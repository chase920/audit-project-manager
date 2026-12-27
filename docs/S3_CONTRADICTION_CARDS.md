# S3 · FR-5.5 矛盾登记卡与出具前清零门禁

## 目标
把散落在 `contradicts` 语义边上的冲突升级为可复核、可签核的矛盾登记卡：记录冲突双方证据及版本、冲突类型、当前状态、结论与责任人，并在相关成果出具前强制清零未决矛盾。

## 数据模型（schema v10）
`project_store.rs` 迁移 10 新增 `contradiction_cards`：

| 字段 | 含义 |
|---|---|
| `id` / `link_id` | 登记卡主键与唯一关联的 `evidence_links.id`（`ON DELETE CASCADE`） |
| `conflict_type` | `金额` / `口径` / `时点` / `主体` 四类受控枚举，默认 `口径` |
| `status` | `待核实` / `已解释` / `已定性` / `已关闭`，与 `evidence_links.status` 双向同步 |
| `conclusion` / `owner` | 处理结论与闭环责任人；闭环状态必填 |
| `resolved_at` | 闭环时间；回退 `待核实` 时清空 |
| `created_at` / `updated_at` | 创建与修订时间 |

迁移 10 对既有 `relation_type = 'contradicts'` 且无卡的边自动生成默认卡（沿用原状态），并支持 v9 → v10 幂等升级。

## 关联成果判定
一张矛盾登记卡通过以下路径关联成果条目：
1. 矛盾边任一端本身为成果；
2. `deliverable_sources` 或 `evidence_links` 中成果来源直接指向矛盾边任一端；
3. `report_drafts` 的标题或正文显式提及冲突对象名称、对象 ID（长度 ≥ 6）或异常编号 `issue_number`。

## 后端命令
- `get_contradiction_cards(projectPath)`：按「未决优先」返回全部登记卡，含冲突双方类型/名称/版本/SHA-256 前 8 位来源与关联成果 ID。
- `upsert_contradiction_card(projectPath, input)`：创建或修订登记卡，同时同步 `evidence_links.status`；校验冲突类型、状态、必填结论/责任人与长度上限。
- `get_deliverable_contradiction_gate(projectPath, deliverableId)`：返回 `canIssue` / `unresolvedCount` / `cards`。
- `update_evidence_link_status` 继续兼容快捷状态标记，并同步登记卡状态与 `resolved_at`。

## 出具前强制清零
`ensure_deliverable_contradictions_resolved` 在以下入口强制校验（不仅依赖前端禁用）：
- `report_templates::review_draft`（`approve = true`）
- `report_export::export_package`
- `deliverable_store::transition_draft`（`to_status = "confirmed"`）

## 前端接线
- 文件地图 → 质检视图 →「未决矛盾」展示矛盾登记卡列表，支持「登记 / 修订」抽屉表单（自定义 listbox 下拉、14px 最小字号、品牌红主按钮）与快捷「标记已解释 / 已定性」。
- 项目成果视图对选中草稿展示未决矛盾警示条，禁用「复核通过」与「导出成果包」，并提供「前往矛盾登记卡」跳转。
- 四项健康度中的「未决矛盾数」统一以登记卡状态为准，闭环后即时下降并恢复证据链完整率。

## 验证
- `cargo test --lib`：覆盖 schema v10 迁移与幂等、v9 存量矛盾边自动补卡、双方证据与版本、结论/责任人必填、状态双向同步、成果门禁与证据链健康度联动。
- `npm run build`、`npm test` 全绿；91 个 Tauri command 全量接线。
