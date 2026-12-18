# 统信 UOS 20 专业版（1032）适配开发规划（v0.6）

> 仓库：`chase920/audit-project-manager`
> 规划基线：`feat/sqlite-project-foundation @ 7ac6ddc`（191 个 Rust 测试；CI run 50216774791 success）
> 目标机（2026-12-18 用户提供系统信息截图 + `check-uos20-env.sh` 实机输出，见 §0.1）：
> - **统信桌面操作系统 20 专业版（1032），64 位，已激活**
> - **内核 `4.19.0-amd64-desktop`**
> - **处理器 ZHAOXIN KaiXian KX-U6780A @ 2.7GHz（兆芯 x86_64）**
> - **内存 16 GB（15.2 GB 可用）**
>
> 版本说明：v0.1 以 UOS V25 为目标；按用户确认，**首期唯一目标是 UOS 20 专业版 1032，适配成功后再考虑 UOS V25 及更新版本**。
> 本文区分“已在沙箱容器验证”“仓库文档/外部资料”“已获 UOS 实机证据（预检输出 + 用户确认的安装/启动）”“待 UOS 实机验证”。**目标机已安装并启动过上一版 deb；细节验收（§7）尚未完成**。

---

## 0. 最新状态（2026-12-18 20:15 更新）

### 0.5 合并回 Tauri 2 主干 / PR / Release（本次）

- **背景**：`feat/sqlite-project-foundation` 在 UOS 分支分叉后新增 6 个提交（`0026a2a`：原生项目注册表、SQL ZIP 归档、Office 预览、SQL 运行筛选、文件目录原子导出、备份恢复矩阵），不能简单回移（会把主干从 Tauri 2 降级为 Tauri 1）。
- **做法**：以 Tauri 2 主干 `0026a2a` 为基线，反向合并 `uos/tauri1`（`95f6e81`），只移植 UOS 功能增量，**保持 Tauri 2 与 Tauri 2 前端 API**。冲突文件 `Cargo.toml`/`lib.rs`/`App.tsx`/`styles.css` 已逐一解决；补全 `uos20` feature 声明（`default=[]`、`uos20=["dep:base64"]`，默认关闭走 `tauri::ipc::Response`）。
- **merge commit**：`integration/uos-feat-merge-2026-12-18 @ db35e13`（双父提交），已推送。
- **PR #34**：`integration/uos-feat-merge-2026-12-18` → `feat/sqlite-project-foundation`，标题 `feat(uos): integrate UOS 20 features onto Tauri 2 foundation`，state=open（非 draft）。
  https://github.com/chase920/audit-project-manager/pull/34
- **CI 验证（已通过 ✅）**：run `50294917674`（head `27caf21`）`conclusion=success`——`Frontend and Rust verification`（Windows：前端构建 + clippy + check + test）与 `Unix path and symlink regression tests`（Ubuntu 22.04 + `libwebkit2gtk-4.1-dev` + `cargo test`）两条 lane 均 success。PR #34 `mergeable=true`、`mergeable_state=clean`。
  - **过程中修复的两处合并回归**（由 CI 暴露，本地静态检查未发现）：① `generate_handler!` 注册了 `export_sql_archive`/`load_project_registry`/`save_project_registry` 但三个 `#[tauri::command]` 包装函数在冲突解决中丢失 → 从基线恢复；② 误带入 Tauri 1 格式的 `tauri.linux.conf.json`（含 `desktop.hbs`），被 Tauri 2 build script 报 `unknown field` → 删除（在所有分支均不存在、无人引用，UOS 打包在 `uos/tauri1` 分支用自己的 Tauri 1 配置完成）。
  - 本地因宿主为 Ubuntu 24.04 且缺 `javascriptcoregtk-4.1` 无法跑 Tauri 2 `cargo test`；已通过 `npm run build`、`npx tsc -b`、`cargo metadata`。
- **Release**：`v0.1.0-uos20`（tag 指向 `db35e13`），资产 `audit-project-manager_0.1.0_amd64.deb`（3,820,048 bytes）与 `.sha256`，deb 以资产分发不入库。
  https://github.com/chase920/audit-project-manager/releases/tag/v0.1.0-uos20
- **注意**：远端另有 5 个本账号早前的 draft PR（#1/#9/#31/#32/#33，其中 #31/#32 是另一套 `office_preview.rs` 实现），与本次 UOS 集成无关，未改动。

### 0.1 实机预检结论（用户回传 `check-uos20-env.sh` 输出）

| 项目 | 实机实测值 | 与之前文档假设的差异 / 影响 |
|---|---|---|
| 系统 | UnionTech OS Desktop 20 Pro（Debian 10.8 基础），x86_64，内核 `4.19.0-amd64-desktop` | 一致 |
| glibc | 2.28.14-1+dde | 一致 |
| **WebKitGTK** | **`libwebkit2gtk-4.0-37 2.30.6-1~deb10u1`**、`libjavascriptcoregtk-4.0-18 2.30.6` | **关键偏差**：文档假设为 2.36.4，实机是 **2.30.6**（约 Safari 13.1 代系）。`flex gap`、`inset`、`structuredClone` 等均不可用 → 见 §0.2 修复 |
| GTK / libsoup | `libgtk-3-0 3.24.5.7-1+deepin`、`libsoup2.4-1 2.64.2-2` | 一致 |
| CPU / 内存 | ZHAOXIN KaiXian KX-U6780A @ 2.7GHz（8 核）、15 GiB | 一致 |
| GPU | Zhaoxin ZX-E C-960 GPU（兆芯集显） | 需实机验证合成模式（白屏/闪烁 → `WEBKIT_DISABLE_COMPOSITING_MODE=1`） |
| 输入法 | fcitx（`XMODIFIERS=@im=fcitx`、`GTK_IM_MODULE=fcitx`、`QT_IM_MODULE=fcitx`） | 需实测中文输入与候选框定位 |
| 中文字体 | 阿里巴巴普惠体 2.0、方正系列、汉仪系列、宋体 SimSun、黑体 SimHei、楷体 KaiTi、仿宋 FangSong、隶书 LiSu 等；**没有 Noto Sans CJK SC** | 字体栈已补 UOS 实际字体（见 §0.2 #4） |
| 已安装版本 | `audit-project-manager 0.1.0`，`/usr/bin/audit-project-manager` 9,118,312 bytes | 旧版 deb 在实机可装可启动（用户已确认） |

### 0.2 WebKitGTK 2.30 兼容修复（提交 `9076f6a`，`uos/tauri1` 分支）

| # | 问题（WebKitGTK 2.30 / Safari 13.1 代系） | 修复 |
|---|---|---|
| 1 | **无 `structuredClone`**：PDF.js 3.11 主构建在 `getDocument` 路径直接调用 → 打开 PDF 预览即报错 | `PdfPreviewModal.tsx` 改用 `pdfjs-dist/legacy/build/pdf` 与 `legacy/build/pdf.worker.min.js`（legacy 构建内置 core-js polyfill）；`AnnotationMode` 等类型同步从 legacy 入口导入 |
| 2 | **flex 容器不支持 `gap`**（Safari 14.1+ 才有）：工具栏/表单/卡片内元素粘连、无间距 | `main.tsx` 运行时用探针检测 `row-gap` 是否生效，不支持时给 `<html>` 加 `no-flex-gap` 类；`styles.css` 为 57 条 flex+gap 规则生成 `.no-flex-gap X > * + *{margin-left/…}` 回退（纵向 `flex-direction:column` 用 `margin-top`）；内联 flex 样式的容器加 `data-fg="N"` 属性（12 处：`App.tsx`、`AuditTaskWorkspace.tsx`、`ProjectBackupWorkspace.tsx`），CSS 按 `N` 生成 margin 回退 |
| 3 | **不支持 `inset` 简写**（Safari 14.1+）：模态遮罩层不会铺满全屏 | `PdfPreviewModal.tsx` 等处的 `inset: 0` 展开为 `top/right/bottom/left: 0`；`styles.css` 中 `inset` 全部展开 |
| 4 | 字体栈首选 `DM Sans`/`Noto Sans SC`，但实机无 Noto Sans CJK SC | 字体栈改为 `'DM Sans','Noto Sans SC','Source Han Sans SC','Noto Sans CJK SC','Microsoft YaHei','WenQuanYi Micro Hei',…`，并追加 UOS 常见字体（SimSun/SimHei/KaiTi/FangSong/阿里巴巴普惠体等）作最终回退 |
| 5 | Vite 构建目标 `["es2020","safari15"]` 对 Safari 13.1 仍偏高 | 下调为 `["es2019","safari13.1"]` |
| 6 | `:focus-visible` / `aspect-ratio` / `:has()` / `clamp()` | 已核查，使用数量为 0，无需处理；`color-mix()` 早在上一轮已改为 `rgba(82,105,216,.2)` |

