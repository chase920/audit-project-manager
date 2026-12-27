# 已知问题、技术债与回归案例库（KNOWN ISSUES）

> 基线核对：2026-12-23 / `develop @ 74bdfa9`（PR #117 合并提交，schema v8 / 81 command，Windows CI 全绿）。
> 状态含义：OPEN=已确认未解决；IN PROGRESS=处理中；RESOLVED=已修复并验证；VERIFY=修复已提交但证据不足；PLANNED=规划项，并非当前缺陷。
> 仅将有源码、日志、CI 或明确历史记录支持的问题登记为“已确认”。

## 1. 当前已确认问题与限制

### APM-001：项目创建仍是前端原型数据
- 状态：IN PROGRESS（项目主记录与目录已迁移至 SQLite；列表缓存、驾驶舱、个人资料与偏好仍部分使用 localStorage）
- 位置：`src/App.tsx`、`src/lib/projectRegistry.js`、`src-tauri/src/project_store.rs`
- 现象：项目创建/打开已通过 Rust IPC 初始化 `.audit/project.db`（schema v8）并建立标准目录；跨模块业务数据已入库。项目列表缓存与部分界面偏好仍留在 localStorage。
- 建议：将项目列表、驾驶舱任务、个人资料与显示偏好统一迁移至 SQLite，localStorage 仅保留 UI 偏好缓存。
- 回归：新建、重启恢复、重名、非法路径、非空目录、权限拒绝、创建中断、项目重开/切换。
- 验收：关闭应用后可从真实项目目录重新打开，数据库与目录结构一致；不得仅凭 localStorage 显示成功。

### APM-002：Rust 业务后端尚未建立
- 状态：RESOLVED（2026-12-23，PR #117 合并至 `develop @ 74bdfa9`；Windows CI 388 项 Rust 测试全绿，前端 81/81 command 已接线）
- 位置：`src-tauri/src/lib.rs`（81 个 command）、`src-tauri/src/*_store.rs`（17 个 Rust 模块）
- 现象：项目、资料、版本、SQL、日志、异常、证据关系、成果模板/草稿、FTS5 检索、备份恢复与 Office 预览均已实现 Rust 侧业务链路。
- 回归：IPC 命令参数校验、错误映射、应用状态生命周期、应用退出时资源清理。
- 残余风险：Windows 实机验收尚未执行（见 APM-009）。

### APM-003：Windows 构建缺少 Tauri 图标资源
- 状态：RESOLVED（2026-12-23，`develop @ 74bdfa9` Windows CI 图标预检与 NSIS/MSI 打包全绿）
- 证据：2026-12-17 Actions run `50024712090`，head `203746a496da71b1b883474b95f82e6de05f6d58`，日志明确报错 `src-tauri/icons/icon.ico not found`；Clippy 在 Tauri build script 阶段失败，cargo check/test 和安装包 job 随后跳过。
- 根因：develop 分支缺少 Tauri Windows 资源文件 `src-tauri/icons/icon.ico`，不是 Rust 源码 lint 缺陷。
- 修复提交：`a935b4c8581cb400bcb52ae1efbb091c743658d4` 将已有 ICO 资源加入 develop；随后 workflow 增加 ICO 文件头预检，避免再次到 Rust build script 才暴露缺失资源。
- 回归：最新 develop Actions 必须通过图标预检、Clippy、cargo check、cargo test；Windows 打包只在允许的发布触发条件下执行。随后检查 NSIS/MSI 产物及 SHA-256，并在 Windows 10 实机安装启动。
- 验证记录：`develop` push run `51239914140` success；滚动 Release `test-build-latest` 已刷新至 `74bdfa9`。

### APM-004：CI 原先缺少 PR 质量门禁
- 状态：RESOLVED（2026-12-23，PR #117 与 `develop` push 均自动触发并执行完整质量门禁）
- 历史现状：原工作流仅 workflow_dispatch 和 v* tag 触发；没有 pull_request / develop push 自动验证，也没有 fmt/Clippy 步骤。
- 改进：拆分常规验证与正式 Windows 打包；常规验证加入 npm build、cargo fmt、Clippy、cargo check、cargo test。
- 回归：PR 到 develop 自动触发；故意引入格式/Clippy错误时 job 应失败；workflow_dispatch/tag 才执行安装包构建。
- 验收：检查实际 Actions run 的每个 job，不以 YAML 已提交代替 CI 通过。

