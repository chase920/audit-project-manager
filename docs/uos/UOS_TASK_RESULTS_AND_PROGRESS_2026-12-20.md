# 统信 UOS 版研发成果汇总与进度对照（2026-12-20，2026-12-21 12:16 复核更新）

> 汇总范围：项目任务「统信 UOS 版开发计划（Windows 稳定版后启动）— 总纲」（`rydEJ1`）及其 8 个子任务 U1–U8。
> 对照基准：① 项目任务计划表（U1–U8，含状态/到期日/退出门槛）；② GitHub `docs/ROADMAP.md` 十轮并行研发执行计划；③ `docs/uos/UOS_DEVELOPMENT_PLAN.md` §8 阶段计划表。
> 证据来源：项目任务评论（U3/U5/U6/U7）、GitHub 分支/提交/PR 记录、UOS 开发规划文档。所有"完成"判定沿用总纲 DoD：**代码 + 测试 + 验收证据三者齐备，CI/容器测试不替代 UOS 目标机型实机验收**。

---

## 一、结论摘要（2026-12-21 12:16 复核更新）

1. **总体进度：8 个阶段中 0 个正式闭环**（任务系统 `subtask_progress: done 0 / total 8`）。**U8 已从「未启动」变为「进行中」**：已产出发布文档包（`/workspace/U8-UOS发布包/`）并拆出 U8-A~U8-D 四个待开始子任务；结论为 🔴 NO-GO（前置门槛未满足）。U1 至 U8 全部为 running。
2. **12-21 新出现的一批成果同步（项目留言 11:20–11:23 + 项目盘）**：
   - **UOS 20 适配 v0.1.0 成果**（留言 11:23）：`UOS_DEVELOPMENT_PLAN.md` v0.6、`UOS_FEATURE_MATRIX.md`、迁移补丁、`audit-project-manager_0.1.0_amd64.deb`（3,820,048 B）+ sha256；**PR #34 已合并**、**Release tag `v0.1.0-uos20` 已发布**；CI run `50294917674` 双 lane 全绿。归档在项目盘「统信UOS20适配成果」。
   - **U2 代码成果同步**（留言 11:20）：`u2/dde-desktop-compat` 分支（本地提交 `46997dc`、`8594156`，**未推送**）；`desktopCompat` 纯函数层、→ 56/56 Node 测试、cargo test 20/20、clippy 零警告；新增 deb 打包目标；**未推送**。
   - **U3 成果同步**（留言 11:22）：项目盘「U3-文件系统与路径安全适配-成果同步-20261221」已上传成果包 tar.gz + 成果说明；复跑 102 单测 + 14 集成 + 7 文档测试全通过。
   - **U4 用例清单同步**（留言 11:22）：项目盘已上传《U4_UOS项目管理与持久化回归用例清单.md》（15 条可执行用例，B-01~B-07、I-01~I-08、X-01~X-03）。
   - **U5 成果同步**（留言 11:21）：项目盘「U5核心功能回归」已上传《U5_验收记录.md》+ `u5-core-regression.patch`（对应本地提交 71cac9c）。
   - **U6 成果同步**（留言 11:22）：项目盘「U6 成果模板与导出（2026-12-20）」已上传验收文档、证据 zip、界面截图与 DOCX/XLSX 样例。
3. **本轮（12:16 复核）对上一版汇总的更正**：
   - 上一版写 **U8「未启动」**——已过期，U8 已 running 并拆出 U8-A/B/C/D 四个子任务（待开始），发布文档包已产出；结论仍是 **NO-GO**。
   - 上一版写 **U2 依赖实机复测**——实际 U2 已有新一轮成果同步（56 测试 + desktopCompat + deb 包目标），但代码在本地分支 `u2/dde-desktop-compat` **未推送**。
   - 上一版「U1/U2 已入库、PR #34 已合并」的说法需澄清：**PR #34 已合并**（12-18 合并到 `feat/sqlite-project-foundation`）、**tag `v0.1.0-uos20` 已打**，说明 UOS 20 适配成果已有一个可安装的 v0.1.0 候选证据链。
