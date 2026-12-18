# 开发技术与工程经验手册

> 项目：审计项目管理器（Audit Project Manager）
> 文档：DEVELOPMENT_EXPERIENCE.md
> 维护分支：develop
> 初版日期：2026-12-17
> 定位：项目专属、持续更新的工程知识库；与 `QUALITY_MANAGEMENT.md` 配套使用。

## 1. 文档目的与使用规则

本文记录本项目实际采用的语言、框架、模块边界、核心函数/接口模式、开发经验、故障根因、验证方法，以及从优秀开源项目和官方文档中吸收的实践。

后续每次研发遇到新的编译错误、CI 故障、数据问题、跨平台问题、性能问题或设计取舍，都应按第 12 节的模板补充本文。不能只写“已修复”，必须记录症状、根因、修复、回归测试和适用边界。

**事实标记：**
- **[已实现]**：在当前代码中能定位到实现。
- **[已配置]**：仓库配置已存在，但不代表实际运行成功。
- **[已设计]**：架构/产品文档已经确定，代码可能尚未实现。
- **[建议]**：参考外部最佳实践提出，需结合项目验证后采纳。
- **[待验证]**：缺少构建、测试或实机证据。

不要将“代码已提交”“CI 通过”“安装包生成”“Windows 10 实机验收”混为同一个状态。

## 2. 仓库与研发基线（2026-12-17 核对）

- 仓库：`chase920/audit-project-manager`
- 默认分支：`main`
- 当前研发主线：`develop`
- 核对时 develop HEAD：`23b49ba3467c123194a93d54f422cafb55f73e70`
- 最新提交主题：`docs: add project quality management standard`
- 并行分支包括：`parallel/ci-reliability`、`parallel/ci-reliability-v2`、`parallel/ci-reliability-v3`、`parallel/regression-fixtures`、`parallel/sql-export-hardening`，以及 `feat/sqlite-project-foundation`。
- Windows 构建工作流：`.github/workflows/windows-build.yml`。
- 现有项目文档：`docs/ARCHITECTURE.md`、`docs/DEVELOPMENT_PROCESS.md`、`docs/PRODUCT_SPEC.md`、`docs/QUALITY_MANAGEMENT.md`、`docs/ROADMAP.md`、`docs/SQL_WORKFLOW.md`。

以上分支和 SHA 是本次核对时的快照，后续每次开发应重新读取 GitHub 最新状态，不得长期沿用旧 SHA。

## 3. 语言、框架与工具职责

### 3.1 Rust（桌面后端与领域逻辑）

**用途**
- Tauri 桌面进程、系统能力访问和 IPC 命令。
- 项目/资料/版本/SQL 元数据等领域服务。
- 文件导入、路径安全、哈希、归档、导出。
- SQLite 持久化、迁移和事务。

**项目现状**
- [已配置] `src-tauri/Cargo.toml` 使用 Rust 2021 edition、Tauri 2。
- [已实现] `src-tauri/src/lib.rs` 中存在应用入口函数 `run()`，负责创建 Tauri Builder 并运行应用。
- [已实现] `src-tauri/src/main.rs` 为桌面二进制入口（需随代码扩展继续核对）。
- [待实现/待核对] 业务命令、Repository、Service、SQLite 访问函数应以实际源文件为准；当前不可将架构设计中的服务名称当作已有函数。

**Rust 重点语法与函数模式**
- `fn`：函数定义；一个函数只做一个清晰的工作。
- `pub`：控制模块/API 可见性；默认优先私有，避免无意扩大公共接口。
- `struct` / `enum`：表达领域实体和有限状态；优先用类型约束非法状态。
- `impl`：组织类型行为；不要为了形式而给简单函数套多层对象。
- `Result<T, E>`：可恢复失败；业务层返回有上下文的错误，避免用 `unwrap()`/`expect()` 处理用户输入、文件、数据库等运行期错误。
- `Option<T>`：表达字段可能缺失；不要用空字符串或魔法值代替。
- `? `：传播错误；在应用边界统一转换为用户可理解且不泄露敏感数据的错误信息。
- `match`：显式处理枚举和异常分支；避免遗漏状态。
- `Iterator`、`map`、`filter`、`collect`：处理集合；链条过长时拆分命名步骤。
- `Path` / `PathBuf`：处理路径，不用字符串拼接代替路径语义。
- `std::fs`：文件系统；注意权限、符号链接、原子替换和跨平台差异。
- `#[test]`：单元测试；测试名应表达行为和边界。

