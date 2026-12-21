# 审计项目管理器 · 项目成果汇总（2026-12-21）

> 汇总范围：GitHub 仓库 `chase920/audit-project-manager` 的 Windows 十轮主线 + 统信 UOS 版开发计划（任务总纲 `rydEJ1`）。
> 数据来源：GitHub `develop` / 各分支提交与 PR、`docs/ROADMAP.md`、`docs/DEVELOPMENT_HISTORY.md`、项目任务系统（U1–U8 + U8-A~D）、项目留言与项目盘（2026-12-21 11:20–11:23 同步）。
> 判定口径：沿用总纲 DoD——**代码 + 测试 + 验收证据三者齐备**才可标记完成；CI 通过、容器测试、安装包 artifact 均**不替代** Windows 10/11 或 UOS 目标机型实机验收。

---

## 一、一页结论

| 维度 | 当前状态 |
|---|---|
| 仓库基线 | `develop` 最新 `dca4ec9`（2026-12-21 15:35，PR #113 合并提交），含第 1–4 轮主体 + PR #113 合入的 U4/U5/U6；后端模块增至 10 个（app_registry / asset_store / audit_log_store / font_compat / project_persistence_regression / project_store / report_export / report_templates / sql_store / lib） |
| Windows 十轮 | 第 1–4 轮主体已并入 `develop`；**第 5–8 轮代码在各自分支（round5/6/7/8）上，尚未合并到 `develop`**；第 9–10 轮未开始 |
| 合并 PR | 已合并：#34（UOS）#47 #48 #49 #51 #57 #61 #64 #75 #112 #113 等；待合并：#62 #63 有合并冲突（原 #72/#73/#74 已关闭，由 #113 重做取代） |
| Windows 发布 | 首轮 Windows NSIS + 中文 MSI 安装包已构建上传 artifact；**新增滚动测试包 Release `test-build-latest`**（每次 `develop` 合并自动重建安装包 + `SHA256SUMS.txt`，见 `docs/TEST_BUILD.md`）；**Windows 10/11 实机安装/升级/卸载未验证** |
| UOS 计划 | 8 个阶段（U1–U8）全部 `running`，**0 个正式闭环**；U8 已启动但结论 🔴 **NO-GO** |
| 最大卡点 | ① Windows 10/11 实机验收未做；② UOS 20 1032（兆芯/WebKitGTK 2.30）实机验收未做 |

---

## 二、Windows 十轮主线（ROADMAP 对照）

| 轮次 | 主题 | 状态（2026-12-21 核实） | 关键交付 / 证据 |
|---|---|---|---|
| 1 | 需求冻结、数据模型、持久化底座 | ✅ 已并入 `develop`（PR #47 `5fd7940`；#48/#49/#51） | 首轮质量门禁 + Windows NSIS/中文 MSI 安装包构建成功，artifact 已上传、SHA-256 已记录；**Windows 实机安装升级卸载未验证** |
| 2 | 资料管理闭环 | 🟡 主体并入 | 单文件/目录导入、扩展名+签名校验、SHA-256 内容寻址、重复引用（schema v3）、版本历史/恢复、元数据编辑；补强 PR #63 CI-PASS 但**合并冲突未并入** |
| 3 | SQL 工作台闭环 | 🟡 主体并入（#57） | 脚本存储/不可变版本 SHA-256/当前版本指针/人工运行记录绑定精确版本/离线词法检查；补强 PR #62（差异/恢复/归档）CI-PASS 但**合并冲突未并入** |
| 4 | 检查日志与知识管理 | ✅ 已并入（PR #64 squash `1a8262f`） | `audit_log_store`、wikilinks `[[asset:id]]` 等、反向引用、检查日志模板；Actions run 50649894610 通过 + 安装包 artifact |
| 5 | 异常事项与证据链 | 🔴 BLOCKED | PR #59 关闭未合并；分支 `round5/anomaly-evidence-chain` 上有 `anomaly_store`，**未并入 `develop`** |
| 6 | 全文检索 | 🟡 分支开发 | 分支 `round6/integrated-on-current-develop` 含 `search_store.rs`，**未并入 `develop`** |
| 7 | 成果模板与报告草稿 | 🟡 分支开发 | 分支 `round7/integrated-on-current-develop` 含 `deliverable_store.rs`，**未并入 `develop`** |
| 8 | 备份、恢复与完整性 | 🟡 分支开发 | 分支 `round8/integrated-on-current-develop`、`round8/backup-restore-core` 含 `backup_store.rs`，**未并入 `develop`** |
| 9 | 全模块集成与质量加固 | ⚪ 未开始 | 已有 `b148b6b`「prepare round9-10」等准备性文档、`integration/round3-8-*` 多次 CI 验证分支 |
| 10 | Windows 稳定版验收 | ⚪ 未开始 | 需 Windows 10/11 实机验收 |

