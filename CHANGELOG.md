# 更新日志

## [UI v1.5 深化 · PDF 缩略图与大文档搜索] - 2026-12-29

### 预览深化
- PDF 侧栏新增「目录 / 缩略图」双视图：缩略图按当前页前后 8 页按需渲染、缓存上限 80 页，当前页以边框与加粗页码标识，点击直达。
- PDF 书签目录定位支持整数页码目标与 `#page=N` 链接，降低多级目录项无法跳转的概率。
- PDF 全文搜索覆盖页数由 60 页提升至 200 页，每 8 页让出主线程并展示扫描进度，支持「取消」搜索；命中页跳转后滚动至首个高亮；复制本页文本保留段落换行。
- OFD 补齐命中页上/下一处导航、Enter 跳下一命中页与搜索框内 Esc 清空搜索；7Z / ZIP 补齐 Ctrl+F 聚焦筛选与 Esc 清空筛选。

## [UI v1.5 收口 · 全应用图标统一与 PDF 目录/搜索精度] - 2026-12-29

### UI
- 14 个视图与组件文件共 80 处图标统一为 16px / 描边 1.75，快捷键徽标改用文本 `⌘`；仅空状态插画保留装饰尺寸。
- 移除 `--r-xs / --r-sm / --r-md / --r-lg` 别名，50 处引用收敛到分层圆角令牌（`--r-control / --r-panel / --r-card / --r-dialog`）。

### 预览深化
- PDF 书签目录递归携带目标，修复多级嵌套目录项无法跳转；全文搜索增加 180ms 防抖与竞态序号，区分「搜索中…」与「无匹配」；新增命中页上/下一处导航、整页文本复制按钮及搜索框内 Esc 清空搜索。

## [UI v1.5 · 25 条界面规范落地与预览交互深化] - 2026-12-29

### UI
- 建立分层圆角令牌（控件 6 / 内嵌 6·8 / 面板 10 / 卡片 14 / 弹窗 20），内层圆角按外层圆角与间距收敛；去除按钮、标签、头像、阶段标识与进度条的胶囊圆角，补齐 `.icon-button` 定义。
- 统一 4/8/12/16/24/32/48 间距刻度，组内小于组间；统一图标 16px 与 1.75 描边，新增 `.nav-item--sub` 二级菜单缩进。
- 总览驾驶舱改为非等大布局，突出核心数字并统一 `tabular-nums`；四项健康度改为共享分隔带，状态同时以颜色、符号与文字表达。
- 去除列表图标彩色背景与重复边框，收敛轻柔阴影；保持品牌红与中性墨线聚焦，无蓝紫渐变与发光。

### 预览深化
- PDF：页码直接输入跳转、适配宽度 / 实际大小、PDF.js `TextLayer` 文本选择与复制、书签目录侧栏、文件大小 / SHA-256 / 页面尺寸元信息、键盘快捷键（←/→、+/-、Ctrl+F、Esc）。
- OFD：缩放与适宽、页码跳转、全文搜索与命中页高亮、元数据状态条与快捷键。
- 7Z / ZIP：条目名称筛选、路径层级缩进、类型文字标签（目录 / 文本 / 图片 / PDF / 其他）与 CRC32 对齐展示。

### 文档
- 新增 `docs/UI_V15_PREVIEW_AND_LAYOUT.md`，更新 `README.md`。

## [S3 · PDF 预览深化与 OFD / 7Z / ZIP 只读预览] - 2026-12-29

