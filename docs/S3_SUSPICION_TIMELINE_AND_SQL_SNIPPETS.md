# S3 · 疑点升级、对象时间轴与 SQL 片段复用（schema v13）

> 基线：`develop @ 316be9f`（PR #126，schema v12，100 个 Tauri command）。
> 本文件记录 PRD v1.2 §4.0 中 S3 阶段剩余三项 P0 能力的落地口径与验证方式。

## 1. 范围与优先级依据

| PRD 条目 | 能力 | 落地前状态 | 本轮交付 |
|---|---|---|---|
| FR-4.3 | 疑点→异常转化 | 「疑点」仅以 SQL 人工运行记录间接承载，无独立对象与 `derive` 升级链 | `suspicion_items` 表 + `suspicion_store.rs` + 一键升级为异常 |
| FR-3.4 | 时间轴回溯 | 仅按对象分表查询，无跨对象时间线 | `timeline_store.rs` + 对象时间轴面板 |
| FR-2.2 | 脚本库片段复用 | 语法高亮与离线格式化已完成，片段复用缺失 | `sql_snippets` 表 + `snippet_store.rs` + 一键插入 |

按 PRD §2.1 北极星指标「证据链完整率」，本轮补齐 **SQL 运行 → 疑点 → 异常 → 成果** 链路上缺失的疑点对象化与自动派生边，使成果条目可沿 `derive` 边完整回溯到来源 SQL 精确版本。

## 2. schema v13 增量迁移

`CURRENT_SCHEMA_VERSION` 由 12 提升至 13，采用纯新增表与索引（expand，向后兼容）：

```sql
CREATE TABLE IF NOT EXISTS suspicion_items (
    id TEXT PRIMARY KEY NOT NULL,
    suspicion_no TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    source_run_id TEXT NOT NULL DEFAULT '',
    source_script_id TEXT NOT NULL DEFAULT '',
    source_version_id TEXT NOT NULL DEFAULT '',
    source_version_no INTEGER NOT NULL DEFAULT 0,
    source_sha256 TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '待核实'
        CHECK(status IN ('待核实', '已转异常', '已排除')),
    raised_by TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sql_snippets (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL UNIQUE,
    dialect TEXT NOT NULL DEFAULT '标准 SQL',
    category TEXT NOT NULL DEFAULT '通用',
    body TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
```

`health_store::exists` 增加 `suspicion` 与 `sql_run` 分支，健康度计算与断链检查覆盖新增语义边目标。

## 3. FR-4.3 疑点数据对象化与升级

`src-tauri/src/suspicion_store.rs`：

- `create_suspicion_item`：来源 SQL 人工运行记录非空时，从 `sql_run_records` JOIN `sql_script_versions` 读取 `script_id`、`script_version_id`、`version_no`、`content_sha256` 并固化到疑点记录；分配 `SUS-{:03}` 编号；单个 `Immediate` 事务内建立 `sql_run → suspicion` 的 `derive` 边（携带版本与哈希）与 `suspicion → sql_run` 的 `reference` 反向边；追加 `链接增删` 变更日志；同运行记录同标题拒绝重复登记。
- `promote_suspicion_to_anomaly`：仅允许「待核实」状态；单个 `Immediate` 事务内分配 `APM-{:03}` 编号、写入 `anomalies` 与 `anomaly_status_history`、建立 `suspicion → anomaly` 的 `derive` 边与 `anomaly → suspicion` 的 `reference` 反向边、将疑点状态置为「已转异常」、追加 `异常状态变更` 变更日志；防止重复升级。
- `list_suspicion_items`：支持按状态筛选，并实时带出已关联的 `anomalyId`。

前端 `src/workbenches/SuspicionWorkbench.tsx` 接入「异常与证据」视图，支持选择来源脚本与人工运行记录、登记疑点、一键升级为异常并展示回执（APM 编号、双向链接 ID、变更日志序号）。

## 4. FR-3.4 对象时间轴回溯

`src-tauri/src/timeline_store.rs` 的 `get_object_timeline`：

- 支持 9 类对象：`script`、`sql_run`、`suspicion`、`anomaly`、`log`、`asset`、`deliverable`、`compiled`、`summary`；
- 相关对象集合按「外键派生（脚本 → 运行记录 → 疑点）+ 证据语义边双向两跳扩展」构建，保证以脚本为中心也能聚合疑点与异常状态流转；
- 聚合 `knowledge_change_log`、`sql_run_records`、`suspicion_items`、`anomaly_status_history`、`audit_logs` 与 `evidence_links`，按时间倒序输出，最多 500 条，所有表访问带 `table_exists` 守卫；
- 前端 `src/workbenches/ObjectTimelineWorkbench.tsx` 作为「知识」视图独立分区，提供对象类型与快捷选择、事件时间线回放。

## 5. FR-2.2 SQL 片段复用

`src-tauri/src/snippet_store.rs` 提供 `save_sql_snippet`（按标题 upsert）、`list_sql_snippets`（分类筛选）、`delete_sql_snippet`；片段库随项目数据库持久化，不引入外部依赖。前端 `src/workbenches/SqlSnippetWorkbench.tsx` 接入「SQL 工作台」，支持载入当前脚本正文、保存片段、一键追加到编辑器与删除。

## 6. Tauri command 清单（100 → 107）

| 命令 | 用途 |
|---|---|
| `create_suspicion_item` | 登记疑点并绑定来源 SQL 版本与哈希 |
| `list_suspicion_items` | 按状态筛选疑点列表 |
| `promote_suspicion_to_anomaly` | 疑点一键升级为异常并建双向链接 |
| `get_object_timeline` | 按对象聚合时间轴事件 |
| `save_sql_snippet` | 保存或更新 SQL 片段 |
| `list_sql_snippets` | 按分类筛选 SQL 片段 |
| `delete_sql_snippet` | 删除 SQL 片段 |

命令定义与 `generate_handler![]` 注册均为 **107 / 107**，无遗漏、无多余。

## 7. 验证口径与已知限制

- Rust：`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --lib`；新增 5 项单元测试覆盖疑点版本绑定/重复防护、疑点升级双向链接与防重复、时间轴跨对象聚合、片段 CRUD 与输入校验。
- 前端：`npm run build`（`tsc -b && vite build`）、`npm test`。
- 边界：疑点升级由人工触发，不做自动定性；SQL 片段仅存储文本，不连接数据库或执行 SQL；时间轴单对象最多返回 500 条事件，按时间倒序截断。