> 以上 1–5 的代码改动**仅存在于 `uos/tauri1` 分支**（Windows 走 Tauri 2/WebView2，无需这些回退）；`uos/tauri2-multiarch` 不需回移，但两分支的前端差异因此扩大，后续合并时以 `uos/tauri1 → uos/tauri2-multiarch` 方向处理即可（回退逻辑对 WebView2 无害，可选择保留）。
>
> **说明**：`detectFlexGapSupport()` 的探针在部分无头渲染环境下也可能返回“不支持”（如 §0.3 的 Chromium 无头复核），此时页面会进入 `no-flex-gap` 回退分支；回退用 `> * + *` 加 margin，视觉上与 gap 等价（间距值一致），但在支持 gap 的浏览器上两者叠加时会出现“间距翻倍”的风险——本版设计中两者互斥（同一时刻只有一个生效，因为选择器只在 `no-flex-gap` 类存在时命中），故无叠加问题。**实机若出现间距偏大或偏小，请截图回传以便修正。**

### 0.3 构建与验证状态

- **最近一次重建（`uos/tauri1 @ 4918959`，Debian 10 容器，2026-12-18 18:54）**：`cargo test --lib` **197 passed / 0 failed**（含本轮新增 `document_text_preview` 3 个、`export_integrity_report` 2 个、`ipc_registry_tests` 1 个）；`npm run build` 通过；deb 为 **3,820,048 bytes**，`Installed-Size 9277`，`Depends: libwebkit2gtk-4.0-37, libgtk-3-0`，SHA-256 `6787016725183cd30fa6f30b92a3de79b8385ef1d17a9b8d40e893ab66fc94d0`。新增前端分块：`DocumentPreviewModal-BJqbF6ku.js`、`FileMapWorkspace-C_0QlyI7.js`、`mammoth.browser.min-DxCQueLt.js`。
- **本轮新增功能（`d5dfa78`，见 §0.6）**：DOCX/XLSX 只读预览、文件地图视图、完整性报告导出、检索结果深链。
- **待实机复测（新版 deb 装上后）**：DOCX/XLSX 预览（重点，含含表格的 Word 与多 sheet 表格）、文件地图筛选与 CSV 导出、完整性报告导出、检索结果点击跳转；以及上一轮仍待复测的 PDF 预览、fcitx 中文输入、文件对话框、备份/恢复、三主题与缩放下布局间距、兆芯 GPU 渲染。
- **容器内启动冒烟（2026-12-18，上一版）**：Debian 10 容器 Xvfb 1366×900 下安装 deb（`/usr/bin/audit-project-manager` 9,150,984 bytes）并启动 9 秒后 `xwd` 抓图；界面完整渲染、无白屏，布局元素间距正常。**注意**：容器无中文字体，中文渲染为方块（环境限制，非应用缺陷）；容器无法验证 PDF 预览、fcitx 输入法、文件对话框与 GPU 合成。
- **前端 DOM 级复核（Chromium 无头 + 本地构建产物，2026-12-18）**：页面正常加载，标题「审计项目管理器」，无脚本异常；运行时探针 `detectFlexGapSupport()` 返回“不支持”（正好触发回退分支），`<html>` 已加 `no-flex-gap` 类；实测回退 margin 规则命中。本轮功能已在同一环境下用 Tauri 1 invoke mock 复测，结果见 §0.6。

### 0.4 双分支结构（不变）

| 分支（已推送至 GitHub） | 桌面壳 | 目标平台 | 关键差异 |
|---|---|---|---|
| `uos/tauri2-multiarch`（`97f5a1a`、`901b572`、`73bd475`） | Tauri 2.2 | **Windows（NSIS/MSI）**、未来 UOS V25 等新版本 | `uos20` 特性默认关闭；`read_project_pdf` 返回 `tauri::ipc::Response`；PDF.js 6；CSP 已收口；补齐 32/128/256/512 PNG 与 `icon.png`；Linux 打包配置 + `scripts/` + `uos20-build.yml` |
| `uos/tauri1`（`ffa5c94`、`afa0371`、`9076f6a`、`81b0c48`、`d5dfa78`、`4918959`） | Tauri 1.8 | **UOS 20 专业版 1032（webkit2gtk-4.0）** | 由 `uos/tauri2-multiarch` 之上的提交派生；`uos20` 为默认特性（`read_project_pdf` 返回 Base64）；Tauri 1 前端 API；PDF.js 3.11 legacy 构建；`vite` 目标 `es2019/safari13.1`；WebKit 2.30 的 flex gap / inset 回退；`color-mix` 回退 |

- 两分支业务代码（`document_preview.rs` / `lib.rs` / `PdfPreviewModal.tsx` 双模式）仍收敛，合并方向 **`uos/tauri1` → `uos/tauri2-multiarch`**。
- 实机进度：最早的 Spike 版 deb 与 `81b0c48` 的外观缩放版均已在 UOS 20 1032 实机安装启动成功（用户确认，字体/间距问题已通过外观设置解决）；本版（3,820,048 bytes，`d5dfa78` + 测试 `4918959`）为新增四项功能后的重建，**待实机复测**。

### 0.5 外观与字号设置（新功能，提交 `81b0c48`）

- **背景**：UOS 实机反馈“界面字体太小、间距太大”。新增设置入口（侧栏底部「设置」→ 弹窗「界面与字号」），三项独立调节，保存在 `localStorage`（键 `apm-appearance`），启动时在首屏渲染前应用（`src/main.tsx` 调 `applyAppearance(loadAppearance())`）。
- **实现方式**：`src/styles.css` 中字号/行高（`font-size`/`line-height`）与间距（`padding`/`margin`/`gap` 及方向变体）的 px 值全部改为 `var(--fs-N)` / `var(--sp-N)`；`:root` 给出默认值（13 个字号 token：7–27px；31 个间距 token：1–49px）；`src/scaleTokens.ts` 由转换脚本生成同名数组，供运行时遍历重设。
- **不依赖 `calc()` 乘法**（WebKit 2.30 不支持），运行时用 `style.setProperty` 直接写具体像素值。
- **内联样式**：`App.tsx`、`AuditTaskWorkspace.tsx`、`PdfPreviewModal.tsx`、`ProjectBackupWorkspace.tsx` 中数值型 `fontSize/gap/margin*/padding*` 与字符串型 `padding: "12px 14px"` 一并改为变量（误转换的 `--sp-0` 已还原为 `0`）。

| 控件 | 档位 | 实现 | 影响的属性 |
|---|---|---|---|
| 字体大小 | 标准 100% / 较大 115% / 大 130% / 特大 150% | 覆盖 `--fs-*` | 只改字号（行高随字号比例），不改间距与控件尺寸 |
| 界面大小 | 90% / 100% / 110% / 125% / 140% | `body` 的 `zoom`；先探测 `zoom` 再探测 `-webkit-zoom`，两者都不支持则退化为同时放大字号与间距 | 整体等比放大（文字、间距、图标、控件） |
| 间距 | 紧凑 80% / 标准 100% / 宽松 120% | 覆盖 `--sp-*` | 只改 padding / margin / gap |

