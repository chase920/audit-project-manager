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

具体架构和阶段计划见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)、[docs/PRODUCT_SPEC.md](docs/PRODUCT_SPEC.md) 和 [docs/ROADMAP.md](docs/ROADMAP.md)。

## 安全原则

本仓库只存放源代码、开发文档和虚构测试数据。严禁提交真实审计资料、客户数据、项目数据库、凭据或生产环境连接信息。项目资料默认留在用户本地设备。

## 开发状态

当前处于 Milestone 1：Windows 桌面壳初步搭建。前端工程、Tauri 基础框架和 Windows 构建工作流已提交；尚待真实 Actions 构建验证。当前项目创建界面仍为原型，尚未接入真实项目目录和 SQLite。


## 开发者文档入口

新加入项目的开发者建议从 [开发者上手指南](docs/DEVELOPER_GUIDE.md) 开始，并按下列文档了解项目：

- [代码地图与函数索引](docs/CODE_MAP.md)：当前实际文件、组件、函数和依赖。
- [开发历史与迭代记录](docs/DEVELOPMENT_HISTORY.md)：按时间了解每次迭代、技术决策、提交和遗留事项。
- [已知问题与回归案例库](docs/KNOWN_ISSUES.md)：当前问题、技术债、复现方式和测试矩阵。
- [开发技术与工程经验手册](docs/DEVELOPMENT_EXPERIENCE.md)：语言、框架、函数模式和故障经验。
- [项目质量管理规范](docs/QUALITY_MANAGEMENT.md)：研发、测试、审查、CI 和发布门禁。

所有文档均区分“已实现”“已配置”“已设计”和“待验证”，请以源码、测试和对应 commit 的 CI 证据为准。
