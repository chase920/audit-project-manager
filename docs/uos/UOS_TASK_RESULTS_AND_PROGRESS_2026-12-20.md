# 统信 UOS 版研发成果汇总与进度对照（2026-12-20）

> 汇总范围：项目任务「统信 UOS 版开发计划（Windows 稳定版后启动）— 总纲」（`rydEJ1`）及其 8 个子任务 U1–U8。
> 对照基准：① 项目任务计划表（U1–U8，含状态/到期日/退出门槛）；② GitHub `docs/ROADMAP.md` 十轮并行研发执行计划；③ `docs/uos/UOS_DEVELOPMENT_PLAN.md` §8 阶段计划表。
> 证据来源：项目任务评论（U3/U5/U6）、GitHub 分支与提交记录、UOS 开发规划文档。所有"完成"判定沿用总纲 DoD：**代码 + 测试 + 验收证据三者齐备，CI/容器测试不替代 UOS 目标机型实机验收**。

---

## 一、结论摘要

1. **总体进度：8 个阶段中 0 个正式闭环**（任务系统 `subtask_progress: done 0 / total 8`）。但代码层已取得实质进展：**U1、U2 的可核验代码已推送 GitHub；U3、U5、U6 的代码与测试已完成，其中 U5/U6 仅存于本地、尚未推送**；U4、U7 尚无独立成果记录；U8 处于「待开始」。
2. **共同卡点**：所有已完成的代码成果都停在 **UOS 20 专业版 1032（兆芯 KX-U6780A / WebKitGTK 2.30.6）实机验收**之前。按 DoD，容器/CI 通过不算功能完成，因此没有阶段可标记「完成」。
3. **入库缺口**：U5（`uos/u5-core-regression`，本地提交 `71cac9c`）、U6（本地 `uos-integration`，`d9e7619`/`d8f27fd`）因当时沙箱无 GitHub 凭据未推送；U3 的 `fsvault` 为独立沙箱工程，亦未在仓库中。本次同步的是**成果与进度的汇总文档**；上述代码需在具凭据环境中另行推送。

---

## 二、进度对照总表（对照计划表）

| 阶段 | 计划主题（任务计划表） | 计划状态 | 到期日 | 已完成成果（截至 2026-12-20） | 代码入库情况 | 验收状态 | 判定 |
|---|---|---|---|---|---|---|---|
| **U1** | 平台工具链评估与构建底座 | 进行中 | 2026-12-20 | 锁定 UOS 20 1032；确定 Tauri 2→Tauri 1.8 降级路线；Debian 10 容器构建跑通；deb 产出并校验；191→197 测试通过；实机旧版安装启动成功 | ✅ 已推送 `uos/tauri1`、`uos/tauri2-multiarch` | 细节验收待做 | 实质完成，待实机 |
| **U2** | 桌面外壳、窗口与 DDE 兼容性 | 进行中 | 2026-12-20 | WebKitGTK 2.30 兼容修复；外观/字号设置；DOCX/XLSX 只读预览、文件地图、完整性报告导出、检索深链；IPC 注册回归测试；deb 重建 | ✅ 已推送 `uos/tauri1` | 新版待实机复测；Windows 分支未回移 | 实质完成，待实机 |
| **U3** | 文件系统与路径安全适配（Linux 语义） | 进行中 | — | `fsvault` Rust 工程：路径归一化/大小写敏感/穿越拒绝、符号链接与硬链接防护、内容寻址去重、只读落盘、原子发布与失败清理、流式 SHA-256、归档炸弹防护；102 单测+14 集成+7 文档测试；`scripts/uos_acceptance.sh` | ⚠️ 独立沙箱工程，未入库 | 本地 Ubuntu 全通过；UOS 目标机未复跑 | 代码+测试完成，待实机 |
| **U4** | 项目管理与持久化回归 | 进行中 | — | 暂无 UOS 专项成果记录；仓库 Windows 主线已有 schema 迁移、备份恢复相关 PR（#43/#23/#51），但未见 UOS 回归证据 | — | 无记录 | 未见可核验成果 |
| **U5** | 资料/SQL/日志/异常/检索核心功能回归 | 进行中 | — | `uos/u5-core-regression` 本地提交 `71cac9c`：索引重建命令与按钮、成果分类修复、8 组 50 个回归场景；533/534 测试通过 | ❌ 本地未推送 | 容器通过；UOS 20 1032 未复跑 | 代码+测试完成，待推送+实机 |
| **U6** | 成果模板、导出与信创格式/字体兼容 | 进行中 | — | 本地 `uos-integration`：schema v6、15 个 Tauri 命令、人工复核链、字体兼容/OOXML 导出、OFD/7z 评估；新增 42 测试共 495 通过；UI 30/30；验收证据齐备 | ❌ 本地未推送 | 容器通过；UOS 20 1032 未复跑 | 代码+测试+证据完成，待推送+实机 |
| **U7** | 信创生态与离线部署加固 | 进行中 | — | 暂无独立成果记录（任务近期有更新，但无评论/提交留证） | — | 无记录 | 未见可核验成果 |
| **U8** | UOS 候选版与实机验收发布 | 待开始 | — | 未启动 | — | — | 未开始 |