### APM-005：缺少前端 lint 与组件测试脚本
- 状态：PLANNED
- 证据：当前 package.json scripts 只有 dev/build/preview/tauri。
- 影响：目前前端主要依靠 TypeScript 与 Vite 构建门禁，缺少专门 lint 和组件行为测试。
- 建议：先定义 ESLint 规则和关键行为测试范围，再选择 Vitest/Testing Library；避免只为增加工具数量而引入依赖。
- 验收：新建项目、名称校验、项目切换、搜索过滤、主题持久化等关键行为有稳定断言。

### APM-006：localStorage 读入缺少健壮性恢复
- 状态：IN PROGRESS（本支线增加安全读取、损坏数据隔离和自动化测试；待 PR CI 验证）
- 位置：`src/App.tsx`、`src/lib/persistence.js`
- 改进：主题值白名单校验；项目 JSON 解析和字段结构校验；无效项目数据先备份到 `apm-projects-recovery` 再回退为空列表；当前项目 ID 必须存在于项目列表；存储不可用时不让应用启动崩溃。
- 测试：使用 Node 内置 test runner 覆盖合法/非法主题、合法项目、非法 JSON、字段损坏、活动项目不存在、Storage API 抛错等场景。
- 边界：这只是当前 localStorage 原型的防御性修复，不替代后续真实 SQLite 持久化迁移。

### APM-007：仓库缺少 npm lockfile，CI 暂时无法使用 npm ci
- 状态：RESOLVED（2026-12-23，`package-lock.json` 已随 `fca9510` 提交，`635dee90` 将 CI 切换为 `npm ci` + npm cache 并通过 Windows CI）
- 证据：此前 develop 根目录无 `package-lock.json`，导致 setup-node npm cache 失败；PR #117 修复补丁已补入锁文件（2097 行）。
- 影响：锁文件已固定依赖解析，但 CI 尚未启用 `npm ci`，可重复性门禁未完全闭环。
- 正式修复：将 `.github/workflows/windows-build.yml` 的安装步骤切换为 `npm ci` 并重新启用 npm cache。
- 回归：删除锁文件应让专门检查失败；锁文件存在时 npm ci 必须成功且不修改锁文件。

### APM-008：Tauri 二进制入口引用了不存在的 Rust crate 名称
- 状态：RESOLVED（2026-12-18 Windows Actions run `50205894468`：Clippy、cargo check、cargo test 均通过）
- 位置：`src-tauri/Cargo.toml`、`src-tauri/src/main.rs`
- 证据：Actions run `50032473856`（head `a4b949ee552160b8f06ae5ede40e82eec6368171`）已通过图标预检、前端构建和 fmt，但 Clippy 编译阶段报错 `cannot find module or crate audit_project_manager_lib`；Cargo 包默认库 crate 名为 `audit_project_manager`，而 main.rs 调用 `audit_project_manager_lib::run()`。
- 根因：Tauri 标准库 crate 命名约定未在 Cargo.toml 显式声明，二进制入口和包默认 crate 名不一致。
- 修复：在 Cargo.toml 增加 `[lib]`，显式声明 `name = "audit_project_manager_lib"` 及 Tauri 桌面库需要的 `staticlib`、`cdylib`、`rlib` crate types，保持 main.rs 的调用语义不变。
- 回归：最新 Windows workflow 的 Clippy、cargo check、cargo test 必须全部完成；不能只看 fmt/前端结果。
- 状态规则：CI 全部通过前不得标记 RESOLVED。

### APM-009：Windows 10/11 与 UOS 实机验收记录待补
- 状态：PARTIAL（Windows 可用性已由用户确认「Windows上可以使用」，UI P1/P2 冻结解除；`docs/S1_WINDOWS_ACCEPTANCE.md` 签字表与环境哈希待回填，UOS 适配仍 OPEN）
- 证据：CI 与滚动测试包 `test-build-latest` 全绿；用户实机反馈 Windows 可用。
- 影响：Windows 正式签字与 UOS 兼容性风险仍未关闭。
- 建议：按 `docs/S1_WINDOWS_ACCEPTANCE.md` 回填测试环境、包哈希与签字；UOS 按 PRD v1.2 S3 评估。