4. **当前仍未闭环的共同卡点**：全部代码成果仍停在 **UOS 20 专业版 1032（兆芯 KX-U6780A / WebKitGTK 2.30.6）实机验收**之前；按总纲 DoD「代码 + 测试 + 验收证据三者齐备」，容器/CI 通过不算完成，因此 8 个阶段均保持 running，0 个标记完成。
5. **U1 与 U7 在 12-21 未见新成果同步**：U1（到期 2026-12-20）与 U7 的任务描述仍为 12-20 版本，无 12-21 新评论；U7 仅 12-20 23:54 的离线加固记录（含 1 项 CSP 待修缺陷、aarch64/LoongArch 硬缺口）。

---

## 二、进度对照总表（对照计划表）

| 阶段 | 计划主题 | 计划状态 | 到期日 | 已完成成果（截至 2026-12-21） | 代码入库情况 | 验收状态 | 判定 |
|---|---|---|---|---|---|---|---|
| **U1** | 平台工具链评估与构建底座 | 进行中 | 2026-12-20 | UOS 20 1032 目标锁定；Tauri 2→1.8 降级；Debian 10 容器构建+deb 产出；191→197 测试 | ✅ `uos/tauri1`、`uos/tauri2-multiarch` | 细节验收待做 | 实质完成，待实机 |
| **U2** | 桌面外壳、窗口与 DDE 兼容性 | 进行中 | 2026-12-20 | ① `uos/tauri1` 的 WebKitGTK 2.30 兼容/外观设置/四项功能（已入库）；② **12-21 新成果**：`desktopCompat` 纯函数层 + deb 打包目标 + CSP 去外链，56/56 Node 测试、cargo test 20/20 | ① ✅ `uos/tauri1`；② ⚠️ 本地 `u2/dde-desktop-compat`（`46997dc`/`8594156`）**未推送** | 待 UOS 实机验收（APM-009） | 代码完成，待推送与实机 |
| **U3** | 文件系统与路径安全适配 | 进行中 | — | `fsvault` Rust 工程：路径归一化/大小写敏感/穿越拒绝、链接防护、内容寻址去重、只读落盘、原子发布、流式 SHA-256、归档炸弹防护；102 单测+14 集成+7 文档测试；12-21 成果包已传项目盘 | ⚠️ 代码在独立沙箱，**未入库**（项目盘有成果包） | 本地 Ubuntu 全通过 | 代码+测试完成，待入库+实机 |
| **U4** | 项目管理与持久化回归 | 进行中 | — | 2026-12-21 按 develop 基线重做 40 场景回归（迁移/隔离/导入版本/元数据索引/SQL 版本绑定/日志链接/清单/守卫）；**225 测试通过**（全量 lib，合并后复跑） | ✅ 已合并进 `develop`：**PR #113**（`dca4ec9`，原 PR #74 已关闭） | CI/容器通过；UOS 实机未做 | 已入库，待实机验收 |
| **U5** | 资料/SQL/日志/异常/检索核心功能回归 | 进行中 | — | 2026-12-21 按 develop 基线重做：schema v5 `search_assets` + FTS5 触发器、`search_assets`/`rebuild_asset_search_index`/`archive_sort_key`、界面检索与重建；**225 测试通过** | ✅ 已合并进 `develop`：**PR #113**（`dca4ec9`，原 PR #72 已关闭） | CI/容器通过；UOS 实机未做 | 已入库，待实机验收 |
| **U6** | 成果模板、导出与信创格式/字体兼容 | 进行中 | — | 2026-12-21 按 develop 基线重做：`report_templates`/`report_export`/`font_compat`，模板/草稿/复核链、DOCX（`w:eastAsia`）/XLSX（5 表无公式）/ZIP 成果包（manifest SHA-256）、字体回退；**225 测试通过** | ✅ 已合并进 `develop`：**PR #113**（`dca4ec9`，原 PR #73 已关闭） | CI/容器通过；UOS 实机未做 | 已入库，待实机验收 |
| **U7** | 信创生态与离线部署加固 | 进行中 | — | 2026-12-20 23:54 评论：`/workspace/u7-hardening/` 离线约束审计、多架构构建/依赖本地化脚本、UOS 安全测试矩阵、CI 离线守门配置、交付报告；五条退出门槛静态结论 | ⚠️ 独立沙箱工程，未入库 | 静态通过；1 项 CSP 缺陷待修、aarch64/LoongArch 硬缺口 | 静态成果完成，待入库+实机 |
| **U8** | UOS 候选版与实机验收发布 | 进行中（12-21 改为 running） | — | 发布文档包（`/workspace/U8-UOS发布包/`，00-发布就绪度评估~06-实机验收矩阵）；**结论 🔴 NO-GO**；拆出 U8-A~U8-D 四个待开始子任务 | ❌ 文档仅在工作区，未入库 | 未做实机验收 | 已启动、NO-GO 待前置 |

