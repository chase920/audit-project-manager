# Development Roadmap

> 勾选表示已有可核验实现；平台验收另行记录，UI 原型不计作完整业务模块。

## Milestone 0 — Engineering foundation
- [x] Repository, product scope, architecture and development documentation
- [x] React/TypeScript/Vite and Tauri 2 scaffold
- [x] Windows CI frontend and Rust quality gates
- [ ] Contribution guidance

## Milestone 1 — Windows desktop shell
- [x] Responsive workspace shell and themes
- [x] Project cockpit, profile and Word fact confirmation export
- [x] Project create/open via Tauri IPC and SQLite project metadata (initial slice)
- [ ] Project list reconciliation and all project metadata persisted in SQLite
- [ ] Windows 10 clean install, upgrade, launch and uninstall acceptance

## Milestone 2 — Project storage foundation
- [x] Initial SQLite project table and schema version marker
- [x] Standard project folder initialization
- [x] Reject symlink/non-directory managed paths and database files
- [ ] Versioned migration framework and failure recovery
- [ ] Asset import and file signature detection (backend implementation started on `round2/asset-import-foundation`; pending CI and UI integration)
- [ ] Public / Specialized material categories
- [ ] Complete path containment, file size and archive safety controls
- [ ] SHA-256 content-addressed snapshots and restore
- [ ] Backup / restore

## Milestone 3 — Knowledge and SQL workflow
- [ ] Markdown editor, daily logs, wikilinks and backlinks
- [x] SQL script storage, organization, dialect and project-scoped list
- [x] Immutable SQL version snapshots with SHA-256 and current-version pointer
- [x] Manual SQL run records linked to exact script versions
- [x] Offline lexical validation for balanced strings, quoted identifiers, comments and parentheses
- [ ] SQL syntax highlighting and full dialect-aware static parser
- [ ] Version text diff and restore-as-new-version
- [ ] Import original result attachments byte-for-byte
- [ ] Run history search, filters and summaries
- [ ] One-click local ZIP export with CSV, JSON manifest and original attachments
- [ ] Enforce no database connectivity, SQL execution, credential storage or browser automation

## Milestone 4 — Audit evidence workflow
- [ ] Anomaly register and categories
- [ ] Deliverables and tags
- [ ] Typed evidence relationships
- [ ] Link SQL runs/results to logs, anomalies and deliverables
- [ ] File map visualization
- [ ] Search and indexing

## Milestone 5 — Windows release readiness
- [ ] PDF / DOCX / XLSX preview
- [ ] OFD and 7z compatibility evaluation
- [ ] Integrated regression, malformed-file and large-project tests
- [ ] Freeze core scope and complete release checklist
- [x] Windows icon resource and CI preflight
- [ ] NSIS/MSI artifacts, SHA-256, clean install/upgrade/launch
- [ ] Windows release candidate and stable release

## Later platform phase — UOS
- [ ] Evaluate UOS toolchain after Windows stability
- [ ] UOS build and target-device compatibility validation

## Build cadence
- PRs run frontend and Rust quality gates.
- Package candidates are built only after quality gates pass.
- Stable release requires Windows 10 device acceptance; CI alone is insufficient.


## 十轮并行研发执行计划

完整需求编号、逐项验收标准、五项新增建议（资料智能管理、SQL 工作台、全文检索、成果模板/报告草稿、备份恢复/完整性）及并行研发规则统一维护于 [docs/REQUIREMENTS.md](REQUIREMENTS.md)。

| 轮次 | 交付主题 | 核心需求范围 |
|---|---|---|
| 1 | 需求冻结、数据模型、持久化底座 | A/B、schema/migration、IPC 契约、安全基线 |
| 2 | 资料管理闭环 | C：导入、签名、分类、去重、版本、预览 |
| 3 | SQL 工作台闭环 | D：脚本、版本、人工运行记录、附件和归档 |
| 4 | 检查日志与知识管理 | E：Markdown、持久化、双向链接、引用 |
| 5 | 异常事项与证据链 | F：事项、状态、证据关系、驾驶舱 |
| 6 | 全文检索 | G：本地索引、筛选、定位、重建和性能 |
| 7 | 成果模板与报告草稿 | H：模板、字段映射、可编辑输出、人工复核 |
| 8 | 备份、恢复与完整性 | I：备份包、manifest、恢复、哈希校验、演练 |
| 9 | 全模块集成与质量加固 | J 前置项：端到端、安全、性能、迁移、文档 |
| 10 | Windows 稳定版验收 | J：NSIS/MSI、哈希、Windows 10/11 实机安装升级卸载和业务验收 |

