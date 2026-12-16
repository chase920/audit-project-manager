# 工程质量规范与历史问题复盘

本文把项目研发中已经暴露的问题固化为检查规则。新增功能和修复缺陷时均应遵守；规则用于减少回归，不代表相关测试已经执行通过。

## 一、已经暴露的问题与对应经验

| 历史问题 | 根因类别 | 后续强制检查 |
|---|---|---|
| Rust 分支返回类型不一致 | 表达式与语句边界不清 | 检查 `if/else`、闭包和 match 各分支的返回类型；仅用于副作用的调用以分号结束 |
| Rust move 后再次读取字段 | 所有权顺序错误 | 构造结构体前先提取需要复用的字段；避免在同一表达式中隐式移动后继续借用 |
| SQL 查询外层引用列别名失败 | UNION/子查询列定义不完整 | 所有 UNION 分支按相同列数、顺序和兼容类型输出；外层引用的列必须显式命名 |
| 旧项目迁移后打开失败 | 迁移依赖顺序不正确 | 先执行依赖模块迁移，再执行上层迁移；迁移必须幂等、事务化并记录版本 |
| 旧记录缺少 ID 或路径为空 | 历史数据假设过强 | 对可空旧字段使用显式兼容处理；列表、搜索、导出和恢复都覆盖旧数据 |
| 文件更新失败可能破坏旧成果 | 数据库与文件系统非同一事务 | 写入前备份，失败时恢复；数据库提交失败也必须回滚文件；成功后才清理备份 |
| 快照路径或内容被篡改 | 只相信数据库记录 | 恢复前校验相对路径范围、规范化路径、普通文件属性和 SHA-256 |
| 导出目标可能指向项目内部文件 | 路径检查不充分 | 检查绝对路径、规范化父目录、扩展名、项目元数据目录及符号链接目标 |
| CSV 内容可能触发电子表格公式 | 不可信文本直接导出 | 对以 `=`、`+`、`-`、`@` 等开头的单元格做公式中和；正确处理引号、逗号、换行并使用 UTF-8 BOM |
| Markdown 报告内容可改变文档结构 | 用户字段未转义 | 所有用户可控字段在进入 Markdown 标题、列表或表格前统一转义；换行不能突破单元格/列表边界 |
| 快速切换项目时旧查询覆盖新结果 | 异步响应竞态 | 使用请求序号或取消机制；组件卸载和依赖变化时清理旧请求 |
| 新模块与旧模块关联行为不一致 | 重复实现导致规则分叉 | 统一关系 ID、关系类型、重复处理和对象存在性校验；旧入口调用统一规则 |

## 二、后端与数据库规范

1. **迁移必须单调且可重入**：每个版本只做一次结构升级；使用事务；迁移失败不得写入版本号。
2. **明确迁移依赖**：例如成果版本 v2 必须先于证据关系 v3；项目打开、列表、报告和其他入口不得各自隐式采用不同迁移顺序。
3. **兼容旧项目**：至少覆盖初始结构、每个已发布迁移版本及最新版本；不能只测试新建项目。
4. **SQL 使用参数绑定**：动态表名只能来自封闭白名单；用户输入不得拼接进 SQL 语句。
5. **保持数据约束**：ID、状态、数值范围和关系类型在后端校验；前端校验仅用于体验，不能代替后端。
6. **数据库连接设置一致**：每个连接显式设置所需的外键等 pragma；事务边界要清晰。
7. **错误信息可定位**：保留操作上下文，不吞掉错误；禁止用默认值掩盖关键数据损坏。

## 三、文件与证据安全规范