### APM-010：中文全文检索使用字面 LIKE 临时兜底
- 状态：OPEN（登记为技术债，S2 修复）
- 位置：`src-tauri/src/search_store.rs`
- 现象：FTS5 `unicode61` 分词器不切分连续汉字，中文子串查询恒为空；PR #117 修复补丁对含中文查询增加字面 `LIKE` 匹配与高亮片段生成，非中文查询仍走 FTS5 bm25。
- 影响：中文检索可用但缺少分词排序与结构化字段索引，大数据量下性能与相关性不足。
- 正式修复：S2 采用 FTS5 `trigram` 或预分词方案替换 `LIKE` 兜底，并纳入自动化回归测试。

### APM-011：Windows 上 Rust 测试清理临时目录遭遇 os error 5/32
- 状态：RESOLVED（2026-12-23，`develop @ 74bdfa9` Windows CI 388 项 Rust 测试全绿）
- 位置：`src-tauri/src/lib.rs`（`test_support`）、`backup_store.rs`、`search_store.rs`、`deliverable_store.rs`、`project_store.rs` 等测试清理点
- 证据：Windows CI run `51224082557` / `51218484886` 的 `Rust automated tests` 失败 10 项，均集中在 `backup_store::tests`；报错为删除测试临时目录时 `Access is denied (os error 5)` / `os error 32`（文件被占用）。同一批测试在 Linux 上全绿。
- 根因（已证实，共两类）：
  1. 测试结束立即 `fs::remove_dir_all` 清理临时目录，Windows 下 SQLite 连接/文件句柄释放与 Defender 扫描存在延迟，导致权限拒绝或占用错误；Linux 允许立即删除。
  2. `backup_project_once` 在写完 `manifest.json` / `manifest.sha256` 后，用只读 `File::open(...)` 调用 `sync_all()`；Windows `FlushFileBuffers` 要求写权限句柄，只读句柄返回 `ERROR_ACCESS_DENIED (5)`。
- 修复：
  - `lib.rs` 增加 `#[cfg(test)] mod test_support` 的 `remove_dir_all_retry`（仅 Windows 对 5/32 错误做退避重试，最多 20 次），各模块测试清理点统一替换；
  - `317a630` 新增 `write_file_synced`（`File::create → write_all → sync_all`）替换只读句柄同步，并补中文错误上下文；
  - `ec014a0` 为 `backup_records_success_in_source_project` 补 `drop(db);` 释放 SQLite `Connection`；
  - `search_store.rs` 3 处、`deliverable_store.rs` 1 处测试同步补 `drop(db);`。
- 回归：Windows CI `Frontend and Rust quality gates` 的 `Rust automated tests` 388 项全绿（`develop` push run `51239914140`）。
- 残余风险：若 Windows 上目录被外部进程长期锁定，重试耗尽会 panic 并暴露失败，不会静默跳过清理。
- 经验文档：`docs/CI_WINDOWS_TRIAGE_2026-12-23.md`。

### APM-012：前端对 Rust command 接线不完整（S1 补齐）
- 状态：RESOLVED（本轮前端接线补齐，`npm run build` 通过、`npm test` 20 passed、81 commands / 81 wired / 0 unwired）
- 位置：`src/app/AppContext.tsx`、`src/App.tsx`、`src/views/*.tsx`、`src/workbenches/{types,AnomalyWorkbench,SqlWorkbench,DeliverableWorkbench}.tsx`（UI P1 重构后 `IntegratedWorkbenches.tsx` 已移除，5 tab 归位到 8 模块）
- 现象：PR #117 后端 `generate_handler!` 注册 81 个 command，但异常事项详情/编辑/证据关联/历史/仪表盘、SQL 历史版本恢复与导出、成果草稿详情/来源/状态流转/清单导出、报告包校验、日志详情、报告模板初始化/保存/版本历史等能力仅在 Rust 侧可用，前端未调用。
- 修复：按工作台拆分 `AnomalyWorkbench` / `SqlWorkbench` / `DeliverableWorkbench` 并补齐全部缺失调用；`App.tsx` 补 `ensure_report_builtin_templates`、`get_audit_log`、`save_report_template`、`list_report_template_versions`。
- 回归：静态接线审计 81/81；前端构建与 20 项测试通过；Windows CI 门禁与 S1 实机验收清单 `docs/S1_WINDOWS_ACCEPTANCE.md` 复验。

