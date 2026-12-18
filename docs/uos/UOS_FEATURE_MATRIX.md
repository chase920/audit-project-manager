# 统信 UOS 版功能对照清单（对照 Windows 版需求与功能）

> 整理时间：2026-12-18 19:30
> 对照对象：`uos/tauri1`（统信 UOS 版）↔ `uos/tauri2-multiarch`（Windows 版）+ 仓库需求文档
> 依据：两分支代码逐项比对（`git diff`）、`docs/ROADMAP.md`、`docs/PRODUCT_SPEC.md`、`docs/SQL_WORKFLOW.md`、`docs/PROJECT_INSIGHTS.md`、`docs/ARCHITECTURE.md`

## 1. 对照口径

| 项 | Windows 版 | 统信 UOS 版 |
|---|---|---|
| 分支 | `uos/tauri2-multiarch @ 73bd475` | `uos/tauri1 @ 4918959` |
| 共同基线 | `feat/sqlite-project-foundation @ 7ac6ddc`（业务代码同源） | 同左 |
| 桌面壳 | Tauri 2.2（WebView2） | Tauri 1.8.3（WebKitGTK 4.0） |
| 分支提交 | +3（共享 `uos20` 特性、Linux 打包配置、Debian 10 CI 与脚本、图标） | +6（Tauri 1 迁移、图标、WebKitGTK 2.30 兼容、外观设置、四项功能、IPC 注册测试） |

- **需求清单来源**：`docs/ROADMAP.md` 共 74 项，已勾选 55 项、未勾选 19 项；`docs/PRODUCT_SPEC.md` 列出的产品模块；`docs/SQL_WORKFLOW.md`、`docs/PROJECT_INSIGHTS.md` 的流程约定。
- 两分支从 `7ac6ddc` 分叉，**业务 Rust 命令与 React 页面同构**；UOS 版在此基础上新增了外观设置与四项功能（见 §3.13 / §4.4）。

## 2. 结论摘要

1. **Windows 版当前已有的全部业务功能，UOS 版均已覆盖，无缺失**（两分支共享同一套 Rust 命令与前端工作区）。
2. **UOS 版另有 5 项 Windows 分支尚未包含的功能**：外观设置（字号 / 间距 / 界面缩放），以及 4 项此前只存在于 ROADMAP 未完成条目的功能——DOCX/XLSX 只读预览、文件地图视图、完整性检查报告导出、检索结果深链（基础版）。
3. **UOS 版相对 Windows 分支缺少的不是业务功能，而是工程配套**：`.github/workflows/uos20-build.yml`、`scripts/build-uos20-deb.sh`、`scripts/check-uos20-env.sh` 只存在于 Windows 分支，UOS 分支没有带入（本轮 deb 为 Debian 10 容器手工构建）；`capabilities/default.json` 为 Tauri 2 权限配置，Tauri 1 用 allowlist，不需要。
4. **ROADMAP 19 个未勾选需求中，UOS 版已完成 4 项**（见第 2 条）；其余（Windows 版也未完成）见 §4.1。
5. **验证状态**：Debian 10 容器 `cargo test --lib` **197 passed / 0 failed**；Chromium 无头 + Tauri 1 mock 验证前端交互通过；实机仅确认过「安装、启动、界面可正常切换」，外观设置与本轮四项功能**尚未实机复测**。

## 3. 已实现功能清单（统信 UOS 版）

### 3.1 项目与工作空间

| 功能 | 说明 |
|---|---|
| 新建项目 | 仅允许空目录；初始化 `.audit/`（`project.db`、`index/`、`versions/`）与 7 个业务目录（`01_调阅资料/公共`、`01_调阅资料/专门`、`02_SQL脚本`、`03_检查日志`、`04_异常数据`、`05_项目成果`、`06_附件`） |
| 打开已有项目 | 校验 SQLite 完整性（`quick_check`）；支持 schema v1–v5；项目根、`.audit`、`project.db` 为符号链接时拒绝 |
| 项目切换 | 项目列表与当前项目存 `localStorage`（`apm-projects`、`apm-active-project`） |
| 三主题 | light / dark / graphite，`localStorage`（`apm-theme`）持久化 |
| 外观设置（UOS 新增，`81b0c48`） | 字号 100/115/130/150%，间距 80/100/120%，界面缩放 90%–140%；带实时预览、推荐值、恢复默认；`localStorage`（`apm-appearance`），启动渲染前应用；全部通过 CSS 变量注入，并带 WebKit 2.30 `no-flex-gap` 回退 |

