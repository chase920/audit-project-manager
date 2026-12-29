# S3 日志条目提升与知识库变更日志（schema v11）

## 目标与范围

对应 PRD v1.2 的 **FR-3.6 日志条目提升** 与 **FR-3.7 知识库变更日志**：

- 将已保存的结构化检查日志一键提升为「异常」「问题卡片」或「稳定知识页」，沉淀为可追溯的稳定对象，而不是停留在日记式文本。
- 将知识结构的演进从业务检查日志中分离，形成独立、append-only 的知识库变更日志（对应 `00_知识库/log.md`），可与业务对象互链。

## 数据模型（schema v11）

在 schema v10（`contradiction_cards`）基础上新增：

```sql
CREATE TABLE IF NOT EXISTS compiled_pages (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('问题卡片', '稳定知识页')),
    title TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    body_markdown TEXT NOT NULL DEFAULT '',
    source_log_id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT '待核实'
        CHECK(status IN ('待核实', '已确认', '已归档')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS knowledge_change_log (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    event_type TEXT NOT NULL CHECK(event_type IN
        ('资料导入', '资料删除', '分类变更', '版本跳跃', '链接增删',
         '矛盾状态变更', '日志提升', '异常状态变更')),
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    summary TEXT NOT NULL,
    actor TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);
```

`knowledge_change_log` 由两条 SQLite 触发器强制 append-only：任何 `UPDATE` / `DELETE` 直接 `RAISE(ABORT)`。编译页本身可修订，修订行为以新变更记录追加留痕。

## 日志提升（FR-3.6）

入口：检查日志页面 →「日志条目提升」面板。

- **异常**：按现有 `APM-{:03}` 规则分配编号，写入 `anomalies`（`category = '日志提升'`、`status = '待核实'`）与 `anomaly_status_history`，摘要为空时取日志正文前 2000 字符作为描述。
- **问题卡片 / 稳定知识页**：写入 `compiled_pages`，`body_markdown` 继承来源日志正文，`source_log_id` 指向来源检查日志。
- 统一在单个 `TransactionBehavior::Immediate` 事务中写入两条受控语义边：
  1. `log → 目标对象` 的 `derive` 派生边；
  2. `目标对象 → log` 的 `reference` 反向互指边。
- 追加一条 `日志提升` 变更记录，含操作人与理由，返回 `changeSeq`。
- 防重复：同一日志、同一目标类别、同一标题已存在 `derive` 边时拒绝重复提升。

## 知识库变更日志（FR-3.7）

入口：知识库页面 →「知识变更日志」与「编译知识页」。

- 按事件类型筛选、按 `seq` 倒序查看（最多 200 条），显示摘要、实体、操作人、理由与时间。
- 「导出 log.md」生成完整 Markdown 时间线（最多 1000 条，按 `seq` 正序），提供复制按钮，可保存为项目内 `00_知识库/log.md`。
- 编译知识页支持修订标题、摘要、正文、状态（待核实/已确认/已归档），每次修订追加一条 `分类变更` 记录并留操作人与理由。

已接入的事件来源：

| 事件类型 | 触发点 | 当前状态 |
|---|---|---|
| 日志提升 | `promote_log_entry` | 已接入 |
| 链接增删 | `save_audit_log` | 已接入 |
| 矛盾状态变更 | `upsert_contradiction_card` | 已接入 |
| 分类变更 | `update_compiled_page` | 已接入 |
| 资料导入 / 资料删除 / 分类变更（资料）/ 版本跳跃 / 异常状态变更 | 对应业务写入点 | 待后续增量接入 |

旧库尚无 v11 表时，`append_change` 做表存在性守卫并安全跳过，不阻塞既有业务。

## 新增 Tauri command（6 个，合计 97 个）

| Command | 输入 | 输出 |
|---|---|---|
| `promote_log_entry` | `projectPath`, `PromoteLogInput` | `PromoteResult` |
| `list_compiled_pages` | `projectPath`, `kind` | `CompiledPage[]` |
| `get_compiled_page` | `projectPath`, `pageId` | `CompiledPage` |
| `update_compiled_page` | `projectPath`, `pageId`, `CompiledPageUpdate` | `CompiledPage` |
| `list_knowledge_changes` | `projectPath`, `eventType`, `limit` | `KnowledgeChange[]` |
| `export_knowledge_change_log_markdown` | `projectPath` | `string` |

## 验证口径

- `cargo fmt --all -- --check` PASS
- `cargo clippy --all-targets -- -D warnings` PASS
- `cargo test --lib` 413 passed / 0 failed（含 `knowledge_store::tests` 5 项：双向提升链接、异常编号分配、append-only 触发器、重复提升拒绝、编译页状态修订）
- `npm run build` PASS；`npm test` 26 passed / 0 failed
- `generate_handler![]` 注册 command 97/97