### 并行执行方式
- 常驻四条主线：A 数据与安全底座；B 资料与知识；C SQL 与审计业务；D 前端交付、测试和发布。
- 每轮至少三条主线有可核验代码成果；数据库迁移由底座主线统一编号，模块间通过稳定 IPC/API 契约集成。
- CI 等待期间继续开发独立模块、测试和文档；不在依赖接口未验证时堆叠下游功能。
- 每轮至少补充 30 个有明确断言的细分测试场景；安全敏感模块按风险追加。
- 每轮结束更新开发历史、PR/commit、CI 结果、缺陷率和未完成需求。
- 十轮完成的定义是 A-J 核心需求全部通过自动化测试，并完成 Windows 10/11 实机验收；UOS 在 Windows 稳定版后推进。



### 第二轮当前交付状态（2026-12-20）
- 已实现：单文件导入基础、扩展名/签名校验、SHA-256 内容寻址、重复内容识别、SQLite 资料元数据、导入后初始版本 v1、资料清单查询与前端展示。
- 正在验收：当前资料导入与清单展示提交的 Windows CI。
- 尚未完成：重复资料引用策略、目录递归批量导入、可取消/进度、分类/标签/元数据编辑、版本历史/差异/恢复、DOCX/XLSX/PDF 只读预览。
- 因此 C-01/C-03/C-04/C-06/C-09/C-10 均不得整体勾选完成。


### 第二轮并行支线进展：资料版本管理
- 已实现版本历史查询、新版本快照、历史版本恢复（恢复时创建新版本，不覆盖历史）。
- 已实现前端版本历史和恢复操作。
- 仍需完成 CI、实机验收，以及版本内容损坏/路径异常/并发新增版本等边界场景测试。


### 第二轮进度补充：目录批量导入
- 已新增递归目录导入、单文件复用现有签名校验与 SHA-256 去重流程、失败明细和汇总 UI。
- 已加入 32 层深度、5000 文件数量上限，拒绝符号链接并跳过项目内部 `.audit` 管理目录。
- 实时进度、取消、断点续传尚未实现，仍列为待完成项。


### 第二轮进展补充：重复资料引用
- 新增数据库 schema v3，支持重复资料来源引用而不重复复制内容。
- 单文件与目录导入可选择跳过重复文件或建立引用；建立引用前再次核验 SHA-256。
- 资料列表和详情展示引用数量与来源路径。
- 迁移、幂等和哈希一致性测试已加入，等待 CI。


### 第三轮当前交付状态（2026-12-20）
- 已开发（待 CI 验收）：SQL 脚本本地存储、方言/分类、SHA-256 不可变版本快照、版本列表、当前版本指针、人工运行结果登记、运行记录与精确脚本版本绑定、项目隔离 IPC 和工作台 UI。
- 新增离线词法检查：识别未闭合字符串/标识符、块注释和括号不平衡；该检查不冒充完整方言语法解析。
- 产品边界：SQL 工作台仅存储脚本文本和人工录入的运行结果；未实现数据库连接、SQL 执行器、凭据保存或自动化浏览器功能。
- 尚未完成：注释/高亮、离线静态语法检查、版本差异、运行结果附件、筛选统计和一键归档导出。
- 本轮质量门槛：TypeScript/Vite、Rust fmt/Clippy/check/test 全部通过；新增版本历史、跨脚本版本绑定、无效结果类型和项目路径安全测试。


### 第一轮收尾状态（2026-12-20）
- [x] PR #47 已合并至 develop（`5fd7940`）。
- [x] 对应 CI 前端/Rust 质量门禁通过。
- [x] Windows NSIS 与中文 MSI 安装包在 Windows runner 构建成功，SHA-256 和 artifact 上传通过。
- [ ] Windows 10/11 实机安装、升级、启动、核心业务和卸载验收。


### 第二轮补充支线：资料元数据管理
- [x] 资料分类、标签、来源、来源日期、责任人和备注的读取/编辑/保存。
- [x] SQLite Immediate 事务更新，保留未知 JSON 字段；损坏元数据拒绝覆盖。
- [x] 前端资料清单增加“维护信息”编辑入口。
- [ ] 批量元数据编辑、资料预览、资料与日志/SQL/异常/成果关系、资料清单导出。