1. 项目路径必须是绝对路径并规范化；所有项目内相对路径都必须验证仍位于受控根目录。
2. 对符号链接使用不跟随链接的元数据检查；不能仅依赖 `exists()` 或字符串前缀判断。
3. 覆盖文件前先保护旧内容；文件写入和数据库提交任一失败，都要恢复一致状态。
4. 历史版本不可原位覆盖；恢复必须生成新的版本记录。
5. 每个归档文件记录 SHA-256 和大小；完整性检查同时核验资料/成果当前文件、历史快照、SQL 脚本版本内容和 SQL 运行结果附件，并执行 SQLite 外键约束检查；旧项目缺少 v2 成果版本表时必须只读兼容，不得为检查而隐式迁移。
6. 导出只能写到用户选择的外部目标；不得覆盖数据库、快照、项目元数据或其链接目标。
7. 对外部文件名、项目标题、说明、标签和结果摘要一律视为不可信输入。
8. 项目备份必须先完成 SQLite WAL 检查点；逐文件记录相对路径、大小和 SHA-256；拒绝符号链接、路径穿越、清单外文件及哈希不匹配。
9. 恢复只能写入新的目标目录；先校验清单和数据库完整性，再原子提交目录，失败时清理临时目录且不得覆盖已有项目。
10. 备份清单用于发现意外损坏或修改，不是数字签名；不得把 SHA-256 清单描述为来源认证或防伪机制。

## 四、前端与 Tauri 接口规范

1. 新增 Tauri 命令时，必须同时检查 Rust 函数、`generate_handler!` 注册、前端命令名和参数命名。
2. 命令参数和返回结构应保持稳定；新增字段要考虑旧项目和旧界面。
3. 切换项目、筛选条件或检索词时，异步结果必须绑定发起时的上下文，过期响应不得覆盖当前视图。
4. 加载、空数据、错误和重试状态都要有明确呈现；禁止将失败伪装成空列表或成功。
5. 删除关系不得连带删除证据对象或原始文件；破坏性操作应明确提示并保持可追溯。

## 五、SQL 功能边界

SQL 模块只负责脚本保存、分类、注释、离线静态结构检查、版本管理、外部运行结果登记、附件留存和脚本导出。应用内不得执行 SQL、连接数据库、保存数据库凭据或自动操作数据库客户端。任何后续实现都不得突破此边界。

## 六、提交前检查清单

- [ ] 先检查最新分支、PR、未完成事项和 Actions，再开始修改。
- [ ] 每个缺陷都添加能复现旧行为的回归测试。
- [ ] 覆盖正常、空值、非法输入、边界值、重复操作和失败回滚。
- [ ] 数据库测试同时覆盖新建项目与旧版本迁移。
- [ ] 文件测试覆盖缺失文件、权限/写入失败、路径穿越、符号链接和哈希不匹配。
- [ ] 备份恢复测试覆盖 WAL 检查点、数据库完整性、清单内外文件差异、SHA-256 不匹配、目标目录边界和失败清理。
- [ ] 导出测试覆盖公式注入、Markdown 特殊字符、逗号、引号和换行。
- [ ] 前端测试/检查覆盖快速切换、重复请求和组件卸载。
- [ ] 核对 Tauri 命令注册及前后端参数。
- [ ] 运行前端构建、Rust check、Rust tests；Windows 构建另行验证。
- [ ] 只有看到对应作业真实执行并成功，才记录为通过；Runner 未分配不等于代码测试失败，也绝不等于通过。
- [ ] Windows 10 实机安装、启动、升级和关键流程验收独立记录，不以 CI 构建替代。

## 七、验收口径

研发状态分为四类并分别记录：

- **已修改**：代码已提交到目标分支。
- **静态复核**：已检查实现与接口，但尚未执行相关测试。
- **自动化验证通过**：对应 CI 步骤真实运行且成功。
- **实机验收通过**：目标 Windows 环境完成安装及业务流程验证。

不得把前两类表述成后两类。任何未验证的改动都应明确列为待验收项。

## 八、Rust 技能与效率工作流

参考并吸收以下公开项目的工程思想，不直接复制其整套规则或未经评估的配置：

