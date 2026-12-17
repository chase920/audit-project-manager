# 开发者上手指南（DEVELOPER GUIDE）

欢迎参与审计项目管理器开发。本指南帮助新开发者快速理解项目目标、当前实现边界、研发流程和验证方式。

## 1. 先了解项目

审计项目管理器是本地优先的审计项目资料与过程管理桌面应用。当前首要交付平台为 Windows 10。

- 产品范围：`PRODUCT_SPEC.md`
- 目标架构：`ARCHITECTURE.md`
- 当前研发阶段：`ROADMAP.md`
- 质量要求：`QUALITY_MANAGEMENT.md`
- 技术经验：`DEVELOPMENT_EXPERIENCE.md`
- 当前代码地图：`CODE_MAP.md`
- 已知问题：`KNOWN_ISSUES.md`
- 开发历史：`DEVELOPMENT_HISTORY.md`

## 2. 当前状态必须先看清楚

当前仓库包含 React/TypeScript/Vite 前端工作台原型和 Tauri 2/Rust 桌面启动壳。项目创建目前仍是 localStorage 原型；尚不能将它当作完整项目目录和 SQLite 持久化实现。当前 Rust manifest 也尚未引入 SQLite 驱动或领域业务服务。

因此，开始开发前先读 CODE_MAP 和 KNOWN_ISSUES，避免在尚不存在的模块上做假设。

## 3. 技术栈和本地开发

- Node.js：建议使用与 CI 一致的 Node 22。
- 依赖锁文件：当前仓库尚无 package-lock.json，CI 暂时使用 npm install；这是待修复的可重复构建问题（APM-007）。
- Rust：stable toolchain；格式和 Clippy 组件需安装。
- 前端：React 18、TypeScript、Vite 6。
- 桌面：Tauri 2。
- 数据库：SQLite 是目标架构的一部分，但当前代码尚未接入；驱动选择需要按架构文档评估。

常用命令（仓库根目录）：

```bash
npm install  # 当前仓库尚无 package-lock.json；提交锁文件后改用 npm ci
npm run dev
npm run build

cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml

# Windows 桌面打包；需在 Windows 环境执行并满足 Tauri 依赖
npm run tauri -- build
```

## 4. 关键开发约束

1. Windows 10 是当前第一交付目标。
2. SQL 模块只保存 SQL 文本、注释、版本、外部运行记录和结果附件；严禁数据库连接和 SQL 执行。
3. 导入资料保留原始字节；路径、归档、附件和导出必须考虑安全边界。
4. Rust command 是信任边界，前端 TypeScript 校验不能替代 Rust 校验。
5. 数据库 schema 变更必须通过版本化 migration；历史版本和运行记录不可静默覆盖。
6. 不引入没有明确价值的依赖；新增依赖需说明维护、许可、安全和平台影响。
7. 任何未执行的测试必须标为未验证；不能把编译成功说成实机验收通过。

## 5. 推荐任务流程

1. 更新本地分支并检查最新 develop、未完成任务和 Actions 状态。
2. 阅读相关产品需求、架构、代码地图和已知问题。
3. 建立范围明确的任务与验收条件。
4. 在独立分支实现；避免并行任务无协调修改同一文件。
5. 先补充能复现缺陷的测试，再修复问题。
6. 执行前端构建、Rust fmt/Clippy/check/test 和相关集成测试。
7. 提交 PR，说明影响、风险、测试命令、结果和未验证项。
8. 合并后更新开发历史、代码地图、经验手册和问题库。

## 6. 新开发者首批可做的任务

建议从以下工作切入：
- 阅读并绘制当前 App 原型与未来 ProjectService 的数据流；
- 设计 SQLite schema 和可重复 migration；
- 设计项目目录初始化的失败回滚；
- 增加 localStorage 损坏数据恢复测试；
- 补齐 Windows CI 门禁并验证 workflow；
- 为新增模块建立单元/集成测试。

不要同时大范围重写前端、后端和数据库。先完成一条端到端、可验证的小链路。

## 7. 提交前自查

- [ ] 功能是否符合产品边界？
- [ ] 是否存在未处理错误或 panic？
- [ ] 是否有路径/数据/隐私风险？
- [ ] 是否新增必要测试？
- [ ] 是否通过适用质量门禁？
- [ ] 是否删除无用代码和调试输出？
- [ ] 是否更新相关文档？
- [ ] 是否如实记录 CI、平台验收和遗留问题？

## 8. 获取帮助

遇到问题先查：
1. `KNOWN_ISSUES.md`；
2. `DEVELOPMENT_EXPERIENCE.md`；
3. `DEVELOPMENT_HISTORY.md`；
4. GitHub Actions 对应 commit 的失败日志；
5. Rust、Tauri、React、TypeScript、SQLite 官方文档。

新增经验应记录复现步骤、根因证据、修复提交和回归测试，不只记录最终结论。