### 3.2 调阅资料（资产）

| 功能 | 说明 |
|---|---|
| 导入公共 / 专门资料 | 系统文件对话框；文件名清洗；扩展名与文件头签名一致性校验；SHA-256；首版快照 `.audit/versions/assets/{id}/v1` |
| 资料列表 / 检索 | 列表展示名称、路径、版本号、大小；FTS5 全文检索（≥3 字符） |
| 版本管理 | 更新资料生成不可变新版本；查看版本历史；从历史版本恢复 |
| 资料 ↔ 每日日志关联 | 建立 / 解除 / 查看 |
| PDF 只读预览 | PDF.js 3.11 legacy；路径越界 / 符号链接 / 非 PDF / 空文件 / 50 MB 上限拒绝；分页、缩放；禁用注释 |
| DOCX 只读预览（UOS 新增，`d5dfa78`） | mammoth 转 HTML（标题、列表、表格、内嵌图片）；路径 / 符号链接 / 50 MB / 空文件校验；ZIP 头 + `[Content_Types].xml` + `word/document.xml` |
| XLSX 只读预览（UOS 新增，`d5dfa78`） | SheetJS 读为二维表；每表最多 500 行 × 60 列；多 sheet 可切换（上一张 / 下拉 / 下一张）；校验 `xl/workbook.xml` |

### 3.3 每日检查日志

- 新建 / 编辑日志（检查日期、标题、检查过程与结论）
- 按日志关联资料、查看关联资料

### 3.4 SQL 脚本库

| 功能 | 说明 |
|---|---|
| 脚本保存与版本 | 每次保存生成不可变版本（V1..Vn）；版本列表；保存脚本元数据（业务分类、方言、用途、标签） |
| 离线静态结构校验 | `validate_sql_structure`：引号、括号、注释闭合检查（不连接数据库、不执行 SQL） |
| 外部运行记录 | 手动登记：关联脚本及**精确版本**、执行时间、平台、上下文、结果状态、耗时、行数、摘要 |
| 结果附件 | 导入外部结果文件，原样保存并登记 SHA-256、媒体类型、大小 |
| 运行更正 | append-only 的更正/补充记录（不覆盖原始运行记录） |
| SQL 汇总导出 | 单文件 `.sql` 文本汇总（当前不含附件/版本目录） |
| 安全边界 | 不连接数据库、不执行 SQL、不保存凭据、不接管浏览器 |

### 3.5 异常数据与疑点

- 登记 / 编辑疑点（标题、类别、状态 `open` / `in_progress` / `resolved` / `closed`、事实描述）
- 列表、关键词搜索、按状态筛选
- 疑点与资料证据关联 / 解除

### 3.6 项目成果

- 成果归档 / 更新（每次生成版本与快照）；状态 `draft` / `review` / `final` / `archived`
- 版本历史、从历史版本恢复

### 3.7 证据关联（统一关系）

- 七类对象：项目资料、每日日志、异常疑点、SQL 脚本、SQL 运行记录、项目成果、审计任务
- 六类关系：`evidence`、`supports`、`derived_from`、`references`、`reviewed_by`、`related`
- 关系列表、创建（校验对象存在、类型与关系合法、重复自动复用）、删除

### 3.8 审计任务

- 任务规划：任务编号（大小写不敏感唯一）、类别、负责人、优先级、计划开始/结束日期、工作描述、完成结论
- 状态流转：`planned` / `in_progress` / `blocked` / `completed` / `cancelled`；状态变更需填说明并记入事件历史；完成前必须先有结论
- 事件历史：append-only（SQLite 触发器禁止改删）
- 任务 ↔ 证据资料关联 / 解除
- 任务计数：总数、进行中、受阻、完成、逾期、7 日内到期、未分配负责人、未关联证据
- 审计任务清单 CSV 导出（含公式注入防护）

### 3.9 项目驾驶舱 / 统一检索 / 完整性

| 功能 | 说明 |
|---|---|
| 项目统计 | 资料、日志、疑点（待核实/整改中/已解决）、SQL 脚本与外部运行、成果、任务计数 |
| 最近活动时间线 | 七类实体（含 SQL 外部运行记录）按更新时间倒序 |
| 统一检索 | 七类实体关键词检索；按实体类型过滤；最多 100 条 |
| 完整性检查（只读，14 项） | SQLite 状态、缺失文件、缺失历史快照、资料/成果快照与哈希不匹配、SQL 脚本版本哈希、SQL 附件哈希、SQLite 外键违规、悬空证据关联 |
| 导出项目汇总报告（Markdown） | `export_project_summary` |
| 导出证据清单（CSV） | `export_evidence_register`（公式注入防护） |
| 导出审计任务清单（CSV） | `export_audit_task_register`（公式注入防护） |
| 导出完整性检查报告（Markdown，UOS 新增） | `export_integrity_report`：14 项指标 + 问题清单（`d5dfa78`） |
| 检索结果深链（UOS 新增，`d5dfa78`） | 点击/回车跳转到对应模块并选中、滚动定位（资料、日志、疑点、成果、任务、SQL 脚本/运行）；目标已不存在时提示 |