**建议的函数边界（未来实现时采用，不代表当前已经存在）**
- 命令层：`create_project`、`open_project`、`import_asset`、`export_sql_package` 等薄接口；只负责参数接收、权限/上下文边界和结果映射。
- 服务层：`ProjectService`、`AssetService`、`VersionService`、`SqlScriptService`、`ExportService`；封装业务规则。
- 持久层：`ProjectRepository` 等；封装 SQL 查询和事务。
- 文件层：`normalize_project_path`、`validate_import_path`、`calculate_sha256` 等纯/窄职责函数。
- 不要把完整业务流程写进 Tauri command，也不要在 React 组件里实现文件安全或数据库规则。

### 3.2 TypeScript（前端类型与 IPC 数据契约）

**用途**
- 前端业务数据类型、组件属性、状态和调用 Tauri 命令。
- 将 Rust 返回值映射成前端可展示的状态。

**常用语法/函数**
- `type` / `interface`：定义 DTO、组件 Props 和业务联合类型；IPC 输入输出应有明确类型。
- `async` / `await`：异步命令调用；所有失败路径必须处理。
- `Promise<T>`：明确异步返回类型。
- `try/catch`：捕获并转换错误，避免静默吞错。
- `unknown`：接收未验证外部数据，再通过校验缩窄；避免无条件使用 `any`。
- `Record<K, V>`、联合类型、可辨识联合：表达状态与映射。
- `map`、`filter`、`reduce`：集合转换；避免在 JSX 中堆叠复杂逻辑。
- `import { invoke } from '@tauri-apps/api/core'`：Tauri 2 前端 IPC 常用调用入口（使用前确认依赖已安装且命令名一致）。

**建议约束**
- 前后端共享同一套命令名、字段名、枚举值和错误语义；修改契约必须同步更新双方及测试。
- IPC 边界数据视为不可信输入；Rust 端必须重新校验，不能只依赖 TypeScript。
- 不用 `as any` 掩盖契约错误；确需类型断言时说明来源和安全依据。
- 组件只管理展示和交互；业务规则移到可测试的服务/Hook/纯函数中。
- 避免过度拆分小组件，也避免将所有业务塞进单一巨型组件。

### 3.3 React 18（用户界面）

**用途**
- 页面、表单、项目导航、列表、编辑器和状态反馈。
- 组件化组织用户交互。

**核心函数/Hook**
- `function Component(props)`：函数组件。
- `useState`：局部状态；状态更新应保持不可变。
- `useEffect`：同步外部系统/订阅；必须清理监听器、定时器和事件。
- `useMemo` / `useCallback`：仅在有测量或稳定引用需求时使用，不作为默认装饰。
- `useRef`：保存不触发渲染的引用/句柄。
- `useContext`：跨组件共享稳定上下文；避免把所有状态塞入全局 Context。
- `ErrorBoundary`：隔离渲染异常（需类组件或兼容实现）。
- `key`：列表项稳定标识，不能使用可能变化的数组索引作为长期身份。

**常见故障预防**
- 异步加载时处理组件卸载、请求竞态和过期结果。
- 表单状态、加载状态、空状态、失败状态、成功状态必须明确。
- useEffect 依赖完整；禁止通过省略依赖隐藏逻辑错误。
- 大型页面按业务域拆分，避免组件承担数据库/文件系统规则。

### 3.4 Vite、Node.js 与 npm

**项目配置**
- [已配置] Vite 6、TypeScript 5.7、React 18、Node.js 22（Windows workflow）。
- [已配置] `npm run build` 执行 `tsc -b && vite build`。
- [已配置] `npm ci` 使用锁文件进行确定性依赖安装；提交 package-lock.json，不能在 CI 中用 `npm install` 替代锁定安装。

**重要命令**
- `npm ci`：按锁文件安装。
- `npm run build`：先做 TypeScript 项目检查，再执行 Vite 生产构建。
- `npm run dev`：本地开发服务器，不等于生产构建通过。
- `npm run tauri -- build`：调用 Tauri 构建桌面包。

### 3.5 SQLite（本地持久化）

**用途**
- 项目元数据、资料索引、标签、关联、SQL 脚本版本和外部运行记录。
- 不存放大体积原始附件；附件按文件存储，数据库保存相对路径、大小、哈希等元数据。

**关键概念/函数**
- `CREATE TABLE` / `CREATE INDEX`：schema 与索引；每次结构变更通过版本化 migration 管理。
- `BEGIN` / `COMMIT` / `ROLLBACK`：事务；多表业务更新应保证原子性。
- `PRAGMA foreign_keys = ON`：显式启用外键约束并在连接初始化中验证。
- `PRAGMA journal_mode`：日志模式；WAL 不是无条件开启，需结合备份、网络文件系统、并发和目标平台测试。
- 参数化查询：严禁将用户输入拼接进 SQL 字符串。
- 唯一约束、外键、CHECK：尽量让数据库也保护关键不变量。
- 迁移应可检测当前版本、按顺序执行、失败回滚，并测试旧版本升级。

