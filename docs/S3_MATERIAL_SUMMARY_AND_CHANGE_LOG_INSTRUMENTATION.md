# S3 · 资料摘要页与知识库变更日志埋点收口（schema v12）

## 1. 范围与边界

按 PRD v1.2 完成 **FR-1.7 资料摘要页**，并补齐 **FR-3.7 知识库变更日志** 的剩余业务写入点。

**严格边界（PRD v1.1 补充）**：
- 资料摘要页**仅做事实提取与结构化，不下审计结论**；不做 AI 自动定性、不自动写报告。
- 新建摘要页状态固定为「待人工确认」，界面标注「AI 生成 · 待人工确认」，必须经人工确认（或驳回）并记录确认人与理由。
- 摘要页与原件双向互链，来源指纹直接读取 `assets.sha256`，保证与只读原件一致。

## 2. schema v12

迁移 12 新增 `material_summaries`：

| 字段 | 说明 |
|---|---|
| `id` | 摘要页标识 |
| `asset_id` | 来源资料 ID |
| `title` | 摘要页标题（1–120 字符，同资料下唯一） |
| `source_sha256` | 来源指纹（64 位十六进制，取自 `assets.sha256`） |
| `source_path` | 原件相对路径 |
| `document_type` | `合同` / `报表` / `事实确认书` / `其他` |
| `key_fields_json` | 关键字段数组 `[{label, value, pageRef}]` |
| `entities_json` | 涉及主体数组 |
| `period` / `amount` | 涉及期间 / 金额 |
| `page_refs_json` | 原文页码定位数组 |
| `body_markdown` | 事实摘要正文（仅事实与页码定位） |
| `status` | `待人工确认` / `已确认` / `已驳回` |
| `confirmed_by` / `confirmed_at` | 人工确认留痕 |
| `created_at` / `updated_at` | 时间戳 |

索引：`idx_material_summaries_asset(asset_id, status)`。

## 3. 双向证据链

`create_material_summary` 在单个 `Immediate` 事务内完成：
1. 校验来源资料存在且未删除、同资料无同名摘要页；
2. 写入 `material_summaries`（`status = '待人工确认'`）；
3. `asset → summary` 建立 `derive` 派生边；
4. `summary → asset` 建立 `reference` 反向互指边；
5. 追加 `链接增删` 知识库变更记录（含操作人与理由）。

`health_store::exists` 已增加 `summary` / `material_summary` 分支，支持证据健康检查与链接目标校验。

## 4. 新增 Tauri command（合计 100/100）

| Command | 职责 |
|---|---|
| `create_material_summary` | 创建事实摘要页、双向链接与变更记录 |
| `list_material_summaries` | 按资料（或全部）列出摘要页 |
| `confirm_material_summary` | 人工确认 / 驳回（仅「待人工确认」状态可执行，禁止重复确认） |

前端接入：`src/app/AppContext.tsx` 提供 `createMaterialSummary`、`listMaterialSummaries`、`confirmMaterialSummary`；`src/views/MaterialsView.tsx` 新增「资料摘要页（FR-1.7）」面板，支持关键字段逐行录入（`字段名: 值 @ 页码`）、主体/期间/金额/页码定位与人工确认门禁。

## 5. FR-3.7 变更日志埋点矩阵

`knowledge_change_log` 为 append-only（SQLite 触发器禁止 `UPDATE` / `DELETE`），8 类受控事件接入状态：

| 事件类型 | 业务写入点 | 状态 |
|---|---|---|
| 资料导入 | `asset_store::import_asset` | 已接入 |
| 资料删除 | 受控类型预留 | 待资料删除能力上线后接入 |
| 分类变更 | `asset_store::update_asset_metadata`（分类变化时）、`knowledge_store::update_compiled_page`、`summary_store::confirm_material_summary` | 已接入 |
| 版本跳跃 | `sql_store::create_sql_script_version` | 已接入 |
| 链接增删 | `audit_log_store::save_audit_log`、`summary_store::create_material_summary` | 已接入 |
| 矛盾状态变更 | `health_store::upsert_contradiction_card` | 已接入 |
| 日志提升 | `knowledge_store::promote_log_entry` | 已接入 |
| 异常状态变更 | `anomaly_store::transition_anomaly_status` | 已接入 |

所有写入统一经 `knowledge_store::append_change` 校验事件类型、摘要与操作人/理由长度；对旧库缺少 v11 表时安全跳过。

## 6. 验证口径

- `cargo fmt --all -- --check` PASS
- `cargo clippy --all-targets -- -D warnings` PASS
- `cargo test --lib` **415 passed / 0 failed**（含 `summary_store::tests` 2 项新增）
- `npm run build` PASS
- `npm test` **26 passed / 0 failed**
- `generate_handler![]` 注册 **100 / 100**，无遗漏、无多余

Windows 兼容修复：测试中显式 `drop(connection)` 释放 SQLite 句柄，并统一使用 `test_support::remove_dir_all_retry` 清理测试目录，避免 Windows `os error 32` 文件占用。

## 7. 已知限制

1. 「资料删除」受控事件类型已预留，但当前应用尚未提供资料删除命令，故无业务写入点。
2. `export_knowledge_change_log_markdown` 返回 Markdown 文本供界面复制保存为 `00_知识库/log.md`，尚未自动写入项目目录。
3. 资料摘要页为事实结构化录入与人工确认门禁，不包含自动抽取或 AI 生成能力；自动抽取属于后续评估项，须遵守「不下审计结论」边界。
