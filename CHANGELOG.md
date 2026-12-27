# 更新日志

## [S3 · 日志提升与知识库变更日志] - 2026-12-28

### 新增
- S3 FR-3.6 日志条目提升（schema v11）：检查日志一键提升为异常条目、问题卡片或稳定知识页，自动建立 `derive` 派生与反向 `reference` 互指链接，拒绝重复提升；新增 `compiled_pages` 表与编译页修订界面。
- S3 FR-3.7 知识库变更日志：新增 append-only `knowledge_change_log` 表（SQLite 触发器禁止 UPDATE/DELETE），记录日志提升、链接增删、矛盾状态变更与编译页修订，含操作人与理由，支持筛选与 `log.md` Markdown 导出。
- 新增 6 个 Tauri command（`promote_log_entry`、`list_compiled_pages`、`get_compiled_page`、`update_compiled_page`、`list_knowledge_changes`、`export_knowledge_change_log_markdown`），合计 97 个，全量接线。

### 文档
- 新增 `docs/S3_LOG_PROMOTION_AND_CHANGE_LOG.md`。

## [S3 · 矛盾登记卡与质检闭环] - 2026-12-27

### 新增
- S2 侧车元数据导出与只读离线证据包：`*.meta.md` 单向交接视图、证据链三段总览、逐条签核清单与 `SHA256SUMS.txt`。
- S3 FR-5.5 矛盾登记卡（schema v10）：`contradiction_cards` 表保存冲突类型（金额/口径/时点/主体）、状态、结论、责任人与闭环时间；v9 存量 `contradicts` 边自动补卡；与 `evidence_links.status` 双向同步。
- 出具前未决矛盾清零门禁：复核通过、成果包导出与正式成果确认在后端强制校验，相关成果条目在界面持续提示并禁用出具动作。
- 新增 3 个 Tauri command（`get_contradiction_cards`、`upsert_contradiction_card`、`get_deliverable_contradiction_gate`），合计 91 个。

### 文档
- 新增 `docs/S2_SIDECAR_AND_EVIDENCE_PACK.md`、`docs/S3_CONTRADICTION_CARDS.md`。

## [0.2.0-2 测试构建（test-build-latest）] - 2026-12-21

### 新增
- PR #113 合入（`dca4ec9`）：U4 项目管理与持久化回归（40 场景）、U5 资料检索索引（schema v5 + FTS5）检索与重建、U6 成果模板/人工复核链/DOCX·XLSX·ZIP 成果包导出与字体兼容。
- CI：合并进 `develop` 时自动构建 Windows NSIS `.exe` / MSI `.msi` 并刷新预发布 Release `test-build-latest`（含 `SHA256SUMS.txt`），说明见 `docs/TEST_BUILD.md`。
- 新增已合并/已关闭旧分支清理工作流（`.github/workflows/branch-cleanup.yml` + 清单文件）。

### 验证状态
- `cargo test --lib` 225 passed / 0 failed；Windows 质量门禁（前端构建与测试、fmt、Clippy、cargo check/test）通过。
- 本条目为测试构建记录，不是稳定版；Windows 10/11 与 UOS 20 专业版 1032 实机验收均未完成。

## [0.2.0-2] - 2026-12-19（Windows 候选版）

### 新增
- 项目驾驶舱：七个审计阶段任务及手动进度维护。
- 项目基本信息、SQL 方言、标签、审计期间，个人资料与 Word 事实确认书导出。
- Rust + SQLite 项目初始化首版：项目主记录、schema 版本标记、标准目录创建、从项目数据库重新打开。

### 修复
- 将预发布版本号改为数字标识 `0.2.0-2`，以满足 Tauri/WiX MSI 对预发布版本标识的限制。
- 打开普通文件夹前先检查项目数据库，避免误创建项目元数据。

### 验证状态
- Actions run [50500416931](https://github.com/chase920/audit-project-manager/actions/runs/50500416931)：前端构建/测试、Rust fmt、Clippy、cargo check、cargo test 全部通过；NSIS 成功，MSI 因旧版本字符串 `rc.1` 失败。
- 本轮新版本号和 SQLite 代码仍待新 Actions 验证；当前没有可确认交付的新版安装包。
- Windows 10 实机安装、升级、启动和卸载尚未验收。

### 已知边界
- 项目列表缓存、驾驶舱清单、个人资料、事实确认编号和显示偏好仍有 localStorage 数据。
- SQLite 目前只保存项目主记录；资料导入、SQL 管理、日志、异常、证据关系、搜索和备份恢复仍待开发。
