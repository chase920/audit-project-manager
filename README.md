# 审计项目管理器 | Audit Project Manager

面向审计项目的本地优先知识管理与证据链管理桌面应用。**Windows 10 为第一优先平台**；待 Windows 版稳定后，再评估统信 UOS。

## 产品目标
将调阅资料、SQL 脚本、每日检查日志、异常数据、项目成果和文件地图组织为可检索、可关联、可追溯的审计工作空间。

**SQL 边界：**仅保存、分类、注释和版本管理 SQL 脚本，可提供语法高亮与离线静态校验；不连接数据库、不执行 SQL、不保存生产凭据、不自动操作浏览器。

## 当前开发状态
基线：`develop @ f5581df`（PR #131，schema **v13**，111 个 Tauri command）+ UI v1.5 25 条界面规范落地、收口与 PDF 缩略图/大文档搜索深化（schema 保持 **v13**，111 个 Tauri command）。

- **后端已落地**：项目初始化/打开、资料导入与版本快照、SQL 脚本版本与人工运行记录、检查日志、异常事项与 7 态流转、证据关系、成果模板/草稿/来源快照、FTS5 全文检索、一致性备份与恢复、Office/WPS OOXML 只读预览、PDF.js 页面渲染与 OFD / 7Z / ZIP 只读解析。
- **前端已接线**：桌面工作台、项目驾驶舱、个人资料/Word 导出、主题与显示设置，以及跨模块业务工作台（异常事项、SQL 版本、全文检索、成果草稿、备份恢复）与 Office 预览弹窗；项目列表缓存、驾驶舱任务、个人资料与显示偏好仍部分依赖 localStorage。
- **当前阶段**：S0 集成收口 → S1 Windows 实机可用性已确认 → UI P1 / P2 / P3 → UI v1.4 统一界面设计标准适配 → S2 v9 链接版本绑定、中文正式分词、四项证据链健康度、侧车元数据导出与只读离线证据包 → S3 FR-5.5 矛盾登记卡与出具前未决矛盾清零门禁（91 command 全量接线）→ S3 FR-3.6 日志条目提升与 FR-3.7 知识库变更日志（97 command 全量接线）→ S3 FR-1.7 资料摘要页与变更日志埋点收口（schema v12，100 command 全量接线）→ S3 FR-4.3 疑点升级、FR-3.4 对象时间轴回溯与 FR-2.2 SQL 片段复用（schema v13，107 command 全量接线）→ S3 PDF.js 预览深化与 OFD / 7Z / ZIP 只读预览（111 command 全量接线）→ UI v1.5 分层圆角、间距对齐、信息层级与预览交互深化（111 command 全量接线）→ UI v1.5 收口（全应用图标与圆角令牌统一、PDF 目录与搜索精度）→ UI v1.5 深化（PDF 缩略图与大文档搜索、OFD/7Z 快捷键对齐）（111 command 全量接线）。**尚未达到稳定正式版标准**。

请以 [路线图](docs/ROADMAP.md)、[数据模型](docs/DATA_MODEL.md)、[Office 预览矩阵](docs/OFFICE_PREVIEW_MATRIX.md)、[S3 日志提升与知识库变更日志](docs/S3_LOG_PROMOTION_AND_CHANGE_LOG.md)、[S3 资料摘要页与变更日志埋点](docs/S3_MATERIAL_SUMMARY_AND_CHANGE_LOG_INSTRUMENTATION.md)、[S3 疑点升级、对象时间轴与 SQL 片段复用](docs/S3_SUSPICION_TIMELINE_AND_SQL_SNIPPETS.md)、[PDF/OFD/7Z 只读预览](docs/S3_PDF_OFD_7Z_PREVIEW.md)、[UI v1.5 规范落地与预览深化](docs/UI_V15_PREVIEW_AND_LAYOUT.md)、[已知问题](docs/KNOWN_ISSUES.md) 和 Actions 验证为准。

