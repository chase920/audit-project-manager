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


## 2026-12-21 更新：项目持久化与全文检索基础

> 以下条目按 round6/local-fulltext-index 分支源码核对；此前第 1 节的 2026-12-17 结构快照已过期，不应再作为当前代码状态依据。

| 文件 | 符号 | 类型 | 当前职责 |
|---|---|---|---|
| src-tauri/src/project_store.rs | CURRENT_SCHEMA_VERSION / MIGRATIONS | SQLite schema | schema v5 新增项目级 FTS5 search_documents；旧项目通过既有事务迁移升级。 |
| src-tauri/src/search_store.rs | rebuild_search_index | Rust 服务 | 事务性重建当前项目索引，覆盖资料元数据、SQL 当前版本、检查日志、异常事项和成果模板；同步写入 search_index_meta 时间与 SHA-256 来源指纹。 |
| src-tauri/src/search_store.rs | search_project | Rust 服务 | 项目内 FTS5 短语检索，按 BM25 排序并返回安全摘要；查询长度和结果数量有上限。 |
| src-tauri/src/search_store.rs | SearchHit | 序列化 DTO | 返回稳定对象 ID、类型、标题、摘要、相对路径和更新时间。 |
| src-tauri/src/lib.rs | rebuild_search_index / search_project | Tauri commands | 暴露索引重建和项目范围检索 IPC。 |

### 当前全文检索边界（Round 6 第一批）
- 当前支持字段为资料文件名/相对路径/分类/元数据，SQL 标题/方言/分类/当前版本文本，日志标题/分类/标签/正文，异常标题/分类/状态/描述，以及成果模板名称/正文。
- 索引保存在各项目的 .audit/project.db，不跨项目共享，也不上传内容。
- 重建操作使用 SQLite Immediate 事务；旧索引删除和新索引填充在同一事务内提交，失败时回滚。
- 查询最大 256 字符，默认 50 条，硬上限 100 条；空白查询返回空结果。
- 尚未实现 DOCX/XLSX/PDF 正文提取、自动增量更新/删除钩子、日期/类型/标签筛选、全局搜索 UI、取消与大型项目性能验收。未索引文件的原因提示仍是待完成要求。
- 本模块只存储和检索 SQL 文本，不执行 SQL、不连接数据库、不保存凭据。
- 当前 PR #68 是第一批后端实现；在对应 Windows Actions 全部成功并完成集成前，状态为 VERIFY。