### APM-013：UI P2 深化与 v9 模型依赖
- 状态：PARTIAL（P2 编辑器与图谱已落地；v9 依赖能力仍 OPEN）
- 位置：`src/components/CodeEditor.tsx`、`src/components/RelationGraph.tsx`、`src/lib/sqlDialectMap.ts`、`src/views/{SqlView,LogsView,MapView}.tsx`、`vite.config.ts`
- 现象：P2 已落地 CodeMirror 6（SQL 14 种方言高亮、Markdown `[[` 五类对象补全、4 套语法高亮主题、编辑器主题/字号/行高联动）与 Cytoscape.js（六类对象色标、七类链接线型、三种布局、节点筛选、主题联动），以及全项目三类链接加载和四种质检视图；但链接版本绑定 `target_version_no` / `target_sha256`、矛盾登记卡与四项健康度真实计算依赖 S2 v9 模型，尚未落地。
- 影响：版本漂移与未决矛盾质检视图在 schema v8 下明确标注能力边界，不伪造数据；SQL 仍不建立数据库连接、不执行语句。
- 建议：按 PRD v1.2 S2 完成 v9 迁移后接入真实版本绑定与矛盾实体；体积与大规模图谱性能已复测，见 `docs/P3_PERF_AND_FIXES.md`。
- 记录：`docs/UI_P1_REFACTOR.md`、`docs/UI_P2_REFACTOR.md`、`docs/P3_PERF_AND_FIXES.md`。

### APM-014：选中光标漂移与 SQL 工作台标题被遮挡
- 状态：RESOLVED（浏览器回归通过，Windows 实机待用户复核）
- 严重级别：高
- 首次发现日期：2026-12-24
- 模块 / 文件：`src/components/CodeEditor.tsx`、`src/app/AppContext.tsx`、`src/styles.css`
- 复现步骤：SQL 工作台粘贴多行语句或点击编辑器行，观察高亮行与光标位置及顶部标题。
- 预期 / 实际：预期点击行与高亮行一致、标题始终可见；实际 `.cm-host` 与 `.cm-scroller` 双滚动叠加 CodeMirror `scrollIntoView` 连带滚动 `.content`（163–165 px），造成行命中漂移、`h1Top = -83` 被顶栏遮挡。
- 根因（已证实）：双滚动容器 + 外层自动滚动 + 小数行高（12.5×1.4=17.5px）。
- 修复：移除 `.cm-host` overflow、聚焦期间锁定 `.content` 滚动基线、新增整数像素 `--editor-line-height-px`、`overscroll-behavior: contain`。
- 回归测试：1.0/1.25 DPI × 3 档字号行高共 56 次逐行点击 100% 命中；滚动后 `content.scrollTop=0`、`h1Top=80 ≥ topbarBottom=56`。
- 记录：`docs/P3_PERF_AND_FIXES.md`。

### APM-015：SQL 语句缺少自动换行与缩进整理
- 状态：RESOLVED
- 严重级别：中
- 首次发现日期：2026-12-24
- 模块 / 文件：`src/lib/sqlFormatter.js`、`src/lib/sqlFormatter.d.ts`、`src/lib/sqlFormatter.test.js`、`src/components/CodeEditor.tsx`、`src/views/SqlView.tsx`
- 修复：零依赖离线 SQL 格式化器；粘贴自动整理、工具栏按钮、`Ctrl+Shift+F` 三入口；保持不连库、不执行 SQL 边界。
- 回归测试：6 项格式化单测 + Playwright 三入口一致性验证；`npm test` 26 passed。
- 记录：`docs/P3_PERF_AND_FIXES.md`。

