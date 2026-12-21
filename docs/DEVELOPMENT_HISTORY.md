# 开发历史与迭代记录（DEVELOPMENT HISTORY）

> 项目：审计项目管理器（Audit Project Manager）
> 仓库：chase920/audit-project-manager
> 历史来源：GitHub develop 分支提交历史、仓库文档、配置、源码和可见 Actions 记录。
> 初版整理：2026-12-17。
> 说明：历史按 Git 提交和现存证据重建。提交标题只能证明提交主题，不能单独证明功能已完整实现或验收通过。

## 1. 如何阅读本历史

每次迭代记录：
- 日期、基线与结果 commit；
- 目标和需求背景；
- 代码、文档、配置的具体变化；
- 技术决策及未采用方案；
- 实际执行的检查和证据；
- 已知问题、未完成事项；
- 后续开发入口。

状态定义：
- **DONE-DOC**：文档/规范已提交。
- **DONE-CODE**：代码已提交，但不自动代表验收通过。
- **CI-PASS**：对应 commit 的必需 CI 已通过。
- **VERIFY**：提交存在，验证证据不完整。
- **BLOCKED**：有明确阻塞。
- **PLANNED**：仅有规划。

## 2. 项目启动与技术脚手架（2026-12-16）

### 2.1 项目目标与初始规划
- 提交：`5c37d13` — define product scope and principles
- 提交：`750c60a` — record initial technical architecture
- 提交：`82719f6` — add staged implementation roadmap
- 提交：`5426a16` — add security handling policy
- 提交：`fb42787` — add project overview and development principles
- 内容：确定本地优先审计项目知识与证据管理方向，形成产品范围、技术架构、阶段路线图、安全原则和项目概览。
- 技术方向：Tauri 2 + Rust + React/TypeScript + SQLite（SQLite 属于目标架构；当前依赖状态见 CODE_MAP）。
- 结果：规划文档已提交；不代表领域功能已完成。
- 后续：以产品规格和架构文档为边界，逐步落地可运行功能。

### 2.2 前端工程初始化
- 提交：`45cf28a` — scaffold React and Vite workspace
- 提交：`24add96` — add Vite HTML entry
- 提交：`49f8ab4` — configure Vite React dev server
- 提交：`c90e58e` — configure TypeScript project
- 提交：`d57ea20` — configure app TypeScript checks
- 提交：`b510f09` — configure Vite TypeScript checks
- 提交：`6a7c304` — add React application entry
- 提交：`977391f` — build initial audit workspace shell
- 提交：`b17b285` — style responsive audit workspace and themes
- 内容：建立 React/Vite/TypeScript 入口、构建配置、初始工作台布局和主题样式。
- 当前代码落点：`index.html`、`src/main.tsx`、`src/App.tsx`、`src/styles.css`。
- 注意：当前 App 仍是前端工作台原型；项目数据使用 localStorage，不是正式数据库项目管理。

### 2.3 Tauri 桌面运行时接入
- 提交：`34a7fd5` — add Tauri Rust application manifest
- 提交：`319ace6` — add Tauri build script
- 提交：`faa8f32` — add Tauri desktop entry point
- 提交：`72e0d17` — initialize Tauri desktop runtime
- 提交：`382b8ae` — configure Tauri desktop application
- 提交：`9b45696` — define minimal Tauri window permissions
- 当前代码落点：`src-tauri/Cargo.toml`、`build.rs`、`src/main.rs`、`src/lib.rs`、`tauri.conf.json`。
- 当前事实：Rust 入口负责启动 Tauri；尚未看到业务 command、SQLite 驱动和 Repository 服务。
- 经验：桌面壳成功启动只是基础设施里程碑，不等于业务功能完成。

### 2.4 初期 CI 与脚手架问题修正
- 提交：`7c2303e` — add Windows desktop build validation
- 提交：`0863d21` — add Tauri CLI build command
- 提交：`dbb9e51` — remove unused starter state
- 提交：`5784d27` — keep workspace fonts fully local
- 提交：`73e81e3` — ignore Rust target directories
- 内容：增加 Windows 构建验证入口、Tauri CLI npm script、清理 starter state、字体本地化及 Rust target 忽略规则。
- 经验：CI 和打包配置必须与本地依赖、资源文件及真实构建目标一致；远程字体和外部资源应评估离线/隐私影响。

## 3. 产品边界逐步明确（2026-12-16）

### 3.1 SQL 功能定位
- 提交：`c464ddb` — clarify SQL is a reference library, not query runner
- 提交：`7d2832c` — define SQL library boundary and Windows-first delivery
- 提交：`0735edd` — prioritize Windows release and scope SQL library
- 提交：`b881b74` — state Windows-first and SQL storage-only product scope
- 决策：SQL 是脚本资料库，不是数据库客户端或查询执行器。
- 允许：SQL 文本存储、注释、分类、静态语法检查、版本管理、外部执行记录、结果文件导入与汇总导出。
- 禁止：数据库连接、凭据保存、SQL 实际执行、生产查询提交、浏览器自动化和结果网页抓取。
- 原因：实际 SQL 仍由用户在现有业务浏览器系统中执行，软件负责留存脚本及审计轨迹。

### 3.2 前端与 Windows 目标修正
- 提交：`ceeef3a` — add React TypeScript definitions
- 提交：`88537a4` — use explicit Windows WebView2 build target
- 提交：`c6e0b6c` — publish Windows installer artifacts from successful builds
- 内容：补充 React 类型定义、明确 Windows WebView2 构建目标、在构建后上传 Windows 安装包。
- 经验：显式构建目标；CI 必须确认安装包路径有文件，不能只看 build 命令退出码。
- 验证边界：提交说明和工作流配置不代表目标 Windows 10 实机安装验收。

## 4. SQL 运行历史和导出设计（2026-12-16）

- `52ae4c5` — Define SQL run history and export requirements
- `00b80ee` — Design traceable SQL run and result storage
- `c21d262` — Plan SQL run history and one-click export
- `e25abdf` — Add SQL run-result workflow and export specification
- 主要设计：
  - SQL 脚本具有稳定身份和不可变版本快照；
  - 每条外部运行记录绑定实际使用的脚本版本；
  - 保存运行时间、结果摘要、用户录入信息及导入的原始结果附件；
  - 附件记录相对路径、大小、SHA-256；
  - 支持脚本、版本、运行记录、结果附件的本地汇总导出；
  - 修订采用追加更正，避免覆盖历史。
- 状态：设计/规范已提交；不能据此宣称 SQL 运行记录或导出业务代码已实现。

## 5. Windows 优先的开发节奏调整（2026-12-16）

- `45cee69` — Defer Windows packaging to release checkpoints
- `6dff111` — Align roadmap with Windows feature-first release gate
- `13f4697` — Document efficient feature-first Windows development process
- 决策：日常功能开发优先，不为每个微小提交反复制作安装包；模块完成后进行集中集成、完整测试和 Windows 安装验收。
- 原因：减少低价值打包等待，把时间投入业务功能、自动化测试和稳定性。
- 后续：PR 仍应运行轻量且快速的质量门禁；发布候选必须从准确 commit 构建。

## 6. 质量规范和研发知识库建设（2026-12-17）

### 6.1 项目质量管理规范
- 提交：`23b49ba` — add project quality management standard
- 内容：明确质量原则、并行研发线、测试策略、Bug 率与下一轮工作量规则、缺陷等级、PR 审查、CI 门禁、Windows 验收和研发报告。
- 结果：规范文档已提交；自动化执行覆盖率仍需通过 workflow 和测试持续完善。

### 6.2 开发技术与工程经验手册
- 提交：`5562d7c` — add project development experience handbook
- 内容：整理语言/框架、函数模式、文件安全、SQLite、Tauri、外部优秀实践、本项目已知故障和经验更新模板。
- 进一步校正：当前真实代码与规划架构存在差距，CODE_MAP.md 记录了当前源码事实；后续手册应以该事实为准。

## 6.3 开发者知识库与 CI 质量门禁完善（2026-12-17）

本次迭代在既有质量规范和技术经验手册基础上，补齐面向新开发者的文档体系，并把部分质量要求落入 GitHub Actions。

- `100f926` — 新增 `docs/CODE_MAP.md`：根据当前源码建立文件、组件、函数和依赖事实索引；明确 localStorage 原型与 SQLite 目标架构的区别。
- `19604da` — 新增 `docs/KNOWN_ISSUES.md`：建立已知问题、技术债、回归场景和状态维护机制；记录项目创建原型、Rust 后端未完成、历史 Windows 构建失败等。
- `0a2cbed` — 新增 `docs/DEVELOPMENT_HISTORY.md`：按 Git 提交历史重建项目启动、前端脚手架、Tauri 接入、SQL 边界、SQL 运行历史设计、Windows 优先策略和质量文档迭代。
- `45bc9ea` — 新增 `docs/DEVELOPER_GUIDE.md`：提供阅读顺序、技术环境、常用命令、开发流程和首批任务。
- `0b2bb24` — 更新 `.github/workflows/windows-build.yml`：增加 develop push / pull_request 质量验证；增加 fmt、Clippy、check、test；将 Windows 安装包构建拆为 gated job，并检查产物非空及 SHA-256。
- `56bf7bb` — 校准 `DEVELOPMENT_EXPERIENCE.md`：明确当前前端 localStorage 原型、Rust 空业务壳和 SQLite 尚未接入，防止把规划写成已实现。