**项目特定约束**
- SQL 脚本管理功能只存储 SQL 文本、注释、版本、用户手工录入的外部执行记录和结果附件。
- 不增加数据库连接驱动/连接配置/凭据管理/SQL 执行/查询提交/浏览器自动化。
- 每条运行记录必须绑定实际使用的不可变脚本版本；历史记录不得被后续编辑静默改写。

### 3.6 Tauri 2（桌面外壳与 IPC）

**用途**
- Rust 后端与 React WebView 的桌面应用桥接。
- 文件选择、窗口、系统能力、应用打包等。

**核心接口/模式**
- `tauri::Builder::default()`：构建应用。
- `invoke_handler(tauri::generate_handler![...])`：注册可调用的 Rust command。
- `#[tauri::command]`：定义前端可调用的命令。
- `app.manage(state)` / `app.state::<T>()`：管理应用级状态。
- 前端 `invoke<T>('command_name', args)`：调用后端命令。
- `src-tauri/capabilities/*.json`：按窗口配置能力/权限，采用最小权限原则。
- `tauri.conf.json`：窗口、构建、bundle、图标等配置。

**安全做法**
- command 是信任边界；Rust 端校验路径、权限、输入和项目上下文。
- 不向前端暴露任意命令执行、任意路径读写或不受约束的 shell 能力。
- capability 权限按需开启，不能为了快速解决报错就授予宽泛权限。
- 异步任务注意取消、应用退出时清理和资源释放。
- 对文件操作使用项目根目录约束；不要信任前端传来的绝对路径。

## 4. 项目业务模块与边界

以下是已确定的领域设计，代码实现进度需以源码和测试为准。

| 模块 | 主要职责 | 关键不变量 |
|---|---|---|
| 项目管理 | 创建、打开、重开、切换项目 | 项目目录身份明确；切换后旧项目状态不串用 |
| SQLite 基础 | schema、迁移、事务、索引 | migration 可追踪；失败不留下半更新 |
| 资料导入 | 文件识别、复制/登记、哈希 | 保留原始字节；扩展名不作为唯一判断 |
| 版本管理 | 内容快照、差异、版本追溯 | 历史快照不可被新版本覆盖 |
| SQL 管理 | 文本、注释、分类、版本 | 只管理脚本，不执行 SQL |
| 外部运行记录 | 时间、结果摘要、附件 | 每条记录固定关联实际使用的脚本版本 |
| 搜索/关联 | 全文检索、标签、资料关系 | 可重建索引；不能破坏原始数据 |
| 导出 | 脚本、版本、记录、附件打包 | 清单/哈希正确、路径安全、附件字节一致 |
| 备份恢复 | 数据库与附件一致性 | 恢复后关系和文件可用 |

## 5. 关键函数设计准则与示例

以下为设计示例，不能直接视为当前已有函数。

### 5.1 Rust：返回错误而不是 panic

```rust
pub fn normalize_project_relative_path(input: &str) -> Result<PathBuf, AppError> {
    let path = Path::new(input);
    if path.is_absolute() {
        return Err(AppError::InvalidPath("absolute path is not allowed".into()));
    }

    let normalized = path.components().try_fold(PathBuf::new(), |mut out, part| {
        match part {
            Component::Normal(name) => out.push(name),
            Component::CurDir => {}
            _ => return Err(AppError::InvalidPath("path traversal is not allowed".into())),
        }
        Ok(out)
    })?;

    if normalized.as_os_str().is_empty() {
        return Err(AppError::InvalidPath("empty path".into()));
    }
    Ok(normalized)
}
```

注意：仅拒绝 `..` 还不足以防止符号链接逃逸；实际打开/写入时还要在可信项目根目录下验证最终解析路径，并考虑 TOCTOU 竞态。高风险文件操作优先使用目录句柄/安全封装，而不是先检查字符串再盲目写入。

### 5.2 TypeScript：明确 IPC 返回类型和错误状态

```ts
type ProjectSummary = {
  id: string;
  name: string;
  rootPath: string;
};

async function loadProject(projectId: string): Promise<ProjectSummary> {
  try {
    return await invoke<ProjectSummary>("open_project", { projectId });
  } catch (error: unknown) {
    // 统一转换为用户可理解的错误；不要静默返回伪造的成功对象。
    throw new Error(toUserFacingMessage(error));
  }
}
```

示例中的 command 和字段名必须与最终 Rust 实现同步。

### 5.3 Rust：数据库事务

多表更新采用单个事务：开始事务 -> 校验关联 -> 写入主记录和关联记录 -> 提交；任何步骤失败则回滚。避免先提交主表再写关联表造成孤儿记录。事务不应包含长时间用户交互或不必要的文件网络 IO。

### 5.4 文件导入/导出