- 弹窗自带预览区，并提供「推荐设置」（字体 115% + 间距 80%）与「恢复默认」。
- `zoom` 会把 `100vh` 的物理高度放大 `uiScale` 倍，已用 `--app-viewport-h`（`100 / uiScale vh`）反向补偿，避免 125% 时窗口总是出现滚动条。
- 新样式（`.setting-row` / `.segmented` / `.appearance-preview` 等）均带 `.no-flex-gap` margin 回退，兼容 WebKitGTK 2.30。
- **验证**（Chromium 无头 + 构建产物，1366×900）：默认 h1 27px、导航 12px、卡片 padding 17px 17px 15px；选「大 + 紧凑」后 h1 31.05px、导航 13.8px、卡片 padding 13.6px 13.6px 12px；界面 125% 时 `body` zoom=1.25；刷新后设置保持；无控制台报错。容器内安装 deb 启动正常。

### 0.6 需求清单推进：四项功能（提交 `d5dfa78`，回归测试 `4918959`）

> 用户指示“按项目库里的需求清单继续开发”。仓库内没有名为“需求清单”的独立文件，因此以 `docs/ROADMAP.md` 中未勾选的条目为清单，选取本轮可在一轮内闭环的四项；全部仅为 `uos/tauri1` 分支增量，未改动业务数据模型与 SQLite schema。

| # | ROADMAP 条目 | 实现 | 关键点 |
|---|---|---|---|
| 1 | `DOCX / XLSX preview` | 新增 Tauri 命令 `read_project_document`（`src-tauri/src/document_text_preview.rs`）+ 前端 `DocumentPreviewModal.tsx`（`React.lazy`） | 路径校验与 PDF 预览同级别：项目路径必须绝对、项目根/`.audit`/`project.db` 拒绝符号链接、拒绝 `..`/绝对路径/反斜杠/NUL、逐级 `symlink_metadata` 拒绝符号链接、canonicalize 后必须仍在项目根内；仅 `docx`/`xlsx`；空文件与 >50 MB 拒绝；校验 ZIP 魔数 `PK\x03\x04`、`[Content_Types].xml`、docx 需 `word/document.xml`、xlsx 需 `xl/workbook.xml`，拒绝任意 ZIP 冒充；读取用 `File::open` + `take(MAX+1)` 缩小 TOCTOU 窗口。UOS 构建（Tauri 1）返回 Base64 `String`，Windows 分支返回 `tauri::ipc::Response`。前端：docx 动态加载 `mammoth`（`convertToHtml`），保留标题/列表/表格/图片（图片为内联 base64）；xlsx 用 `xlsx` 读为二维数组，每表最多 500 行、最多 60 列，多 sheet 时提供“上一张 / 下拉 / 下一张”，表格外层可横向滚动。资料列表按扩展名显示“预览文档 / 预览表格 / 预览 PDF”按钮。 |
| 2 | `File map visualization` | 新增侧栏视图“文件地图”（`FileMapWorkspace.tsx`，`React.lazy`）+ 命令 `build_project_catalog` / `export_project_file_catalog`（后端 `project_catalog.rs` 为既有模块，本次接通前端） | 筛选：关键词、分类（公共资料/专门资料/项目成果/项目文件/其他文件）、扩展名、最小/最大字节、结果上限、是否计算 SHA-256（默认关闭）。汇总条显示项目目录名、文件总数、总大小、当前显示数，并提示跳过符号链接/特殊文件/截断。左栏按目录聚合（文件数 + 大小），右栏表格列出文件/分类/大小/层级/修改时间/SHA-256 前 12 位。支持“导出 CSV 清单”（走系统保存对话框）。 |
| 3 | `Exportable integrity report` | 新增命令 `export_integrity_report`（`project_reports.rs`）+ 完整性检查区的“导出完整性报告”按钮 | 复用 `project_insights::integrity` 的 14 项指标与问题清单，输出 UTF-8 Markdown：标题、生成时间、检查时间标识、结论、指标表、“问题清单”编号列表（无问题则一句“未发现…”）；输出路径校验沿用 `validate_output`（不得落在项目内、必须 `.md`）。 |
| 4 | `Search result deep links`（基础版） | `ProjectInsightsWorkspace` 的检索结果可点击/回车，回调 `App.tsx` 的 `jumpToEntity(entityType, id)` | `asset` → 回首页并重新拉取资料列表后滚动定位 `[data-asset-id]`；`daily_log` → 日志视图；`anomaly` → 异常视图选中并滚动；`deliverable` → 成果视图选中并滚动；`audit_task` → 任务视图选中（轮询等待列表渲染）；`sql_script`/`sql_run` → SQL 视图选中对应脚本或运行记录。目标已不存在时给出提示“该资料已不存在，可能已被移除。”。 |

- **验证（Debian 10 容器）**：`cargo test --lib` 197 passed；`document_text_preview` 3 个测试（正常读取 docx/xlsx、拒绝越界/绝对路径/非支持扩展名、拒绝伪内容与空文件）、`project_reports` 2 个新测试（正常项目导出完整性报告、拒绝不安全目标与非 `.md` 扩展名）全部通过。
- **新增回归测试 `ipc_registry_tests`（`4918959`）**：使用 `tauri::test::mock_builder` + `get_ipc_response` 把 **真实 invoke 载荷** 送进 `generate_handler!`，断言 `read_project_pdf`、`read_project_document` 被分发（前者返回 Base64 载荷，后者对 PDF 路径返回“仅支持 DOCX / XLSX”业务错误而非 `command not found`），并逐一确认 59 个命令中没有任何一个返回 `not found`，同时确认未知命令确实返回错误。**背景**：静态 `strings` 扫描曾发现 `read_project_pdf` 不在命令名串联字符串中，误报为“未注册”；反汇编确认是 LLVM 把命令名字面量合并到了另一字符串池地址（`0xa6a70`），`lea` 后 `movq $0x10` 表示 16 字节长度，再调用 `CommandArg::from_command`，命令实际可用。该测试可防止类似误判再发生。dev-dependency 仅为测试启用 `tauri/test` feature，不进入发布包。
- **前端 mock 验证（Chromium 无头 + `dist` + Tauri 1 invoke mock，1366×900）**：资料行按钮出现“预览文档 / 预览表格 / 预览 PDF”；DOCX 弹窗渲染标题、列表、1 张表格，文本完整；XLSX 弹窗 500 行、首行“账号/客户名称/余额（元）/风险等级”、sheet 下拉 `['账户明细','汇总']`、切到“汇总”显示“风险等级 账户数量 | 高 200 | 低 400”；文件地图 3 行、汇总条“项目目录：2026年度专项审计 | 文件总数：3 | 总大小：57.1 KB | 当前显示：3”、按“项目成果”筛选后 1 行；完整性检查后按钮 `['检索','立即执行完整性检查','导出完整性报告']`，检索结果 1 条点击后面包屑回到项目工作空间；疑点结果点击后面包屑为“异常数据与疑点”且 `.anomaly-item.active` 命中。全程无 pageerror（仅 favicon 404）。**说明**：该验证用 mock 替代 Tauri 命令与 `save()` 对话框，只证明前端交互与命令参数传递正确；DOCX/XLSX 解析由 `mammoth`/`xlsx` 在真实浏览器内核中执行，WebKitGTK 2.30 实机表现仍待复测。
- **补充说明**：`mammoth@1.13.1` 与 `xlsx@0.18.5` 已加入 `package.json`/`package-lock.json`，补丁包含 lockfile。xlsx（SheetJS 社区版）已知在解析不可信文件时存在原型污染/资源消耗类公告，本场景文件均来自用户本地审计资料且运行在隔离的本地 WebView 中；后续若需要可换成 `exceljs` 等替代或加解析超时，已记录为后续评估项。

---

## 1. 结论摘要