本轮验收边界：
- 文档文件已通过 GitHub 内容接口提交，需以仓库文件存在性复核。
- CI 工作流已提交，但新工作流的真实运行结果仍待 GitHub Actions 生成；提交 YAML 不等于门禁通过。
- 未在本轮执行本地编译或 Windows 10 实机验收。
- 新增 CI 后，前端 lint/组件测试仍未配置；待后续建立有效测试后加入。

下一轮建议：
1. 检查本次 workflow push 触发的 Actions run 和失败日志。
2. 解决 Windows icon / Tauri bundle 资源问题（若最新日志仍复现）。
3. 为 localStorage 原型加入损坏数据安全恢复和行为测试，随后逐步迁移至真实 Rust/SQLite 项目服务。
4. 按 CODE_MAP 维护真实函数索引，新增业务模块时同步更新。

状态：DONE-DOC / DONE-CODE（CI 配置）/ VERIFY（实际 Actions 与打包结果待验证）。

### 6.4 CI 首轮运行故障与修正（2026-12-17）
- 新工作流初始提交：`0b2bb24`。
- Actions run：`50024117664`、`50024156200`；两次均在 Setup Node.js 步骤失败，后续检查跳过。
- 排查发现：仓库根目录没有 `package-lock.json`，但 workflow 配置 npm cache；完整 runner 错误日志未取得，因此缓存路径问题是高度疑似根因，仍待后续 run 验证。
- 修正提交：`0d484cb`、`49f55d8`；移除 npm cache，并将 validation/package 安装步骤暂时改为 `npm install`。
- 遗留：必须生成并提交 package-lock.json，随后恢复 npm ci 与缓存。当前 npm install 只是恢复 CI 的临时兼容措施，不是最终依赖锁定方案。
- 状态：VERIFY；等待修正后 workflow run。

### 6.5 文档事实校准与入口整合（2026-12-17）
- `3474485` — README 增加开发者文档入口，链接上手指南、代码地图、历史、问题库、经验手册和质量规范。
- `0d484cb`、`49f55d8` — CI 依赖安装排错：确认仓库缺少 package-lock.json 后，暂时移除 npm cache 并将 npm ci 改为 npm install。
- `50c95e4` — 修正 CODE_MAP，明确仓库当前没有 package-lock.json。
- `31c3c21` — 增加 APM-007，记录缺少 npm lockfile 的可重复构建风险；将 CI 门禁状态标记为待验证。
- `0443026` — 在经验手册记录 CI 首轮 Setup Node.js 失败和临时恢复方案。
- `eef8bbe` — 补记本次 CI 排错与修复过程。
- `1a97217` — 将按 ref 取消过期 Actions run 的 concurrency 优化补入历史记录。
- `ff561f9` — 开发者指南同步标注当前缺少 package-lock.json，暂用 npm install；锁文件提交后恢复 npm ci。
- `5ad5c25` — 将 CI 门禁问题状态修正为 VERIFY，避免配置提交被误报为已验证。
- `3e15005` — workflow 增加按 ref 的 concurrency group 和 cancel-in-progress，避免每个文档提交触发的重复验证长期并发占用 runner。
- 当前观察到的验证运行：Actions run `50024565419`，head `3e15005`，检查进行中；本历史更新会触发更新一轮 run，最终状态以最新 head 对应 run 为准。
- 重要取舍：npm install 是临时恢复措施，必须补交 package-lock.json 后恢复 npm ci 和依赖缓存。
- 状态：DONE-DOC / VERIFY（CI）。

## 7. 当前迭代基线与已知限制（2026-12-17）

### 当前分支状态
- develop HEAD（本历史创建前）：`5562d7c81086a576ab7667c3f0f8156aa5349396`。
- 默认分支：main；本轮文档工作目标分支：develop。
- 当前代码主要是 React 工作台原型与 Tauri 启动壳。
- 当前 Cargo 运行依赖仅 Tauri 2；尚无 SQLite 驱动。
- 当前 npm scripts 未配置 lint/test。
- 当前 CI 原始工作流在本次修改前仅 workflow_dispatch 与 v* tag 触发；缺少 PR 质量门禁和 Rust fmt/Clippy。
- 旧 Windows Actions run 49703885423（head `e25abdf`）结果为 failure。该结果不代表当前 HEAD 的状态。
- `docs/DEVELOPMENT_PROCESS.md` 记录曾因 `src-tauri/icons/icon.ico` 缺失导致打包失败；当前需在新 workflow 运行中重新验证。

### 当前建议的研发顺序
1. 先补齐 CI 的 PR 门禁与 Rust 静态检查。
2. 建立项目真实目录与 SQLite migration 基础。
3. 把前端 localStorage 原型迁移到受校验的 Rust IPC 服务。
4. 完成文件导入、路径安全、哈希和版本快照。
5. 建设 SQL 脚本版本、外部运行记录和结果附件。
6. 完成搜索、关联、导出和备份恢复。
7. 在 Windows 10 上进行集成验收和正式打包。

### 7.1 / 2026-12-17：Windows Tauri 图标资源故障修复
- 基线 commit：`203746a496da71b1b883474b95f82e6de05f6d58`。
- 结束代码修复 commit：`a935b4c8581cb400bcb52ae1efbb091c743658d4`；随后追加 workflow 与经验文档更新。
- 目标与需求：按最新 Actions 失败日志定位 Windows 验证阻塞，恢复 Rust 检查链路。
- 实际改动：新增 `src-tauri/icons/icon.ico`；Windows workflow 增加 ICO 存在性和头字段预检。
- 根因证据：run `50024712090` 的 Clippy 日志显示 Tauri build script 因 `src-tauri/icons/icon.ico` 缺失而失败。
- 验证：修复提交后仍需检查最新 Actions；本条记录创建时尚未取得修复后完整 CI 结果，cargo check/test 和安装包构建不标记通过。
- 文档同步：更新 `KNOWN_ISSUES.md`、`DEVELOPMENT_EXPERIENCE.md` 和本历史。
- 未完成事项：等待修复后 CI；检查 cargo check、cargo test 和 Windows 安装包；随后在 Windows 10 实机执行安装、启动和升级验收。
- 状态：DONE-CODE / VERIFY。

### 7.2 / 2026-12-18：修复 Tauri Rust library crate 命名不一致
- 基线：`a4b949ee552160b8f06ae5ede40e82eec6368171`。
- 证据：Actions run `50032473856` 前端构建、图标预检和 fmt 通过；Clippy 编译阶段失败，报 `audit_project_manager_lib` crate 不存在。
- 根因：Cargo package 默认 crate 名与 `src-tauri/src/main.rs` 调用名不一致。
- 改动：Cargo.toml 显式声明 `[lib]` 名称和 Tauri 桌面库 crate types；同步新增 APM-008、经验记录及路线图/流程文档校准。
- 验证：代码提交后需以最新 develop Actions 为准；在 CI 通过前 cargo check/test 不得记为通过。
- 状态：DONE-CODE / VERIFY。

### 7.3 / 2026-12-18：localStorage 安全读取与前端回归测试（独立支线）
- 分支：`feat/storage-recovery-tests`，基于修复 crate 命名后的 develop。
- 目标：关闭 APM-006 的启动崩溃风险，建立不引入新依赖的前端回归测试门槛。
- 改动：将存储读写抽离至 `src/lib/persistence.js`；加入主题白名单、项目结构验证、损坏数据恢复备份、活动项目引用校验和 Storage API 异常保护；新增 Node 内置测试并接入 CI。
- 验证：待 PR Actions；测试用例通过前不标记问题关闭。
- 状态：DONE-CODE / VERIFY。

### 7.4 / 2026-12-18：Tauri crate 命名修复完成 CI 验证
- 修复提交：`57322bf7b4223fb2819b1d935ce5e544ea94a616`。
- Windows Actions run：`50205894468`，结果 success。
- 通过项：ICO 预检、npm install、TypeScript/Vite build、cargo fmt、Clippy、cargo check、cargo test。
- 重要边界：cargo test 成功，但当前 develop 空业务壳没有 Rust 测试用例（0 tests）；不能把它描述为业务回归覆盖通过。
- APM-008 状态更新为 RESOLVED；APM-003 图标资源仍需后续 Tauri 安装包构建验证，暂不关闭。
- 状态：CI-PASS（基础构建门禁）/ VERIFY（真实业务与安装包）。