### 3.10 文件地图（UOS 新增，`d5dfa78`）

- 目录聚合视图：按目录统计文件数与总大小
- 文件清单：名称、分类、大小、层级、修改时间、SHA-256（可选计算，默认关闭）
- 筛选：关键词、分类（公共资料 / 专门资料 / 项目成果 / 项目文件 / 其他文件）、扩展名、最小/最大字节、结果上限
- 汇总条：项目目录名、文件总数、总大小、当前显示数；跳过符号链接/特殊文件与截断提示
- 导出 CSV 清单（`export_project_file_catalog`）

### 3.11 备份与恢复

- 备份：版本化清单（相对路径、字节数、SHA-256）、原子提交
- 恢复：预检、清单比对、SQLite 完整性检查、不覆盖已有项目

### 3.12 平台与安全（UOS 专属适配）

- Tauri 1.8.3 + `libwebkit2gtk-4.0-37`（`Depends: libwebkit2gtk-4.0-37, libgtk-3-0`），deb 3,820,048 bytes
- `uos20` feature 默认开启：PDF / 文档二进制以 Base64 返回（Windows 分支为 `tauri::ipc::Response`）
- WebKitGTK 2.30 适配（`9076f6a`）：PDF.js 3.11 legacy（无 `structuredClone`）、flex `gap` 回退 `no-flex-gap`、`inset` 展开、字体栈追加 UOS 本地字体、Vite 目标 `es2019/safari13.1`、`color-mix()` 已替换

### 3.13 测试与验证现状

- Debian 10 容器 `cargo test --lib`：**197 passed / 0 failed**（本轮新增 6 个：`document_text_preview` 3、`export_integrity_report` 2、`ipc_registry_tests` 1）
- Chromium 无头 + Tauri 1 invoke mock：DOCX 渲染标题/列表/表格；XLSX 500 行与多 sheet 切换；文件地图 3 行并筛选；完整性报告导出按钮；检索深链跳转命中
- 实机：用户已确认「deb 可安装、启动、界面可正常切换」；外观设置与本轮四项功能**尚未实机复测**

## 4. 未实现功能清单

### 4.1 需求清单（ROADMAP）中尚未实现（Windows 版同样未完成）

| # | 需求条目（ROADMAP） | 现状 / 缺口 |
|---|---|---|
| 1 | Markdown editor, wikilinks, and backlinks | **未实现**：日志编辑为普通 textarea，无 Markdown 渲染、无 `[[wikilink]]` 与反链 |
| 2 | SQL 语法高亮 | **未实现**（仅离线静态结构校验） |
| 3 | SQL 版本文本 diff | **未实现**（仅版本列表与内容查看） |
| 4 | SQL 运行记录高级筛选 / 日期汇总 | **未实现** |
| 5 | SQL 导出 ZIP 证据包（版本/运行/附件/manifest） | **未实现**：当前只导出单个 `.sql` 汇总文本 |
| 6 | 项目注册表独立持久化（脱离 localStorage） | **未实现**：项目列表、当前项目、主题均在 `localStorage` |
| 7 | 文件签名检测与格式特定元数据 | **部分实现**：扩展名↔文件头签名一致性校验（PDF/PNG/JPEG/GIF/ZIP 容器/7z/OLE/RTF/GZIP）；格式元数据提取未做 |
| 8 | SHA-256 内容寻址（content-addressed）版本快照服务 | **部分实现**：已有按 `id + version` 的快照与 SHA-256，非内容寻址去重 |
| 9 | forward-only 迁移运行器与升级测试 | **部分实现**：v2–v5 迁移按模块 `ensure_schema` 懒执行且有升级测试；无统一运行器 |
| 10 | 附件路径校验与导入回滚压力测试 | **部分实现**：路径校验 / 符号链接拒绝有测试；压力（stress）测试未做 |
| 11 | 搜索高级筛选（日期范围、组合条件） | **未实现**：现有「关键词 + 实体类型」筛选；深链已实现基础版 |
| 12 | 项目进展 / 进度汇总（独立报表） | **未实现**：现有项目汇总报告含统计与任务计数，未单列进度汇总 |
| 13 | 文件关系图谱 / 关系地图（Cytoscape.js，ARCHITECTURE 规划） | **未实现**：文件地图是「目录聚合 + 清单」视图，不是关系图 |
| 14 | OFD 与 7z 兼容性评估 | **未实现**：仅签名识别为容器格式，无解析/预览 |
| 15 | 集成回归测试、畸形文件测试、大项目测试 | **未实现** |
| 16 | Windows 安装包构建/校验、干净安装升级启动、Windows RC / 稳定版 | Windows 平台专属，未完成 |
| 17 | Windows 上验证创建 / 打开流程 | Windows 平台专属，未完成 |
| 18 | UOS 实机全面验收 | **部分完成**（见 §4.3） |