1. **UOS 20 专业版 1032 属于 Debian 10 代系**：glibc 2.28、内核 4.19、WebKitGTK 4.0 系列。Tauri 2 在 Linux 上强制依赖 `libwebkit2gtk-4.1` / libsoup3，而 UOS 20 只有 `libwebkit2gtk-4.0`，**Tauri 2 无法在目标机运行**。
2. **主路线改为将桌面壳从 Tauri 2 降级到 Tauri 1.8.3**（Tauri 1 支持 webkit2gtk-4.0），Rust 业务代码、SQLite schema 与前端页面保持不变。一次迁移可同时服务 UOS 20 与 Windows（需回归 Windows CI/打包）。
3. **已在 Debian 10 容器（glibc 2.28 + webkit2gtk-4.0 2.36.4）完成可行性验证**：迁移后的前端构建通过，`cargo check` 通过，`cargo test` **191 passed / 0 failed**；并成功打出 `audit-project-manager_0.1.0_amd64.deb`（3,581,284 bytes，依赖 `libwebkit2gtk-4.0-37, libgtk-3-0`，最高 `GLIBC_2.28` 符号，容器内 `dpkg -i` 成功、`ldd` 无缺失）。该容器与 UOS 20 1032 同代（Debian 10 基础、glibc 2.28、webkit2gtk 4.0），**但不等于 UOS 实机验收；容器内仅在 Xvfb 下做过进程级启动冒烟（12 秒未退出），未做真实桌面交互验证**。
4. **剩余工作集中在打包与实机适配**：完整图标集、PDF.js 降级（6.x 需要 Safari 17+ API）、CSS `color-mix()` 回退、deb 包名/依赖/图标规范、CI 增加 Debian 10 构建 lane、Windows 回归、UOS 20 1032 实机验收。
5. **后续版本兼容**：Tauri 1 依赖的 `libwebkit2gtk-4.0-37` 在 Debian 12（UOS V25 同代）仍存在，理论上同一套 Tauri 1 代码可覆盖 UOS V25；届时以目标机实测为准，再决定是否升级回 Tauri 2。

---

## 2. 目标平台约束与影响

| 维度 | 目标机事实/推断 | 对开发与交付的影响 |
|---|---|---|
| 系统版本 | 统信桌面操作系统 20 专业版 1032（约 2021 年） | 软件源、glibc、WebKit 以 Debian 10 (buster) 为基础；**不能用 Ubuntu 22.04/24.04 构建发布包**（glibc 2.35/2.39 过高） |
| glibc | 2.28（Debian 10） | 构建镜像用 `debian:buster`（glibc 2.28）或目标机自身；产物需检查最高 `GLIBC_` 符号版本 |
| 内核 | 4.19.0-amd64-desktop | X11/DDE 桌面环境；无需 Wayland 特性；不依赖新内核 API |
| CPU | 兆芯 KX-U6780A，x86_64 | 使用 Rust 默认 `x86_64-unknown-linux-gnu` 基线即可；避免要求 AVX-512 等指令集 |
| GPU | 兆芯集显 | WebKitGTK 合成/渲染需实机验证（白屏、闪烁）；准备 `WEBKIT_DISABLE_COMPOSITING_MODE=1` 等机器级排障开关 |
| WebKitGTK | 仅 4.0 系列；**实机 `libwebkit2gtk-4.0-37 2.30.6-1~deb10u1`**（沙箱 Debian 10 归档为 2.36.4，UOS 20 实机更旧） | 决定 **Tauri 1**；前端基线按 **Safari 13.1**；`color-mix()`、`inset`、flex `gap`、`structuredClone`、`Promise.withResolvers` 均不可用 → 已修复（§0.2） |
| 输入法 | 实机 fcitx（`XMODIFIERS=@im=fcitx`、`GTK_IM_MODULE=fcitx`、`QT_IM_MODULE=fcitx`） | 需实测中文输入、候选框定位、编辑器/搜索框兼容 |
| 字体 | 实机：阿里巴巴普惠体 2.0、方正/汉仪系列、宋体 SimSun、黑体 SimHei、楷体 KaiTi、仿宋 FangSong、隶书 LiSu；**无 Noto Sans CJK SC** | 字体栈已补 UOS 实际字体作回退（§0.2 #4），避免排版截断 |
| Node 22 | 已在本沙箱 Debian 10 容器验证可运行（v22.12.0） | 可在目标机或容器内开发构建；运行 deb 不需要 Node |
| Rust | 稳定版工具链可在 Debian 10 容器安装并编译本项目 | 可在容器或目标机本地编译；优先容器/CI 固定环境 |

---

## 3. 已完成的技术 Spike（2026-12-18，沙箱 Debian 10 容器）

> 说明：以下为**沙箱内的 Debian 10 容器**结果，用于验证“降级 Tauri 1 是否可行”，不是 UOS 20 1032 实机验收。容器环境：Debian 10 (buster)、glibc 2.28-10+deb10u3、`libwebkit2gtk-4.0-dev 2.36.4-1~deb10u1`、`libgtk-3-dev 3.24.5`、`libsoup2.4-dev 2.64.2`、Node v22.12.0、Rust stable。

### 3.1 迁移改动（分支 `uos/tauri1` 已推送至 GitHub；Tauri 2 侧同步改动见 §0）

| 文件 | 改动 | 原因 |
|---|---|---|
| `src-tauri/Cargo.toml` | `tauri 2` → `tauri 1.8`（feature `dialog-open`、`dialog-save`）；`tauri-build 2` → `1.5`；移除 `tauri-plugin-dialog`；新增 `base64 = "0.22"`；新增 `[features] custom-protocol = ["tauri/custom-protocol"]` | Tauri 1 使用 webkit2gtk-4.0；Tauri 1 对话框内置在 `tauri` feature 中；release 构建需要 `custom-protocol` |
| `src-tauri/src/lib.rs` | 移除 `.plugin(tauri_plugin_dialog::init())` 和 `#[cfg_attr(mobile, ...)]`；`read_project_pdf` 返回 `Result<String, String>` | Tauri 1 无插件初始化/移动入口宏；Tauri 1 **没有 `tauri::ipc::Response` 原始二进制返回** |
| `src-tauri/src/document_preview.rs` | PDF 读取结果改为 Base64 字符串返回 | 兼容 Tauri 1 IPC；**50 MB 上限下存在内存/耗时开销，需实测**，后续可换自定义协议优化 |
| `src-tauri/tauri.conf.json` | 改为 Tauri 1 schema：`build.devPath/distDir`、`package`、`tauri.allowlist.dialog.open/save`、`tauri.bundle`、`tauri.windows`、`tauri.security.csp`；CSP 移除 `fonts.googleapis.com` / `fonts.gstatic.com` | Tauri 1 配置格式；离线/无外网请求 |
| `src-tauri/capabilities/default.json` | 删除 | Tauri 2 专用权限文件，Tauri 1 不识别 |
| 前端 9 个 `.tsx` | `@tauri-apps/api/core` → `@tauri-apps/api/tauri`；`@tauri-apps/plugin-dialog` → `@tauri-apps/api/dialog` | Tauri 1 前端 API 路径 |
| `src/PdfPreviewModal.tsx` | 接收 Base64 字符串并解码为 `Uint8Array` 交给 PDF.js | 适配 Tauri 1 返回值 |
| `package.json` | `@tauri-apps/api` → `1.6.0`；`@tauri-apps/cli` → `1.6.3`；移除 `@tauri-apps/plugin-dialog` | Tauri 1 对应版本 |
| `vite.config.ts` | `build.target` 从 `chrome105` 改为 `["es2020", "safari15"]` | 老 WebKitGTK 兼容，避免生成过新 JS 语法 |
| 新增 `package-lock.json`、`src-tauri/Cargo.lock` | 锁定依赖 | 解决 APM-007 可重复构建；CI 可恢复 `npm ci` |
| 新增 `src-tauri/tauri.linux.conf.json`、`src-tauri/linux/audit-project-manager.desktop.hbs` | Linux 构建时覆盖 `productName` 为 `audit-project-manager`（合法 Debian 包名/二进制名）；自定义桌面入口保留中文 `Name=审计项目管理器`、`Categories=Office;Utility;`、`StartupWMClass`；`section=utils` | 中文包名会被 `dpkg` 拒绝；Windows 配置保持不变 |
| `src-tauri/icons/*` | 新增 1024×1024 主图标 `app-icon.png` 及 32/128/256/512 PNG，重生成多尺寸 ICO；`bundle.icon` 列全 | 原仅 32×32 兜底图标，桌面/包规范不满足 |
| `src/PdfPreviewModal.tsx` + `package.json` | `pdfjs-dist` 6.5.438 → **3.11.174**；worker 改为 `pdf.worker.min.js?url`；`page.render` 改用 `canvasContext`；`getDocument` 设 `isEvalSupported: false` | PDF.js 6 使用 `Promise.withResolvers` 等 Safari 17+ API；兼容 WebKit 2.36 与严格 CSP |
| `src/styles.css` | `color-mix(...)` 改为 `rgba(82,105,216,.2)` | WebKit 2.36 不支持 `color-mix`（Safari 16.2+） |

