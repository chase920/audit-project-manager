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


## 2026-12-21：Round 6 全文检索（基于当前 Round 5 集成基线）

- `src-tauri/src/search_store.rs`：项目本地 FTS5 索引、重建、来源指纹和 BM25 检索。
- `src-tauri/src/lib.rs`：`rebuild_search_index` / `search_project` Tauri IPC。
- `src/App.tsx`：当前项目全文检索面板、手动重建和命中摘要。
- schema v7：在异常事项 v5/v6 迁移之后创建 FTS5 虚拟表。
- 当前覆盖资料元数据、SQL 当前版本、检查日志、异常事项、成果模板；文档正文提取和增量索引仍待实现。


## Round 7：成果模板与可复核草稿（当前集成基线）

- schema v8：deliverable_templates、deliverable_drafts、deliverable_sources、deliverable_exports。
- `deliverable_store.rs`：模板登记、来源快照、草稿创建/读取/编辑和人工复核状态机。
- `lib.rs`：6 个成果模板/草稿 Tauri IPC。
- `App.tsx`：模板创建、来源 ID 关联、草稿正文编辑、提交复核/确认工作区。
- 当前 30 个 Rust 测试；DOCX/XLSX 实际文件生成、模板版本更新、导出原子发布与回读校验仍未实现。


## Round 8：项目备份、验证与恢复（当前集成基线）

- `src-tauri/src/backup_store.rs`：SQLite 在线备份、目录型 manifest、SHA-256 文件校验、完整性验证、恢复到新目录和原子发布。
- `src-tauri/Cargo.toml`：启用 rusqlite backup feature。
- `src-tauri/src/lib.rs`：create_project_backup、verify_project_backup、restore_project_backup IPC。
- `src/App.tsx`：项目备份/验证/恢复工作区。
- 当前 30 个 Rust 测试；不支持覆盖恢复、ZIP、加密、定时备份或云同步。
