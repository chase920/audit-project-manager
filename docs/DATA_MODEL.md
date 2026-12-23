# SQLite 数据模型与迁移约定

> 更新基线：2026-12-23 / `integration/rebuild-develop-2026-12-22 @ e71f774`（schema **v8**）。
> 表存在不代表对应业务 UI 已完整接线；以 `src-tauri/src/project_store.rs` 的 `MIGRATIONS` 为唯一事实来源。

## 1. 存储原则

- 每个审计项目独立保存于项目根目录的 .audit/project.db，项目文件夹之间不共享业务数据库。
- SQLite 仅保存结构化元数据、脚本文本、日志正文、关系和索引状态；原始资料/结果附件保留为项目目录中的普通文件。
- 数据库启用外键约束，连接设置 5 秒 busy timeout；所有 schema 变更必须通过版本化 migration。
- PRAGMA user_version 是唯一 schema 版本来源。每个 migration 使用独立 BEGIN IMMEDIATE 事务，SQL 执行和版本号更新同事务提交；失败时自动回滚。
- 应用遇到高于自身支持版本的数据库必须拒绝写入并给出可理解提示，不得降级覆盖。
- 所有文件路径在数据库中存项目根目录相对路径，不持久化未经校验的任意绝对路径。
- 原始文件字节由文件系统保存；数据库记录文件名、大小、媒体类型、SHA-256、分类、导入时间和版本元数据。

## 2. 当前 schema 版本

当前代码定义 `CURRENT_SCHEMA_VERSION = 8`（`PRAGMA user_version` 为唯一版本来源，每步迁移独立 `BEGIN IMMEDIATE` 事务）。

| 版本 | 内容 |
|---|---|
| v1 | 项目主记录 `project` |
| v2 | 阶段任务、资料、资料版本、SQL 脚本/版本/人工运行记录、日志、异常、证据关系、模板、搜索索引元数据、备份记录 |
| v3–v5 | 资料检索、签名与重复引用、资料版本比较等演进 |
| v6 | 异常事项字段、状态历史 `anomaly_status_history`、证据快照 |
| v7 | FTS5 全文索引 `search_documents` / `search_assets_fts` / `search_assets`、检索索引 |
| v8 | 成果模板与不可变模板版本 `deliverable_templates` / `deliverable_template_versions`、草稿 `deliverable_drafts`、来源快照 `deliverable_sources`、复核与状态历史 `deliverable_status_history`、导出记录 `deliverable_exports` |

### 2.1 表与职责（24 张表/虚拟表）

| 表 | 职责 | 关键约束 |
|---|---|---|
| project | 单项目基本信息 | 项目 ID 主键；名称长度约束 |
| audit_stage_tasks | 项目阶段清单 | stage_key 唯一；完成状态布尔约束 |
| assets | 原始资料元数据 | 相对路径唯一；大小非负；SHA-256 长度约束 |
| asset_versions | 资料版本快照索引 | 外键指向 assets；同一资料版本号唯一 |
| asset_duplicate_references | 重复资料引用 | 关联哈希与引用路径 |
| sql_scripts | SQL 脚本身份和当前版本指针 | 脚本独立身份；方言字段 |
| sql_script_versions | SQL 不可变文本版本 | 外键指向脚本；版本号唯一；文本哈希 |
| sql_run_records | 人工录入的外部运行记录 | 绑定脚本及精确版本；结果摘要和备注 |
| audit_logs | 检查日志/工作底稿 | 日期索引；Markdown 正文 |
| anomalies | 异常事项 | 事项编号唯一；状态和分类 |
| anomaly_status_history | 异常状态流转历史 | 外键指向异常；记录操作人、说明与时间 |
| evidence_links | 审计对象间的类型化关系 | 关系组合唯一；来源/目标索引；**v9 计划增 `target_version_no` / `target_sha256` / `status` 与七类受控语义** |
| document_templates | 旧版报告/底稿模板 | 模板格式和版本 |
| deliverable_templates / deliverable_template_versions | 不可变成果模板与版本 | 模板版本哈希不可变 |
| deliverable_drafts | 成果草稿 | 绑定模板版本与状态 |
| deliverable_sources | 成果来源快照 | 记录来源类型、版本、SHA-256 与字段路径 |
| deliverable_status_history | 成果复核与状态历史 | 记录流转前后状态与操作人 |
| deliverable_exports | 成果导出记录 | 导出路径与哈希 |
| search_index_meta | 本地全文索引状态 | 单例记录 ID 固定为 1 |
| search_documents / search_assets / search_assets_fts | FTS5 索引与重建表 | 中文查询当前 `LIKE` 临时兜底，S2 替换为正经分词 |
| backup_records | 备份历史元数据 | manifest 哈希、状态和 JSON manifest |

> **数据模型下一步（S2 v9）**：`evidence_links` 增加目标版本与哈希绑定、收敛 `relation_type` 为 `contradicts` / `supports` / `supersedes` 等七类受控语义，使「证据链健康度」与「版本漂移」可计算。

## 3. 核心关系

