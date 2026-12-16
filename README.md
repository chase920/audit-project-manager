# 审计项目管理器 | Audit Project Manager

面向审计项目的本地优先知识管理与证据链管理桌面应用。目标平台：Windows 10 优先，后续验证统信 UOS。

## 产品目标

将调阅资料、SQL 脚本、每日检查日志、异常数据、项目成果和文件地图组织为可检索、可关联、可追溯的审计工作空间。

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

当前处于 Milestone 0：工程基础与架构定义。应用程序脚手架和 Windows 构建流水线将在下一阶段建立。