- [BeautifulRust](https://github.com/morganlinton/BeautifulRust)：所有权、类型设计、错误处理、测试和 Clippy 日常规范。
- [huiali/rust-skills](https://github.com/huiali/rust-skills)：按错误类别拆解 Rust 诊断任务。
- [navikt/copilot Rust Development](https://github.com/navikt/copilot/tree/main/skills/rust-development)：Cargo、Clippy、错误处理和测试流程。
- [SOTA-skills](https://github.com/martinholovsky/SOTA-skills)：先设计类型与不变量，再实现；审查时按风险分级。
- [Trail of Bits Skills](https://github.com/trailofbits/skills/tree/main/plugins/rust-review)：重点审查安全边界、panic、并发和 FFI。

### 本项目采用的工作循环

1. **Recon**：检查分支 head、PR、Actions、Cargo manifest、依赖和本轮未完成项。
2. **Design**：先写出数据不变量、迁移前后状态、失败回滚行为和 Tauri 输入输出，再写实现。
3. **Implement**：小步修改，参数化 SQL；优先使用明确类型、借用和 `Result`，避免用默认值吞掉错误。
4. **Test first**：每个已确认缺陷配一个回归测试；迁移测试至少覆盖旧版与当前版；文件测试覆盖篡改、缺失和回滚。
5. **Review**：检查所有权移动、SQL UNION 列结构、路径边界、文件系统与 SQLite 事务一致性、前后端字段兼容。
6. **Verify**：依次运行格式检查、Clippy、cargo check、cargo test、前端 build 和 Windows bundle。每项单独记录真实执行结果。
7. **Deliver**：提交后检查 PR head 和 Actions；Runner 未分配时只报告阻塞，不把静态审查冒充测试通过。

### 当前 CI 质量门

- Cargo lint 配置禁止在应用 crate 中使用 `unsafe`。
- Clippy 对 `dbg!` 和 `todo!` 设为硬性错误。
- CI 增加 Clippy 全目标检查；现有 Rust 文件尚未统一格式化，因此格式检查暂不设为阻断门，待完成格式化基线后再启用。
- 未来可逐步引入 `unwrap_used`、`expect_used`、依赖审计和更严格的 lint；必须先区分生产代码与测试代码，避免一次性引入大量噪声。

### 推荐本地命令

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D clippy::dbg_macro -D clippy::todo
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
npm run tauri -- build
```

这些命令已纳入研发标准；除非有对应执行日志或 CI 成功记录，否则不能标注为已通过。


## Audit task workflow rules
- Schema v4/v5 are forward-only and must apply after the existing deliverable v2 and evidence-link v3 migrations; schema initialization is idempotent and must not recurse through public entity-list APIs.
- Task codes are unique without regard to ASCII letter case. Validate IDs, date ranges, status values, priority values, and bounded text lengths at the Rust command boundary.
- Task status changes and edits are recorded in a dedicated event table in the same SQLite transaction as the task update. Do not rewrite or delete prior event history through normal UI flows.
- A task cannot transition to completed until a written review conclusion exists. Evidence associations must reference existing project assets and be protected by foreign keys.
- Dashboard counts, cross-module search, recent activity, and exports must include task records while remaining compatible with the project migration path.


## Local document preview safety
- PDF preview accepts only a project-relative path with normal path components; absolute paths, parent traversal, backslashes, and symlinks in any path component are rejected.
- Canonicalize the project root and target file and verify containment before reading. The file must be a regular PDF with a PDF header in the first 1 KiB.
- Enforce a strict 50 MiB per-document preview limit before loading bytes into the webview.
- Return binary file data through Tauri's raw IPC Response rather than JSON-serializing a byte array; keep the preview read-only and never expose an arbitrary filesystem read command.
- Use a pinned PDF.js version and matching bundled worker. Disable eval-supported PDF features and XFA for this canvas-only preview; do not render PDF annotations or execute document actions.
- Treat encrypted/password-protected PDFs as unsupported until a deliberate password UX and security review exist.