> **编号说明**：任务计划表用 U1–U8；`UOS_DEVELOPMENT_PLAN.md` §8 用另一套 U0–U5（U0 目标锁定／U1 可行性 Spike／U2 适配打包／U3 实机验收／U4 版本兼容／U5 发布分发）。两套编号**不对应**，以任务计划表 U1–U8 为准。

---

## 三、各任务成果明细

### U1｜平台工具链评估与构建底座（进行中，到期 2026-12-20）
- **目标机锁定**：统信 UOS 20 专业版 1032，内核 `4.19.0-amd64-desktop`，兆芯 KX-U6780A（x86_64），glibc 2.28，**WebKitGTK 4.0 仅 2.30.6**。
- **技术路线**：Tauri 2 强制依赖 `webkit2gtk-4.1`，UOS 20 无法运行 → 桌面壳降级 **Tauri 1.8.3**；Windows 保留 Tauri 2，双分支。
- **已推送分支**：`uos/tauri1`（`95f6e81`）、`uos/tauri2-multiarch`（`73bd475`）。
- **构建底座**：Debian 10 容器完成 `npm ci`/`npm run build`/`cargo check`/`cargo test`/deb 打包；测试 191→197 passed。
- **未闭环**：新版 deb 细节验收（PDF/DOCX/XLSX 预览、文件对话框、输入法、字体、GPU 合成）待实机复测。

### U2｜桌面外壳、窗口与 DDE 兼容性（进行中，到期 2026-12-20）
- **WebKitGTK 2.30 兼容修复**（`9076f6a`）：legacy PDF.js + core-js polyfill；flex gap 回退；字体栈补 UOS 字体；vite 目标 `es2019`。
- **外观与字号设置**（`81b0c48`）：字号 4 档、缩放 5 档、间距 3 档，`localStorage(apm-appearance)` 持久化。
- **新增四项功能**（`d5dfa78`）：DOCX/XLSX 只读预览、文件地图、完整性报告导出、检索深链；IPC 注册回归测试（`4918959`）。
- **验证**：`cargo test --lib` 197 passed；容器 deb 冒烟 + Chromium 无头 + Tauri mock 通过。
- **12-21 新成果（留言 11:20，本地分支未推送）**：`u2/dde-desktop-compat`（本地提交 `46997dc`、`8594156`）；`desktopCompat` 纯函数层（平台/DDE 识别、字体栈、缩放钳制、IPC 错误分类、操作状态机）；新增 deb 打包目标 + 去 Google Fonts 外链 + 中文字体栈（Noto Sans CJK SC/思源黑体/文泉驿正黑）；`zoom` → `--ui-scale` CSS 变量；验证：Node 56/56、`tsc -b && vite build` 通过、fmt/clippy/test 全绿（cargo test 20/20）。登记 APM-009（实机）、APM-010（`concurrent_registry_migrations_are_serialized_safely` 偶发 database is locked，归 U4）。
- **未闭环**：实机复测；**新成果仍在本地分支 `u2/dde-desktop-compat` 未推送**；四项功能未回移 `uos/tauri2-multiarch`；Windows 回归待做。

