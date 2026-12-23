# 已知问题、技术债与回归案例库（KNOWN ISSUES）

> 基线核对：2026-12-23 / `integration/rebuild-develop-2026-12-22 @ 6b8cdc9`（schema v8 / 83 command）。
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
- 状态：RESOLVED（2026-12-23，PR #117 集成收口；本地 397 项 Rust 测试全绿，远端 CI 待最终确认）
- 位置：`src-tauri/src/lib.rs`（83 个 command）、`src-tauri/src/*_store.rs`（17 个 Rust 模块）
- 现象：项目、资料、版本、SQL、日志、异常、证据关系、成果模板/草稿、FTS5 检索、备份恢复与 Office 预览均已实现 Rust 侧业务链路。
- 回归：IPC 命令参数校验、错误映射、应用状态生命周期、应用退出时资源清理。
- 残余风险：Windows 实机验收尚未执行（见 APM-009）。

### APM-003：Windows 构建缺少 Tauri 图标资源
- 状态：VERIFY（资源已补齐并增加 CI 预检；等待后续完整 Windows CI 验证）
- 证据：2026-12-17 Actions run `50024712090`，head `203746a496da71b1b883474b95f82e6de05f6d58`，日志明确报错 `src-tauri/icons/icon.ico not found`；Clippy 在 Tauri build script 阶段失败，cargo check/test 和安装包 job 随后跳过。
- 根因：develop 分支缺少 Tauri Windows 资源文件 `src-tauri/icons/icon.ico`，不是 Rust 源码 lint 缺陷。
- 修复提交：`a935b4c8581cb400bcb52ae1efbb091c743658d4` 将已有 ICO 资源加入 develop；随后 workflow 增加 ICO 文件头预检，避免再次到 Rust build script 才暴露缺失资源。
- 回归：最新 develop Actions 必须通过图标预检、Clippy、cargo check、cargo test；Windows 打包只在允许的发布触发条件下执行。随后检查 NSIS/MSI 产物及 SHA-256，并在 Windows 10 实机安装启动。
- 注意：修复提交和预检配置不等于 CI 已通过；在新 run 全部门禁成功前保持 VERIFY。

### APM-004：CI 原先缺少 PR 质量门禁
- 状态：VERIFY（工作流配置已补充，运行结果仍待 CI 证据）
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
- 状态：VERIFY（2026-12-23，`package-lock.json` 已随 `fca9510` 提交；CI 工作流仍使用 `npm install`，待切换为 `npm ci` 并验证）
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

### APM-009：Windows 10/11 与 UOS 实机验收为零
- 状态：OPEN（S1 硬门槛）
- 证据：仓库仅有 CI 与滚动测试包 `test-build-latest`，无干净安装、升级、启动、卸载与真实项目端到端实机记录。
- 影响：CI 转绿与安装包 artifact 不等于可交付稳定版；Windows 10/11 与 UOS 兼容性风险未关闭。
- 建议：从 `test-build-latest` 取包，按 PRD v1.2 §8 S1 清单逐项验收并留存签字与样本哈希；通过前冻结新业务功能与 UI P1/P2 重构。

### APM-010：中文全文检索使用字面 LIKE 临时兜底
- 状态：OPEN（登记为技术债，S2 修复）
- 位置：`src-tauri/src/search_store.rs`
- 现象：FTS5 `unicode61` 分词器不切分连续汉字，中文子串查询恒为空；PR #117 修复补丁对含中文查询增加字面 `LIKE` 匹配与高亮片段生成，非中文查询仍走 FTS5 bm25。
- 影响：中文检索可用但缺少分词排序与结构化字段索引，大数据量下性能与相关性不足。
- 正式修复：S2 采用 FTS5 `trigram` 或预分词方案替换 `LIKE` 兜底，并纳入自动化回归测试。

### APM-011：Windows 上 Rust 测试清理临时目录遭遇 os error 5/32
- 状态：VERIFY（修复提交 `25c2d27` 已进入集成分支；待 Windows CI 回归确认）
- 位置：`src-tauri/src/lib.rs`（`test_support`）、`backup_store.rs`、`project_store.rs` 等测试清理点
- 证据：Windows CI run `51224082557` / `51218484886` 的 `Rust automated tests` 失败 10 项，均集中在 `backup_store::tests`；报错为删除测试临时目录时 `Access is denied (os error 5)` / `os error 32`（文件被占用）。同一批测试在 Linux 上全绿。
- 根因：测试结束立即 `fs::remove_dir_all` 清理临时目录，Windows 下 SQLite 连接/文件句柄释放与 Defender 扫描存在延迟，导致权限拒绝或占用错误；Linux 允许立即删除。
- 修复：在 `lib.rs` 增加 `#[cfg(test)] mod test_support` 的 `remove_dir_all_retry`（仅 Windows 对 5/32 错误做退避重试，最多 20 次）；各模块测试的 `fs::remove_dir_all(...).unwrap()` 统一替换。
- 回归：Windows CI `Frontend and Rust quality gates` 的 `Rust automated tests` 必须全绿；本地 Linux 397 项 Rust 测试通过。
- 残余风险：若 Windows 上目录被外部进程长期锁定，重试耗尽会 panic 并暴露失败，不会静默跳过清理。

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

## 5. 维护规则

- 新缺陷先登记，再修复；紧急修复可先提交，随后补档。
- 只有回归测试或可核验平台验收通过，才允许标记 RESOLVED。
- 历史问题不得删除；修复后保留原记录和验证证据。
- 每轮开发开始前检查 OPEN/VERIFY；结束时更新状态。
- 不能把规划功能（PLANNED）误报为代码缺陷，也不能把“功能尚未实现”伪装成已修复。