**Windows 侧事实补充（PR 现状 12-21 12:16 拉取）**：共 100 条 PR 记录；已合并含 #34 #47 #48 #49 #51 #57 #61 #64 #75；#72/#73/#74 #109/#110 等 33 条 open；#62/#63 曾 CI-PASS 但冲突未合并。

**12-21 更新**：PR #112（成果汇总与 UOS 进度对照）已合并进 `develop`（`082bd13`）；因原 UOS U4/U5/U6 分支与 develop 属于并行两套实现且无法合并（`mergeable_state: dirty`，合并接口 405 冲突），经确认「以 develop 为基线重做」，已新开 **PR #113**（`feat/u4-u5-u6-develop-rework-2026-12-21`）并关闭 #72/#73/#74。**PR #113 已于 2026-12-21 15:35 合并**（合并提交 `dca4ec9`，10 commits / 25 files），合并后 `develop` 复跑 `cargo test --lib` **225 passed / 0 failed**；Windows 质量门禁绿，`package-windows` 在 push develop 时自动出包并刷新测试 Release `test-build-latest`（见 `docs/TEST_BUILD.md`）。

---

## 三、统信 UOS 版（U1–U8，全部 running，0/8 闭环）

| 阶段 | 主题 | 代码入库 | 验收 | 判定 |
|---|---|---|---|---|
| U1 | 平台工具链评估与构建底座 | ✅ `uos/tauri1`（`95f6e81`）、`uos/tauri2-multiarch`（`73bd475`） | 实机待做 | 实质完成，待实机 |
| U2 | 桌面外壳、窗口与 DDE 兼容性 | ✅ `uos/tauri1`；⚠️ 新成果 `u2/dde-desktop-compat`（`46997dc`/`8594156`）**未推送** | 待 APM-009 实机 | 代码完成，待推送+实机 |
| U3 | 文件系统与路径安全适配 | ⚠️ `fsvault` 独立沙箱**未入库**（成果包已传项目盘） | 本地 Ubuntu 123 测试通过 | 待入库+实机 |
| U4 | 项目管理与持久化回归 | ✅ 已合并：PR #113（`dca4ec9`，含 40 场景回归 `project_persistence_regression.rs`）；原 PR #74 已关闭 | 容器/CI `cargo test --lib` 225 通过（合并后复跑）；实机未做 | 待实机验收 |
| U5 | 资料/SQL/日志/异常/检索核心功能回归 | ✅ 已合并：PR #113（`dca4ec9`；schema v5 `search_assets` + FTS5 触发器、`search_assets`/`rebuild_asset_search_index`/`archive_sort_key`、界面检索与重建）；原 PR #72 已关闭 | 容器/CI 225 测试通过；实机未做 | 待实机验收 |
| U6 | 成果模板、导出与信创格式/字体兼容 | ✅ 已合并：PR #113（`dca4ec9`；`report_templates`/`report_export`/`font_compat`，复核链 + DOCX/XLSX/ZIP 导出 + 字体回退）；原 PR #73 已关闭 | 容器/CI 225 测试通过；实机未做 | 待实机验收 |
| U7 | 信创生态与离线部署加固 | ⚠️ `u7-hardening` 未入库 | 静态通过；1 项 CSP 缺陷、aarch64/LoongArch 缺口 | 待入库+修复+实机 |
| U8 | UOS 候选版与实机验收发布 | ❌ 发布文档包仅在工作区，未入库 | 🔴 **NO-GO**（前置门槛未满足），拆出 U8-A~D 待开始 | 已启动、NO-GO |

