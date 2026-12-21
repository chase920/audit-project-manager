# 审计项目管理器 | Audit Project Manager

面向审计项目的本地优先知识管理与证据链管理桌面应用。**Windows 10 为第一优先平台**；待 Windows 版稳定后，再评估统信 UOS。

## 产品目标
将调阅资料、SQL 脚本、每日检查日志、异常数据、项目成果和文件地图组织为可检索、可关联、可追溯的审计工作空间。

**SQL 边界：**仅保存、分类、注释和版本管理 SQL 脚本，可提供语法高亮与离线静态校验；不连接数据库、不执行 SQL、不保存生产凭据、不自动操作浏览器。

## 当前开发状态
已具备桌面工作台、项目驾驶舱、个人资料/Word 导出、主题和显示设置。项目创建/打开已开始迁移至 Rust + SQLite：当前可初始化项目数据库和标准目录，并从数据库读取项目主记录。项目列表缓存、驾驶舱任务、个人资料和显示偏好仍部分使用 localStorage。资料导入、SQL 管理、日志、异常、证据关系和全文搜索仍待开发。

本项目尚未达到稳定正式版标准。请以 [路线图](docs/ROADMAP.md)、[更新日志](CHANGELOG.md)、[开发历史](docs/DEVELOPMENT_HISTORY.md) 和 Actions 验证为准。

## 测试安装包
- Windows 滚动测试包（每次合并进 `develop` 自动重建并覆盖）：[test-build-latest](https://github.com/chase920/audit-project-manager/releases/tag/test-build-latest)。校验方式与测试范围见 [docs/TEST_BUILD.md](docs/TEST_BUILD.md)。
- UOS 20 预编译包：[v0.1.0-uos20](https://github.com/chase920/audit-project-manager/releases/tag/v0.1.0-uos20)（Tauri 1.8 / `uos/tauri1` 分支构建）。

## 技术路线
- Rust + Tauri 2：桌面应用与核心业务
- React + TypeScript：用户界面
- SQLite + FTS5：本地元数据和全文检索
- CodeMirror 6：Markdown / SQL 编辑
- PDF.js：PDF 预览
- Cytoscape.js：文件关系地图

## 安全原则
仓库仅存放源代码、开发文档和虚构测试数据。严禁提交真实审计资料、客户数据、项目数据库、凭据或生产连接信息。项目资料默认留在用户本地设备。

## 开发者文档
- [开发者上手指南](docs/DEVELOPER_GUIDE.md)
- [代码地图](docs/CODE_MAP.md)
- [开发历史](docs/DEVELOPMENT_HISTORY.md)
- [已知问题](docs/KNOWN_ISSUES.md)
- [开发经验手册](docs/DEVELOPMENT_EXPERIENCE.md)
- [质量管理规范](docs/QUALITY_MANAGEMENT.md)