### APM-016：界面设计体系切换至审计部天津分部 v1.4 标准
- 状态：RESOLVED（浏览器回归与静态规范自检通过；Windows 实机待用户复核）
- 严重级别：中
- 首次发现日期：2026-12-25
- 模块 / 文件：`src/styles.css`、`src/App.tsx`、`src/app/AppContext.tsx`、`src/components/{Dropdown,ReadabilityDock,HelpOnboarding,CodeEditor,RelationGraph}.tsx`、8 个视图与 3 个工作台
- 现象：原 Apple HIG 风格（13px 正文、蓝色主色 `#5269D8`、字重 600/650、原生 `<select>`、无帮助与可读缩放）与《小工具 · AI 界面修改提示词 v1.4》冲突。
- 修复：全量替换设计令牌与组件；26 处原生 `<select>` 改自定义 listbox；新增缩放/字号控件与帮助/渐进引导；左下角开发者署名；停用自定义字体导入；编辑器与图谱配色对齐 v1.4；5 处多余红色主按钮降级。
- 回归：`npm run build` 通过、`npm test` 26 passed；静态扫描 0 违规；Playwright 字号/聚焦/下拉/缩放/帮助/暗色/320px/APM-014 全通过，`pageerror` 0。
- 边界：开发者署名暂用团队名待确认；Office 预览宽幅弹窗保留 1100px 上限；统计图表规范待后续新增统计视图时落地；详见 `docs/UI_V14_STANDARD.md`。

### APM-017：SQL 检查未定位问题语句且缺少修改建议
- 状态：RESOLVED（本地验证通过；Windows CI 待远端合流复核）
- 严重级别：中
- 首次发现日期：2026-12-25
- 模块 / 文件：`src-tauri/src/sql_store.rs`、`src/components/CodeEditor.tsx`、`src/views/SqlView.tsx`、`src/app/AppContext.tsx`
- 现象：离线 SQL 检查只返回 `issues: Vec<String>` 文本列表，无法定位到具体行列与问题语句，也不给修改建议。
- 修复：Rust 侧新增 `SqlDiagnostic` / `SqlValidationResult`，输出 `code / severity / line / column / statementLine / snippet / message / suggestion`；覆盖括号、引号、注释、全角标点、双等号、尾逗号与空子句等 11 类诊断；前端渲染诊断卡片并提供「定位语句」按钮，调用 `CodeEditor.jumpTo` 跳转行列并居中滚动。仅 warning 不否定词法平衡。
- 回归：`cargo test sql_store::tests` 45 passed；`npm run build` 与 `npm test` 26 passed。

### APM-018：原生窗口框突兀
- 状态：RESOLVED（本地验证通过；Windows 实机手感待复核）
- 严重级别：低
- 首次发现日期：2026-12-25
- 模块 / 文件：`src-tauri/tauri.conf.json`、`src/App.tsx`、`src/styles.css`
- 修复：`decorations: false` + `shadow: true` + `backgroundColor: "#FCFBF9"`；顶栏 `data-tauri-drag-region`，自定义最小化/最大化/关闭按钮 `data-tauri-no-drag`，柔和背景与悬停反馈。
- 边界：非 Tauri 浏览器环境不渲染窗口控件；拖动与缩放手感需 Windows 实机确认。

### APM-019：设置下拉菜单滚动条出现引起布局抖动、动画生硬
- 状态：RESOLVED（本地验证通过；Windows 实机待复核）
- 严重级别：中
- 首次发现日期：2026-12-25
- 模块 / 文件：`src/components/Dropdown.tsx`、`src/styles.css`
- 根因：下拉菜单在设置弹窗内部参与文档流与滚动，滚动条出现时挤压布局；展开无过渡。
- 修复：改 `createPortal(..., document.body)`，按触发器 `getBoundingClientRect()` 计算 fixed 定位、上下翻转、最大高度与页面缩放；140ms 柔和展开动画与 `prefers-reduced-motion` 兼容；设置弹窗加 `scrollbar-gutter: stable; overscroll-behavior: contain;`。保留 Esc/↑↓/Home/End/Enter、点击外部关闭与焦点归还。
- 回归：Playwright v1.4 下拉键盘交互与最小字号 14px 通过，`pageerror` 0。