### 7.5 / 2026-12-18：前端持久化容错支线合并
- PR：[#10](https://github.com/chase920/audit-project-manager/pull/10)，分支 `feat/storage-recovery-tests`。
- 合并提交：`d8d74b70d09a2111733992007716da35f46adbd4`（squash merge）。
- 改动：将 localStorage 访问抽离为防御性模块；校验主题、项目记录与活动项目引用；损坏 JSON 尽可能保留恢复副本；处理 Storage API 异常；加入 Node 内置回归测试。
- 验证：Actions run `50206888838` success，TypeScript/Vite、前端持久化测试、Rust fmt/Clippy/check/test 全部通过。
- 边界：这仍是 localStorage 原型的防御性增强，不是 SQLite 项目注册表，不代表重启后真实项目生命周期已完成。
- 状态：MERGED / CI-PASS。

### 7.6 / 2026-12-18：项目打开路径符号链接防护（基础功能支线）
- 分支：`feat/sqlite-project-foundation`；PR #1。
- 改动提交：`e4e06204eb90c218209a3fe960efa819a1f130e7`；路线图同步提交：`7b28a982edce4e3eb5ffa25a99ea00bfe9d29d15`。
- 改动：项目打开前分别使用不跟随链接的元数据检查，拒绝符号链接形式的项目根目录、`.audit` 元数据目录和 `project.db` 文件；项目根路径规范化后返回；新增 Unix 三类回归测试。
- 验证：提交后 Actions run `50212217428` 已触发，记录时仍 in progress；不得提前标记测试通过。
- 集成风险：PR #1 仍与 develop 分支历史分叉，GitHub 显示 dirty/unknown，不能仅凭本次 CI 成功直接合并；需先完成范围审查和分支整合。
- 状态：DONE-CODE / VERIFY。


### 7.7 / 2026-12-18：Windows 路径规范化断言修复
- Actions run `50212217428`：Windows Rust 测试 179 passed / 1 failed；Unix 路径/符号链接回归 job success。
- 失败原因：测试比较原始临时目录路径与 canonicalize 后的路径字符串。Windows runner 使用扩展长度路径前缀/短路径表示，二者可指向同一文件但文本不同。
- 修复提交：`7ac6ddc8a8e3136e1b1828e351d27b7969034e99`，测试改为将创建路径也规范化后比较。
- 新 Actions run：`50216774791`，截至本条记录仍 in progress；尚未宣称复测通过。
- 分类：测试平台假设修复，不计为已证实产品逻辑缺陷。

### 7.8 / 2026-12-18：SQL 导出安全与并发覆盖保护（支线）
- 分支：`parallel/sql-export-hardening`，PR #7。
- 改动：SQL 汇总导出改为只读数据库连接；拒绝符号链接形式的 `.audit` 元数据目录和数据库文件；使用同目录 hard-link 原子发布临时导出文件，避免 Unix `rename` 在目标文件竞态创建时覆盖已有文件。
- SQL ZIP 完整归档也采用 no-clobber hard-link 发布；增加 SQL 导出拒绝符号链接元数据/数据库的 Unix 回归测试，并修正一个原先缺少 `#[test]` 标记的项目内导出保护用例。
- 提交：`65e92595c53d3577692c21cedbbd2866936d9b28`、`3db3147f92e3ef1f31fb07b673468cb099be54f0`、`b377f7e49a1fefdaec7ad8c86c6851c931e8e188`、`70540e2eb077a0580c07f5b99c2ec2a7a82d16d6`。
- CI：此前该支线 push 没有触发 workflow；已增加分支 push 触发并限制安装包仅 workflow_dispatch/tag 构建。最新 Actions run `50216935135` 已启动 Windows 与 Unix 两个验证 job，记录时仍 in progress。
- 状态：DONE-CODE / VERIFY。

## 8. 后续迭代追加模板

每次迭代在本节顶部追加一条，不覆盖旧记录：

```markdown
### YYYY-MM-DD / Iteration N：标题
- 基线 commit：
- 结束 commit：
- 目标与需求：
- 实际改动（文件/模块/接口）：
- 技术决策与取舍：
- 生产代码/测试/文档/配置变化：
- 执行的命令与测试结果：
- CI run / PR / artifact：
- 修复的缺陷及回归测试：
- 未完成事项与风险：
- 下一轮衔接任务：
- 状态：[DONE-DOC/DONE-CODE/CI-PASS/VERIFY/BLOCKED]
```

## 9. 维护制度

1. 每次有意义的功能、修复、重构、架构、CI 或发布更新，都必须更新本历史。
2. 同一个迭代可包含多个 commit，但必须记录基线和结束 SHA。
3. 只记录实际发生的事；没有测试就写“未执行”，失败必须如实记录。
4. PR 合并后补充 PR 链接、合并 SHA 和 CI 结果。
5. 发布后补充版本号、安装包链接、SHA-256、验收环境与结果。
6. 对历史条目只追加更正说明，不抹除曾经发生的失败。
7. 与 `DEVELOPMENT_EXPERIENCE.md`（通用经验）、`KNOWN_ISSUES.md`（缺陷状态）、`CODE_MAP.md`（当前源码）互相链接，避免重复堆叠。


### 7.9 / 2026-12-18：工作台导航补齐
- 基线：feat/sqlite-project-foundation；功能提交：4af53ed51a1f26e85c3f0e65d9397aac6ab12633；工作流触发配置后续提交：b9780058f5c2caf6916967a6ce6f9e21ac87da34。
- PR：[#11](https://github.com/chase920/audit-project-manager/pull/11)。
- 改动：为已存在的审计任务、项目驾驶舱、备份恢复组件增加侧边栏独立入口、视图状态和标题路由。
- 验证：Actions run 50226406262 成功；前端构建、Rust Clippy、cargo check、Unix 路径回归通过；Rust 测试 180 passed / 0 failed。Windows 安装包 job 按草稿 PR 条件跳过。
- 未完成：Windows 10 实机导航布局和业务流程验收；集成前仍需处理基础分支与 develop 的分叉。
- 状态：DONE-CODE / CI-PASS / DEVICE-VERIFY。

### 7.10 / 2026-12-18：项目文件地图界面与筛选
- 分支：feature/project-file-catalog-ui；PR：[#12](https://github.com/chase920/audit-project-manager/pull/12)。
- 代码提交：1227ef0bbafa3e0530e8d4cfde7a5e6fc8c519aa；TypeScript 导入修复：01685524a6eba2eec12d98a72a8dac7a7d6caa8a；工作流配置和 UI 文案/哈希上限说明：a5ce108738443ec78d31c3d9b9ff1ceba1eea97d、e027bb572a59b7dedeb2238c4d27b9c9d99915c0。
- 改动：新增只读项目文件目录界面，接入现有 Rust 文件目录扫描；支持文件名/路径、分类、扩展名、字节范围筛选，按需计算 SHA-256，并可导出 CSV；显示跳过符号链接、特殊文件和扫描截断提示。
- 安全与边界：不扫描 .audit 内部文件；不跟随符号链接；文件地图不修改原始资料。单文件超过 256 MB 时哈希留空并在 UI 明确说明。
- 首次验证：run 50226435979 因 FormEvent 作为普通值导入（TS1484）失败；修复提交 01685524a6eba2eec12d98a72a8dac7a7d6caa8a 改为 type-only import，后续 run 50245591633 成功，180 passed / 0 failed。
- 后续验证：Actions run 50245851042（a5ce108）和 50246202141（e027bb5）均成功；最新提交 e027bb5 的前端构建、Clippy、cargo check、Unix 路径回归通过，Rust 测试 180 passed / 0 failed。
- 未完成：树形/图形化文件地图、内容级全文索引、Windows 10 实机验证。
- 状态：DONE-CODE / CI-PASS。

### 7.11 / 2026-12-18：文件地图 CSV 原子发布与真实哈希
- 分支：feature/catalog-export-atomicity；PR：[#13](https://github.com/chase920/audit-project-manager/pull/13)。
- 最新提交：750352e1ddad1d8607a49aafec6d2147f05e8470。
- 改动：移除“检查目标不存在后再 rename”的竞态发布方式；使用同目录临时文件加 hard-link 原子 no-clobber 发布，文件系统不支持时 fail closed；补充已有目标不被覆盖的回归测试。
- 同步修复：CSV 虽有 SHA-256 列但默认未计算的问题；导出现在对 256 MB 以内文件计算真实 SHA-256，增加已知内容摘要测试。
- 文档：docs/DEVELOPMENT_PROCESS.md 增加原子无覆盖发布规范。
- 验证：最新 Actions run 50246186530 成功；前端构建、Rust Clippy、cargo check、Unix 路径回归通过；Rust 测试 182 passed / 0 failed。草稿 PR 的 Windows installer job 跳过。
- 状态：DONE-CODE / CI-PASS / DEVICE-VERIFY。

### 7.12 / 2026-12-18：每日检查日志 Markdown 预览
- 分支：feature/markdown-log-preview-v2；PR：[#15](https://github.com/chase920/audit-project-manager/pull/15)。
- 最新提交：84f06dac90fabe2a4ed025118e12c227d1303aed。
- 改动：在每日检查日志编辑器增加编辑/预览切换；支持标题、段落、有序/无序列表、引用、围栏代码块、粗体、行内代码和 [[文档名]] 可视标记。
- 安全边界：通过 React 节点渲染，不使用 dangerouslySetInnerHTML，不调用远程 Markdown 服务；[[文档名]] 目前仅显示标记，尚未实现解析跳转和反向链接。
- 验证：Actions run 50246066622 成功；前端构建、Clippy、cargo check、Unix 路径回归通过；Rust 测试 180 passed / 0 failed。Windows installer job 跳过。
- 未完成：完整 Markdown 语法、文档独立持久化、wikilink 解析、双向链接索引、Windows 10 实机验收。
- 状态：DONE-CODE / CI-PASS / PARTIAL-FEATURE。

### 7.13 / 2026-12-18：SQL 外部运行历史筛选
- 分支：feature/sql-run-history-filters；PR：[#16](https://github.com/chase920/audit-project-manager/pull/16)。
- 首次功能提交：913ed0bb1db93c3ab045541fa8eed83adbec62a3；筛选器样式修复：8a5fcb5350e060af228e37b0ea99b4467d59c51e。
- 改动：在当前脚本的已加载运行记录中增加开始/结束日期、成功/失败/其他结果、平台/执行环境/摘要关键词筛选；显示筛选结果数量并支持清除筛选；选中记录随筛选结果同步。
- 边界：只筛选本地已记录的外部执行结果，不连接数据库、不执行 SQL、不改变不可变运行记录。
- 验证：首次提交 Actions run 50246517280 的前端构建、Clippy、cargo check 已通过，完整 Rust 测试仍在运行；样式修复提交 8a5fcb5 的 run 50246951421 正在验证。不得提前标记 CI-PASS。
- 状态：DONE-CODE / VERIFY。

### 7.14 / 2026-12-18：备份清单确定性回归补强
- 分支：parallel/regression-fixtures；PR：[#6](https://github.com/chase920/audit-project-manager/pull/6)。
- 最新提交：6a5045454fd224f602a6dc5c3d489cfae31ad3ab。
- 改动：确定性测试现在连续创建同一项目快照的两份备份，比较两份 manifest 的完整文件清单，并额外断言路径按字典序排列；避免原测试只验证单份清单已排序、未真正比较重复备份结果的缺陷。
- 验证：截至记录时，未检索到该提交对应的 PR Actions run；验证状态仍为 pending。
- 状态：DONE-CODE / VERIFY-PENDING。

### 7.15 / 2026-12-18：SQL 完整归档集成与备份回归测试修正
- SQL 集成 PR：[#22](https://github.com/chase920/audit-project-manager/pull/22)，分支 `integration/sql-archive-hardening-v2-2026-12-18`，合并提交：`b887fc0e30520fffd5db4feeb557fdabd677e384`。
- SQL 归档成果：加入 ZIP 完整归档导出，包含脚本元数据、不可变版本、外部运行记录、更正记录和结果附件；manifest 记录路径、大小和 SHA-256；导出前校验源数据，原子发布且不覆盖既有目标；路径穿越、符号链接、项目内导出目标等均拒绝。
- SQL 安全测试：新增 55 个细分路径场景（20 个非法对象 ID、15 个非法附件文件名、15 个非法相对路径、5 个有效边界输入）。前端增加“完整归档 ZIP”入口。SQL 仍只存储和追溯，不连接数据库、不执行 SQL。
- 验证：PR #22 自身 Windows 前端构建、Clippy、cargo check、Rust 全量测试及 Unix 路径/符号链接测试均通过；安装包 job 在该 PR 验证事件中跳过，不代表安装包构建成功。
- 备份恢复支线 PR：[#21](https://github.com/chase920/audit-project-manager/pull/21)，最新修复提交：`df7d2c686560cee6fe7f54c522808da366b8aab5`。
- Windows 首次回归发现 1 项测试失败：测试将两次备份的 SQLite 文件哈希也要求完全相同，但 SQLite 内部元数据可变化。修复后改为比较两次备份的有序文件路径清单，并断言字典序；不再错误比较易变的数据库哈希。保留真实的清单排序要求。
- 修复提交触发 Actions run `50265378542`，记录时 Windows 与 Unix 验证 job 均在运行；尚未记录复测通过。PR #21 因 PR #22 合并后基础分支更新，需完成分支同步并以最新基线重新验证后才能合并。
- 文档：同步更新 `docs/ROADMAP.md`，将 SQL ZIP 归档标为完成，并注明 CI 验证范围及 Windows 安装包/实机验收仍未完成。
- 下一步：完成 PR #21 最新基线同步和 CI；继续备份/恢复、文件目录、格式预览等未完成模块；在核心范围冻结后执行 Windows 安装包与 Windows 10 实机验收。
- 状态：SQL-DONE / CI-PASS / BACKUP-VERIFY。

### 7.16 / 2026-12-18：备份恢复矩阵迁移至 SQL 归档最新基线
- 新集成 PR：[#23](https://github.com/chase920/audit-project-manager/pull/23)，分支 `integration/backup-restore-matrix-v3-2026-12-18`，基线为 SQL 归档 PR #22 合并后的 `feat/sqlite-project-foundation`。
- 实际迁移：备份恢复矩阵测试文件、8 项跨模块回归测试、备份恢复工作流说明，以及备份根目录符号链接拒绝修复；同步注册测试模块。
- 变更规模：5 个文件，约 1,730 行新增；其中包括 113 个备份/恢复细分场景和 8 个跨模块场景。保留基础分支已有的项目根目录/元数据目录/数据库符号链接防护和 SQLite quick-check，避免用旧版 `project_open.rs` 覆盖较新的安全实现。
- 测试修正：不再将两次备份中可能变化的 SQLite 数据库哈希当作确定性排序条件；只比较文件相对路径清单顺序，并独立断言字典序。恢复时逐文件哈希验证仍然保留。
- PR #23 当前为 draft，GitHub 报告 mergeable；本次记录时尚未取得该 PR head 对应的 CI 结果，因此不得视为验证通过或合并。
- 旧 PR #21 的修复提交 `df7d2c686560cee6fe7f54c522808da366b8aab5` 对应 Actions run `50265378542`：Unix 路径/符号链接 job 已通过；Windows 前端构建、Clippy、cargo check 已通过；完整 Rust 测试仍在运行。
- 下一步：为 PR #23 获取独立的 Windows/Unix CI 结果；完成全量测试后再审查并合并，关闭被替代的 PR #21；继续其他独立支线，不把 CI 等待当作研发停止条件。
- 状态：CODE-PORTED / VERIFY-PENDING。

### 7.17 / 2026-12-18：备份恢复矩阵通过 Windows/Unix CI 并合并
- PR [#23](https://github.com/chase920/audit-project-manager/pull/23) 已 squash 合并至 `feat/sqlite-project-foundation`，合并提交 `4fefe3cfae4453472d0d9fbd34979c1e9cf03c32`。
- 集成 113 个备份/恢复矩阵场景、8 个跨模块回归测试、备份根目录符号链接拒绝修复；保留 SQL ZIP 归档及最新项目打开路径防护。
- 独立 CI run `50265862881`：Windows 前端构建、Clippy、cargo check、Rust 全量测试通过；Unix 路径/符号链接测试通过。安装包 job 在此 PR 事件中跳过，不能据此声称安装包构建通过。
- 旧 PR #21 因基线变更关闭，由 PR #23 替代。

### 7.18 / 2026-12-18：本机项目注册表持久化功能开发
- 功能分支：`feature/native-project-registry-v5-2026-12-18`；当前 PR [#29](https://github.com/chase920/audit-project-manager/pull/29)，以 PR #23 合并后的最新 foundation 为基线。
- 新增 Rust `project_registry` 模块及 Tauri `load_project_registry` / `save_project_registry` 命令；前端最近项目列表与活动项目选择迁移到 Tauri 应用数据目录，不再依赖 localStorage。旧 localStorage 数据在 native registry 为空时一次性迁移。
- 注册表采用版本化 JSON，限制最多 100 个项目；校验 ID/名称/路径长度、控制字符、跨平台绝对路径、重复 ID/路径、活动项目引用和 schema 版本；拒绝注册表文件/应用数据目录符号链接；保留离线项目路径。
- 保存使用唯一临时文件、flush/sync 和同目录发布；Unix 使用原子 rename，Windows 使用备份/回滚替换；前端串行化保存请求，避免同进程并发写入互相覆盖；损坏注册表不在启动时被自动覆盖。
- 新增 56 个 Rust 测试场景。首轮 Unix CI 发现 3 个控制字符测试字符串在 trim 后未正确构造，已修复为检查原始字段再 trim。
- PR #27 的 Windows 全量测试随后发现 19 项失败，根因是 Windows `Path::is_absolute()` 不接受 POSIX 根路径测试样本；已改为词法识别 POSIX 根路径、Windows 盘符绝对路径和 UNC 路径，增加回归用例，并由 PR #29 重新验证。
- PR #29 Actions run `50268755499`：前端构建通过，Unix 路径/符号链接 job 通过；Windows Clippy 正在运行，cargo check 和 Windows Rust 全量测试尚未完成。
- Windows 10 实机验收仍未完成；本功能不能视为正式交付。
- 状态：BACKUP-MERGED / REGISTRY-CI-PENDING / PR-29.

### 7.19 / 2026-12-18：DOCX / XLSX 本地只读预览支线
- 功能分支：`feature/office-preview-v3-2026-12-18`；PR [#31](https://github.com/chase920/audit-project-manager/pull/31)，基于 SQL 归档和备份恢复矩阵已合并后的 foundation。
- 新增 Rust `office_preview` 模块与 Tauri `read_project_office_preview` 命令；新增前端 `OfficePreviewModal`，在项目资料列表中提供 Word/Excel 预览入口。
- DOCX：提取正文段落和表格单元格文本，支持多个文本 run 和 XML 常见/数字实体解码。
- XLSX：读取首个工作表、工作表名称、共享字符串、内联字符串及缓存单元格值；不计算公式。
- 安全边界：仅允许项目内普通文件，拒绝项目/元数据/数据库/目标路径符号链接和越界路径；30 MiB 文件、256 个 ZIP 条目、单个 XML 8 MiB、DOCX 文本 100,000 字符、XLSX 50 行 × 20 列上限；不落盘解压、不执行宏、不修改文件。
- 新增 22 个 Rust 测试，覆盖 DOCX 文本/表格/实体、XLSX 工作表关系/共享与内联字符串、路径穿越、恶意关系目标、无效 ZIP、缺失部件、超大 XML、大小限制、符号链接等。
- PR #28 首轮 Unix 测试发现缺少 TempDir 导入；PR #30 修正后，Unix 测试又发现列截断提前结束整个 XLSX 工作表的问题，现已修复并由 PR #31 替代。PR #31 当前 draft；Actions run `50269130973` 正在执行 Windows 前端/Rust 和 Unix 路径测试，尚未取得最终结果。功能不作为已验收交付。
- 状态：OFFICE-PREVIEW-CODED / CI-PENDING / PR-31.

### 7.17 / 2026-12-18：最近项目原生持久化合并
- PR [#29](https://github.com/chase920/audit-project-manager/pull/29) 已 squash 合并至 `feat/sqlite-project-foundation`，合并提交：`0026a2ad989b983aaded45431a8963b1aaf48e12`。
- 将最近项目列表和当前项目选择从浏览器 localStorage 迁移到 Tauri 原生应用数据目录，支持应用重启后恢复、旧 localStorage 一次性迁移、100 项上限、路径/ID/名称校验、重复项检测、符号链接拒绝和安全写入。
- 原生注册表包含 56 个 Rust 测试；Windows 与 Unix CI 均通过。Windows 安装包任务在该 PR 验证事件中跳过，尚不代表本轮安装包产出。
- 数据最小化：仅保存项目 ID、显示名、绝对路径、最后使用显示值和活动项目 ID；不保存项目文件、SQL、数据库凭据或证据内容。

### 7.18 / 2026-12-18：Office 预览支线迁移到原生注册表最新基线
- 原 Office 预览 PR [#31](https://github.com/chase920/audit-project-manager/pull/31) 的 Windows 前端/Rust 验证与 Unix 路径安全验证通过；Windows Rust 测试 382/382 通过。
- PR #29 合并后，PR #31 与最新基础分支分叉 1 个提交，故不直接合并旧 head。新建 [PR #32](https://github.com/chase920/audit-project-manager/pull/32)，分支 `integration/office-preview-v4-2026-12-18`，以合并 PR #29 后的最新 foundation 为基线，重新接入 Office 解析模块、前端入口和 Tauri 命令。
- Office 预览包含 22 个 Rust 测试；文件限 30 MiB、ZIP 条目最多 256、单个 XML part 最多 8 MiB、DOCX 文本 100,000 字符、XLSX 预览 50×20。只读，不执行公式/宏、不上传文件、不使用外部服务。
- PR #32 已创建且 GitHub 报告 mergeable；创建时尚未发现对应 PR CI run，须等待新 head 的完整 Windows/Unix CI 后审查合并。
- Roadmap 已更新：Office 预览实现项标记完成（以 PR #32 的独立 CI 和 Windows 10 实机运行验收为剩余门槛）；原生注册表测试数量由 55 更正为 56。
- 状态：REGISTRY-MERGED / OFFICE-REBASED / CI-PENDING / WIN10-RUNTIME-PENDING。

### 7.19 / 2026-12-18：证据导入根目录安全与事务回滚修复
- 新 PR [#33](https://github.com/chase920/audit-project-manager/pull/33)，分支 `integration/asset-import-hardening-v2-2026-12-18`，以最近项目原生注册表合并后的基础分支为基线。
- 修复资料导入路径校验：在 canonicalize 之前检查用户选择的项目根目录，拒绝符号链接和特殊文件；避免通过项目根目录别名写入项目。
- 新增两个回归测试：项目根目录符号链接拒绝且不写入；构造有效但未初始化的 SQLite 数据库，强制资料 INSERT 失败，验证已发布的资料文件和版本快照均被清理。
- 资料导入模块现有 8 项测试，本 PR 增至 10 项。保留原有 known-format 文件签名一致性校验。
- 明确限制：尚未完成全文件系统故障注入、并发导入碰撞测试及完整附件路径矩阵；失败后允许保留空目录骨架，但不残留资料文件或快照。
- 更新 `docs/ROADMAP.md` 和新增 `docs/workstreams/ASSET_IMPORT_HARDENING.md`。PR #33 已创建，独立 CI 待验证。

### 7.20 / 2026-12-18：Office 预览边界条件修复
- 在新基线集成 PR [#32](https://github.com/chase920/audit-project-manager/pull/32) 中追加一个 DOCX 边界回归测试。
- 修正 DOCX 文本长度恰好等于 100,000 字符时被错误标记为截断的问题：仅在确实存在超出上限的额外文本时标记 `truncated=true`。
- Office 预览测试由 22 项增至 23 项；PR #32 最新 head `9edbbece1df00469a778763287300e4d9364400f` 的 Windows/Unix CI 正在运行。
- 状态：IMPORT-HARDENING-CI-PENDING / OFFICE-BOUNDARY-FIX-CI-PENDING。


### 7.21 / 2026-12-19：项目驾驶舱与 Windows 0.2.0-rc.1 候选构建准备
- 研发分支：`fix/windows-dialog-profile-ui`；PR [#47](https://github.com/chase920/audit-project-manager/pull/47)，目标分支 `develop`。
- 本轮功能提交：`d9e5963fe094632363c859bcb82d9bb003b789a6`。
- 功能变化：项目驾驶舱新增七阶段手动任务清单、完成进度、阶段状态和项目资料摘要；项目创建/打开增加原生文件夹选择；补充审计员姓名/员工号、事实确认书 DOCX 导出、SQL 方言、项目标签、字体导入和界面缩放。
- 统计口径调整：总览只显示来自当前项目记录的项目数、关联文件夹数、未完成任务数和已设置审计期间项目数；不再把占位值标成真实资料数/问题数。
- 自动化验证：Actions run [50460579828](https://github.com/chase920/audit-project-manager/actions/runs/50460579828) 对应提交 `d9e5963`，前端构建、前端持久化回归、Rust fmt、Clippy、cargo check、cargo test 全部 success。
- 打包发现：该 run 的 `Build Windows installers` job 被旧条件跳过（PR 事件不构建安装包），因此 run success 不代表安装包已生成。
- 本轮发布准备改动：版本号统一提升至 `0.2.0-rc.1`；新增 `CHANGELOG.md`；修改 Windows workflow，使 PR 质量门禁通过后也构建 NSIS/MSI 并上传 14 天 artifact。
- 候选版功能边界：项目资料与驾驶舱仍是 localStorage 数据模型；文件夹选择仅保存路径，不等于真实目录扫描/导入；驾驶舱为手工勾选；未完成 Windows 10 实机安装、升级、启动验收。
- 待验证：本次发布准备提交触发的新 Actions run，尤其 Windows 安装包构建、产物非空检查、artifact 上传。只有这些步骤通过后才能提供本轮安装包；Windows 10 实机验收前仍标记 RC，不标记稳定正式版。
- 状态：FEATURE-CI-PASS / RELEASE-DOC-DONE / PACKAGE-VERIFY-PENDING / WIN10-DEVICE-PENDING。


### 7.23 / 2026-12-19：SQLite 项目存储首轮与 MSI 版本兼容修复
- 基线：`e92a91b895280b70f30bef6bfa40d963b028c0b9`；代码提交：`ed9d222`，安全修正：`d96e1dd`。
- Actions run `50500416931` 的前端/Rust 质量门禁全通过；NSIS 成功，MSI 因 Tauri/WiX 不接受 `rc` 字母预发布标识失败。
- 版本统一切换为数字预发布标识 `0.2.0-2`。
- 引入 rusqlite bundled、serde 与 Tauri IPC；新增项目主表、SQLite user_version 初始 schema、标准目录和项目初始化/打开命令。
- 新建项目须先完成数据库初始化；打开项目从数据库读取，普通文件夹不会被自动伪装为项目。
- 新增 Rust 测试覆盖 schema/目录初始化、重复项目拒绝覆盖、非法名称和未初始化文件夹。
- 新提交 Actions 尚待验证；Windows 10 实机安装仍未执行。


## 9. 十轮研发计划归档与第一轮启动（2026-12-19）

### 9.1 十轮计划成为执行基线
- 需求清单提交：`425578a9f2eff747675b526185fc5f84d9744b0f`，文件：`docs/REQUIREMENTS.md`。
- 路线图提交：`0db5f1184b7f8010abb6e68dad9201c5abbc1581`，文件：`docs/ROADMAP.md`。
- 计划范围：A-J 全部核心需求，含项目管理、资料智能管理、SQL 工作台、日志知识管理、异常与证据链、全文检索、成果模板/报告草稿、备份恢复/完整性、Windows 发布验收。
- 十轮安排：第 1 轮数据模型与持久化底座；第 2 轮资料管理；第 3 轮 SQL 工作台；第 4 轮日志知识管理；第 5 轮异常与证据链；第 6 轮全文检索；第 7 轮成果模板；第 8 轮备份恢复；第 9 轮集成加固；第 10 轮 Windows 稳定版验收。
- 并行机制：数据与安全底座、资料与知识、SQL 与审计业务、前端交付与质量四条常驻主线；每轮至少三线有实质代码成果，每轮至少 30 个有明确断言的测试场景；CI 等待期间推进不依赖任务。
- 执行约束：十轮计划作为固定基线；每轮记录实际成果和证据；未达本轮退出门槛不得宣告本轮结束。所有 A-J 核心需求完成并通过测试、Windows 10/11 实机验收后，方可宣告十轮研发完成。UOS 在 Windows 稳定版后推进。
- SQL 安全边界重申：仅存储、注释、离线静态校验、版本管理、人工录入外部运行结果及导出；禁止数据库连接和 SQL 执行。
- 状态：DONE-DOC（计划与路线图归档）。

### 9.2 第一轮启动：SQLite 迁移框架与领域 schema
- 基线：`0db5f1184b7f8010abb6e68dad9201c5abbc1581`。
- 代码提交：
  - `9c7330354c43abff36c6e6a1a46a7b463d2c61d2` — 引入 SQLite v1/v2 版本迁移注册表、独立事务、外键启用和并发 busy timeout。
  - `e3b85c7576f3820dd06eb19cce8aa87b0356c328` — 格式化 Tauri IPC 入口，修复前一轮 Rust fmt 门禁失败点。
  - `7f00fd9a66945e0452df98c64b511547351c049d` — 明确迁移外键测试参数。
  - `2389bdda05a162902898b00fa31f965490530ee7` — 新增 `docs/DATA_MODEL.md`，归档数据模型、关系和迁移约定。
- v2 schema 初步覆盖：阶段任务、资料与资料版本、SQL 脚本/不可变版本/人工运行记录、检查日志、异常事项、证据关系、报告模板、搜索索引元数据和备份历史。
- 安全与兼容性：拒绝符号链接项目根目录；拒绝高于当前应用版本的数据库；每个迁移使用 BEGIN IMMEDIATE 事务，迁移 SQL 和 user_version 同事务提交；启用 SQLite 外键和 5 秒 busy timeout。
- 新增 Rust 测试场景：schema 与标准目录、项目重复创建保护、无效项目输入、迁移幂等、高版本数据库拒绝、迁移失败版本号回滚、资料版本外键、符号链接项目根目录。
- 当前验证边界：此前 Actions run `50503423932` 的前端构建及 9 项前端回归测试通过；Rust fmt 失败，导致 Clippy、cargo check 和 cargo test 跳过。fmt 根因是 `lib.rs` 与 `project_store.rs` 未按 rustfmt 排版。已提交格式修正，但修正后 CI 尚待执行，不标记 CI-PASS。
- 第一轮尚未完成：统一项目列表/个人资料/驾驶舱状态持久化；补齐 Repository/IPC 服务；继续完善数据模型约束与迁移测试；达到四条主线和 30 个细分测试场景要求；完成 CI 全绿。
- 状态：DONE-CODE / VERIFY；第一轮进行中，未达到退出门槛。



### 9.3 第一轮并行支线：应用级项目注册表与前端恢复
- 分支：`round1/project-registry-persistence`，基于第一轮 schema 集成提交 `20cdc0994bd17bca8a58732a61178c607294cb25`。
- 代码提交：
  - `b0f4849017a02c3dc43ec1fcd15e74daaed575df` — 新增应用级 SQLite 项目注册表，保存项目路径、基础信息和最近打开时间。
  - `1c88936528362234ebdf9eca18709e2a8672fd2f` — 增加 list_projects IPC，并在项目创建/打开成功后 upsert 注册表。
  - `f20dde47c5eb4914112357be5ca409530915abae`、`4c36e9a3b4102c3d18a4bebcd7d7321bdc7a0842` — 新增前端注册表映射模块及 TypeScript 契约。
  - `c34488a910e15cb05597a416127bb22d3ea54337` — 新增注册表映射/合并回归测试。
  - `8045692902a5a23e0f01818b3f3b5a4ee2e3f433` — 应用启动时从 SQLite 恢复最近项目，数据库记录优先，同时保留未登记的旧缓存项目。
  - `c53a51b18f724b9c1248ceb3c996c5e121442088` — 补充应用级注册表数据模型说明。
- 设计边界：应用级注册表只用于项目导航索引；每个项目业务数据仍位于项目目录的 .audit/project.db。驾驶舱清单、个人资料和事实确认编号尚未完全迁入 SQLite。
- 验证状态：支线尚未创建集成 PR，未取得 Actions 结果；不得标记 CI-PASS。
- 后续：创建针对本轮集成分支的 PR；检查 Tauri AppHandle 注入、SQLite 注册表、前端 TypeScript 和 5 项 Node 回归测试；修复所有失败后合并回第一轮集成分支。
- 状态：DONE-CODE / VERIFY。


### 9.4 第一轮并行支线扩展：个人资料与驾驶舱状态持久化
- 分支：`round1/workspace-state-persistence`，基于 `7713d0843bb4030ba33d6de7aaae122526b238e3`。
- 代码提交：
  - `f3cbd95bdb24149ec36ad3959fae1306e393b4e3` — 应用级注册表升级至 schema v2，新增个人资料表。
  - `2994b7aa5520428203f0617042b0ad9ee2c6f827` — 增加 get_profile / save_profile Tauri IPC。
  - `715b83a85f97e6ca2566140414259db04aa31985` — 前端个人资料读取、保存和事实确认书编号递增改为 SQLite 优先；保留 localStorage 迁移/缓存。
  - `f12a7928e8345ba6e94bc9907ef9e76f3b346738` — 项目记录增加 checklist 数据契约。
  - `f78c99ed8f700b078b96eec4825228dd77ae5033` — 注册表 v2 增加 project_checklists，支持按项目保存驾驶舱任务状态。
  - `df658207687740c8b67a9e6712da520c8949e27c` — 增加 save_project_checklist IPC；项目创建/打开时恢复清单。
  - `02a28fbb91f5496f9b35eb3fbed8b8614e7667db`、`b29303d8a377d990c6036b525a5158aab334da44` — 前端映射与类型契约加入 SQLite checklist。
  - `a7b2f4b789fb6f662945e5660f7e1cab5cb4b055` — 驾驶舱勾选状态保存到 SQLite。
  - `21cd5aae9e7d4c2346fa1447a01f838d044453df` — 注册表连接显式启用外键。
  - `82061c7ba117bda1dd93eafc85874e8b00a72cab` — 抽离可测试数据库函数，增加注册表迁移、旧版本升级、个人资料、驾驶舱任务和外键测试。
  - `ab580cfc2878f938e9c2e393ec49fb50298d8231`、`7cb252c6d5edb1e62eb1d41de82dd9752c8bef68`、`1c727ab5ec463ebdcc27da5557b683aa5e8140e6` — 保留旧 localStorage 驾驶舱进度并迁移到 SQLite。
  - `5546761d58be80f42d62f81d9608e9f86750f067` — 修正 Windows 文件句柄清理、旧迁移测试 fixture 和单项目约束测试的三个失败场景。
  - `d3a15fc7cc9c212255b9cc966e252d003dad7f51` — 对齐 Rust 格式门禁。
  - `beff4f99b33e8b99783999c8eefe1ceed279a010` — 更新数据模型文档至注册表 v2。
- 当前持久化范围：项目导航/最近打开、项目基本信息、个人资料、事实确认书编号和驾驶舱任务状态均有 SQLite 存储路径；主题/字体/缩放等 UI 偏好继续保存在本地偏好存储。
- 兼容策略：启动时以 SQLite 项目记录为主；对旧缓存中存在、而注册表清单为空的驾驶舱进度执行迁移；个人资料在注册表无记录时从旧缓存迁移。
- 测试证据：前一集成基线 Actions run `50505148598` 的前端 build、Node tests、Rust fmt、Clippy、cargo check 通过；cargo test 发现 3 个测试问题（Windows 删除仍打开的 SQLite 文件、旧 fixture 标签数据不匹配、单例约束测试未插入首行）。修复已提交至当前支线，尚未取得修复后 CI 结果。
- 状态：DONE-CODE / VERIFY；第一轮仍进行中。


### 9.5 第一轮并发迁移加固与回归场景扩展
- 项目数据库迁移并发修复：`28c8b46bd8df156e366e0fc98ab823302dd468bc`。每轮迁移在 BEGIN IMMEDIATE 写锁后重新读取 user_version，若其他实例已完成同一迁移则跳过，避免重复 CREATE TABLE。
- 应用注册表迁移并发修复：`7e8a49f32230f7ae684827c22852c89d585c4d41`。同样使用写锁和事务内版本复核，支持多个应用启动线程安全竞争初始化。
- 新增项目库并发初始化测试：`18d3e65e8f8e8f724c136b771ade301a0a32fa22`。
- 新增应用注册表并发初始化测试：`dd0ca9292628b746f27a34bba701609f4098c811`。
- 资料模型文档补充并发迁移保障：`904ca4e863f737d03621f6f3acb6d26294c7c111`。
- 前一集成基线 Actions run `50505148598`：前端、fmt、Clippy、cargo check 通过；cargo test 3 项失败已定位并修复，修复后仍需在包含最新并发代码的 commit 上重新跑全套门禁。
- 当前分支状态：第一轮仍在开发和验证中；本记录不将尚未复测的并发测试、个人资料迁移或驾驶舱持久化标记为 CI-PASS。


### 9.6 第一轮补齐：当前项目选择持久化（B-02）
- 分支：`round1/active-project-persistence`，基于第一轮集成基线 `d2d3ce368e0e7e050f79fee216af38a2f0a5e02f`。
- 代码提交：
  - `61a1c0cf6e17218332b7d50059af87c74c1c54e4` — 应用注册表升级至 schema v3，新增 workspace_state，并在项目登记后保存当前项目。
  - `b0ea0e3672605ea57872d2e2525f343734b8bf19` — 增加 get_active_project / set_active_project IPC。
  - `d96b40986f39a24555b636c0425cc8b48cc4e6e6` — 应用启动时从 SQLite 恢复当前项目；切换项目/返回总览时同步保存。
  - `baa0c53202f612e64bd53e1d7c3ade44d504a1cf` — 新增当前项目选择的持久化、外键和非法 ID 测试。
  - `377f62b664f2569a07a565cd6b88145210a3a8ea`、`c8c6f9972f356bdd64af8b35346db64bdbb6c58a` — 避免将尚未登记的旧缓存项目写入注册表，并确保新建/打开项目登记 ID 状态一致。
  - `216e2f49ea48f9a5933579c9baf6c28859c37ad3` — 更新数据模型文档。
- 约束：当前项目外键只允许选择注册表中存在的项目；旧缓存中未登记项目继续由本地缓存兼容，打开成功后再正式登记。
- 验证：当前支线尚未合入 PR #47，待与第一轮集成分支合并后执行前端构建、Rust fmt/Clippy/check/test。
- 状态：DONE-CODE / VERIFY；第一轮仍进行中。


### 9.7 当前项目恢复策略测试补充
- `68a7b43a44691135d49952d0cf88517b7d798701` — 抽取当前项目恢复优先级函数：SQLite 当前选择优先，其次兼容缓存选择，再回退最近打开项目。
- `e1bc962d5a65ce534ef04eb11dbd73f0a23b16ba` — 补充 TypeScript 类型契约。
- `52ad097d890a26d9d4e2dc20ef6a0e17ec192de4` — 增加 4 项当前项目恢复策略测试（SQLite 优先、缓存回退、最近项目回退、空工作区）。
- `2c2397879194494aadcb37de2e87cb46e7431ceb` — 前端启动恢复逻辑改用已测试的纯函数。
- 当前支线仍待合入 PR #47 并通过全量 CI；本节不代表 B-02 已验收。


### 9.8 第二轮并行启动：资料导入安全底座（2026-12-20）
- 分支：`round2/asset-import-foundation`，基于第一轮集成提交及格式修复基线。
- 新增 `src-tauri/src/asset_store.rs`：项目目录与数据库路径校验、普通文件限制、512 MiB 单文件上限、扩展名/文件签名校验、UTF-8 文本检查、SHA-256 流式计算、内容寻址存储、重复内容检测、原子暂存发布和失败回滚。
- 新增 Tauri `import_asset` 命令；新增 SHA-256 依赖；补充 8 项 Rust 场景测试（正常导入、重复导入、伪装扩展名、不支持类型/非法分类、空文件、符号链接、未初始化项目、非法 UTF-8）。
- 当前状态：DONE-CODE / CI-PENDING。此阶段仅为后端导入服务，不代表批量导入 UI、资料版本快照、目录导入、取消/进度、预览等 C 类需求已完成。
- 安全边界：原始文件按 SHA-256 保存于项目 `.audit/assets/`；SQL 仍仅存储，不增加执行能力。
- 第一轮集成验收：合并项目选择持久化后，前端构建与 20 项前端测试通过；Rust fmt 因 active-project 测试一处格式差异失败，已在第一轮分支提交格式修复 `e586b5d`，等待重新 CI 验证。


### 9.9 第二轮资料导入首批实现的格式门禁修正
- 首次 Windows CI（run `50512009396`）已通过前端构建与 20 项前端测试，Rust fmt 检出 `asset_store.rs` 与 `lib.rs` 的格式差异。
- 根据 Windows runner 的 rustfmt 差异逐项修正；第二次检查（run `50512212513`）进一步定位并修正 2 处测试断言布局。
- 最终格式修正提交：`fd4bec22b9b9e519105dd20e91952473d849b394` 及其后续命令间距清理。
- 状态：FORMAT-FIX-CODE / CI-PENDING；未将资料导入服务标记为 CI-PASS。


### 9.10 第二轮：资料清单查询与初始版本留存
- 提交：`526b326a26bde565e184a409e3d8bd6d9681fa38`（资料列表查询、导入时自动创建不可变 v1 版本记录）。
- 提交：`cd32f49b281b87548062ea08070c603c1353edf7`（注册 `list_assets` Tauri IPC）。
- 提交：`5fccd340db7f98b4400a1031e25648cf2572f9a7`、`5fbf9d654590d07395d56ad5b4bf0b92902b1e42`（前端展示持久化资料清单、类型/大小/分类/哈希摘要/版本数及响应式布局）。
- 新增功能范围：导入成功后创建 asset_versions v1 快照；项目切换时从 SQLite 查询资料；UI 展示资料元数据与版本数量。
- 当前限制：版本历史详情、创建后续版本、版本差异与恢复、用户可选重复引用、目录递归导入、进度/取消、元数据编辑/标签及预览仍未完成。
- 验证：等待本轮最新 commit 的 Windows CI；本节不提前宣称通过。
- 状态：CODE-COMPLETE / CI-PENDING。


### 9.11 第二轮并行支线：资料版本管理
- 分支：`round2/asset-version-management`，基于资料导入基础分支。
- 已新增版本历史查询 `list_asset_versions`、新增版本 `add_asset_version`、恢复版本 `restore_asset_version`。
- 版本采用不可变快照：新增版本不覆盖旧文件；恢复历史版本时创建新的版本号，避免破坏审计轨迹。
- 增加版本文件类型一致性校验、源文件符号链接拒绝、版本目录符号链接防护、资料 ID 路径校验、恢复路径遍历防护、版本号溢出保护。
- 前端新增版本历史面板、版本说明输入、新版本文件选择和恢复为新版本操作。
- 新增测试：版本创建与倒序查询、恢复旧版本产生新版本、拒绝不同文件类型。
- 验收状态：等待 Windows CI；不提前标记版本管理需求完成。


### 9.12 第二轮并行支线：目录批量导入
- 新增递归目录导入服务与 Tauri IPC：逐文件调用既有导入校验/哈希/去重流程，逐项返回成功、重复或失败结果。
- 安全边界：不跟随目录/文件符号链接；跳过项目内部 `.audit` 目录；拒绝把 `.audit` 本身作为来源；限制递归深度 32 层、单次最多 5000 个文件。
- 前端新增“批量导入目录”入口，并展示扫描数、新增数、重复数、失败数及失败样例。
- 新增递归目录导入、失败文件报告、拒绝项目内部管理目录、符号链接跳过等测试。
- 当前未实现：任务进度实时推送、用户取消、断点续传；本批次调用为顺序执行，未达到完整批量导入最终验收标准。


### 9.13 第二轮并行支线：重复资料引用与数据库迁移
- 项目数据库 schema v3 新增 `asset_duplicate_references`，保存重复文件来源名称、来源路径、SHA-256 和关联原始资料 ID；旧 v2 项目通过迁移升级，保留既有资料。
- 用户可选择“跳过重复资料”或“建立来源引用（不复制文件）”；单文件与目录批量导入均支持。
- 建立引用前重新读取来源文件并计算 SHA-256，要求与目标资料当前哈希一致；拒绝符号链接和内容变化。
- 资料清单显示来源引用数量，资料详情展示来源文件名与路径；同一资料的同一路径引用幂等。
- 新增 schema v2→v3 迁移测试、重复引用创建/幂等/哈希不匹配测试。
- CI 待验收；仍需进一步测试 Windows 路径、并发引用和迁移失败回滚。


## 第三轮研发 — SQL 工作台核心闭环（2026-12-20）

### 已提交代码（待 CI 验收）
- 分支：`round3/sql-workbench-core`
- 新增 `src-tauri/src/sql_store.rs`：项目级 SQL 脚本存储、SHA-256 内容摘要、不可变版本快照、版本列表、当前版本指针、人工运行结果登记和历史查询。
- 新增 Tauri IPC：`create_sql_script`、`list_sql_scripts`、`list_sql_script_versions`、`create_sql_script_version`、`record_manual_sql_run`、`list_manual_sql_runs`。
- 前端 `src/App.tsx` 增加 SQL 工作台：新建脚本、保存新版本、查看版本历史、人工登记运行时间/执行人/环境/结果摘要和备注。
- `src/styles.css` 增加 SQL 编辑器、版本历史和运行记录布局。
- `docs/ROADMAP.md` 同步更新第三轮状态和未完成边界。

### 数据与安全约束
- 脚本内容只作为文本存储；后端没有数据库连接、SQL 执行器、凭据存储或浏览器自动化入口。
- 运行记录必须关联同一脚本真实存在的版本；历史版本保持不变。
- 单份脚本限制 1 MiB；对脚本名称、方言、分类、人工结果字段设置长度校验。
- 项目路径、`.audit` 目录和 SQLite 数据库执行符号链接/普通文件校验。

### 新增测试场景
1. 新建脚本并生成初始版本和 SHA-256。
2. 新版本写入后保留旧版本内容。
3. 当前版本指针随版本递增。
4. 人工运行记录绑定准确的历史脚本版本。
5. 拒绝跨脚本版本绑定。
6. 拒绝非法结果类型和空脚本内容。
7. 拒绝未初始化项目目录和无效项目路径。

### 未完成与验收要求
- 当前仅为第三轮核心闭环第一批；注释/语法高亮、离线静态语法检查、版本 diff、运行结果附件、筛选统计和一键 ZIP/CSV/JSON 导出仍未完成。
- 当前分支 CI 尚待执行；只有 fmt、Clippy、check、全量测试和前端构建通过后才标记 CI-PASS。
- SQL 工作台仍严格遵守存储/追溯定位，不得添加 SQL 实际执行或数据库连接能力。


### 第三轮补充：离线静态检查与版本绑定修正
- 新增 `validate_sql_text` 命令及前端“离线静态检查”入口。
- 当前检查范围为字符串/标识符引号闭合、块注释闭合和括号平衡；不连接数据库、不执行 SQL，不将轻量词法检查误称为完整方言语法解析。
- 新增测试：合法转义/注释、未闭合字符串、未闭合块注释、左右括号不匹配、字符串/注释内部括号忽略。
- SQL 工作台累计新增 32 个 Rust 测试场景，覆盖初始脚本、不可变版本、SHA-256、当前版本指针、精确版本运行记录、跨脚本拒绝、输入长度边界、结果枚举、空目录、脚本隔离和离线词法检查。
- 修正人工运行记录 UI：用户选择历史版本后，登记结果绑定所选版本 ID；保存新版本后自动选中新版本，避免误绑定。
- 待验收：当前分支提交后仍须通过完整前端/Rust CI；PR #54 暂为 Draft。


### 第一轮收尾验收 — 2026-12-20
- PR #47 已合并至 develop，合并提交：`5fd7940003984c9bd4a9109a914def23ec69897c`。
- 对应 Actions run 50584109379：前端/Rust 质量门禁和 Windows NSIS/MSI 安装包构建均成功。
- Windows NSIS 与中文 MSI 已完成非空校验、SHA-256 计算并上传 Actions artifact 17349540857（保留 14 天）。
- Windows 实机安装、升级、启动、核心业务和卸载仍未验证；状态为 CODE-MERGED / CI-PASS / PACKAGE-BUILT / DEVICE-VERIFY-PENDING。


### 第二轮并行支线 — 资料元数据管理
- 新增 AssetMetadataRecord / AssetMetadataUpdate、get_asset_metadata / update_asset_metadata 和 Tauri IPC。
- 支持资料分类、标签、来源、来源日期、责任人和备注；数据保存在 assets.metadata_json，与原始文件字节分离。
- 使用 SQLite Immediate 事务，保留未知 JSON 字段；损坏/非对象元数据拒绝覆盖；字段长度和标签数量均校验。
- 前端资料清单新增元数据维护面板；Rust 测试覆盖往返、未知字段保留、非法分类、标签上限和缺失资料。
- 状态：CODE-DONE / CI-PENDING（本集成分支待完整门禁）。

### 第四轮开发记录 — 日志知识库基础闭环
- 分支：`round4/log-knowledge-base`；基线：`integration/round2-round3-core`。
- 新增 `audit_log_store.rs`：日志 CRUD、分类/标签校验、256 KiB 正文上限、项目根目录与数据库符号链接防护、SQLite Immediate 事务。
- schema v4 为 audit_logs 增加 category/tags_json，并建立分类/日期索引。
- 新增 Markdown 内部链接语法：`[[asset:id|label]]`、`[[sql:id]]`、`[[log:id]]`；严格校验 ID、目标类型和目标存在性，拒绝自引用。
- 保存时通过 evidence_links 原子替换出链，支持反向引用查询；失败时保留原日志和旧关系。
- 新增 Tauri IPC 和 React 日志编辑器、搜索列表、分类标签、关联摘要及安全纯文本预览。
- 新增 30+ 个日志存储、字段边界、链接解析、目标校验、更新回滚和反向引用测试场景。
- 当前状态：CODE-DONE / CI-PENDING；尚未包括日志模板、附件、导出、全文索引和 Windows 实机验收。

- 集成基线已随 PR #57 合并进入 develop（2026-12-20）；PR #58 已调整为直接对 develop 进行独立验收。


### 第四轮补强 — 检查日志模板
- 复用 document_templates 表，以 audit-log-markdown 格式隔离模板。
- 首次读取幂等创建日常检查、资金检查、现场访谈三类内置模板。
- 自定义模板支持创建和更新，更新时递增 version_no；禁止覆盖 builtin 模板；限制名称和正文大小。
- 模板渲染支持 {{project_name}}、{{date}} 占位符；前端提供插入模板和保存当前正文为自定义模板。
- 新增 6 个模板专项测试：默认模板幂等、自定义版本递增、内置保护、字段限制、占位符渲染和缺失模板。


### 2026-12-21：第四轮模板合并与第六至第八轮启动
- 当前基线：develop 在第四轮模板合并后为 1a8262f3bf387bcbb540416aee7a1108e438d0e9；路线图状态记录提交为 f9c17ee16564f7113deaea698ace0a9c562e8c79。
- PR #64（检查日志模板）已 squash 合并；对应 Windows Actions run 50649894610 的前端/Rust质量门禁与 NSIS/MSI 构建均成功。artifact 17375697791，SHA-256：ed763b5cab9a81dd4cb00c8b589ac7d84f346f4957aa6a827ae735ebfef037c6。
- PR #62（第三轮 SQL 差异/恢复/归档补强）与 PR #63（第二轮资料批量编辑/manifest/版本比较补强）均有成功 Windows CI，但当前 GitHub 报告与 develop 合并冲突；未合并，不计为集成完成。
- PR #59（第五轮异常事项与证据链）处于关闭未合并状态；第五轮尚未完成主干集成。旧 PR #1 仍为 Draft 且与 develop 分叉，不得强制合并。
- 第六轮全文检索、第七轮成果模板/报告草稿、第八轮备份恢复/完整性已拆分为 GitHub issues #65、#66、#67，并写入 docs/ROADMAP.md。该阶段目前属于任务启动/规划，尚无代码完成声明。
- 下一步：从最新 develop 基线重建 #62/#63/#59 的干净集成分支；同步检查 schema 迁移编号、接口兼容和完整 CI；第 6–8 轮按独立模块并行开发，优先建设测试夹具与安全边界。
- 验收边界：Windows CI 成功和安装包 artifact 不等于 Windows 10/11 实机验收；所有设备测试继续标记 NOT VERIFIED，直至有设备记录。
- 状态：PR #64 = MERGED / CI-PASS；PR #62/#63 = CI-PASS / MERGE-BLOCKED；第 5 轮 = BLOCKED（未集成）；第 6–8 轮 = PLANNED / TASKS-OPEN。


### 2026-12-21 集成重建（以最新 develop 为基线）
- develop 已吸收 Round 2 批量资料元数据和 manifest（commit 338dd4a）；旧 PR #63 仍开放但不再作为代码是否入主线的唯一依据。
- 新分支 integration/current-develop-round3-8 从最新 develop 重建，避免重复合入 Round 2。
- 在新基线上恢复 Round 3 SQL 版本差异/恢复/归档，Round 5 异常状态/证据快照/统计，Round 6 FTS5（schema v6），Round 7 成果草稿（schema v7），Round 8 备份/恢复。
- Round 6 已扩展至 30 个 Rust 测试函数；Round 7 已扩展至 36 个；Round 8 已有 32 个；需最终 Windows CI 验证。
- 之前基于旧 develop 的 PR #76/#81/#84 与验证镜像 #80/#85 均可能因 develop 前进而过时；本轮以新分支和最终 head CI 结果为准。
- SQL 继续严格限定为存储、版本、静态校验和人工运行记录，不执行 SQL、不连接数据库、不保存凭据。


### 2026-12-21：本轮继续开发记录（第一至第八轮收尾、第九/十轮准备）
- 复核 PR #88 当前集成分支与 develop 比较：ahead 50、behind 0，变更涉及异常事项、备份、成果模板、全文检索、SQL版本恢复/归档及前端集成。
- 最新验证 run 50718403657 中，前端 TypeScript/Vite 与前端持久化回归通过；Rust fmt 在 backup_store.rs 的长错误提示行失败，导致 Clippy、cargo check、cargo test 和 Windows安装包步骤跳过。
- 已按 rustfmt 输出修复 backup_store.rs 对应格式（commit 049013ddcdd20fb5b141b313a28eb069c4f1f90e），等待新 head Actions 重跑。未将旧失败 run 记作通过。
- 第六轮检索30个测试函数；第七轮成果模板/来源追溯36个；第八轮备份恢复32个。测试函数计数不等于通过测试，需以最新 CI 为准。
- 创建第九轮 issue #103：端到端跨模块回归、迁移兼容、安全、性能和质量加固。
- 创建第十轮 issue #104：Windows 10/11稳定版构建、安装升级卸载、实机业务验收、哈希与GitHub Release。
- 当前仍未宣称第一至第五轮全部收尾或第六至第八轮验收完成；主集成 PR #88 未合并，Windows 10/11实机验收未执行。

### Round 6 检索索引缺陷修复
- 代码复核发现 anomalies 索引查询漏选 issue_number，但映射代码读取第七列，导致存在异常事项时全文索引重建可能失败。
- 已修正 SELECT 列顺序与映射保持一致，现有 indexes_anomaly_title_and_description / indexes_anomaly_issue_number 测试覆盖该路径（commit 721e8ff）。
- 该修复尚待最新 Windows Actions 复验，未宣称通过。