推荐流程：选择输入 -> 检测类型/大小 -> 规范化目标路径 -> 写入临时文件 -> 计算 SHA-256 -> fsync（按可靠性要求）-> 原子替换/登记数据库 -> 清理临时文件。数据库和文件系统无法天然共享事务，因此要设计可恢复状态/补偿清理，不能假设跨两者原子提交。

## 6. 本项目实际研发经验与故障记录

### 6.1 Windows WebView2 构建目标必须显式

- **现象**：Windows 桌面构建配置可能因目标选择不明确而产生不符合预期的构建结果。
- **仓库证据**：2026-12-16 提交历史包含 `fix: use explicit Windows WebView2 build target`。
- **经验**：Windows CI 显式选择目标和运行环境；不要仅依赖 runner 默认值。
- **后续要求**：构建日志记录 target、Node、Rust、Tauri CLI 版本；在干净 Windows 10 环境验收最终安装包。
- **状态**：[已提交修复]；当前是否覆盖所有目标 Windows 10 机器仍需实机验证。

### 6.2 构建产物必须做存在性断言

- **仓库证据**：Windows workflow 使用 `actions/upload-artifact@v4`，收集 NSIS EXE 和 MSI，并配置 `if-no-files-found: error`。
- **经验**：不能仅凭构建命令退出码判断发布产物存在；上传阶段必须在没有安装包时失败。
- **后续要求**：进一步验证产物大小、文件类型、版本号、SHA-256 和提交关联；下载后执行安装测试。
- **状态**：[已配置]；上传成功不等于安装验收成功。

### 6.3 CI 必须区分前端、Rust 检查和安装包构建

当前 Windows workflow 的顺序为：checkout -> Node 22 -> stable Rust -> npm ci -> npm run build -> cargo check -> cargo test -> Tauri build -> 上传产物。

- **经验**：前端编译、Rust 检查、自动化测试、打包是不同门槛，应分别展示结果。
- **后续改进**：补充 `cargo fmt --all -- --check`、`cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`，以及前端 lint/test（在配置脚本和测试后）；按 PR 和 release/tag 分离快速验证与打包任务。
- **注意**：当前 workflow 没有显示 Clippy、Rust fmt、前端单测或前端 lint 步骤，不能声称这些门槛已通过。

### 6.4 历史图标资源缺失类故障

- **历史问题**：此前研发排查曾遇到 Tauri 构建引用 Windows 图标但 `src-tauri/icons/icon.ico` 不存在，导致检查/打包失败。
- **经验**：配置引用的静态资源必须纳入版本控制；不要只在开发者本机存在。
- **预防**：CI 增加资源路径检查；对 tauri.conf.json 中图标、安装器资源、前端入口和 bundle 文件做配置一致性检查。
- **状态**：[历史故障记录]；本次 develop 树快照未见 icons 目录，需重新核对 tauri.conf.json 和后续资源提交，不能据此推断当前仍失败或已修复。

### 6.5 SQLite 项目基础与目录安全

- **历史研发内容**：项目初始化、目录结构、SQLite 基础表、初始化测试和 Windows 目录选择器曾作为阶段性研发成果推进。
- **经验**：创建项目时要防止覆盖非空目录；相对路径要做规范化；项目数据库放在 `.audit/project.db`；初始化过程要么完整成功，要么可安全恢复。
- **后续测试**：空目录/非空目录、重复创建、权限拒绝、路径穿越、特殊字符、深层路径、项目重开、项目切换、数据库损坏、迁移中断。
- **状态**：[设计与历史研发记录]；本次 develop 代码树中后端业务文件仍很少，需逐项以源码/测试验证实际完成度。

### 6.6 SQL 运行历史与结果存储

- **历史设计提交**：2026-12-16 提交历史包含 SQL run/result storage 相关设计提交。
- **经验**：脚本当前内容不能代表过去运行时内容；运行记录必须引用不可变脚本版本。结果附件保存原始字节，元数据记录 SHA-256、大小、路径和导入时间。修订运行记录采用追加更正，不静默覆盖。
- **硬边界**：SQL 仅保存、注释/高亮、可选静态语法检查、版本管理、外部运行结果记录和汇总导出；不连接数据库、不执行 SQL、不自动操作浏览器。
- **后续测试**：脚本编辑后旧运行记录仍指向旧版本；附件损坏/重复/路径异常；导出后 manifest 哈希一致。

### 6.7 并行研发分支的经验

- 仓库存在 CI 可靠性、回归夹具、SQL 导出加固等并行分支。
- **经验**：支线必须明确边界，避免同时修改同一文件；共享 schema/API 先定义契约；合并后在最新 develop 上重跑受影响测试。
- **注意**：分支存在不代表成果已合并或测试通过；每次推进前检查分支 head、PR 状态、CI run 和差异。

### 6.8 Windows Tauri 图标资源缺失的 CI 根因与预防