> **编号说明**：任务计划表使用 U1–U8；`UOS_DEVELOPMENT_PLAN.md` §8 使用另一套 U0–U5 阶段编号（U0 目标锁定／U1 可行性 Spike／U2 适配打包／U3 实机验收／U4 版本兼容／U5 发布分发）。两套编号**不对应**，文档中的阶段结论以任务计划表 U1–U8 为准。

---

## 三、各任务成果明细

### U1｜平台工具链评估与构建底座（进行中，到期 2026-12-20）
- **目标机锁定**（用户确认 + `check-uos20-env.sh` 实机输出）：统信 UOS 20 专业版 1032，内核 `4.19.0-amd64-desktop`，兆芯 KX-U6780A（x86_64），glibc 2.28，**WebKitGTK 4.0 仅 2.30.6**（远低于原假设 2.36.4）。
- **技术路线决策**：Tauri 2 在 Linux 强制依赖 `webkit2gtk-4.1`，UOS 20 无法运行 → 桌面壳降级到 **Tauri 1.8.3**，业务代码/SQLite schema 保持不变；Windows 保留 Tauri 2，形成双分支。
- **已推送分支**：
  - `uos/tauri1`（HEAD `95f6e81`，含 `9076f6a`/`81b0c48`/`d5dfa78`/`4918959`）：Tauri 1.8，面向 UOS 20 1032。
  - `uos/tauri2-multiarch`（HEAD `73bd475`，含 `97f5a1a`/`901b572`）：Tauri 2.2，面向 Windows/未来 UOS 新版本，含 `uos20` 共享特性、Linux 打包脚本、`uos20-build.yml` CI。
- **构建底座**：Debian 10 容器（glibc 2.28）完成 `npm ci`/`npm run build`/`cargo check`/`cargo test` / deb 打包；deb 最高 `GLIBC_2.28`、`ldd` 无缺失；测试 191→197 passed。
- **未闭环**：新版 deb 细节验收（PDF/DOCX/XLSX 预览、文件对话框、输入法、字体、GPU 合成）待实机复测。

### U2｜桌面外壳、窗口与 DDE 兼容性（进行中，到期 2026-12-20）
- **WebKitGTK 2.30 兼容修复**（`9076f6a`）：legacy PDF.js + core-js polyfill 解决无 `structuredClone`；flex `gap` 探针 + 57 条 margin 回退；`inset` 展开；字体栈补 UOS 实际字体；vite 目标降至 `es2019/safari13.1`。
- **外观与字号设置**（`81b0c48`）：字号 4 档、界面缩放 5 档、间距 3 档，`localStorage(apm-appearance)` 持久化，首屏前应用；解决实机"字太小、间距太大"反馈。
- **新增四项功能**（`d5dfa78`，见 ROADMAP 未完成项）：DOCX/XLSX 只读预览（`read_project_document`）、文件地图视图、完整性报告导出、检索结果深链；配套 IPC 注册回归测试（`4918959`，59 个命令分发断言）。
- **验证**：`cargo test --lib` 197 passed；容器内 deb 启动冒烟 + Chromium 无头 + Tauri mock 交互复核通过。
- **未闭环**：实机复测；四项功能尚未回移到 `uos/tauri2-multiarch`；Windows 回归待做。