- 一个项目数据库对应一个项目主记录。
- 一个资料可有多个版本；版本记录通过 asset_id 关联资料主记录。
- 一个 SQL 脚本有多个不可变版本；每条 sql_run_records 必须指向具体 script_version_id。
- 日志、异常、资料、SQL 运行记录、模板和成果之间通过 evidence_links 建立明确类型的关系。
- evidence_links 的实体外键暂不采用跨类型多态外键；服务层必须按 source_type / target_type 校验目标实体存在。后续可根据业务边界拆分强类型关联表。
- 搜索索引是派生数据，允许从业务表和文件内容重建，不作为原始资料的唯一存储。
- 备份 manifest 是备份内容校验依据；备份历史记录不替代实际备份包。

## 4. SQL 功能安全边界

SQL 相关表只保存脚本、版本和人工录入的运行信息。禁止增加以下能力：
- 数据库连接字符串、账号、密码或其他连接凭据；
- SQL 执行命令、驱动调用、连接池或查询结果自动读取；
- 浏览器自动化、生产系统网页抓取或自动提交查询。

outcome、summary、executor、environment 均由用户手工录入；外部结果文件作为普通附件导入并计算哈希。

## 5. Migration 开发规则

1. 只追加新的递增 migration，禁止修改已发布 migration 的 SQL。
2. 同一 migration 必须包含建表/变更、索引、约束和 schema version 更新的原子事务。
3. 每个 migration 至少覆盖：空库升级、旧版本升级、重复执行/幂等、失败回滚、高版本拒绝。
4. 破坏性变更采用 expand-migrate-contract：先加兼容字段/表，迁移数据并验证，再在后续版本清理旧结构。
5. 不允许把文件系统操作放进 SQLite migration 事务；文件操作必须使用独立的暂存、校验和原子发布流程。
6. migration 不得自动删除项目文件或用户资料。
7. Windows 与 Unix 均应测试数据库路径、锁等待、路径大小写和文件权限差异。

## 6. 第一轮当前实现与待办

已实现代码：
- SQLite v1/v2 migration registry 和独立事务；
- 高版本数据库拒绝；
- 迁移失败时版本号回滚；
- 外键启用、busy timeout；
- v2 核心业务表、唯一约束、检查约束和索引；
- 项目根目录符号链接拒绝；
- 基础 migration、schema 和外键测试。

尚待后续轮次实现：
- 项目列表/最近项目/个人资料/驾驶舱清单完全迁入 SQLite；
- 各业务实体 Repository 和 Tauri IPC；
- 文件导入、版本快照的实际文件写入；
- SQL 编辑、版本服务、人工运行记录 UI；
- 日志/异常/证据关系业务操作；
- FTS5 全文索引构建和增量维护；
- 模板渲染、备份包和恢复服务。

## 7. 第一轮验收边界

本文件和 schema 只能证明数据模型与迁移基础已提交。只有对应 Windows CI 的 fmt、Clippy、cargo check、cargo test 全部通过，且回归结果被记录后，才可将本轮数据库底座标记为 CI-PASS；项目持久化迁移仍需后续完成。


## 8. 应用级项目注册表（第一轮并行支线）

项目级数据库之外，应用数据目录维护独立的 project-registry.sqlite，用于跨项目导航，不承载项目业务明细。

- projects 表保存项目 ID、规范化项目路径、名称、审计期间、SQL 方言、标签、创建/更新时间和最近打开时间。\n- user_profile 表保存审计员姓名、员工号和事实确认书下一个编号；员工资料跨项目共用。\n- project_checklists 表按 project_id 保存驾驶舱阶段任务 JSON，并通过外键随项目注册记录生命周期管理。\n- workspace_state 表保存当前选中项目 ID；外键保证只能选择已登记项目，项目移除后自动清空。
- 项目创建和打开成功后，Tauri IPC 同步登记或更新注册表，并将其设为当前项目；注册表以项目 ID upsert，路径唯一约束阻止同一文件夹被两个项目 ID 重复登记。
- 应用启动时读取注册表，恢复最近项目；注册表记录优先于 localStorage 缓存，同时保留尚未登记的旧缓存项目，避免升级后丢失用户现有导航信息。
- 注册表采用独立 user_version，当前版本为 3；高版本拒绝写入；设置 5 秒 busy timeout，并显式启用外键约束。
- 注册表只保存项目索引元数据；每个项目的业务数据仍留在该项目自己的 .audit/project.db。
- 未来迁移需支持旧 localStorage 项目逐步登记、重复路径冲突提示、项目移动/重定位和最近项目清理。

当前实现状态：注册表 v1/v2 migration、项目 upsert/list、个人资料读写、事实确认编号持久化、驾驶舱清单读写 IPC、前端启动恢复及旧 localStorage 状态迁移已提交到第一轮并行支线；仍待 Actions 编译/测试验证。界面主题、字体和缩放等纯偏好仍保存在本地偏好存储中，不属于项目业务数据。


### 检查日志与知识链接（schema v4）
- `audit_logs` 新增 `category`、`tags_json`，按分类和日期建立索引。
- 日志通过 Markdown 原文保存；内部链接语法 `[[asset:id|label]]`、`[[sql:id]]`、`[[log:id]]`。
- `evidence_links` 记录日志作为 source 的引用关系，支持出链与反向链接查询；链接目标由应用层按类型校验。
- 日志更新和链接重建在同一 SQLite Immediate 事务内完成。