- **现象**：2026-12-17 develop 最新验证 run `50024712090` 中，前端构建和 Rust 格式检查通过，但 Clippy 在编译 Tauri build script 时失败；日志明确指出 `src-tauri/icons/icon.ico` 不存在。cargo check、cargo test 因步骤依赖而跳过，Windows installer job 也未运行。
- **根因**：Tauri Windows 构建所需 ICO 静态资源未进入 develop 分支。该错误不是 Clippy 规则问题，不应通过放宽 lint 或跳过 build script 解决。
- **修复**：从已有研发分支复用项目 ICO blob，将 `src-tauri/icons/icon.ico` 补入 develop，提交 `a935b4c8581cb400bcb52ae1efbb091c743658d4`。
- **预防**：Windows workflow 增加 PowerShell 预检，验证 ICO 文件存在、长度及 ICONDIR 头字段；资源缺失时在明确的 CI 步骤提前失败。
- **回归与状态**：修复后必须重新检查最新 develop Actions 的图标预检、Clippy、cargo check、cargo test；当前仍为 [待验证]，不能将资源提交等同于构建成功。
- **通用经验**：桌面应用的图标、manifest、capability 和打包资源都属于构建输入，应纳入版本控制，并在 CI 中做结构化预检；不要把资源缺失误诊为 Rust 代码质量问题。

### 6.9 Tauri Rust library crate 命名必须与 main.rs 一致
- **现象**：图标资源修复后，Windows Clippy 进入真正的 Rust 编译阶段，报错 `cannot find module or crate audit_project_manager_lib`，定位到 `src-tauri/src/main.rs`。
- **根因**：Cargo package 名 `audit-project-manager` 默认生成的库 crate 名为 `audit_project_manager`；入口却调用 `audit_project_manager_lib::run()`，Cargo.toml 没有显式声明对应的 [lib] 名称。
- **修复**：在 `src-tauri/Cargo.toml` 显式声明 `[lib] name = "audit_project_manager_lib"`，并配置 Tauri 常用的 `staticlib`、`cdylib`、`rlib` crate types。
- **经验**：Tauri 应用的 package 名、lib crate 名和二进制入口引用是三个需要核对的构建契约；修改其中任一项时，必须检查 Cargo.toml、main.rs、build script 和 Windows workflow 的完整编译。
- **验证状态**：[已验证]。Windows Actions run `50205894468` 对应提交 `57322bf7b4223fb2819b1d935ce5e544ea94a616`，图标预检、fmt、Clippy、cargo check、cargo test 全部通过。该基线 Rust 测试套件当时实际包含 0 项测试，因此此结果仅证明 crate 编译与门禁通过，不代表业务测试覆盖完成。

### 6.10 浏览器本地存储必须按不可信输入处理
- **问题**：React 初始化阶段直接对 localStorage 执行 JSON.parse，缓存损坏、字段类型不符或浏览器存储不可用都可能阻断应用启动。
- **做法**：把存储读写集中到独立纯函数模块；对主题使用白名单，对项目数组做完整结构校验，对 active project ID 做引用完整性校验；损坏原文先复制到恢复键，再使用安全默认值；捕获 Storage API 访问异常。
- **测试**：优先使用 Node 内置 `node:test`，无需引入额外测试依赖；测试真实边界和数据结果。
- **限制**：localStorage 仅作为迁移前的原型缓存，不得继续扩展为正式业务数据源；核心项目数据仍需迁移到 Rust/SQLite。
- **状态**：[代码已提交至独立支线，待 PR CI 验证]。

## 7. 优秀开源项目与官方资料的实践采纳

外部资料用于形成方法，不照搬与本项目产品边界冲突的功能。参考链接在 2026-12-17 整理，后续应定期核对版本变化。

### 7.1 Rust