### 新增
- PDF 预览深化（FR-7.3 / FR-1.4）：引入 `pdfjs-dist@4.10.38` 与按需 `lazy()` 加载的 `PdfPreviewModal`，支持真实分页渲染、翻页、0.5×–2× 缩放、90° 旋转、全文文本搜索与命中页跳转、页内高亮；主包不携带 PDF.js。
- OFD 只读解析预览（FR-1.4）：`document_preview.rs` 解析 `OFD.xml` / `Document.xml` / 各页 `Content.xml`，输出元数据、页面尺寸（mm）、TextCode 坐标与段落；前端提供版式视图与文本视图切换，明确不验证数字签名/印章法律效力。
- 7Z / ZIP 只读预览（FR-1.5）：引入 `sevenz-rust@0.6.1`（仅解压），提供包内条目清单、大小、CRC32 与限额内单条目内容预览；文本/图片直接展示，包内 PDF 一键转交 PDF 预览器，其他二进制明确提示不展开二级内容。
- 文本资料预览：TXT / MD / CSV / JSON / SQL 只读预览；`asset_store.rs` 新增 OFD（ZIP 签名）与 7Z 签名识别，签名不匹配明确报错。
- 新增 4 个 Tauri command（`read_project_document_bytes`、`read_project_text_preview`、`read_project_ofd_preview`、`read_project_archive_preview`），由 107 增至 **111** 个，全量接线；`OfficePreviewModal` 升级为统一格式路由外壳。

### 安全
- 复用统一项目路径安全校验；拒绝符号链接、越界路径与不安全归档条目名；30 MB 文件、64 MB 累计解压、4 MB 单条目等限额；只读内存解析，不写盘、不执行包内脚本、不支持加密 7Z 解密。

### 文档
- 新增 `docs/S3_PDF_OFD_7Z_PREVIEW.md`，更新 `README.md` 与 `report_export.rs` 的 OFD/7Z 评估文案。

## [S3 · 疑点升级、对象时间轴与 SQL 片段复用] - 2026-12-29

### 新增
- S3 FR-4.3 疑点数据对象化与「疑点 → 异常」转化（schema v13）：新增 `suspicion_items` 表与 `suspicion_store.rs`，疑点由 SQL 人工运行记录派生并固化来源脚本版本与 SHA-256；一键升级为异常时在单个 Immediate 事务内分配 `APM-{:03}` 编号、建立 `suspicion → anomaly` 的 `derive` 与反向 `reference` 链接、追加 append-only 变更日志，并阻止重复登记与重复升级。
- S3 FR-3.4 对象时间轴回溯：新增 `timeline_store.rs` 与「知识」视图时间轴分区，按脚本/SQL 运行/疑点/异常/日志/资料等 9 类对象聚合外键派生与两跳语义边关联的运行记录、疑点、日志、异常状态流转、证据链接与知识变更日志，按时间倒序回放。
- S3 FR-2.2 SQL 片段复用：新增 `sql_snippets` 表与 `snippet_store.rs`，支持按标题 upsert、分类筛选、一键插入 SQL 编辑器与删除。
- 新增 7 个 Tauri command，由 100 增至 **107** 个，全量接线。

### 文档
- 新增 `docs/S3_SUSPICION_TIMELINE_AND_SQL_SNIPPETS.md`。

## [S3 · 资料摘要页与变更日志埋点收口] - 2026-12-28

### 新增
- S3 FR-1.7 资料摘要页（schema v12）：新增 `material_summaries` 表与 `summary_store.rs`，针对合同、报表、事实确认书生成事实结构化摘要页，记录来源指纹、关键字段、涉及主体/期间/金额与原文页码定位；仅事实提取与结构化，不下审计结论，须人工确认（已确认 / 已驳回）后生效，并与原件建立 `derive` 与 `reference` 双向互链。
- 资料摘要页界面：「调阅资料」新增摘要页面板，标注「AI 生成 · 待人工确认」，支持关键字段逐行录入（字段名: 值 @ 页码）、原文页码定位、人工确认人与理由留痕。
- S3 FR-3.7 变更日志埋点补齐：资料导入、分类变更（资料）、版本跳跃（SQL）、异常状态变更四类业务写入点接入 append-only `knowledge_change_log`；「资料删除」受控事件类型已预留，待资料删除能力上线后接入。
- 新增 3 个 Tauri command（`create_material_summary`、`list_material_summaries`、`confirm_material_summary`），合计 100 个，全量接线。

### 修复
- Windows 测试目录清理：显式释放 SQLite 连接句柄，修复 `knowledge_store` 与 `summary_store` 测试在 Windows 上因 `os error 32` 导致的偶发清理失败。

### 文档
- 新增 `docs/S3_MATERIAL_SUMMARY_AND_CHANGE_LOG_INSTRUMENTATION.md`。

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
