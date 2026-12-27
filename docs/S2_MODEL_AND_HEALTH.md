# S2：v9 链接版本绑定、中文正式分词与证据链健康度

> 基线：`develop @ cb25f7bb`（UI v1.4，schema v8 / 81 command）
> 目标提交分支：`feedback-a`（含 A 组用户反馈修复 + 本 S2 数据地基）
> 对应 PRD v1.2 §2.1 / §2.2 / §3.2 / FR-1.3 / FR-5.3 / FR-5.6

## 1. schema v9 增量迁移

`src-tauri/src/project_store.rs` 将 `CURRENT_SCHEMA_VERSION` 升至 9，迁移 9 仅做增量补齐：

- `evidence_links` 新增：
  - `target_version_no INTEGER NOT NULL DEFAULT 0`
  - `target_sha256 TEXT NOT NULL DEFAULT ''`
  - `status TEXT NOT NULL DEFAULT '待核实' CHECK(status IN ('待核实','已解释','已定性','已关闭'))`
- 历史非七类 `relation_type` 归一化为 `reference`；受控语义由 `health_store::SEMANTIC_RELATION_TYPES` 与 `link_anomaly_evidence` 写入校验共同保证：`reference / embed / derive / evidence / contradicts / supports / supersedes`。
- 新增索引 `idx_evidence_links_target_version`、`idx_evidence_links_status`。
- 重建 `search_documents` FTS5 表，增加 `title_tokens / body_tokens / tags_tokens` 三列并清空索引指纹以触发自动重建。

## 2. 中文正式分词（关闭 APM-020 检索口径冲突）

`src-tauri/src/search_store.rs`：

- `cjk_pretokenize` 把连续汉字展开为 1/2/3-gram，保留英文数字原词与空白分隔；写入 FTS5 tokens 列，原列保留原文用于展示与高亮。
- `fts_match_expression` 将查询切成 bigram（单字查询用 unigram）与英文词，以 `AND` 连接。
- `search_project` 统一执行 `search_documents MATCH '(title_tokens : (...) OR body_tokens : (...) OR tags_tokens : (...))'`，按 `bm25` 排序并用 `cjk_snippet` 生成 `⟦ ⟧` 高亮片段；**不再使用字面 `LIKE` 兜底**。

## 3. 四项健康度确定性计算

新增 `src-tauri/src/health_store.rs`：

| 指标 | 计算口径 |
|---|---|
| 证据链完整率 | 满足 PRD §2.1 四条判定的成果条目占比；无成果时为 100.0% |
| 版本漂移数 | 已绑定 `target_version_no` + `target_sha256` 的链接，与目标最新版本不一致的数量 |
| 断链 / 孤立资料数 | 目标不存在/已删除的链接数 + 无任何入链与出链的资料数 |
| 未决矛盾数 | `contradicts` 边中 `status` 非 `已解释 / 已定性 / 已关闭` 的数量 |

`deliverable_sources` 作为 v8 起成果来源快照，纳入统一链接集合计算，避免旧项目健康度全为零。每条 `HealthIssue` 带 `linkId / targetVersionNo / targetSha256 / currentVersionNo / currentSha256`，支持一键闭环。

新增 3 个 Tauri command（注册总数 81 → 84）：
- `get_project_health`
- `update_evidence_link_status`
- `bind_evidence_link_version`

## 4. 前端接线与界面

- `src/views/OverviewView.tsx`：驾驶舱常驻四项健康度卡，点击直达对应质检视图。
- `src/views/MapView.tsx`：四种质检视图改由 `get_project_health` 驱动；版本漂移支持「重新绑定当前版本」，未决矛盾支持「标记已解释 / 已定性」；图谱节点对漂移/断链加黄/红边框，孤立资料显示标记。
- `src/components/RelationGraph.tsx`：新增 `GraphNode.flag` 与对应样式。
- `src/app/AppContext.tsx`：导出健康度类型与 `qualityFocus` 导航信号。
- `src/styles.css`：健康度卡与质检操作样式遵循 v1.4（14px 最小字号、400/700 字重、中性墨线聚焦）；顺带修复 `.metric` 按钮默认 13.3333px 字号问题。

## 5. 验证结果

```text
cargo fmt --all -- --check        PASS
cargo clippy --all-targets -D warnings  PASS
cargo test --no-fail-fast         403 passed; 0 failed
npm run build                     PASS
npm test                          26 passed; 0 failed
command 接线                      84 commands, 84 wired, 0 unwired
Playwright 冒烟                   健康度卡 75.0% / 1 / 2 / 1；质检操作调用正确；
                                  最小可见字号 14px；pageerror 0
```

## 6. 边界与后续

- 编译页尚无独立实体表，健康度第 3 条按「目标属于资料/脚本/日志/异常，或有指向四类的出链」判定。
- 侧车导出与只读离线证据包已落地（见 [S2_SIDECAR_AND_EVIDENCE_PACK.md](S2_SIDECAR_AND_EVIDENCE_PACK.md)）；矛盾登记卡 S3 表单、图谱 N 度展开仍属后续。

## 7. PR #123 合流与 Windows CI

- 远端分支 `feedback-a` 由补丁应用工作流据 SHA-256 校验后应用，临时分片与工作流自身已自清理。
- PR #123 目标 `develop`，需 Windows CI（fmt / Clippy / cargo test / npm build / npm test / NSIS + MSI 打包）全绿后 squash 合并。
- 合并后刷新 `test-build-latest` 滚动测试包，并核对 `SHA256SUMS.txt`。