### U3｜文件系统与路径安全适配（进行中）
- **成果**（任务评论 2026-12-20）：`/workspace/fsvault`（Rust 1.99.1）实现 `path.rs`（`\`→`/` 归一化、大小写敏感、绝对路径/盘符/穿越/NUL 拒绝、大小写碰撞检测）、`links.rs`（lstat 语义分类、符号/硬链接/特殊文件拒绝）、`vault.rs`（真实落盘、扩展名校验、SHA-256 去重、只读 0o444、版本快照、原子 rename+fsync、TmpGuard 失败清理、同路径互斥锁、流式写入注入防护）、`digest.rs`（流式 SHA-256、EINTR 重试、ENOSPC 传播）、`archive.rs`（归档炸弹与 zip-slip 防护）。
- **收尾补充**：锁中毒恢复、空流等价语义、孤儿内容对象幂等复用；新增 `scripts/uos_acceptance.sh`（一键 fmt/clippy/debug+release 测试/构建/256K tmpfs ENOSPC 用例）。
- **验证**：fmt/clippy -D warnings/cargo doc 全通过；生产代码零 unwrap/expect/panic/unsafe；102 单测+14 集成+7 文档测试，连续 5 轮 + 单线程通过；真实 ENOSPC 清理测试通过。
- **未闭环**：需在 UOS 目标机型（兆芯/飞腾）复跑测试集并留证。

### U4｜项目管理与持久化回归（进行中）
- 本次核查**未发现 UOS 专项成果记录**（任务无评论、无对应提交）。仓库 Windows 主线已有项目注册表持久化（PR #48/#49）、schema 迁移（#43）、备份恢复矩阵（#23/#51）等成果，但**不能直接计为 UOS 回归完成**。
- 建议：补充 UOS 下的迁移重复执行/中断/损坏恢复、项目创建/切换/重启恢复、备份 manifest 跨平台一致性与恢复演练证据。

### U5｜资料/SQL/日志/异常/检索核心功能回归（进行中）
- **成果**（任务评论 2026-12-20 23:28）：分支 `uos/u5-core-regression`（基线 `docs/engineering-handbook...@025ccfc`），本地提交 **`71cac9c`（未推送）**。
  - 新增 `asset_import::rebuild_asset_search_index` + IPC `rebuild_search_index`（校验绝对路径/`.audit`/`project.db` 非符号链接，事务内清失效、补缺失、纠过期，再 FTS5 rebuild）；前端「重建检索索引」按钮。
  - 修复 `project_catalog::classify`：成果实际存于 `05_项目成果/`，此前误归类为「其他文件」。
  - 新增 `uos_core_regression_tests.rs`：8 组 50 个带断言场景（默认 49，1 个 `uos20` 门控），覆盖禁连库/禁执行/禁凭据/禁浏览器自动化、预览不执行宏、导入/版本/FTS、SQL 精确版本/ZIP 归档、日志安全预览、异常证据链/驾驶舱/文件地图、检索定位与筛选、跨模块与多项目隔离。
- **验证**：`cargo test --lib` 533 passed；`--features uos20` 534 passed；clippy 本次改动零新增告警；`cargo check`/`npm run build` 通过。
- **未闭环**：推送分支；UOS 20 1032 实机复跑与 UI 验证。

### U6｜成果模板、导出与信创格式/字体兼容（进行中）
- **成果**（任务评论 2026-12-20 23:38）：本地 `uos-integration`（基于 `integration/uos-feat-merge...@5a7d2ea`），提交 **`d9e7619`/`d8f27fd`（未推送）**。
  - A 平台/安全：schema v6（模板/版本/草稿/只追加事件表）、15 个 Tauri 命令、导出临时文件→sync→预校验→备份→rename→回读→失败回滚、路径/符号链接/扩展名边界、旧项目自愈迁移。
  - B 字体/文档：`font_compat`（fc-list 探测、中文字体别名映射与回退提示）、纯 Rust OOXML DOCX（`w:eastAsia`）/XLSX（5 表、无公式）。
  - C 业务：真实数据生成可编辑草稿（模板快照/生成时间/来源引用）；结论/金额/意见仅占位；全部人工确认 + 独立复核（复核人≠编制人/提交人）后方可导出。
  - D 交付：OFD/7z 评估成文（不直接导出、不静默改名、给替代方案）；ZIP 成果包（DOCX/XLSX/MD + sources.csv + confirmations.csv + manifest.json，逐文件 SHA-256）。
- **验证**：`cargo test --lib` **495 passed**（新增 42 测试）；`npm run build` 通过；Chromium 无头 + Tauri mock 30/30；python-docx/openpyxl 打开导出样例成功；证据位于 `/workspace/u6_acceptance/`；文档 `docs/uos/U6_REPORT_TEMPLATES_ACCEPTANCE.md`。
- **未闭环**：UOS 20 1032 实机验收（WPS/永中打开与排版、字体回退提示、导出失败恢复）；推送合并；向 `uos/tauri1` 回移。

### U7｜信创生态与离线部署加固（进行中）
- 本次核查**未发现独立成果记录**（任务无评论）。建议补充多架构（x86_64/aarch64，评估 LoongArch）产物与离线安装验证、无远程上传/解析路径复核、严重/高危缺陷清零证据。

### U8｜UOS 候选版与实机验收发布（待开始）
- 未启动。按计划应在 U1–U7 全部闭环后执行：deb/AppImage 产物与 SHA-256、UOS 20/23 干净安装与端到端验收、发布文档与回滚方案。

---

## 四、与 ROADMAP 十轮计划的对照

- 项目总纲明确：**UOS 是 Windows 稳定版之后的后续平台阶段，不挤占 Windows 十轮交付，不计入 Windows 十轮**。因此 UOS 成果与 ROADMAP 第 1–10 轮的完成度分属两条线。
- Windows 主线近期进展（供参考，不计入 UOS 阶段）：PR #57（第 2/3 轮资料与 SQL 集成，2026-12-20 合并）、#51（不可变版本历史）、#47（项目驾驶舱/Word 导出）、#49/#48（持久化）。ROADMAP 中「Later platform phase — UOS」仍为未勾选状态——**建议在本轮成果入库后同步勾选/更新该条目**。

---

## 五、风险与建议

| 优先级 | 事项 | 建议动作 |
|---|---|---|
| P0 | U5/U6 代码仅在本地，未推送 | 在具 GitHub 凭据环境推送 `uos/u5-core-regression`、`feature/u6-report-templates-2026-12-20` 并开 PR |
| P0 | 全部阶段卡在 UOS 实机验收 | 在兆芯 UOS 20 1032 目标机执行 `scripts/uos_acceptance.sh` 及各阶段验收清单，回填证据 |
| P1 | U1/U2 新版 deb 待复测 | 复测 PDF/DOCX/XLSX 预览、fcitx 输入、文件对话框、GPU 合成，回填截图/日志 |
| P1 | 四项功能未回移 Windows 分支 | 将 `uos/tauri1` 的 DOCX/XLSX 预览、文件地图、完整性报告、检索深链回移到 `uos/tauri2-multiarch` |
| P1 | U4/U7 无成果记录 | 补充 UOS 专项回归与加固证据，否则无法满足 DoD |
| P2 | ROADMAP 状态未更新 | 更新 `docs/ROADMAP.md` 的 UOS 条目与十轮表格，关联实际 CI run / 实机证据 |

---

## 六、本次同步说明

- 本文档汇总了项目任务评论、GitHub 分支/提交与 UOS 规划文档中的成果与进度，作为**成果与进度的集中留痕**同步到仓库 `docs/uos/`。
- 任务评论中提及的工程代码（`fsvault`、`uos/u5-core-regression`、`uos-integration`）位于生成它们的沙箱/本地分支，当前环境无法访问其源码，故**未随本文档推送代码**；代码入库需在上一步 P0 环境中完成。
- 文档内容严格区分「容器/CI 已验证」与「UOS 实机待验证」，不将未验收代码虚报为完成。
