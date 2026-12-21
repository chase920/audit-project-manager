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


## 2026-12-21 更新：项目全文检索与异常证据快照

| 文件 | 符号 | 类型 | 当前职责 |
|---|---|---|---|
| src-tauri/src/search_store.rs | SearchDocument / insert_document | Rust 内部模型/函数 | 规范化索引字段，写入 FTS5 文档并参与来源指纹计算。 |
| src-tauri/src/search_store.rs | rebuild_search_index | Rust 服务 | 在项目 SQLite 事务中重建资料、SQL、日志、异常和成果模板索引，保存索引时间及 SHA-256 来源指纹。 |
| src-tauri/src/search_store.rs | search_project | Rust 服务 | 项目范围 FTS5 短语搜索、BM25 排序、摘要和结果上限。 |
| src-tauri/src/lib.rs | rebuild_search_index / search_project | Tauri IPC | 暴露当前项目索引重建与查询。 |
| src/App.tsx | 项目全文检索工作区 | React UI | 搜索当前项目索引、手动重建并展示命中摘要。 |
| src-tauri/src/anomaly_store.rs | evidence_snapshot / link_anomaly_evidence | Rust 服务 | 建立异常证据关联时捕获源记录快照、版本信息和 SHA-256。 |
| src-tauri/src/project_store.rs | MIGRATIONS v5–v7 | SQLite schema | v5 异常状态历史；v6 不可变证据快照；v7 FTS5 搜索文档。 |

### 当前边界
- 全文检索只索引数据库中已登记的文本字段；DOCX/XLSX/PDF 正文提取尚未实现。
- 新增/更新业务记录后，当前版本需手动重建索引；自动增量更新队列、删除同步、筛选和原件定位仍待实现。
- 搜索仅作用于当前项目数据库，不跨项目，不上传内容；SQL 文本只被索引，不执行。
- 证据快照保留关联时的 JSON 和哈希；这不是源文件数字签名，也不替代原件备份。


## Round 7：成果模板与可复核草稿（首批）

| 文件 | 符号 | 类型 | 当前职责 |
|---|---|---|---|
| src-tauri/src/deliverable_store.rs | create_template / list_templates | Rust 服务 | 登记项目内成果模板，校验格式、字段映射 JSON 和模板大小。 |
| src-tauri/src/deliverable_store.rs | create_draft / get_draft / update_draft | Rust 服务 | 创建和编辑成果草稿，固定模板版本并记录来源快照。 |
| src-tauri/src/deliverable_store.rs | transition_draft | Rust 服务 | 强制 draft→reviewed→confirmed 状态顺序，复核后锁定正文编辑。 |
| src-tauri/src/project_store.rs | MIGRATION v8 | SQLite schema | 新增成果模板、草稿、来源快照和导出记录表。 |
| src-tauri/src/lib.rs | deliverable commands | Tauri IPC | 暴露模板和草稿生命周期命令。 |
| src/App.tsx | 成果模板与草稿工作区 | React UI | 登记模板、创建草稿、关联来源 ID 并进行人工复核。 |

### 当前限制
- 已支持 Markdown 草稿内容、来源快照和复核状态；DOCX/XLSX 真正文件生成、模板版本更新、导出回读校验尚未完成。
- 当前模板版本创建后固定为 v1；来源快照仅支持 asset/log/sql/anomaly 四种类型。
- 模板不会自动推断审计结论；草稿必须由人员编辑和确认。


## Round 8：项目备份与恢复首批实现

| 文件 | 符号 | 类型 | 当前职责 |
|---|---|---|---|
| src-tauri/src/backup_store.rs | BackupManifest / BackupFile | Rust DTO | 记录项目 ID、schema 版本、备份 ID、相对路径、大小和 SHA-256。 |
| src-tauri/src/backup_store.rs | create_backup | Rust 服务 | 使用 SQLite 在线备份 API 创建一致性数据库快照；复制项目文件到临时目录，生成清单并原子发布。 |
| src-tauri/src/backup_store.rs | verify_backup | Rust 服务 | 校验 manifest SHA-256、路径安全、文件数量/大小/哈希、额外文件和数据库项目身份。 |
| src-tauri/src/backup_store.rs | restore_backup | Rust 服务 | 先完整验证备份，再恢复到新临时目录，执行 SQLite integrity_check/foreign_key_check，最后原子重命名。 |
| src-tauri/src/lib.rs | create/verify/restore_project_backup | Tauri IPC | 暴露备份、校验和恢复接口。 |
| src/App.tsx | 项目备份与完整性工作区 | React UI | 创建备份、验证备份并恢复到新目录。 |

### 当前限制
- 备份采用普通目录形式，不是 ZIP 压缩包；不支持覆盖恢复。
- 文件复制期间通过大小/修改时间复核，SQLite 数据库使用在线备份 API；项目非数据库文件仍需要在无并发编辑条件下完成一致性复制。
- 目前没有备份计划调度、加密、云端存储或自动保留策略。