### 3.2 已执行命令与结果

| 检查 | 命令（容器内） | 结果 |
|---|---|---|
| 安装依赖 | `npm install --registry=https://registry.npmjs.org`（沙箱默认腾讯镜像报 EALLOWREMOTE，改用官方源） | 成功 |
| 前端构建 | `npm run build`（tsc -b && vite build） | **成功**（vite 6.4.6，1591 modules） |
| Rust 检查 | `cargo check --manifest-path src-tauri/Cargo.toml` | **成功** |
| Rust 测试 | `cargo test --manifest-path src-tauri/Cargo.toml` | **191 passed; 0 failed**（4.43s） |
| deb 打包 | `tauri build --bundles deb --config src-tauri/tauri.linux.conf.json`（Debian 10 容器） | **成功**：`audit-project-manager_0.1.0_amd64.deb`（3,581,284 bytes） |
| 包检查 | `dpkg-deb --info/-c`；容器内 `dpkg -i`；`ldd`；`readelf --version-info` | 包名/版本/架构合法；Depends `libwebkit2gtk-4.0-37, libgtk-3-0`；desktop `Name=审计项目管理器`；图标 32/128/256/512；安装成功；`ldd` 0 missing；最高 `GLIBC_2.28` |
| 启动冒烟 | 容器内非 root 用户 + `xvfb-run` 运行 `timeout 12 audit-project-manager` | 退出码 124（超时终止，说明进程持续存活）；仅有 accessibility/GTK 设置/drawable 警告；**未验证窗口内容与交互** |

> 未验证：Tauri 1 的 `open/save` 文件对话框在 GTK/WebKit 上的实际行为、Base64 大 PDF 性能、PDF.js 3.11 在 WebKit 2.36 的渲染、文本输入法、兆芯 GPU 渲染、真实 UOS 20 1032 安装/启动/GUI，以及降级后 Windows 安装包 CI/实机。

---

## 4. 迁移改造清单（已做 / 待做）

### 4.1 已完成（Spike 范围）

- 上述 §3.1 全部改动；前端 TypeScript 构建通过；Rust 全量单元测试通过。

### 4.2 待完成（其中 #1、#2、#3、#5 的代码已在 Spike 落地，见 §3.1/§5.3；仍需实机验证；其余待做）

| # | 事项 | 现状 | 改造内容 | 验收 |
|---|---|---|---|---|
| 1 | 完整图标集 | 仅 `icon.ico` + `build.rs` 生成的 32×32 `icon.png` | 设计 1024×1024 主图标；`npm run tauri icon` 生成 32/128/128@2x/256/512 PNG 与多尺寸 ICO；`tauri.conf.json` 的 `bundle.icon` 列全；确保 deb 内 `/usr/share/icons/hicolor/*/apps/` 齐全 | 桌面/Dock 图标清晰；商店/规范最低 128×128 满足 |
| 2 | 包名与桌面名 | `productName` 为中文「审计项目管理器」；Tauri 1 deb 对非 ASCII 包名可能报错 | 确定 deb 包名 `audit-project-manager`（小写 ASCII）；桌面显示名中文；必要时自定义 `.desktop` 模板（`Name=审计项目管理器`、`Categories=Office;Utility;`）或打包后处理 | `dpkg-deb --info` 包名/版本/架构合法；桌面菜单显示中文 |
| 3 | PDF.js 降级 | `pdfjs-dist 6.5.438` 使用 `Promise.withResolvers`（Safari 17.4+）等新 API，WebKitGTK 2.36 不支持 | 降到 `pdfjs-dist 3.11.174`（经查无 `withResolvers`/`structuredClone`）；调整 worker 引入路径与 `AnnotationMode` 等导入；验证页面渲染/缩放/分页 | UOS 20 1032 上 PDF 可正常预览 |
| 4 | PDF 二进制 IPC 优化 | 当前 Base64（50 MB → 约 67 MB 字符串） | 先实测耗时/内存；若不可接受，改为 Tauri 1 自定义协议（`register_uri_scheme_protocol`）或下调预览大小上限 | 50 MB PDF 预览不卡死；明确上限 |
| 5 | CSS 兼容 | `styles.css` 使用 `color-mix()`（Safari 16.2+） | 将 `color-mix(in srgb, var(--accent) 20%, transparent)` 改为 `rgba()`/预计算颜色；核对 `inset`、flex `gap`（Safari 14.1+，WebKit 2.36 支持） | UOS 20 实机三主题截图无样式缺失 |
| 6 | 字体 | 未内置字体，依赖 `DM Sans`/`Noto Sans SC` | 实机 `fc-list :lang=zh` 确认；缺失时声明 `fonts-noto-cjk` 依赖或内置开源字体子集；确认字号/行高 | 中文无乱码、无截断 |
| 7 | 文件对话框实测 | Tauri 1 `@tauri-apps/api/dialog`（GTK） | 实测目录选择、文件选择、另存为；中文路径、U 盘路径、取消 | 全部可用，取消不报错 |
| 8 | 跨 OS 项目兼容 | 相对路径以 `/` 入库；备份清单已归一 | 补“Windows 创建 → UOS 打开”回归用例（assets/deliverables/sql artifacts/备份 manifest）；大小写敏感文件名、ZIP 中文名 UTF-8；非 UTF-8 文件名显式拒绝 | Ubuntu/Debian CI 回归通过；手工迁移项目可读 |
| 9 | 输入法/高 DPI/主题 | 未验证 | 实测 fcitx 中文输入、Ctrl 快捷键、1.25/1.5/2.0 缩放、多屏、浅色/深色/石墨 | 无错位、无截断、候选框位置正确 |
| 10 | SQLite/WAL | bundled SQLite + FTS5 | 实机本地分区验证 WAL、备份复制、完整性检查；不支持 SMB/NFS 网络盘打开项目并写入文档 | 数据读写/备份恢复用例通过 |
| 11 | 权限/数据目录 | 项目目录由用户选择；不写 `$HOME` | 核对 deb 安装不写 `$HOME`、不装服务、普通用户启动；卸载不删除用户项目目录 | 符合 UOS 应用规范；卸载完好 |
| 12 | Windows 回归 | 降级 Tauri 1 会影响 Windows 构建/配置 | 用 Tauri 1 配置重跑 Windows `verify` 与 NSIS/MSI 打包；确认功能行为一致；若不允许影响 Windows，则需评估双分支维护成本 | Windows CI 全绿；安装包可产出 |
| 13 | CI 适配 | 现有 Unix lane 为 Ubuntu 22.04（glibc 2.35），且无 deb 打包 | 改为 Debian 10 容器 lane（见 §6）；新增 gated `package-uos20-deb` 作业 | CI 全绿；产物非空且校验 |
| 14 | 锁文件与依赖 | Spike 已生成 `package-lock.json`、`Cargo.lock` | 提交锁文件；CI 改 `npm ci`（或 `npm ci --registry=...`）；评估 `Cargo.lock` 锁定 | 删除锁文件可触发失败；构建可复现 |

---

## 5. 打包与分发（UOS 20 1032）

### 5.1 方案

- **首期主交付：amd64 deb**，在 **Debian 10 / UOS 20 1032 同代环境**构建（glibc ≤ 2.28）。**禁止**用 Ubuntu 22.04/24.04 直接产出发布包。
- 后续可选：如内网有 UOS 应用商店要求，补充 `DEBIAN/info` JSON（appid/name/version/arch/permissions）、四段版本号 `MAJOR.MINOR.PATCH.BUILD`、≥3 张 3:2 截图、隐私说明（本地存储、无遥测、不联网）、开发者认证；以提交时官方规范为准。
- 玲珑（Linyaps）在 UOS 20 1032 上未必预装，且先期目标是“能装能跑”，**不纳入首期**；如后续商店/跨版本分发需要再评估。

### 5.2 包规范要点