### APM-020：中文检索依赖 LIKE 兜底且 v8 链接缺版本绑定
- 状态：RESOLVED（PR #123 Windows CI 全绿，合并至 `develop @ 753b387`）
- 严重级别：高
- 首次发现日期：2026-12-23
- 模块 / 文件：`src-tauri/src/project_store.rs`、`src-tauri/src/search_store.rs`、`src-tauri/src/health_store.rs`、`src-tauri/src/sidecar_store.rs`、`src-tauri/src/lib.rs`、前端驾驶舱与文件地图
- 根因：FTS5 `unicode61` 不切分连续汉字，PR #117 临时用 `LIKE` 兜底；`evidence_links` 无 `target_version_no` / `target_sha256` / `status`，四项健康度与版本漂移不可计算。
- 修复：schema v9 增量迁移加三列与索引、收敛七类受控语义边；中文预分词（1/2/3-gram + 英文原词）写入 FTS5 tokens 列，`search_project` 全量走 FTS5 MATCH，移除 `LIKE`；新增 `health_store` 与 `get_project_health` / `update_evidence_link_status` / `bind_evidence_link_version` 三个 command；驾驶舱四项健康度卡与文件地图四种真实质检视图、版本漂移标黄与一键重新绑定、矛盾状态闭环。S2 后续补齐 `sidecar_store`：侧车元数据单向导出与只读离线证据包（含证据链总览、逐条签核清单与 `SHA256SUMS.txt`）。
- 回归：`cargo test --no-fail-fast` 406 passed；`cargo fmt --check` 与 `cargo clippy --all-targets -- -D warnings` 通过；`npm run build`、`npm test` 26 passed；87 commands / 87 wired / 0 unwired；Playwright 健康度卡、质检操作与 v1.4 最小字号 14px 通过。
- 边界：编译页对象尚无独立实体表，健康度第 3 条按「目标属于资料/脚本/日志/异常或有指向四类的出链」判定；证据包为纯 Markdown + 副本目录，不含排版 PDF。

## 2. 已观察 CI 记录（历史快照）

- Windows Desktop Build run：49703885423。
- 该 run 的 head SHA：`e25abdf9c15e1a7308769db073a31df1a1803821`。
- 事件：push；日期：2026-12-16。
- 结果：failure。
- 重要：该运行对应较早提交，不是 2026-12-17 当前 develop HEAD 的 CI 结果。后续应从 Actions 页面读取最新 run 并更新本节。

## 3. 回归测试矩阵（随着实现逐步启用）

| 风险域 | 场景 | 预期结果 |
|---|---|---|
| 项目初始化 | 空目录、非空目录、重名、无权限 | 安全创建或给出明确错误，不覆盖用户数据 |
| 路径安全 | `..`、绝对路径、UNC、盘符、符号链接 | 拒绝逃逸项目根目录 |
| 数据库 | 首次迁移、重复迁移、迁移中断、损坏 | 版本一致，可恢复，不留半更新 |
| 文件导入 | 空文件、超大文件、错误扩展名、损坏内容 | 保留原字节或明确拒绝，不静默转换 |
| 归档 | 路径穿越、超量条目、高压缩比、链接 | 限制资源并拒绝危险条目 |
| 版本管理 | 同内容、内容变更、恢复旧版本 | 快照不可变，哈希匹配 |
| SQL 历史 | 编辑脚本后查看旧运行记录 | 旧记录仍关联原脚本版本 |
| 导出 | 缺附件、坏路径、哈希不匹配、导出中断 | 报告失败，不伪造完整成功 |
| 应用生命周期 | 退出、重启、项目切换 | 无后台残留、数据状态一致 |

## 4. 缺陷新增模板

```markdown
### APM-XXX：简明问题标题
- 状态 / 严重级别：
- 首次发现日期：
- 模块 / 文件 / commit：
- 环境：
- 复现步骤：
- 预期 / 实际：
- 日志或证据：
- 根因（已证实/待定位）：
- 修复提交：
- 回归测试：
- 验证结果与 CI run：
- 残余风险：
- 经验文档链接：
```

## 5. S3 边界说明（非缺陷）

- 矛盾登记卡对 `report_drafts` 的关联依据「显式来源链接 + 标题/正文提及冲突对象名称、ID 或异常编号」判定；若成果正文完全未提及冲突对象，需在成果来源中建立显式 `evidence` 链接，不改写原 Word/草稿正文。
- 图谱 N 度展开与 Web Worker 布局、编辑器独立主题、PDF.js、编译页独立实体表、二维码光学分享（FR-8.1–8.5）与 UOS 并行适配仍按 PRD v1.2 冻结，不在本期承诺范围。

## 6. 维护规则

- 新缺陷先登记，再修复；紧急修复可先提交，随后补档。
- 只有回归测试或可核验平台验收通过，才允许标记 RESOLVED。
- 历史问题不得删除；修复后保留原记录和验证证据。
- 每轮开发开始前检查 OPEN/VERIFY；结束时更新状态。
- 不能把规划功能（PLANNED）误报为代码缺陷，也不能把“功能尚未实现”伪装成已修复。
