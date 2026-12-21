# U6 成果模板、人工复核链与信创字体/格式兼容验收说明

> 基线：`develop @ 082bd13`（2026-12-21）
> 环境：容器内 `cargo test --lib` / `npm test` 验证；UOS 20 专业版 1032 实机验收待执行。
> 说明：原 `feature/u6-report-templates-2026-12-20` 分支与 develop 属于两套并行实现（与 U4/U5 相关 PR 存在整文件冲突），已按 develop 现有架构重写，不合并原 PR。

## 一、交付范围

| 工作流 | 内容 | 模块 |
|---|---|---|
| A 数据与迁移 | 项目库追加四张成果表（`report_templates` / `report_template_versions` / `report_drafts` / `report_draft_events`）+ 只追加触发器；独立于 v1→v5 迁移链的幂等建表，不改写 `user_version` | `report_templates.rs` |
| B 字体/文档 | `font_compat`（fc-list 探测、仿宋_GB2312/宋体/黑体/楷体等别名映射、回退与明确提示）；纯 Rust OOXML：DOCX（`w:eastAsia` 中文字体）、XLSX（5 张表、无公式） | `font_compat.rs` / `report_export.rs` |
| C 业务复核链 | 从真实数据生成可编辑草稿（资料/日志/异常计数 + 占位），确认（须为编制人本人、占位清空）、提交、独立复核（复核人 ≠ 编制人/提交人）、驳回后可退回修订 | `report_templates.rs` |
| D 导出 | ZIP 成果包（DOCX + XLSX + MD + sources.csv + confirmations.csv + manifest.csv 逐文件 SHA-256）；导出目录须在项目目录之外，拒绝已存在文件与符号链接；`verify_package` 校验包内一致性；OFD/7z 评估成文 | `report_export.rs` |
| E 前端 | 「项目成果：模板、草稿与人工复核」工作台：模板选择、生成草稿、编辑、确认/提交/复核/驳回、事件记录、导出回执、字体回退提示 | `src/App.tsx` |

## 二、表结构

- `report_templates`：模板主表，含 `version`、`builtin`；内置模板禁止修改。
- `report_template_versions`：模板版本快照，`UNIQUE(template_id, version)`。
- `report_drafts`：草稿主表，含 `status`、`prepared_by` / `submitted_by` / `reviewed_by`、`sha256`。
- `report_draft_events`：只追加事件表，`BEFORE UPDATE`/`BEFORE DELETE` 触发器 `RAISE(ABORT)`。

`ensure_schema()` 以 `CREATE TABLE IF NOT EXISTS` 幂等建表，旧项目打开时自动补齐；不改 `PRAGMA user_version`（保持 v5），避免破坏 develop 的迁移链与并发迁移保护。

## 三、状态机

```
draft --确认(编制人, 无占位)--> confirmed --提交--> submitted --复核通过--> approved --导出--> 成果包
     <--退回修订(编制人)-- rejected <--复核驳回--
```

- 仅 `draft` 可编辑，`confirmed` 之后正文冻结。
- 确认人必须是编制人本人，且正文不得残留「待人工确认」。
- 复核人不得等于编制人或提交人。
- 所有状态变化写入 `report_draft_events`（`created/edited/confirmed/submitted/rejected/reopened/approved`），只追加。

## 四、代码与测试覆盖

- `src-tauri/src/font_compat.rs`：7 个测试（精确命中、别名回退、未知字体保留原名、空字体拒绝、大小写不敏感、批量保序、无 fc-list 不 panic）。
- `src-tauri/src/report_templates.rs`：24 个测试 `v01`~`v24`，覆盖幂等建表、内置模板只建一次且禁止修改、模板版本递增与快照、真实数据生成草稿、占位保护、编辑冻结、确认人校验、提交/独立复核职责分离、驳回→退回修订→再提交全流程、事件只追加、导出闸门、符号链接/缺失库拒绝。
- `src-tauri/src/report_export.rs`：19 个测试 `e01`~`e19`，覆盖 DOCX 包结构与 `w:eastAsia`、XLSX 5 张表与无公式、成果包文件齐全、manifest 逐文件哈希校验与篡改检测、导出目录必须在项目之外、拒绝已存在目标/符号链接/相对路径、Markdown 无占位、CSV 转义、列名进位、文件名净化、事件确认清单顺序、OFD/7z 评估。
- Tauri 命令：`ensure_report_builtin_templates`、`list_report_templates`、`save_report_template`、`list_report_template_versions`、`list_report_drafts`、`create_report_draft`、`update_report_draft`、`confirm_report_draft`、`submit_report_draft`、`review_report_draft`、`reopen_report_draft`、`list_report_draft_events`、`export_report_package`、`verify_report_package`、`report_font_compatibility`、`report_ofd_7z_assessment`。
- 新增依赖：`zip = { version = "0.6", default-features = false, features = ["deflate"] }`（离线缓存可用）。

## 五、验收对照

| 编号 | 检查项 | 验证方式 | 容器状态 |
|---|---|---|---|
| H-01 | 成果表幂等迁移、旧项目自愈、不改 schema 版本 | `v01`~`v02` | 通过 |
| H-02 | 内置模板幂等创建、禁止覆盖 | `v03`~`v04` | 通过 |
| H-03 | 模板版本递增与快照 | `v05`~`v07` | 通过 |
| H-04 | 草稿由真实数据生成、占位保护 | `v08`~`v10` | 通过 |
| H-05 | 人工确认 / 冻结 / 提交 | `v11`~`v14` | 通过 |
| H-06 | 独立复核职责分离 + 只追加事件 + 驳回修订流程 | `v15`~`v21` | 通过 |
| H-07 | DOCX（`w:eastAsia`）/ XLSX（5 表无公式） | `e01`~`e05` | 通过 |
| J-03 | ZIP 成果包 + manifest SHA-256 校验 + OFD/7z 评估 | `e06`~`e19` | 通过 |

## 六、待 UOS 20 1032 实机验收

1. 在目标机执行字体探测，确认中文字体回退提示在界面正确展示。
2. 用 WPS/永中打开导出的 DOCX/XLSX，核对 `w:eastAsia` 字体下的排版、表格与中文显示。
3. 在导出目标不可写 / 磁盘不足场景验证失败时不留半截成果包。
4. 复核人职责分离在真实多人操作下走一遍完整状态机。
5. 兆芯 KX-U6780A / WebKitGTK 2.30.6 上确认导出与界面交互正常。

## 七、结论

代码、单元测试在容器内全部通过；按 DoD，U6 仍需在 UOS 20 专业版 1032 目标机完成 H-01~H-07 实机验收后方可关闭。
