# S2 交接能力：侧车元数据导出与只读离线证据包

> 对应 PRD v1.2：Q6 / Q7 / Q10 / FR-6.2 / FR-6.4 / FR-6.5 / §3.4
> 基线：`develop @ 753b387`（PR #123，schema v9 / 87 command）

## 1. 边界与架构决策

- `.audit/project.db` 仍是唯一权威主库；侧车是**单向导出视图**，不改写原始资料，也不反向写回数据库。
- 只读离线证据包面向复核人 / 质控，按 PRD §4.8 与 Q10 强制标注「**不加密、需现场管控**」，作为二维码光学分享（FR-8.x，本期冻结）的前置替代方案。
- 输出目录必须在项目目录之外、父目录存在、不得以符号链接形式指向他处，且目标不得已存在，避免覆盖项目资料。

## 2. 侧车元数据导出

新增 command：`export_sidecar_metadata(projectPath) -> SidecarExportResult`

- 输出位置：`<项目>/00_知识库/sidecars/`。
- 为每类对象（资料 / SQL / 日志 / 异常 / 成果）生成 `<type>__<id>.meta.md`，含：
  - front matter：`id / type / label / version / sha256 / updated_at / status`
  - 出链表：语义、目标类型、目标 ID、绑定版本、绑定 SHA-256 前 8 位、状态
  - 反向链接表：语义、来源类型、来源 ID、绑定版本、状态
- 生成 `INDEX.md` 汇总对象数、链接数、生成时间与免责声明。
- 链接集合同时包含 `evidence_links`（含 v9 七类受控语义与版本绑定字段）与 `deliverable_sources` 成果来源快照。

## 3. 只读离线证据包

新增 command：`export_evidence_pack(projectPath, deliverableId, outputDir) -> EvidencePackResult`

以选定成果条目为根，沿无向语义边做广度优先遍历（深度上限 6、节点上限 120），收集上下游证据链并输出：

| 文件 | 内容 |
|---|---|
| `00_封面与声明.md` | 项目名、成果条目、生成时间、主库 SHA-256、不加密声明与校验步骤 |
| `01_证据链总览.md` | 节点表（类型/标识/版本/SHA-256 前 8 位/状态/副本路径）+ 语义链接表（含绑定版本与矛盾状态） |
| `02_签核清单.md` | 逐条签核表，留空复核结论、复核人、日期与备注 |
| `sources/` | 只读证据副本与逐文件 `.sha256`；原件缺失或 SHA-256 不一致时写入警告而不伪造副本 |
| `manifest.json` | 机器可读完整清单，含节点、边、警告与项目主库指纹 |
| `SHA256SUMS.txt` | 所有生成文件与证据副本的 SHA-256，可用 `sha256sum -c` 校验 |

前端入口：
- 「项目成果」选中草稿 → **导出只读证据包（含证据链与 SHA256SUMS）**（任意状态可导出，便于复核交接）
- 「知识库与备份 / 侧车与交接」→ **导出侧车元数据**

## 4. 验证结果

```text
cargo fmt --all -- --check               PASS
cargo clippy --all-targets -- -D warnings  PASS
cargo test --no-fail-fast                406 passed; 0 failed
npm run build                            PASS
npm test                                 26 passed; 0 failed
command 接线                             87 commands, 87 wired, 0 unwired
```

新增 3 项 Rust 单测覆盖：侧车不改写原件、证据链收集与 SHA256SUMS 校验、拒绝项目内或已存在的输出目录。

## 5. 后续

- 编译页独立实体表落地后，纳入侧车与证据链节点集合。
- 只读 PDF 证据包排版、矛盾登记卡表单与图谱 N 度展开仍属后续阶段。