| 项目 | 要求 |
|---|---|
| 包名 | `audit-project-manager`（小写 ASCII） |
| 标识 | `com.auditprojectmanager.desktop`（倒置域名） |
| 架构 | 首期 `amd64`；后续 arm64/loongarch64 另评估（本目标机为 x86_64） |
| 依赖 | 实测闭包：`libwebkit2gtk-4.0-37`、`libgtk-3-0`、`libglib2.0-0`、`libsoup2.4-1` 等（以 Tauri deb 自动生成 + `ldd` 检查为准）；无托盘不带 appindicator |
| 安装路径 | 二进制 `/usr/bin/audit-project-manager`；资源 `/usr/lib/audit-project-manager/`；不写 `/etc` 系统配置 |
| 桌面入口 | `/usr/share/applications/com.auditprojectmanager.desktop`，中文 `Name`/`Comment`、`Categories=Office;Utility;` |
| 图标 | `/usr/share/icons/hicolor/{32x32,128x128,256x256,512x512}/apps/*.png` |
| 版本 | 应用版本 0.1.0；如商店要求四段则映射 `0.1.0.0` |
| 权限 | 普通用户运行，禁止 root 提权；不向 `$HOME` 直接写文件 |
| 校验/签名 | 产出 `.deb` + `.sha256`；如内部分发/商店要求 GPG 签名再补 |
| 构建环境 | Debian 10 容器（与目标机 glibc 2.28 一致）；检查产物最高 `GLIBC_` 符号版本 |

### 5.3 deb 打包实测结果（Debian 10 容器，非 UOS 实机）

- 产物：`audit-project-manager_0.1.0_amd64.deb`，3,581,220 bytes（约 3.4 MiB；首次 Spike 为 3,581,284 bytes，合并双模式代码后重建）。
- `dpkg-deb --info`：`Package: audit-project-manager`、`Version: 0.1.0`、`Architecture: amd64`、`Maintainer: Audit Project Manager Contributors`、`Section: utils`、`Depends: libwebkit2gtk-4.0-37, libgtk-3-0`、`Description: 本地优先的审计项目管理工具`。
- 包内文件：`/usr/bin/audit-project-manager`（9.1 MB）、`/usr/share/applications/audit-project-manager.desktop`、hicolor 32/128/256/512 图标；desktop 内容含 `Name=审计项目管理器`、`Exec=audit-project-manager`、`Categories=Office;Utility;`。
- 容器验证：`dpkg -i` 安装成功；`ldd /usr/bin/audit-project-manager` 缺失库 0 个；`readelf` 最高 `GLIBC_2.28`（与 Debian 10 / UOS 20 代系一致）。
- SHA-256：`93276246b4102649ca6f0399fc0f658f3b4ba4dfa797418d9974d6b352194fa8`。
- **实机**：同结构的上一版 deb（310e81c4…）已在 UOS 20 1032 实机 `dpkg -i` 安装并启动成功（用户截图）；本版仅重构了 PDF IPC 的双模式分支，容器测试 191 项通过，**尚未在实机复测 PDF 预览**。
- **边界**：真实窗口内容交互、文件对话框、输入法、字体、兆芯 GPU 渲染等仍需按 §7 矩阵逐项记录。

---

## 6. CI/CD 调整

现有流水线（foundation）：Windows `verify` + Ubuntu 22.04 `verify-unix-security`（`cargo test`）+ gated Windows 安装包。降级 Tauri 1 后需调整：

| 作业 | 触发 | 运行器 | 内容 |
|---|---|---|---|
| `verify-windows`（保留） | PR / push | `windows-latest` | 前端构建 + clippy + check + test +（gated）NSIS/MSI 打包 |
| `verify-debian10`（替换 Ubuntu 22.04 lane） | PR / push | GitHub `ubuntu-22.04` 上运行 `debian:buster` 容器 | 安装归档源依赖（`libwebkit2gtk-4.0-dev` 等）、Rust stable、Node 22；`npm ci`、`npm run build`、clippy、check、`cargo test`（含 Unix 符号链接用例） |
| `package-uos20-deb`（新增，gated） | 仅 `workflow_dispatch` / `v*` tag | `debian:buster` 容器 | `tauri build --bundles deb`；`dpkg-deb --info/-c`、`desktop-file-validate`、`ldd` 依赖检查、`sha256sum`；上传 artifact |

要点：
- GitHub 托管 runner 不能直接是 Debian 10；用 `container: debian:buster` 或 `docker run` 固定镜像，并在步骤内切换 `archive.debian.org`（https）源；长期建议把依赖镜像/rootfs 缓存到内网或私有 registry，避免归档源消失。
- `package-uos20-deb` 仅在发布检查点运行（遵循仓库“功能开发不为每次提交打包”的节奏）。
- 锁文件提交后统一 `npm ci`；Cargo 使用 `Cargo.lock`（`--locked`）。
- Windows 作业必须先经 Tauri 1 改造后回归通过，再合并主分支。

**Debian 10 容器内构建命令（本次验证用）：**

```bash
apt-get install -y build-essential curl wget file pkg-config \
  libwebkit2gtk-4.0-dev libgtk-3-dev librsvg2-dev libssl-dev libxdo-dev patchelf \
  libsoup2.4-dev libglib2.0-dev
npm ci   # 或 npm install
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build --bundles deb
dpkg-deb --info src-tauri/target/release/bundle/deb/*.deb
dpkg-deb -c src-tauri/target/release/bundle/deb/*.deb | head -60
```

---

## 7. 测试与验收矩阵（UOS 20 1032）

| 域 | 场景 | 期望 | 阶段 |
|---|---|---|---|
| 安装/升级/卸载 | 全新安装、覆盖升级、卸载 | 可启动；升级保留项目数据；卸载不删用户项目目录 | U3 |
| 桌面启动 | DDE 启动、窗口尺寸/标题、最小化恢复 | 正常显示中文标题，无白屏/闪烁 | U3 |
| 项目管理 | 新建/打开/切换/重启恢复；只读目录；符号链接项目；Windows 项目复制到 UOS | 正常或明确中文报错；不越界、不损坏 | U1/U3 |
| 资料导入 | 签名识别、错误扩展名、中文/空格/长文件名、同名、版本替换与恢复 | 原字节保留、哈希一致、版本可恢复 | U3 |
| SQL 工作流 | 脚本版本、外部运行记录、结果附件、修订、ZIP 导出 | 历史版本不丢、ZIP 中文名正常、清单哈希一致 | U3 |
| 日志/疑点/成果/证据关系/任务/驾驶舱/清单导出 | 全量回归 | 与 Windows 一致；CSV 公式注入防护生效 | U3 |
| 备份/恢复 | 备份、篡改/缺文件拒绝、恢复新目录、跨平台恢复 | 校验失败明确报告；恢复完整 | U3 |
| PDF 预览 | 合法/中文 PDF、大文件、超 50 MB、密码 PDF、符号链接/越界 | 正常预览（降级 PDF.js 后）或明确拒绝；记录 Base64 耗时 | U3 |
| 路径安全 | `..`、绝对路径、符号链接、权限拒绝 | Rust 边界拒绝；Unix 回归测试通过 | CI + U3 |
| 输入法/交互 | fcitx 中文输入、复制粘贴、文件对话框、快捷键 | 正常，候选框位置正确 | U3 |
| 显示 | 三主题、1.25/1.5/2.0 缩放、多屏 | 无错位、无截断 | U3 |
| 离线 | 断网启动与全流程 | 无外网请求；功能完整 | U2/U3 |
| 外接介质 | U 盘 exFAT/NTFS 项目/导入源 | 按文档行为可用或提示；不静默损坏 | U3 |
| 稳定性/性能 | 强制结束进程后重启 WAL 恢复；大项目启动/搜索 | 数据一致；性能有基线数据 | U3 |
| 包检查 | `dpkg-deb --info/-c`、`desktop-file-validate`、`ldd`、GLIBC 符号检查 | 无缺失依赖、无高版本 glibc 符号、无构建机路径 | U2 |
| 跨平台回归 | Windows CI + 安装包（Tauri 1） | 编译/测试/打包全绿 | U2 |

