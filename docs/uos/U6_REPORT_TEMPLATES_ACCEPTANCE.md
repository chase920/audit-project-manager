# U6 成果模板、导出与信创格式/字体兼容验收说明

> 分支：`feature/u6-report-templates-2026-12-20`
> 基线：`integration/uos-feat-merge-2026-12-18 @ 5a7d2ea`
> 环境：容器（Ubuntu 24.04 / webkit2gtk-4.1）内验证；UOS 20 专业版 1032 实机验收待执行。

## 一、交付范围

| 工作流 | 内容 | 对应模块 |
|---|---|---|
| A 平台/安全 | schema v6（模板/模板版本/草稿/草稿事件四表 + 事件只追加触发器）、15 个 Tauri 命令、导出临时文件→sync→预校验→备份→写回、路径/符号链接/扩展名边界、旧项目自愈迁移 | `report_templates.rs` |
| B 字体/文档 | `font_compat`（fc-list 探测、仿宋_GB2312/宋体/黑体/楷体等别名映射、Noto/Source Han/文泉驿回退 + 明确提示）；纯 Rust OOXML：DOCX（`w:eastAsia`）、XLSX（5 表、无公式） | `font_compat.rs` / `report_export.rs` |
| C 业务 | 从真实数据生成可编辑草稿（模板快照/版本/来源引用）；结论/金额/意见仅占位；全部人工确认 + 独立复核（复核人 ≠ 编制人/提交人）后导出 | `report_templates.rs` |
| D 交付 | OFD/7z 评估成文（不直接导出、不静默改名、给替代方案）；ZIP 成果包（DOCX/XLSX/MD + sources.csv + confirmations.csv + manifest.json，逐文件 SHA-256） | `report_export.rs` |

## 二、schema v6 表结构

- `report_templates`：模板主表，含 `version`、`builtin`；内置模板禁止修改。
- `report_template_versions`：模板版本快照，`UNIQUE(template_id, version)`。
- `report_drafts`：草稿主表，含 `status`、`prepared_by`/`submitted_by`/`reviewed_by`、`sha256`。
- `report_draft_events`：只追加事件表，BEFORE UPDATE/DELETE 触发器直接 `RAISE(ABORT)`。

迁移通过 `ensure_schema()` 幂等执行，旧项目打开时自动自愈，并写入 `schema_migrations(version=6)`。

## 三、状态机与职责分离

```
draft --确认--> confirmed --提交--> submitted --复核通过--> approved --导出--> 成果包
                                              \--复核驳回--> rejected
```

- 仅 `draft` 可编辑，提交后正文冻结。
- 确认时若正文仍含「待人工确认」占位则拒绝。
- 提交人必填；复核人不得等于编制人或提交人。

## 四、验收对照（H-01~H-07 / J-03）

| 编号 | 检查项 | 验证方式 | 状态（容器） |
|---|---|---|---|
| H-01 | schema v6 幂等迁移、旧项目自愈 | `v01`~`v02` 测试 | 通过 |
| H-02 | 内置模板幂等创建、禁止覆盖 | `v03`~`v04` | 通过 |
| H-03 | 模板版本递增与快照 | `v05`~`v07` | 通过 |
| H-04 | 草稿由真实数据生成、占位保护 | `v08`~`v10` | 通过 |
| H-05 | 人工确认/冻结/提交 | `v11`~`v14` | 通过 |
| H-06 | 独立复核职责分离 + 只追加事件 | `v15`~`v20` | 通过 |
| H-07 | DOCX（`w:eastAsia`）/XLSX（5 表无公式）导出 | `e01`~`e05` | 通过 |
| J-03 | ZIP 成果包 + manifest SHA-256 + OFD/7z 评估 | `e06`~`e15` | 通过 |

## 五、待 UOS 20 1032 实机验收（不能由容器替代）

1. 在目标机执行 `font_compatibility` 命令，确认中文字体回退提示在界面正确展示。
2. 用 WPS/永中打开导出的 DOCX/XLSX，核对 `w:eastAsia` 字体下的排版、表格与中文显示。
3. 在导出目标不可写 / 磁盘不足场景验证失败回滚，不留半截成果包。
4. 复核人职责分离在真实多人操作下走一遍完整状态机。

## 六、结论

代码、单元测试与导出样例在容器内全部通过；按 DoD，U6 仍需在 UOS 20 专业版 1032 目标机完成 H-01~H-07 实机验收后方可关闭。
