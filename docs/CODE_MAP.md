# 代码地图与函数索引（CODE MAP）

> 核对日期：2026-12-17；基线：develop / 5562d7c（本文件创建前）。
> 本文只登记当前仓库可定位的文件、组件、函数和配置。规划中的模块另列，不冒充已实现。

## 1. 当前真实代码结构

```text
.
├── index.html
├── package.json
├── vite.config.ts
├── tsconfig*.json
├── src/
│   ├── main.tsx
│   ├── App.tsx
│   └── styles.css
├── src-tauri/
│   ├── Cargo.toml
│   ├── build.rs
│   ├── tauri.conf.json
│   └── src/
│       ├── main.rs
│       └── lib.rs
├── .github/workflows/
│   └── windows-build.yml
└── docs/
    ├── ARCHITECTURE.md
    ├── DEVELOPMENT_PROCESS.md
    ├── DEVELOPMENT_EXPERIENCE.md
    ├── QUALITY_MANAGEMENT.md
    ├── SQL_WORKFLOW.md
    ├── PRODUCT_SPEC.md
    └── ROADMAP.md
```

实际文件结构可能随迭代变化；以 GitHub 当前分支文件树为准。

## 2. 已实现组件与函数索引

| 文件 | 符号 | 类型 | 当前职责 |
|---|---|---|---|
| `src/main.tsx` | `ReactDOM.createRoot(...).render(...)` | 前端入口 | 获取 root 节点，挂载 React StrictMode 与 App |
| `src/App.tsx` | `App()` | React 组件 | 当前工作台原型、项目列表和主题状态；存储通过 persistence 模块安全读写 |\n| `src/lib/persistence.js` | `getStorage()`、`loadTheme()`、`loadProjects()`、`loadActiveProjectId()` | 存储边界函数 | 安全读取、schema 校验、损坏数据隔离和 Storage API 异常保护 |
| `src/App.tsx` | `createProject(event)` | 事件处理函数 | 校验名称非空，生成 UUID，更新前端项目状态 |
| `src/App.tsx` | 第一个 `useEffect` | React Effect | 同步主题到 document dataset 与 localStorage |
| `src/App.tsx` | 第二个 `useEffect` | React Effect | 将项目数组序列化到 localStorage |
| `src/App.tsx` | 第三个 `useEffect` | React Effect | 同步当前项目 ID 到 localStorage |
| `src-tauri/src/main.rs` | `main()` | Rust 入口 | 调用 Tauri 库的 run |
| `src-tauri/src/lib.rs` | `run()` | Rust 入口 | 创建默认 Tauri Builder 并运行应用 |
| `src-tauri/build.rs` | `main()` | 构建脚本 | 调用 tauri_build::build |
| `.github/workflows/windows-build.yml` | build jobs/steps | CI 配置 | 前端构建、Rust 检查/测试、Windows 打包与产物上传（以当前工作流为准） |

### App 组件的当前状态

- `Theme`：`"light" | "dark" | "graphite"` 联合类型。
- `Project`：当前仅有 `id`、`name`、`updated` 三个字段。
- 状态：`theme`、`projects`、`activeId`、`showCreate`、`projectName`、`query`。
- localStorage 键：`apm-theme`、`apm-projects`、`apm-active-project`。
- 项目创建目前仅生成前端状态和浏览器本地存储记录；**尚未创建真实项目目录、SQLite 数据库或后端项目实体**。
- 搜索目前只对前端项目名称列表过滤；不是全局资料检索。
- 资料文件、疑点和检查日志数字目前是占位显示，不代表已接入业务数据。

## 3. 技术与依赖事实

### 当前配置可证实

- React 18、React DOM 18、TypeScript 5.7、Vite 6。
- lucide-react 图标库。
- Tauri 2 Rust 桌面壳与 Tauri CLI 2。
- Rust edition 2021；`src-tauri/Cargo.toml` 声明 package `audit-project-manager`，库 crate 显式命名为 `audit_project_manager_lib`，crate types 为 staticlib/cdylib/rlib；运行依赖仅声明 Tauri 2，构建依赖为 tauri-build 2。
- npm scripts 当前有 `dev`、`build`、`test`、`preview`、`tauri`；`test` 使用 Node 内置测试运行器。
- 当前仓库根目录尚无 `package-lock.json`；CI 暂时使用 `npm install`，需尽快生成并提交锁文件，再恢复 `npm ci` 和 npm cache。

### 尚未作为当前依赖/实现确认

- SQLite 驱动、数据库连接池、migration 框架。
- Rust 领域服务、Repository、Tauri commands。
- 文件导入、版本快照、全文检索、SQL 版本和结果附件业务服务。
- 前端路由、状态管理库、组件测试框架、Lint 脚本。
- CodeMirror、PDF.js、Excel/Office/OFD 解析依赖。