**验收门槛（DoD）**
1. Debian 10 容器 `verify` 与 `package-uos20-deb` 全绿、Windows `verify` 全绿；产物上传且 SHA-256 匹配。
2. UOS 20 专业版 1032 实机：deb 安装、启动、核心链路（新建项目→导入资料→PDF 预览→SQL 记录/导出→备份恢复）全部通过，无 P1/P2 未关闭缺陷。
3. 跨平台数据用例通过；无数据丢失、无路径逃逸、无外网请求；卸载不删除用户项目。
4. 文档更新 `ROADMAP.md`、`KNOWN_ISSUES.md`、新增 UOS 记录并附真实 CI run / 实机版本证据。

---

## 8. 阶段计划与工作量

| 阶段 | 目标 | 关键任务/交付 | 预估（人日） | 状态 |
|---|---|---|---|---|
| **U0 目标锁定** | 确认首期平台 | 以 UOS 20 专业版 1032 为唯一目标；Windows 保留 Tauri 2（性能最佳），UOS 20 走 Tauri 1 分支 `uos/tauri1`，业务代码共享 | 1 | 已完成（用户已确认） |
| **U1 可行性 Spike** | 证明可编译可测试 | Debian 10 容器完成 Tauri 1 迁移、191 测试通过、前端构建通过、deb 构建与安装检查；UOS 20 1032 实机安装启动 | 已完成主体；实机 2–3 | 容器侧完成；**实机安装/启动已通过**，细节验收待做 |
| **U2 适配与打包** | 产出可安装 deb | 完成 §4.2 剩余项；CI Debian 10 lane + gated deb 作业；Windows 回归；实机问题修复 | 6–10 | 部分提前完成（图标/PDF.js/CSS/deb/WebKit 2.30 已通）；CI 与 Windows 回归待做 |
| **U3 实机验收** | UOS 20 1032 上闭环 | 执行 §7 矩阵；记录版本/截图/日志；修复回归；回写文档 | 5–8 | 待开始（最新 deb 待实机复测） |
| **U4 更新版本兼容（后续）** | 兼容 UOS V25 等 | 在 UOS V25/新版本验证 Tauri 1 deb（其 Debian 12 代系仍有 webkit2gtk 4.0）；若缺失再评估 Tauri 2 分支或双配置 | 3–8 | 适配成功后启动 |
| **U5 发布分发** | 可交付版本 | 版本号、release notes、SHA-256、签名、内部/商店材料 | 2–3 | 待开始 |

**预计**：UOS 20 1032 首发合计约 **17–28 人日**（含已完成的容器 Spike）。

### 8.1 本次 Spike 已交付（已推送至 GitHub）

- 本地分支 `uos/tauri1`（commit `ffa5c94` + `afa0371` + `9076f6a` + `81b0c48` + `d5dfa78` + `4918959`，基于 `uos/tauri2-multiarch`）；相对 `feat/sqlite-project-foundation` 的补丁 `uos20-tauri1-migration.patch`。
- 本地分支 `uos/tauri2-multiarch`（commit `97f5a1a` + `901b572` + `73bd475`）：Tauri 2 主干上的共享 `uos20` 特性、Linux 打包配置、`scripts/build-uos20-deb.sh`、`scripts/check-uos20-env.sh`、`.github/workflows/uos20-build.yml`。**Windows 继续用此分支**。本轮四项功能（§0.6）尚未回移到该分支。
- 预构建 deb：`audit-project-manager_0.1.0_amd64.deb` + `.sha256`（Debian 10 容器构建；3,820,048 bytes，含 WebKit 2.30 修复、外观缩放、DOCX/XLSX 预览、文件地图、完整性报告导出、检索深链；**待实机复测**）。已作为 GitHub Release `v0.1.0-uos20` 资产上传。
- 集成分支 `integration/uos-feat-merge-2026-12-18`（`db35e13`）：把上述 UOS 增量合并回 Tauri 2 主干，PR #34 进行中（见 §0.5）。
- 本规划文档 `UOS_DEVELOPMENT_PLAN.md`；实机预检脚本 `check-uos20-env.sh`；功能对照 `UOS_FEATURE_MATRIX.md`。

### 8.2 下一步（10 个工作日）行动清单

- [x] 在目标机执行 `bash check-uos20-env.sh`，输出已回传：`libwebkit2gtk-4.0-37 2.30.6`（低于假设的 2.36.4）→ 见 §0.1/§0.2 修复；字体为阿里巴巴普惠体/方正/宋体/黑体/楷体/仿宋，无 Noto Sans CJK SC；fcitx；兆芯 C-960 GPU。
- [x] Windows 保留 Tauri 2（`uos/tauri2-multiarch`），UOS 20 走 `uos/tauri1`，业务代码共享。
- [x] `uos20-tauri1-migration.patch` 已更新到 `4918959`（含 WebKit 2.30 修复、外观缩放、DOCX/XLSX 预览、文件地图、完整性报告导出、检索结果深链）。
- [x] 按 `docs/ROADMAP.md` 未完成项推进四项 UOS 功能（`d5dfa78`）：DOCX/XLSX 预览、文件地图视图、完整性报告导出、检索结果深链（基础版），见 §0.6。
- [ ] 在 UOS 20 1032 上安装本版 deb（`67870167…fc94d0`），执行核心链路冒烟（新建项目→导入资料→**PDF 预览**→**DOCX/XLSX 预览**→**文件地图**→**完整性报告导出**→备份），重点复测 PDF 与 DOCX/XLSX 预览、fcitx 中文输入、文件对话框、布局间距、GPU 渲染，截图/记录失败日志。
- [ ] 补做 `desktop-file-validate`、`lintian`（可选）检查；按实机结果修 §4.2 剩余项（文件对话框、字体、输入法、Base64 性能等）。
- [ ] 将本轮四项功能（§0.6）回移到 `uos/tauri2-multiarch`（Windows 分支），并补 `docs/PROJECT_INSIGHTS.md` 中“尚未提供搜索结果直接跳转”的说明。
- [ ] 评估 xlsx 依赖（SheetJS 社区版）的替代方案或解析保护（见 §0.6 末条）。
- [ ] CI：将 Unix lane 改为 Debian 10 容器并补前端构建/clippy；新增加 gated `package-uos20-deb`；Windows verify 回归。
- [ ] 提交 lockfile 并切换 `npm ci`（关闭 APM-007）。
- [ ] 更新 ROADMAP/KNOWN_ISSUES/DEVELOPMENT_HISTORY，只写实际执行结果。
- [ ] 适配成功后，启动 UOS V25 等更新版本的兼容评估（U4）。

---

## 9. 风险登记表

| 风险 | 概率 | 影响 | 应对/触发条件 |
|---|---|---|---|
| 降级 Tauri 1 影响 Windows 构建/行为 | 中 | 高 | 先用 Tauri 1 跑 Windows CI + 安装包；如不允许影响 Windows，再讨论双分支；推荐单代码库 Tauri 1 |
| 目标机 WebKitGTK 版本低于 2.36（如 2.28/2.32） | **已发生：实机为 2.30.6** | 高 | 已修复 `structuredClone`/flex `gap`/`inset`/字体栈/构建目标（§0.2）；剩余风险转为实机复测验证 |
| 降级 PDF.js / legacy 构建仍依赖过新 API | 低（已识别） | 中 | 本版用 legacy 构建 + core-js polyfill；实机复测若仍失败，再降到 PDF.js 2.x 或补 `structuredClone` polyfill |
| PDF.js 6 在新版 WebKit 不可用 | 高（已识别） | 中 | 固定 `pdfjs-dist 3.11.174` 并实机验证；保留回退方案 |
| Base64 PDF 传输内存/耗时过大 | 中 | 中 | 50 MB 上限实测；必要时改 Tauri 1 自定义协议或下调上限 |
| 兆芯 GPU/WebKitGTK 白屏、闪烁 | 中 | 高 | 实机验证；提供机器级环境变量开关（`WEBKIT_DISABLE_COMPOSITING_MODE=1` 等），不作为默认 |
| 输入法候选框/中文输入异常 | 中 | 中 | 实测 fcitx；记录版本与 workaround |
| 字体缺失导致排版错乱 | 中 | 中 | `fc-list` 核对；声明 `fonts-noto-cjk` 或内置开源字体子集 |
| Debian 10 归档源不可用/被移除 | 中 | 中 | 内网镜像/缓存全部构建依赖；或直接用 UOS 20 目标机/内网镜像构建 |
| Tauri 1 维护周期终止、安全更新减少 | 中 | 中 | 锁定已验证版本；仅用本地 IPC/对话框最小能力；待新版本兼容阶段再评估回 Tauri 2 |
| 无 lockfile 导致构建漂移 | 高 | 中 | Spike 已生成，需提交；CI 校验锁文件存在 |
| 应用商店合规（info.json/四段版本/图标/隐私） | 中 | 中 | 按 §5 清单自查；提交前读现行官方规范；预留一次驳回整改 |
| UOS 20 变体多（1020–1070）WebKit 版本不一 | 中 | 中 | 先覆盖 1032；建立实机版本矩阵，必要时放宽 JS/CSS 基线 |
| SQLite WAL 放网络盘/SMB 损坏数据 | 低中 | 高 | 文档明确不支持；后续可在打开项目时检测并警告 |