## 测试安装包
- Windows 滚动测试包（每次合并进 `develop` 自动重建并覆盖）：[test-build-latest](https://github.com/chase920/audit-project-manager/releases/tag/test-build-latest)。校验方式与测试范围见 [docs/TEST_BUILD.md](docs/TEST_BUILD.md)。
- UOS 20 预编译包：[v0.1.0-uos20](https://github.com/chase920/audit-project-manager/releases/tag/v0.1.0-uos20)（Tauri 1.8 / `uos/tauri1` 分支构建）。

## 技术路线
**当前已采用**：
- Rust + Tauri 2：桌面应用与核心业务
- React + TypeScript + Vite：用户界面
- SQLite + FTS5：本地元数据、关系与全文检索（schema v13 中文 1/2/3-gram 预分词索引，已移除 `LIKE` 兜底；`contradiction_cards` 矛盾登记卡、`compiled_pages` 编译知识页、`material_summaries` 资料摘要页、`suspicion_items` 疑点数据、`sql_snippets` 片段库与 append-only `knowledge_change_log`）
- Zip + 自研 OOXML 只读解析：DOCX / XLSX / PPTX 及兼容 WPS ZIP 容器预览（详见 [格式矩阵](docs/OFFICE_PREVIEW_MATRIX.md)）
- PDF.js 4.10.38 + sevenz-rust 0.6.1：PDF 分页/缩放/旋转/文本搜索渲染（按需 lazy 加载），OFD 版式文本解析，7Z/ZIP 包内清单与条目只读预览（详见 [PDF/OFD/7Z 预览](docs/S3_PDF_OFD_7Z_PREVIEW.md)）

- CodeMirror 6：SQL 多方言高亮与 Markdown `[[` 五类对象补全（P2 已引入）
- Cytoscape.js：六类对象 / 七类链接关系图谱，按需 `lazy()` 加载（P2 已引入；P3 补六类配额抽样与大图默认层次布局）
- 离线 SQL 格式化器：粘贴自动换行缩进、关键字大写、工具栏按钮与 `Ctrl+Shift+F`（P3 已引入，零新依赖）
- 界面设计标准 v1.4：审计部天津分部统一界面设计标准（品牌红 `#A71E32`、14px 最小字号、400/700 字重、自定义 listbox、可读缩放、渐进式引导、晴光图表色板；详见 [UI v1.4 适配记录](docs/UI_V14_STANDARD.md)）

- 侧车元数据导出与只读离线证据包：`*.meta.md` 单向交接视图、证据链三段总览、逐条签核清单与 `SHA256SUMS.txt`（详见 [S2 交接能力](docs/S2_SIDECAR_AND_EVIDENCE_PACK.md)）
- 日志条目提升与知识库变更日志：结构化日志一键提升为异常/问题卡片/稳定知识页并建立 derive 与反向引用；append-only 知识变更时间线可导出 `log.md`（详见 [S3 日志提升与变更日志](docs/S3_LOG_PROMOTION_AND_CHANGE_LOG.md)）
- 疑点升级与对象时间轴：SQL 运行记录派生疑点并固化来源版本与 SHA-256，一键升级为异常自动建 derive/reference 双向边；按对象聚合运行、疑点、日志、异常状态与变更日志（详见 [S3 疑点升级与时间轴](docs/S3_SUSPICION_TIMELINE_AND_SQL_SNIPPETS.md)）

**后续评估（未引入，勿视为已实现）**：Tantivy 中文分词、图谱 N 度展开与 Web Worker 布局、OFD 图形/印章图元渲染与数字签名验证、UOS 并行适配。

## 安全原则
仓库仅存放源代码、开发文档和虚构测试数据。严禁提交真实审计资料、客户数据、项目数据库、凭据或生产连接信息。项目资料默认留在用户本地设备。

## 开发者文档
- [开发者上手指南](docs/DEVELOPER_GUIDE.md)
- [代码地图](docs/CODE_MAP.md)
- [开发历史](docs/DEVELOPMENT_HISTORY.md)
- [已知问题](docs/KNOWN_ISSUES.md)
- [开发经验手册](docs/DEVELOPMENT_EXPERIENCE.md)
- [质量管理规范](docs/QUALITY_MANAGEMENT.md)
