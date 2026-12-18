# 审计项目管理器 | Audit Project Manager

面向审计项目的本地优先知识管理与证据链管理桌面应用。**Windows 10 为第一优先平台**；待 Windows 版稳定后，再评估和验证统信 UOS。

## 产品目标

将调阅资料、SQL 脚本、每日检查日志、异常数据、项目成果和文件地图组织为可检索、可关联、可追溯的审计工作空间。

**SQL 功能边界：**本软件只负责保存、分类、注释和版本管理 SQL 脚本，并可提供语法高亮及离线静态语法校验。实际 SQL 查询仍在用户现有的浏览器业务系统中进行；本软件不连接数据库、不提交或执行 SQL，也不接管浏览器操作。

## 技术路线

- Rust + Tauri 2：桌面应用与核心业务
- React + TypeScript：用户界面
- SQLite + FTS5：本地元数据和全文检索
- CodeMirror 6：Markdown / SQL 编辑
- PDF.js：PDF 预览
- Cytoscape.js：文件关系地图

具体架构和阶段计划见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)、[docs/PRODUCT_SPEC.md](docs/PRODUCT_SPEC.md) 和 [docs/ROADMAP.md](docs/ROADMAP.md)。代码质量规范与历史问题复盘见 [docs/ENGINEERING_QUALITY.md](docs/ENGINEERING_QUALITY.md)。

## 开发者资料

- [开发者上手指南](docs/DEVELOPMENT_GUIDE.md)：技术栈、分支协作、测试和完成定义。
- [开发历史与经验总结](docs/DEVELOPMENT_HISTORY.md)：按时间记录可验证的工程里程碑、CI证据和待验收风险。
- [工程质量规范](docs/ENGINEERING_QUALITY.md)：Rust/SQLite/文件安全、前后端接口、测试与审查规则。
- [Windows 完成计划](docs/WINDOWS_COMPLETION_PLAN.md)：剩余工作、并行工作流和正式发布门槛。
- [Windows 0.1.0 构建候选说明](docs/releases/0.1.0-windows-rc.md)：安装包校验值、构建证据和实机验收清单。

## 安全原则

本仓库只存放源代码、开发文档和虚构测试数据。严禁提交真实审计资料、客户数据、项目数据库、凭据或生产环境连接信息。项目资料默认留在用户本地设备。

## 开发状态

当前已具备本地项目创建/打开、资料归档与版本、每日检查日志、SQL 脚本及外部运行留痕、异常疑点、项目成果版本管理，以及覆盖数据库/资料/历史快照/SQL 结果附件的完整项目备份与校验恢复，并支持审计计划任务、责任分工、状态历史和任务证据关联，提供逾期/近期到期/未分配/缺少证据的全局统计，以及带表格公式注入防护的审计任务 CSV 清单导出。项目资料列表现已提供只读 PDF 预览，支持分页和缩放；后端只允许读取项目目录内的普通 PDF 文件，拒绝路径越界/符号链接，并限制单文件 50 MB。PDF 预览仍需通过 Windows CI 和实机验收。项目驾驶舱已提供资料/日志/疑点/SQL/成果统计、七类业务数据统一检索及类型筛选、最近活动时间线、SQLite/文件/证据关联完整性检查，覆盖资料与成果当前文件、历史快照、SQL 脚本版本及运行结果附件的 SHA-256 篡改检测，并支持导出 Markdown 项目汇总报告和覆盖资料/SQL运行结果附件/成果版本的 CSV 证据清单；新增七类业务对象的统一证据关系管理和数据库 v3/v4/v5 迁移。当前仍处于开发验证阶段；Windows CI、安装包及 Windows 10 实机验收全部通过前，不视为可发布版本。