1. [The Rust Programming Language](https://doc.rust-lang.org/book/)：所有权、借用、错误处理、模块、测试和并发基础。
2. [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)：公共 API 命名、类型设计、错误语义、文档和兼容性。
3. [Clippy Lints](https://doc.rust-lang.org/clippy/)：静态发现常见错误、低效写法和可维护性问题。
4. [Rust by Example](https://doc.rust-lang.org/rust-by-example/)：通过短示例理解语言特性。
5. [GitHub Awesome Copilot Rust instructions](https://github.com/github/awesome-copilot/blob/main/instructions/rust.instructions.md)：参考强类型、简化函数、Result 错误处理、可读性和安全优先的编码约束。

**采纳到本项目：** 错误显式传播、窄函数职责、强类型 DTO/领域类型、Clippy 门禁、单元测试先覆盖边界和错误路径。

### 7.2 Tauri 2

1. [Tauri Security](https://v2.tauri.app/security/)：Rust 与 WebView 信任边界、IPC 安全。
2. [Tauri Capabilities](https://v2.tauri.app/security/capabilities/)：按窗口授予最小权限。
3. [Tauri State Management](https://v2.tauri.app/develop/state-management/)：应用状态生命周期和共享状态管理。
4. [Tauri Commands](https://v2.tauri.app/develop/calling-rust/)：命令调用与前后端接口。
5. [Tauri GitHub](https://github.com/tauri-apps/tauri)：跟踪框架版本、issue 和兼容性变化。

**采纳到本项目：** command 层薄、Rust 再校验、能力最小化、状态生命周期明确；不得为省事开放任意文件或 shell 权限。

### 7.3 React / TypeScript / Vite

1. [React Learn](https://react.dev/learn)：组件、状态、Effect 和状态结构。
2. [React Hooks Reference](https://react.dev/reference/react)：Hook 使用语义与依赖约束。
3. [TypeScript Handbook](https://www.typescriptlang.org/docs/handbook/intro.html)：类型缩窄、泛型、联合类型和模块。
4. [Vite Guide](https://vite.dev/guide/)：开发服务器、生产构建和环境配置。
5. [Vitest](https://vitest.dev/guide/)：Vite 生态测试工具；引入前先评估当前测试需求和配置成本。
6. [Testing Library](https://testing-library.com/docs/)：以用户可见行为测试 UI，而不是过度依赖组件内部实现。

**采纳到本项目：** 纯函数优先、组件职责清晰、状态不可变、异步竞态处理、IPC 契约显式、测试关注用户行为。

### 7.4 SQLite

1. [SQLite WAL](https://www.sqlite.org/wal.html)：WAL 的并发、checkpoint、文件生命周期和限制。
2. [SQLite Transactions](https://www.sqlite.org/lang_transaction.html)：事务和锁语义。
3. [SQLite Foreign Keys](https://www.sqlite.org/foreignkeys.html)：外键约束和连接启用要求。
4. [SQLx SQLite](https://docs.rs/sqlx/latest/sqlx/sqlite/)：Rust SQLite 驱动配置、bundled/dynamic linking 差异。
5. [rusqlite](https://docs.rs/rusqlite/latest/rusqlite/)：同步 SQLite API 和事务使用。

**采纳到本项目：** migration 版本化、外键约束、参数化查询、事务原子性、备份时考虑 WAL 文件；SQLx 与 rusqlite 的选择需结合异步架构、打包、目标平台和维护成本实测，不凭偏好决定。

### 7.5 工程质量、测试与 CI

1. [GitHub Actions Documentation](https://docs.github.com/actions)：工作流权限、缓存、矩阵、artifact 和环境。
2. [Microsoft Engineering Fundamentals Checklist](https://github.com/microsoft/code-with-engineering-playbook/blob/main/docs/engineering-fundamentals-checklist.md)：源代码管理、PR、测试、审查和 CI 的工程清单。
3. [NHSDigital Software Engineering Quality Framework](https://github.com/NHSDigital/software-engineering-quality-framework/blob/main/quality-checks.md)：质量检查、依赖/安全、测试、审查和发布检查。
4. [QMahyar/skills Code Review and Quality](https://github.com/QMahyar/skills/blob/main/skills/code-review-and-quality/SKILL.md)：多维审查，关注正确性、可读性、架构、安全和性能。
5. [andrewstellman/quality-playbook](https://github.com/andrewstellman/quality-playbook)：需求驱动测试、避免追逐覆盖率数字。
6. [45ck/software-quality-skills](https://github.com/45ck/software-quality-skills)：可维护性、可靠性、技术债治理思路。

**采纳到本项目：** 先写可复现测试、CI 按阶段给证据、失败定位根因、依赖最小化、PR 小而聚焦；与项目的 `QUALITY_MANAGEMENT.md` 统一执行。

## 8. 推荐开发、测试与排错命令

在仓库根目录执行；命令是否可运行以实际脚本/工具链为准。

```bash
# 前端依赖与生产构建
npm ci
npm run build

# Rust 格式、静态分析、编译与测试
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml

# Windows 桌面包（Windows runner/开发机）
npm run tauri -- build
```

推荐排错顺序：
1. 记录失败命令、完整日志、分支和 commit SHA。
2. 先判断失败属于代码、测试、依赖、runner、权限、配置还是打包环境。
3. 定位第一个根因错误，不从最后一条连锁报错盲目修复。
4. 对缺陷先增加最小复现/回归测试。
5. 做最小修复，避免顺带重写无关模块。
6. 先运行最窄相关测试，再运行完整门禁。
7. 在干净 CI/目标平台复验，记录证据。
8. 不以重跑、屏蔽测试或降低门禁制造绿色结果。

## 9. 文件安全、版本与导出专项经验

- 路径安全必须同时考虑绝对路径、`..`、符号链接、大小写差异、Windows 盘符/UNC、保留设备名和 TOCTOU。
- 归档导入必须限制文件数、单文件大小、总解压大小、压缩比和路径深度；拒绝路径穿越、绝对路径和危险链接。
- 文件类型通过签名/内容检测与扩展名联合判断；检测失败要明确提示，不擅自转换或覆盖源文件。
- SHA-256 用于完整性和去重，不代表真实性或授权。
- 版本快照应不可变；写入前后校验大小和哈希。
- 导出先构造明确 manifest，再按清单写入；每个条目使用规范化相对路径；导出后重新校验哈希。
- 数据库记录与文件写入分属两个系统，必须设计临时状态、补偿删除和崩溃恢复。
- 测试使用合成审计资料，CI 不能上传真实客户数据或项目数据库。

## 10. 性能与简洁性

- 先测量再优化；记录冷启动、项目打开、文件导入、搜索和导出耗时。
- 大文件使用流式读写/哈希，避免一次性载入内存。
- 长时间任务提供进度和取消机制；不要阻塞 UI 主线程。
- SQLite 查询按真实查询计划加索引，避免盲目堆索引。
- React 先定位重复渲染和昂贵计算，再考虑 memoization。
- 优先减少不必要依赖和跨层转换。
- 删除重复逻辑、死代码和无用抽象；不要为追求代码行数制造样板代码。
- 性能优化必须有前后数据和回归测试，不能只凭“感觉更快”。

## 11. 每轮研发经验记录清单

每轮研发结束时检查：
- [ ] 是否出现新的编译/类型/Clippy 错误？
- [ ] 是否出现 CI、依赖、权限或构建问题？
- [ ] 是否出现数据一致性、路径、文件损坏或导入导出问题？
- [ ] 是否出现 UI 状态、异步竞态或应用退出问题？
- [ ] 是否发现重复代码、复杂函数或不必要依赖？
- [ ] 是否增加了能复现缺陷的回归测试？
- [ ] 是否验证 Windows 10 目标环境？
- [ ] 是否需要更新架构、质量规范或本经验文档？

## 12. 持续更新模板

遇到新问题时追加一条记录，保持可检索、可复现：

```markdown
### YYYY-MM-DD：问题标题
- 模块/语言：
- 事实状态：[已实现]/[已配置]/[已设计]/[待验证]
- 环境与 commit：
- 现象与完整错误：
- 复现步骤：
- 根因（有证据）：
- 修复方案与影响范围：
- 回归测试（命令/用例）：
- 测试结果（日志/CI run/平台）：
- 是否存在残余风险：
- 可复用经验：
- 参考链接：
```

**更新要求**
1. 修复后立即更新，不等到项目里程碑。
2. 根因尚未确认时写“待定位”，不能编造解释。
3. 如果原有建议被实践证明不适用，保留历史并注明修订原因。
4. 修改公共接口、schema、构建矩阵或安全边界时同步更新本文相关章节。
5. 每月或每个里程碑检查官方文档和依赖版本是否变化。
6. 所有经验最终回归到代码检查、测试用例、CI 门禁或明确的开发约束；仅有文字提醒而无执行方式的经验要持续改进。

## 13. 相关项目文档

- [项目质量管理规范](QUALITY_MANAGEMENT.md)：质量门禁、Bug 率与工作量规则、PR 和发布要求。
- [架构设计](ARCHITECTURE.md)：模块边界、存储模型和安全约束。
- [开发流程](DEVELOPMENT_PROCESS.md)：分支协作与研发流程。
- [产品规格](PRODUCT_SPEC.md)：功能范围和验收标准。
- [SQL 工作流](SQL_WORKFLOW.md)：SQL 脚本、版本、外部运行记录和导出约束。
- [研发路线图](ROADMAP.md)：阶段目标。

---
**核心原则：** 经验必须来自真实代码、真实失败和可验证的外部实践。保持代码简洁、错误可诊断、测试可复现、数据可恢复；不把计划当成果，不把构建当验收。


## 14. 2026-12-17 源码现状校准（重要）

本次重新核对 `src/App.tsx`、`src/main.tsx`、`src-tauri/src/lib.rs`、`src-tauri/src/main.rs`、`Cargo.toml` 和 `package.json` 后，补充以下事实：

- 当前前端核心只有 `App()`、`createProject(event)` 和三个持久化/主题同步 `useEffect`；详见 `CODE_MAP.md`。
- 当前项目列表、活动项目和主题通过浏览器 `localStorage` 保存；这属于原型持久化，不是 SQLite。
- 当前 Rust `run()` 只启动默认 Tauri Builder；尚未注册项目管理等业务 command。
- 当前 `src-tauri/Cargo.toml` 只有 Tauri 2 运行依赖和 tauri-build 构建依赖，未引入 SQLite 驱动。
- 当前 `package.json` 未配置 lint、前端单测或组件测试脚本。
- SQLite、Repository、领域服务、文件导入/版本快照、SQL 运行记录等均属于目标架构或后续任务，不能标注为已经实现。

后续文档、任务报告和 PR 描述必须遵守“源码可定位才标记已实现”的原则。若架构文档描述了未来能力，应明确写为目标设计。

### 14.1 CI 门禁升级

2026-12-17 更新 `.github/workflows/windows-build.yml`：
- 增加对 develop 的 push 与 pull_request 触发；
- 常规 validate job 执行 npm ci、npm run build、cargo fmt、Clippy、cargo check、cargo test；
- Windows 安装包构建拆分为独立 job，仅在 workflow_dispatch 或 v* tag 时运行，并依赖 validate 成功；
- 打包后检查安装包非空并输出 SHA-256。

状态：[已提交配置，待 GitHub Actions 实际运行验证]。不得仅凭 YAML 提交认定 CI 已通过。前端 lint/测试仍需在引入相应脚本和测试后加入。


## 15. 2026-12-17 CI 依赖安装排错补充

- 新增 PR 门禁后，Actions 在 `Setup Node.js` 阶段失败，后续 npm 和 Rust 检查未执行。
- 仓库根目录文件清单未发现 `package-lock.json`，而 workflow 同时配置 npm cache；这与 setup-node 缓存路径无法解析相符，但本次未取得完整 runner 日志，因此根因按“高度疑似，待下一次 run 验证”记录。
- 临时修正：移除 npm cache，安装步骤改用 `npm install`，避免在没有 lockfile 时调用 `npm ci`。
- 正式做法：生成并提交 package-lock.json，恢复 `npm ci` 和 npm cache；在此之前依赖版本可重复性尚未达到目标。
- 经验：CI 配置不能假设锁文件存在；先核对仓库真实文件树，再配置依赖缓存和确定性安装。


## 16. 2026-12-18 前端存储与项目路径安全补充

### localStorage 防御性读取
- 事实：浏览器存储读取可能因 JSON 损坏、配额/权限或 WebView Storage API 异常而失败。
- 做法：将存储访问集中在小型模块；对主题、项目对象和活动项目引用做白名单/结构校验；损坏数据尽可能复制到独立恢复键后再回退到安全空状态；所有 Storage API 调用都应可失败且不阻断应用启动。
- 验证：PR #10 的 Node 内置测试与 Windows CI run 50206888838 全部通过。
- 边界：此模式只改善 localStorage 原型，不等同于 SQLite 持久化或真实项目注册表。

### Rust 项目打开路径拒绝符号链接
- 事实：Path::is_dir / is_file 会跟随符号链接；仅依赖它们无法拒绝链接形式的项目根目录、元数据目录或数据库文件。
- 做法：对每个安全边界使用 fs::symlink_metadata 检查 file_type().is_symlink()，并验证目录/普通文件类型；项目根目录规范化后再形成数据库路径。测试按平台能力配置，Unix symlink 回归测试不应错误地要求 Windows 创建 POSIX 符号链接。
- 验证状态：PR #1 分支提交 e4e06204eb90c218209a3fe960efa819a1f130e7；对应 Actions run 50212217428 在记录时仍运行中。只有 Unix 与 Windows 对应 job 都通过后，才将此经验标为自动化验证通过。
- 残余风险：路径元数据检查与后续打开之间仍存在文件系统竞态窗口；本次防护不能被描述为抵御所有 TOCTOU 攻击。若未来威胁模型要求强对抗，应评估平台原生 handle-relative open/no-follow 能力。



## 17. 2026-12-18 原子导出文件的 no-clobber 提交

- 风险：先检查 target.exists() 再调用 rename(temp, target) 存在 TOCTOU 窗口。在 Unix 上，rename 可能替换检查后被其他进程创建的目标文件，造成用户文件丢失。
- 改进：临时文件必须与目标位于同一目录/文件系统；写完后 flush/sync；使用 hard_link(temp, target) 作为原子 no-clobber 发布操作，目标已存在时创建链接失败；成功后删除临时目录项。
- 适用：普通文件导出、ZIP 归档等不应覆盖既有目标的场景。
- 注意：硬链接需要目标文件系统支持；应在 Windows NTFS 与目标 Linux 文件系统上做实际 CI/设备验证。若目标文件系统不支持，应明确失败并提供安全替代方案，不能静默退化成可能覆盖目标的 rename。
- 本项目应用：PR #7 的 SQL 汇总 .sql 与完整 .zip 导出路径已采用该模式，等待 CI 验证。
- 额外边界：数据库读取接口应尽可能使用 SQLite read-only flag；并对 .audit 元数据目录和 project.db 做 symlink_metadata 检查，避免普通 is_file() 跟随符号链接。