### 第四轮：检查日志与知识管理（进行中）
- [x] SQLite schema v4：日志分类、标签字段及分类/日期索引。
- [x] 每日检查日志新建、编辑、查询、持久化。
- [x] Markdown 原文安全存储和纯文本预览（不执行 HTML/脚本）。
- [x] `[[asset:id|名称]]`、`[[sql:id]]`、`[[log:id]]` 内部链接，保存时校验目标存在。
- [x] 通过 evidence_links 维护日志出链和反向引用；更新日志时事务替换旧链接。
- [ ] 日志模板、时间线、全文检索、附件和导出。
- [ ] 资料/SQL/日志跨模块关联 UI 深化和 Windows 集成验收。


### 第四轮补强：日志模板
- [x] 内置日常检查、资金检查、现场访谈三类 Markdown 模板。
- [x] 自定义模板创建、编辑和版本号递增；禁止覆盖内置模板。
- [x] 模板支持项目名称和检查日期占位符，前端可插入模板或将当前正文另存为模板。


## 2026-12-21：第一至第五轮收尾核查与第六至第八轮启动

### 可核验的集成与验收状态
- 第 1 轮：PR #47 已合并（见本文件前文）；Windows CI 曾通过。Windows 10/11 实机安装、升级、启动、核心业务和卸载仍未完成，故平台验收保持未验证。
- 第 2 轮：资料管理核心已通过 PR #57 集成；批量元数据、manifest 导出和版本比较补强在 PR #63，Windows CI run 50648878792 的前端/Rust 质量门禁和 Windows 安装包 job 均成功，但 PR 当前与 develop 存在合并冲突，尚未集成。目录导入进度/取消、预览和跨模块关联仍需收尾。
- 第 3 轮：SQL 工作台核心已通过 PR #57 集成；版本差异、历史恢复和归档导出补强在 PR #62，Windows CI run 50647164910 的前端/Rust 质量门禁和 Windows 安装包 job 均成功，但 PR 当前与 develop 存在合并冲突，尚未集成。运行结果附件、筛选统计等需求仍需收尾；SQL 继续严格保持不连接、不执行、不保存凭据的边界。
- 第 4 轮：日志知识库 PR #61 已合并；日志模板 PR #64 已于 2026-12-21 合并，合并提交 1a8262f3bf387bcbb540416aee7a1108e438d0e9。PR #64 对应 Windows Actions run 50649894610 的前端/Rust 质量门禁和 Windows 安装包构建均成功，产物 artifact 17375697791 已上传（SHA-256 ed763b5cab9a81dd4cb00c8b589ac7d84f346f4957aa6a827ae735ebfef037c6）。日志时间线、附件、全文检索及跨模块关联仍待补齐。
- 第 5 轮：异常事项/证据链 PR #59 为关闭且未合并状态；不能视为已集成。需从当前 develop 基线重建干净集成 PR，补齐证据来源版本/哈希快照、删除保护、驾驶舱真实统计及文件地图，并重新执行完整 CI。
- 旧 PR #1（项目基础分支）仍为 Draft 且与 develop 分叉；其历史 Actions 证据不足，不作为当前已验收功能依据。不得直接强制合并。

### 第六至第八轮启动任务
- 第 6 轮全文检索：GitHub issue #65（https://github.com/chase920/audit-project-manager/issues/65）。覆盖元数据/正文索引、受限本地内容提取、筛选/定位、增量更新、删除同步、重建与性能边界。
- 第 7 轮成果模板与报告草稿：GitHub issue #66（https://github.com/chase920/audit-project-manager/issues/66）。覆盖模板版本、字段映射、可编辑草稿、来源追溯、人工复核和 DOCX/XLSX 输出。
- 第 8 轮备份恢复与完整性：GitHub issue #67（https://github.com/chase920/audit-project-manager/issues/67）。覆盖一致性快照、确定性 manifest、SHA-256、恢复预检、原子恢复/回滚及损坏/中断演练。
- 三轮可并行开展设计、接口契约、测试夹具和互不冲突模块；SQLite schema 迁移由数据底座主线统一编号。第 6 轮索引必须能报告未索引文件，不得将解析失败伪装为无搜索结果；第 7 轮不得自动生成审计结论；第 8 轮以不损坏原项目为最高约束。