**UOS 20 适配 v0.1.0 成果（已发布）**：PR #34 已合并、tag `v0.1.0-uos20` 已打；`audit-project-manager_0.1.0_amd64.deb`（3,820,048 B）+ sha256 在项目盘「统信UOS20适配成果」；CI run `50294917674` 双 lane 全绿（容器级，非实机）。

**12-21 项目盘同步目录**：`统信UOS20适配成果`、`U3-文件系统与路径安全适配-成果同步-20261221`、`U5核心功能回归`、`U6 成果模板与导出（2026-12-20）`、`U4_UOS项目管理与持久化回归用例清单.md`。

---

## 四、待办与卡点（按优先级）

| 优先级 | 事项 |
|---|---|
| P0 | Windows 10/11 实机安装/升级/卸载与业务验收未做（十轮完成的硬门槛）；测试包见 Release `test-build-latest`（`docs/TEST_BUILD.md`） |
| P0 | UOS 20 1032 实机验收未做（U1–U7 全部卡在此；U8 因此 NO-GO） |
| P0 | 第 5 轮异常事项与证据链未集成（PR #59 关闭）；#62/#63 合并冲突未解 |
| P1 | U4/U5/U6 已合并入库（PR #113 `dca4ec9`），待 UOS 20 1032 实机验收；#72/#73/#74 已关闭 |
| P1 | U2 新成果 `u2/dde-desktop-compat` 未推送；U3 `fsvault`、U7 `u7-hardening` 未入库 |
| P1 | U7 缺口：`integration` 分支 CSP 仍白名单 `fonts.googleapis.com`/`fonts.gstatic.com`；aarch64/LoongArch 无 CI lane 与真机产物 |
| P1 | U8 发布文档包未入库（`/workspace/U8-UOS发布包/`） |
| P2 | `docs/ROADMAP.md` 里程碑勾选严重滞后（资料管理/SQL 工作台等已完成但仍未勾选）；建议同步 |

---

## 五、本次汇总说明（2026-12-21 12:16 复核）

1. 本文件为**全项目总览**（Windows 十轮 + UOS）；UOS 详细版另见 `docs/uos/UOS_TASK_RESULTS_AND_PROGRESS_2026-12-20.md`（本次已同步更新）。
2. 所有"已完成"的判断均按总纲 DoD 严格区分「代码合并 / CI 通过 / 安装包构建」与「目标机型实机验收」，不将容器或 CI 结果冒充实机验收。
3. 相对上一版 UOS 文档的更正：U8 由「未启动」改为 running（NO-GO）；U2 补入 12-21 新成果；补充 UOS 20 v0.1.0 的 PR #34 合并与 Release；补充 12-21 项目盘同步清单。
4. 仓库现状复核：`develop` 已含第 1–4 轮主体 + 资料元数据整合（最新 `338dd4a`）并新增 Office/WPS 预览线（PR #109/#110）；**第 5–8 轮代码仍在各自 round 分支，未合并**；PR #75 已合并。
5. **16:55 复核**：PR #113 已合并进 `develop`（`dca4ec9`，合并后 `cargo test --lib` 225 passed）；PR #115 已合并（`83b73eb`）：`push develop` 自动构建 Windows 安装包并刷新滚动预发布 Release `test-build-latest`（`docs/TEST_BUILD.md`）；`branch-cleanup.yml` 已按 `.github/branch-cleanup-allowlist.txt` 执行，远程分支 **109 → 30**（删除 80 个：已合并 PR 27、已关闭未合并 52、一次性 1；保留 round5–8 共 15 个、`uos/*` 3 个、open PR 6 个、无 PR 4 个及 develop/main）。首个 Release 的资产名被 GitHub 剥离中文导致与 `SHA256SUMS.txt` 不一致，随后改为 ASCII 资产名并整体重建 Release（PR #116，`fix/test-build-ascii-assets-2026-12-21`）。