> 其余 ROADMAP 已勾选项（资料/日志/SQL/疑点/成果/证据关系/审计任务/驾驶舱/备份恢复/PDF 预览等）UOS 版均已具备，与 Windows 版一致。

### 4.2 UOS 版相对 Windows 分支缺少的工程配套（非用户功能）

| 文件 | 状态 |
|---|---|
| `.github/workflows/uos20-build.yml` | 只在 `uos/tauri2-multiarch` 分支；`uos/tauri1` 无此工作流 |
| `scripts/build-uos20-deb.sh` | 只在 Windows 分支；本轮 deb 用 Debian 10 容器手工构建 |
| `scripts/check-uos20-env.sh` | 只在 Windows 分支（`/workspace` 已单独交付该脚本） |
| `src-tauri/capabilities/default.json` | Tauri 2 权限配置；Tauri 1 使用 `allowlist`，**无需补齐** |

### 4.3 UOS 版待实机验证项

- DOCX / XLSX 预览在 WebKitGTK 2.30 下的渲染（mammoth / SheetJS）与弹窗布局
- 文件地图视图、完整性报告导出、检索深链
- 外观设置（字号 / 间距 / 界面缩放）在 UOS 20 实际分辨率下的效果
- PDF 预览（WebKit 2.30 修复后尚未实机复测）
- fcitx 中文输入法、文件打开 / 保存对话框、兆芯 C-960 GPU 合成模式
- 大文件 Base64 IPC 的内存 / 耗时（50 MB 上限）
- UOS 打包 / 预检脚本与 CI 缺失（见 §4.2）

### 4.4 反向差异：UOS 分支已实现、Windows 分支尚未同步（待回移）

- 外观设置（`81b0c48`）
- DOCX / XLSX 预览、文件地图、完整性报告导出、检索结果深链（`d5dfa78`）
- IPC 注册回归测试（`4918959`）
- WebKit 2.30 适配（`9076f6a`，仅 UOS 需要，不回移）
- 回移注意：两分支 Tauri 版本不同（`@tauri-apps/api/tauri` → `api/core`、`api/dialog` → `plugin-dialog`；`read_project_document` 在非 `uos20` 下应返回 `tauri::ipc::Response`），需按 `uos20` feature 编译验证

## 5. 两分支平台差异速查

| 项 | Windows 分支（`uos/tauri2-multiarch`） | UOS 分支（`uos/tauri1`） |
|---|---|---|
| 桌面壳 | Tauri 2.2（WebView2） | Tauri 1.8.3（WebKitGTK 4.0 / 实机 2.30.6） |
| 前端 Tauri API | `@tauri-apps/api` 2.2 + `@tauri-apps/plugin-dialog` 2.2 | `@tauri-apps/api` 1.6（`api/tauri`、`api/dialog`） |
| PDF.js | 6.5.438（主构建） | 3.11.174（legacy 构建） |
| DOCX / XLSX 预览 | 无 | mammoth 1.13.1 / xlsx 0.18.5 |
| 二进制 IPC | `tauri::ipc::Response` | Base64 字符串（`uos20` feature） |
| 安装包 | NSIS / MSI（Windows CI） | deb（Debian 10 容器） |
| CI | `windows-build.yml` + `uos20-build.yml` + scripts | 仅 `windows-build.yml`（无 UOS 打包 CI） |
| 配置 | `tauri.conf.json` schema 2 + `capabilities` | `tauri.conf.json` schema 1 + `allowlist` |

---

*本清单由分支代码比对与测试记录整理；"已实现"以代码存在且容器测试/无头验证通过为准，"待实机验证"项以 UOS 20 1032 实机复测结果为准。*