### U3｜文件系统与路径安全适配（进行中）
- **成果**（任务评论 2026-12-20）：`/workspace/fsvault` Rust 工程：`path.rs`（`\`→`/` 归一化、大小写敏感、穿越/NUL 拒绝、大小写碰撞）、`links.rs`（lstat 分类、符号/硬链接拒绝）、`vault.rs`（真实落盘、扩展名校验、SHA-256 去重、只读 0o444、版本快照、原子 rename+fsync、TmpGuard 失败清理）、`digest.rs`（流式 SHA-256、EINTR 重试、ENOSPC 传播）、`archive.rs`（归档炸弹/zip-slip 防护）。
- **验证**：fmt/clippy -D warnings/cargo doc 全通过；生产代码零 unwrap/expect/panic/unsafe；102 单测+14 集成+7 文档测试；真实 ENOSPC 清理通过。
- **未闭环**：代码仍在独立沙箱，**未入库**；需在 UOS 目标机型（兆芯/飞腾）复跑留证。

### U4｜项目管理与持久化回归（进行中，2026-12-21 按 develop 基线重做）
- **背景**：原分支 `feat/u4-project-persistence-regression-2026-12-20`（PR #74）与 develop 是并行两套实现，`mergeable_state: dirty` 无法合并；按用户确认「以 develop 为基线重做」关闭 #72/#73/#74。
- **成果**：分支 `feat/u4-u5-u6-develop-rework-2026-12-21`（基线 `develop@082bd13`），**PR #113**；**已于 2026-12-21 15:35 合并进 `develop`（合并提交 `dca4ec9`）**。
- **专项回归 40 场景**（`src-tauri/src/project_persistence_regression.rs`，沿用 develop 模块 `project_store`/`asset_store`/`audit_log_store`/`sql_store`/`app_registry`）：
  - schema 迁移：重复初始化幂等、v4→v5 升级保留旧数据、未来版本拒绝、损坏库拒绝、符号链接 `.audit`/`project.db` 拒绝、初始化目录树、重开恢复、未初始化拒绝；
  - 项目隔离：资料/脚本/日志互不串扰、初始化不替换、外来目录不建库；
  - 资料：导入持久化、重复检测、版本与比较、元数据同步索引、重建索引持久化、自然排序键、清单导出确定性；
  - SQL：脚本版本绑定、离线词法校验（括号/引号/注释）、非法 outcome 拒绝；
  - 日志：wikilink 创建证据链与反向引用、缺失目标拒绝、更新替换旧链接、模板往返与渲染、字段持久化；
  - 守卫：符号链接根目录/来源拒绝、非法项目身份拒绝、多项目索引隔离、空项目重建 no-op、表齐全。
- **验证**：`cargo test --lib` **225 passed / 0 failed**（容器；含 U4 40 + U5 + U6）。
- **文档**：`docs/uos/U4_PROJECT_PERSISTENCE_ACCEPTANCE.md`。
- **未闭环**：UOS 20 1032 实机迁移升级与重开恢复、DDE 文件对话框下的多项目切换。

### U5｜资料/SQL/日志/异常/检索核心功能回归（进行中，2026-12-21 按 develop 基线重做）
- **背景**：原分支 `uos/u5-core-regression`（PR #72）与 develop 架构不同无法合并；按「以 develop 为基线重做」重写。
- **成果**：分支 `feat/u4-u5-u6-develop-rework-2026-12-21`，**PR #113**；**已于 2026-12-21 合并进 `develop`（合并提交 `dca4ec9`）**。
  - schema v5（`project_store.rs`）：`search_assets` 表 + `search_assets_fts` FTS5 外部内容表（`content='search_assets'`，`unicode61`）+ AI/AD/AU 三个触发器；v1–v4 迁移保留；
  - `asset_store.rs`：`search_assets`（<2 字返回空，加引号短语转义，`f.search_assets_fts MATCH ?1`）、`rebuild_asset_search_index`（单事务：删失效/补缺失/刷过期/`rebuild`，幂等）、`archive_sort_key`（小写、`\`→`/`、数字段零填充 20 位自然排序）、导入与元数据更新时同步索引、清单导出按自然排序键排序；
  - IPC：`search_assets`、`rebuild_search_index` 已注册；`App.tsx`：项目资料清单「检索资料（2 字起）」输入框 +「重建检索索引」按钮。
- **验证**：`cargo test --lib` **225 passed / 0 failed**（容器）；`asset_store` U5 专项 5 个测试 + U4 交叉场景。
- **文档**：`docs/uos/U5_CORE_REGRESSION_ACCEPTANCE.md`。
- **未闭环**：UOS 20 1032 实机 FTS5 检索体验与重建耗时验证。

### U6｜成果模板、导出与信创格式/字体兼容（进行中，2026-12-21 按 develop 基线重做）
- **背景**：原分支 `feature/u6-report-templates-2026-12-20`（PR #73）与 develop 架构不同无法合并；按「以 develop 为基线重做」重写。
- **成果**：分支 `feat/u4-u5-u6-develop-rework-2026-12-21`，**PR #113**；**已于 2026-12-21 合并进 `develop`（合并提交 `dca4ec9`）**。
  - `report_templates.rs`：模板/模板版本/草稿/草稿事件四表 + 只追加触发器；`ensure_schema` 幂等补表且不改 `user_version`（保持 v5）；状态机 `draft→confirmed（编制人本人、无占位）→submitted→approved/rejected`，`reopen_draft` 支持驳回后修订；事件 `created/edited/confirmed/submitted/rejected/reopened/approved`；24 个测试；
  - `report_export.rs`：纯 Rust OOXML —— DOCX（`w:eastAsia` 中文字体，`font_compat` 解析）、XLSX（5 张表、无公式、内联字符串）、ZIP 成果包（DOCX/XLSX/MD + `sources.csv` + `confirmations.csv` + `manifest.csv` 逐文件 SHA-256）；导出须在项目目录之外，拒绝已存在目标与符号链接；`verify_package` 复核包内一致性；OFD/7z 评估成文；19 个测试；
  - `font_compat.rs`：fc-list 字体探测、仿宋_GB2312/宋体/黑体/楷体/微软雅黑别名映射与回退提示；7 个测试；
  - `Cargo.toml` 新增 `zip = { version = "0.6", default-features = false, features = ["deflate"] }`；`App.tsx` 新增「项目成果：模板、草稿与人工复核」工作台；图标以 `*.png.b64` 文本基线 + `build.rs` 解码还原（Unix `generate_context!` 需 `icons/icon.png`）。
- **验证**：`cargo test --lib` **225 passed / 0 failed**（容器）；`cargo clippy --all-targets -D warnings`、`cargo fmt --check` 通过；`npm test` 20 passed。
- **文档**：`docs/uos/U6_REPORT_TEMPLATES_ACCEPTANCE.md`。
- **未闭环**：UOS 20 1032 实机验收（WPS/永中打开与 `w:eastAsia` 排版、字体回退提示、导出失败恢复、复核职责分离全流程）。

### U7｜信创生态与离线部署加固（进行中，2026-12-21 补入成果）
- **成果**（任务评论 2026-12-20 23:54）：`/workspace/u7-hardening/` 交付：离线约束审计脚本+证据、多架构构建/依赖本地化脚本+证据、UOS 专项安全加固测试矩阵、CI 离线守门配置、交付报告。
- **五条退出门槛结论**：
  - 门槛2 完全离线：静态通过（两分支零网络依赖/updater/上传/远程解析，SQL 零连库零执行），实机断网待测；
  - 门槛3 无远程路径：静态通过，但发现 **1 项待修缺陷**——`integration` 分支 `tauri.conf.json` CSP 仍白名单 `fonts.googleapis.com`/`fonts.gstatic.com`（`uos/tauri1` 已收敛，无此问题）；
  - 门槛4/5 缺陷清零与安全测试：逻辑层 197 测试覆盖篡改/损坏/符号链接/越界；补齐 6 类 UOS 场景矩阵，D-05 磁盘不足、D-06 中断恢复为明确缺口；本地无 webkit 无法 cargo test，待 CI/实机；
  - 门槛1 多架构：仅 x86_64（兆芯）有产物与实机历史证据，aarch64/LoongArch 无 CI lane 与真机产物，属硬缺口。
- **未闭环**：代码在独立沙箱**未入库**；修 integration 分支 CSP、依赖 vendor 本地化、补 aarch64/LoongArch CI lane、UOS 20 1032 执行测试矩阵并清零高危缺陷。

### U8｜UOS 候选版与实机验收发布（进行中，2026-12-21 启动）
- **任务状态变化**：12-21 11:17 由「待开始」变为 **running**，并拆出 4 个待开始子任务：
  - **U8-A 产物构建与发布校验**（`r7Fv7S`）— 对齐 G-4（deb/AppImage、x86_64/aarch64、SHA-256、版本冻结与回滚）
  - **U8-B UOS 20/23 实机安装与生命周期验收**（`rHEIXo`）— 对齐 AC-01~08、G-1
  - **U8-C 真实审计项目端到端验收**（`r6YLI1`）— 对齐 AC-19~33、G-2/G-5
  - **U8-D 发布文档定稿与质量门禁**（`rhzeFQ`）— 对齐 G-3/G-6/G-7
- **发布文档包**（工作区 `/workspace/U8-UOS发布包/`，当前沙箱不可见、**未入库**）：`00-发布就绪度评估.md`（Go/No-Go = 🔴 **NO-GO**）、`01-发布说明.md`、`02-变更历史.md`、`03-已知问题.md`、`04-用户指南.md`、`05-开发者上手.md`、`06-实机验收矩阵.md`（机型 M1–M7 + 用例 AC-01~AC-40 + 门槛 G-1~G-7）。文档中版本号/哈希/机型结果均标注「待填」，未伪造验收通过。
- **结论**：前置门槛（Windows 第 10 轮稳定版实机验收 + A–J 冻结）尚未满足 → **NO-GO**；状态保持 running、不标记完成。
- **未闭环**：U8-A~D 全部待开始；文档未入库；实机验收未做。

### 附：12-21 项目组成果同步汇总（项目盘 + 留言）
| 任务 | 同步位置 | 内容 |
|---|---|---|
| 总览 | 项目盘「统信UOS20适配成果」`fwQVtrRxIwoP` | `UOS_DEVELOPMENT_PLAN.md` v0.6、`UOS_FEATURE_MATRIX.md`、`uos20-tauri1-migration.patch`、`audit-project-manager_0.1.0_amd64.deb`（3,820,048 B）+ `.sha256` |
| U2 | 留言 11:20 + 本地 `/workspace/audit-project-manager-u2` | `u2/dde-desktop-compat`（未推送）、`/workspace/U2-交付说明.md` |
| U3 | 项目盘「U3-文件系统与路径安全适配-成果同步-20261221」`fqgQhZvalyAV` | 成果包 tar.gz + 成果说明 md |
| U4 | 项目盘根 `cQpFccQqYZNQ` | `U4_UOS项目管理与持久化回归用例清单.md`（15 条用例） |
| U5 | 项目盘「U5核心功能回归」`flsGKUwSVdmV` | `U5_验收记录.md` + `u5-core-regression.patch`（对应 71cac9c） |
| U6 | 项目盘「U6 成果模板与导出（2026-12-20）」`fDWhHmDeRHQy` | 验收文档、`U6-验收证据.zip`、界面截图、DOCX/XLSX 样例 |
| U1/U7 | — | 12-21 无新增同步记录 |

---

## 四、与 ROADMAP 十轮计划的对照

- 项目总纲明确：**UOS 是 Windows 稳定版之后的后续平台阶段，不挤占 Windows 十轮交付，不计入 Windows 十轮**。
- Windows 主线近期进展（供参考）：PR #57（第 2/3 轮资料与 SQL 集成）、#51（不可变版本历史）、#47（项目驾驶舱/Word 导出）、#49/#48（持久化）。**12-21 更新**：develop 已并入第 1–8 轮整合代码（commit `338dd4a` 等），并新增 Office/WPS 预览线（PR #109/#110）与第 9–10 轮准备文档；**PR #75 已合并**（`feat(assets): integrate bulk metadata and manifest export`）。
- **UOS 相关 GitHub 事实（12-21 核对）**：PR #34（UOS 20 功能合入 Tauri 2 主干）**已合并**；tag `v0.1.0-uos20` 已打；`uos/tauri1`、`uos/uos/tauri2-multiarch` 分支已推送；**原 U4/U5/U6 的 PR #72/#73/#74 与 develop 存在整文件冲突、无法合并，已按「以 develop 为基线重做」关闭**；重做成果为 **PR #113**（`feat/u4-u5-u6-develop-rework-2026-12-21`，base `develop`，本地 commit `a0ab4ee` + `84fdd3f`）；**PR #113 已于 2026-12-21 15:35 合并进 `develop`（`dca4ec9`），合并后 `cargo test --lib` 225 passed**。
- ROADMAP 中「Later platform phase — UOS」仍为未勾选状态（develop 的 `docs/ROADMAP.md` 未同步）——建议在本轮 PR 合并后同步更新该条目。
- 本轮新增 PR：#72（U5）、#73（U6）、#74（U4）曾指向 `develop`，因与 develop 并行实现冲突已于 12-21 关闭；重做新 PR **#113** 指向 `develop`。

---

## 五、风险与建议

| 优先级 | 事项 | 建议动作 |
|---|---|---|
| P0 | 全部阶段卡在 UOS 实机验收 | 在兆芯 UOS 20 1032 目标机执行各阶段验收清单，回填证据；容器/CI 通过不能替代 |
| P0 | U8 已启动但结论 NO-GO | 前置：Windows 第 10 轮稳定版实机验收 + A–J 冻结；再推进 U8-A~D；发布文档包未入库 |
| P0 | U4/U5/U6 已入库，待 UOS 20 1032 实机验收 | PR #113 已合并（`dca4ec9`），#72/#73/#74 已关闭；Windows 测试安装包见 Release `test-build-latest`（`docs/TEST_BUILD.md`），UOS 包仍为 `v0.1.0-uos20` |
| P1 | U2 新成果未推送 | `u2/dde-desktop-compat`（`46997dc`/`8594156`）仅在本地，需推送开 PR |
| P1 | U3 `fsvault`、U7 `u7-hardening` 未入库 | 将两处独立沙箱工程代码推送到仓库对应分支（U7 需先修 CSP 缺陷）；U3 成果包已存项目盘 |
| P1 | U7 aarch64/LoongArch 硬缺口 | 补 CI lane 与真机安装产物；修 integration 分支 CSP 远程字体白名单 |
| P1 | U1/U2 新版 deb 待复测 | 复测 PDF/DOCX/XLSX 预览、fcitx 输入、文件对话框、GPU 合成，回填截图/日志 |
| P1 | 四项功能未回移 Windows 分支 | 将 `uos/tauri1` 的 DOCX/XLSX 预览、文件地图、完整性报告、检索深链回移到 `uos/tauri2-multiarch` |
| P2 | ROADMAP 状态未更新 | 更新 `docs/ROADMAP.md` 的 UOS 条目与十轮表格，关联实际 CI run / 实机证据 |

---

## 六、本次同步说明（2026-12-21）

- 本文档同步了**本轮新实现/补齐的成果**：U4/U5/U6 已按 develop 基线重做并开 PR #113（原 #72/#73/#74 已关闭），U7 离线加固成果补入汇总。
- U5/U6 代码为**按任务评论成果描述重新实现**，后又因与 develop 冲突按「以 develop 为基线重做」重写；现测试数为全量 `cargo test --lib` 225 passed（U4 40 + U5 5 + U6 50 + 其他）。
- 因沙箱无 GitHub CLI 凭据（`git push` 报 `could not read Username`），代码通过 GitHub MCP 接口以文件内容方式推送到分支；PK 已回读校验内容完整无损。
- U3 `fsvault`、U7 `u7-hardening` 仍在独立沙箱、未入库，需后续在具备源码的环境中推送。
- 文档严格区分「容器/CI 已验证」与「UOS 实机待验证」，不将未验收代码虚报为完成。

---

## 七、12-21 12:16 复核增补（本次更新）

- **U8 状态**：从「待开始」更正为 **进行中（running）**，拆出 U8-A~D 四个待开始子任务；发布文档包已产出（`/workspace/U8-UOS发布包/`），结论 **NO-GO**（前置门槛未满足）。
- **U2 新成果**：`u2/dde-desktop-compat`（本地未推送）——desktopCompat、deb 打包目标、56/56 Node 测试、cargo test 20/20。
- **UOS 20 适配 v0.1.0**：PR #34 已合并、tag `v0.1.0-uos20` 已发布、deb + sha256 在项目盘「统信UOS20适配成果」。
- **项目盘同步目录**（12-21 11:20–11:23）：U3、U4、U5、U6、UOS20 适配成果共 5 处；U1/U7 无新增。
- **GitHub 现状**：PR #72/#73/#74 已关闭（与 develop 冲突不可合并）；重做 PR #113 **已合并**（base `develop`，合并提交 `dca4ec9`）；PR #112 已合并（`082bd13`）；develop 已含第 1–8 轮整合 + Office/WPS 预览线（PR #109/#110），PR #75 已合并。
- 全部 8 个阶段仍 running、0 个完成；卡点仍是 UOS 20 1032 实机验收。

---

## 八、12-21 16:25 复核增补：PR #113 合并、测试安装包、分支清理

- **PR #113 已合并**：2026-12-21 15:35 合并进 `develop`（合并提交 `dca4ec9`，父提交 `082bd13` + `6165bca`；10 commits / 25 files）。U4/U5/U6 代码与测试正式入库；合并后在 `develop` 复跑 `cargo test --lib` **225 passed / 0 failed**。
- **测试安装包（Windows）**：`windows-build.yml` 的 `package-windows` 在 `push develop` 时也构建，并把 NSIS `.exe`、MSI `.msi` 与 `SHA256SUMS.txt` 发布/覆盖到滚动预发布 Release `test-build-latest`（https://github.com/chase920/audit-project-manager/releases/tag/test-build-latest）。下载、校验与测试范围见 `docs/TEST_BUILD.md`。**UOS 安装包不在该流水线内**，仍为 Release `v0.1.0-uos20` 的 deb（Tauri 1.8 / `uos/tauri1`）。
- **分支清理**：新增 `.github/workflows/branch-cleanup.yml` + `.github/branch-cleanup-allowlist.txt`，只删除清单列出的分支（保护 `develop`/`main`/`uos/*` 与仍有 open PR 的分支）。本轮清单：27 个已合并 PR 分支 + 52 个已关闭未合并的旧尝试分支 + 1 个一次性 ci 分支，共 80 个；执行后远程分支 109 → 30，保留 round5–8（后续集成用，15 个）、`uos/*`（3 个）、6 个 open PR 分支、4 个无 PR 分支（`round1/workspace-state-persistence`、`round2/asset-import-progress`、`round4/log-templates-timeline`、`round5/anomaly-evidence-chain-clean`）以及 `develop`/`main`。
- **资产名修复**：首个 `test-build-latest` Release 的资产名被 GitHub 剥离中文（变成 `_0.2.0-2_x64-setup.exe` / `_0.2.0-2_x64_zh-CN.msi`），与 `SHA256SUMS.txt` 中记录的文件名不一致。已在 PR #116（`fix/test-build-ascii-assets-2026-12-21`）中改为：CI 先把安装包复制到 `release-assets/` 并重命名为 `audit-project-manager_<version>_x64-setup.exe` / `audit-project-manager_<version>_x64_zh-CN.msi`，再计算哈希与上传；刷新 Release 时先 `gh release delete --cleanup-tag` 再 `gh release create`，避免旧的中文名资产残留。
- **仍未闭环**：U1–U8 全部卡在 UOS 20 1032 实机验收；测试包 ≠ 实机验收证据。