---

## 10. 待确认问题

1. 目标机是否为唯一硬件/系统基线（UOS 20 专业版 1032 / 兆芯 KX-U6780A / 16 GB）？是否还有其他 UOS 20 小版本或 ARM/龙芯机器需要首批覆盖？
2. ~~Windows 版本是否一并降级到 Tauri 1~~ → **已定：Windows 保留 Tauri 2，不降级**。
3. 分发方式：内网离线 deb，还是需要提交统信应用商店（涉及开发者认证、info.json、四段版本、截图、隐私说明）？
4. 目标机是否可提供远程/现场操作机会（用于实机安装、截图、日志采集与回归）？
5. PDF 预览在 UOS 20 上是否必须首期可用（决定 PDF.js 降级验证优先级）？
6. 是否接受统一版本号与 UOS 包名规则（`audit-project-manager`、四段版本如 `0.1.0.0`）？

---

## 11. 依据与参考

**仓库内证据**
- `docs/ARCHITECTURE.md`、`docs/ROADMAP.md`、`docs/PRODUCT_SPEC.md`：Windows 优先、SQL 仅存储、UOS 为后期阶段（本次按用户指示将 UOS 20 1032 提为首期目标）。
- `feat/sqlite-project-foundation @ 7ac6ddc`：17 个 Rust 模块、57 个 Tauri command、191 个测试；`Cargo.toml` 原为 Tauri 2 + `tauri-plugin-dialog 2`；`tauri.conf.json` 原为 Tauri 2；CI 含 Windows verify、Ubuntu 22.04 Unix lane、gated Windows 安装包。
- 开放 PR：#1（foundation → develop）、#6、#7、#9。
- Actions：run 50216774791（foundation，success）、run 50217122108（develop，success）。

**外部资料（需在目标机复核）**
- Tauri 官方 Debian 分发文档：Tauri 2 deb 依赖 `libwebkit2gtk-4.1-0`，且需用支持 4.1 的最老基础系统构建 —— https://v2.tauri.app/distribute/debian/
- 统信社区讨论：UOS 20 仅有 `libwebkit2gtk-4.0`，Tauri 2 需 webkit2gtk-4.1，适配 UOS 20 需退回 Tauri 1 或另寻封装 —— https://bbs.chinauos.com/post/23506 、https://bbs.chinauos.com/post/24391 、https://bbs.deepin.org.cn/post/298592
- Deepin/UOS 20 仓库 webkit2gtk 4.0 为 2.36.x 代系（社区帖）—— https://bbs.deepin.org.cn/post/239693
- Debian 10 归档源当前提供 `libwebkit2gtk-4.0-dev 2.36.4-1~deb10u1`（本次容器实测）
- UOS 应用打包规范/上架指南（包格式、info.json、权限、架构、截图）—— https://uosdn.uniontech.com/#document3?dirid=656ef27dbd766615b0b0300e&id=65702eaebd766615b0b0310d 、https://www.deepin.org/zh/app-store-submission-listing-guide
- 统信 UOS V25 发布信息（后续兼容参考）—— https://uniontech.com/m/news-info/2877.html

---

## 附录 A：UOS 20 1032 目标机预检命令（请把输出发回）

```bash
cat /etc/os-release
uname -a
dpkg --print-architecture
dpkg-query -W -f='${Package} ${Version}\n' libc6 libgtk-3-0 libwebkit2gtk-4.0-37 libjavascriptcoregtk-4.0-18 libsoup2.4-1 2>&1
pkg-config --modversion webkit2gtk-4.0 2>&1
ldd --version | head -1
fc-list :lang=zh family | sort -u | head -30
echo "IM=${GTK_IM_MODULE:-unset} QT_IM_MODULE=${QT_IM_MODULE:-unset} XMODIFIERS=${XMODIFIERS:-unset}"
ps -ef | grep -E 'fcitx|ibus' | grep -v grep | head
echo "session=${XDG_SESSION_TYPE:-unknown}"
glxinfo -B 2>&1 | head -15
# 如未安装 glxinfo，可执行：cat /sys/class/drm/card0/device/uevent 2>/dev/null
```

## 12. 本次交付物

| 文件 | 说明 |
|---|---|
| `UOS_DEVELOPMENT_PLAN.md` | 本规划（v0.6，UOS 20 专业版 1032 首期，Windows 保留 Tauri 2；含合并回主干 / PR #34 / Release 记录） |
| `uos20-tauri1-migration.patch` | 相对 `feat/sqlite-project-foundation @ 7ac6ddc` 的二进制补丁（`uos/tauri1 @ 4918959`，含迁移代码、图标、Linux 配置、lockfile、WebKit 2.30 兼容修复、外观缩放设置，以及本轮 DOCX/XLSX 预览、文件地图、完整性报告导出、检索深链与 IPC 注册回归测试；已在干净副本上验证可 `git apply`） |
| `audit-project-manager_0.1.0_amd64.deb` | Debian 10 容器预构建包（3,820,048 bytes；含上述全部功能，**待实机复测**） |
| `audit-project-manager_0.1.0_amd64.deb.sha256` | 安装包 SHA-256（`67870167…fc94d0`） |
| `check-uos20-env.sh` | UOS 20 实机预检脚本（只读，输出发回即可） |
| `UOS_FEATURE_MATRIX.md` | 对照 Windows 版需求与功能整理的 UOS 版已实现 / 未实现功能清单（2026-12-18，含待实机验证项与待回移项） |

> 推送状态（2026-12-18 20:15）：
> - 分支 `uos/tauri1`（`95f6e81`）与 `uos/tauri2-multiarch`（`73bd475`）已推送至 `chase920/audit-project-manager`；
> - 本规划与功能对照清单随提交 `95f6e81` 入库到 `docs/`；迁移补丁随提交入库；deb 安装包作为 GitHub Release `v0.1.0-uos20` 资产分发（不入库二进制）；
> - `feat/sqlite-project-foundation` 分叉后新增的 6 个提交已通过集成分支 `integration/uos-feat-merge-2026-12-18`（最终 `27caf21`）解决冲突并合并；PR #34 已发起（open，mergeable/clean），**CI 两条 lane 全部通过**（run `50294917674` success）；
> - 剩余：PR #34 合并决策（待维护者 review/merge）、UOS 20 1032 实机对本版 deb 的功能复测。

---

## 附录 B：本次 Spike 的 Debian 10 容器验证命令

```bash
# 镜像：debian:buster + 归档源（archive.debian.org，https）
apt-get install -y build-essential curl wget file ca-certificates pkg-config \
  libwebkit2gtk-4.0-dev libgtk-3-dev librsvg2-dev libssl-dev libxdo-dev patchelf \
  libsoup2.4-dev libglib2.0-dev
# Rust stable（rustup，minimal）+ Node v22.12.0
npm install --registry=https://registry.npmjs.org
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build --bundles deb
```

> 所有外部与容器结论在 UOS 20 1032 实机复核前均标为“待实机验证”；实机执行后请把输出、截图与失败日志回填本规划。