架构文档列出的技术属于设计候选/规划，除非 package.json、Cargo.toml 和源代码中已经出现，不得写成当前已集成。

## 4. 新模块的推荐登记方式

新增模块后，在本文件补充：

1. 文件路径和模块职责。
2. 对外公开的 struct/enum/type/interface。
3. 核心函数：签名、输入输出、错误语义、调用者。
4. Tauri command：命令名、前端调用位置、权限 capability。
5. 数据表和 migration 版本（如适用）。
6. 关键测试文件及执行命令。
7. 当前实现状态和未覆盖边界。

函数索引只列稳定、重要的接口，不需要登记每个 JSX 回调、私有临时变量或生成代码。函数重命名/删除时同步更新。

## 5. 新开发者建议阅读顺序

1. `README.md`（如存在）：项目入口。
2. `docs/DEVELOPER_GUIDE.md`：上手路径。
3. `docs/PRODUCT_SPEC.md`：产品范围和禁止事项。
4. `docs/ARCHITECTURE.md`：目标架构与模块边界。
5. 本文：当前源码地图。
6. `docs/DEVELOPMENT_EXPERIENCE.md`：技术与故障经验。
7. `docs/KNOWN_ISSUES.md`：已知问题和验证状态。
8. `docs/DEVELOPMENT_HISTORY.md`：迭代时间线。
9. `docs/QUALITY_MANAGEMENT.md`：必须执行的质量门禁。


## 2026-12-21：Round 3/5/6/7/8 当前实现地图

| 文件 | 符号 | 职责 |
|---|---|---|
| src-tauri/src/sql_store.rs | compare_sql_script_versions / restore_sql_script_version / export_sql_script_bundle | SQL 版本差异、恢复为新版本、版本与人工运行记录归档。 |
| src-tauri/src/anomaly_store.rs | transition_anomaly_status / link_anomaly_evidence / get_anomaly_dashboard | 异常状态机、来源快照/哈希、项目级统计。 |
| src-tauri/src/search_store.rs | rebuild_search_index / search_project | schema v6 FTS5 项目全文索引。 |
| src-tauri/src/deliverable_store.rs | save_template / create_draft / transition_draft | schema v7 成果模板、来源追溯草稿和人工复核。 |
| src-tauri/src/backup_store.rs | backup_project / verify_backup / restore_project | SQLite 一致性快照、文件 SHA-256 manifest、预检和安全恢复。 |
| src/App.tsx | SQL、异常、全文搜索、成果、备份工作台 | 当前 UI 入口。 |

### schema 版本统一
- v4 日志分类/标签；v5 异常事项和证据快照；v6 FTS5；v7 成果模板/草稿/来源/复核历史。
- Round 8 复用既有 backup_records，不增加 schema 版本。

### 当前未完成边界
- Round 3 运行结果附件和高级筛选统计；Round 5 所有删除接口的统一证据保护、文件地图；Round 6 Office/PDF 正文提取、增量索引、筛选、取消和性能验收；Round 7 DOCX/XLSX 渲染；Round 8 ZIP 包、原生目录选择器、中断/磁盘不足/并发故障演练。


### 质量测试计数（2026-12-21）
- Round 2 asset_store：34 tests；Round 3 sql_store：43 tests；Round 5 anomaly_store：34 tests。
- Round 6 search_store：30 tests；Round 7 deliverable_store：34 tests；Round 8 backup_store：32 tests。
- 计数为源码测试函数数，最终是否通过以最新 Windows Actions 为准。

### Round 7 模板版本补充
- deliverable_template_versions 保存不可变模板版本；草稿创建时固定 template_version，导出 manifest 读取对应历史版本内容。
- 空白草稿正文以固定版本模板内容初始化；编辑后重置复核状态。


### 当前模块与验收状态（2026-12-21）
- Round 5 anomaly_store：异常状态、历史、证据快照/哈希和仪表盘接口；34个Rust测试函数。
- Round 6 search_store：SQLite FTS5本地全文索引、重建/删除同步与搜索；30个Rust测试函数。
- Round 7 deliverable_store：模板不可变版本、草稿固定模板版本、来源快照/哈希、人工复核和manifest；36个Rust测试函数。
- Round 8 backup_store：SQLite项目快照、manifest SHA-256、包完整性验证和恢复预检；32个Rust测试函数。
- PR #88 为集成候选，最新 backup_store rustfmt 修复提交 049013d 尚待 CI 复验；不可将此前 fmt 失败的 Actions run 记作通过。
- Round 9/10 准备分别见 GitHub issues #103/#104；本阶段仅完成任务拆解，不宣称开发已开始或验收完成。