### 本次状态判定
- 第 1 至第 5 轮：未全部收尾。第 1/4 轮核心已有合并和 CI 证据；第 2/3 轮增强 PR 有 CI 证据但尚未合并；第 5 轮尚未集成；所有 Windows 实机验收仍未验证。
- 第 6 至第 8 轮：任务已拆分并启动（issues #65–#67）；目前不宣称已有功能代码完成。
- 后续必须先解决 #62/#63 的基线冲突和第 5 轮集成，再逐步把第 6–8 轮代码提交到独立分支并通过门禁。


## 2026-12-21 集成状态更新（第二至第五轮）

- 第二轮重新集成 PR：#75（资料批量元数据、manifest、版本比较）。前端/Vite、前端回归、Rust fmt、Clippy、check、test 已全部通过；Windows 安装包构建仍需最终结果。
- 第三轮重新集成 PR：#77（SQL 版本比较、恢复为新版本、归档导出），以 PR #75 集成分支为基础；待前序合并后转向 develop。
- 第五轮重新集成 PR：#78（异常事项、状态历史、证据关联、不可变快照）。schema v5/v6；需验证完整 CI、旧项目连续迁移、驾驶舱真实统计和文件地图。
- 第二、三轮旧 PR #62/#63 和第五轮旧 PR #59 不再直接合并；新 PR 以三方合并保留当前 develop 和第四轮工作区。
- 第六轮全文检索仍在 PR #68。Clippy 已发现并修复 9 参数函数问题，修复后正在重新运行；第六轮 schema 迁移需在第五轮 v6 基础上提升为 v7。
- 第七轮成果模板与第八轮备份恢复仍为设计/接口开发阶段，不能因设计 PR 已建立而标记完成。


## Round 6 进展：本地全文检索首批集成

- 新增项目内 FTS5 索引服务，覆盖资料元数据、SQL 当前版本文本、检查日志、异常事项及成果模板。
- 新增 Tauri IPC：`rebuild_search_index`、`search_project`；新增 React 项目全文检索面板和手动索引重建。
- 索引采用 SQLite Immediate 事务；记录索引时间和 SHA-256 来源指纹；查询限制 256 字符，最多 100 条结果。
- 为配合 Round 5 schema v5/v6，FTS5 虚拟表迁移编号统一为 schema v7；不得与异常事项迁移争用 v5。
- 当前仅为 Round 6 首批交付。DOCX/XLSX/PDF 正文提取、自动增量更新/删除同步、日期/类型/标签筛选、命中原件定位、取消和大项目性能验收仍未完成。


## Round 7 进展：成果模板与复核草稿首批代码

- schema v8 新增 deliverable_templates、deliverable_drafts、deliverable_sources、deliverable_exports。
- 新增成果模板和草稿 Rust 服务、Tauri IPC 与工作区 UI。
- 来源快照当前覆盖 asset/log/sql/anomaly，保存来源版本、相对路径（适用时）、JSON 快照和 SHA-256。
- 草稿状态必须依次 draft→reviewed→confirmed；提交复核后禁止直接修改草稿。
- 已增加 30 个 Rust 测试场景。
- DOCX/XLSX 文件生成、模板版本编辑、导出原子发布/回读校验仍未实现；不得标记 H-01 至 H-07 完成。


## Round 8 进展：本地备份/恢复首批实现

- 启用 rusqlite backup feature，使用 SQLite 在线备份 API 生成一致性数据库快照。
- 新增确定性排序的 manifest，记录 project ID、schema 版本、文件相对路径、大小和 SHA-256，并独立校验 manifest 哈希。
- 备份拒绝路径穿越、绝对路径、符号链接、特殊文件、重复路径、缺失/额外文件和超出大小/文件数上限的输入。
- 恢复先验证所有文件，再写入新临时目录；执行 SQLite integrity_check 与 foreign_key_check 后原子发布，绝不覆盖现有目录。
- 新增 React 备份、验证和恢复到新目录工作区；新增 30 个 Rust 测试场景。
- 当前备份为目录形式，不支持覆盖恢复、ZIP、加密、定时备份和云同步；并发修改项目原件期间仍需避免文件快照不一致。
