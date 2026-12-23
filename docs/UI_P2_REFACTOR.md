# UI P2 重构记录（编辑器与关系图谱）

> 基线：`develop @ d31dbec`（PR #119，UI P1）  
> 范围：依据 `审计项目管理器_UI设计规范.md` §7 P2 与 `auditlink_ui_preview.html`，在不修改 Rust 后端与 schema v8 的前提下深化编辑器与文件地图。

## 1. 变更清单

| 文件 | 变更 |
|---|---|
| `src/components/CodeEditor.tsx` | 新增 CodeMirror 6 公共编辑器：SQL / Markdown 语言、4 套语法高亮主题（`light` / `dark` / `sepia` / `high-contrast`）、行号、当前行高亮、括号匹配、折叠、搜索、历史、缩进；`[[` 五类对象补全；与 AppContext 编辑器主题、字号、行高联动 |
| `src/lib/sqlDialectMap.ts` | 新增 PRD 方言名 → CodeMirror `SQLDialect` 映射，覆盖 14 种方言（含达梦 DM、KingbaseES、GaussDB、Hive / Spark、ClickHouse） |
| `src/views/SqlView.tsx` | textarea 替换为 CodeMirror 6，新增方言选择器；保持「不建立数据库连接、不执行 SQL、不保存凭据」安全边界 |
| `src/views/LogsView.tsx` | textarea 替换为 CodeMirror 6 Markdown 编辑器；五类对象（资料、脚本、日志、异常、成果）`[[` 补全；安全纯文本预览，不执行 HTML / 脚本 |
| `src/components/RelationGraph.tsx` | 新增 Cytoscape.js 图谱：六类对象色标、七类链接线型、三种布局（`cose` / `breadthfirst` / `circle`）、节点筛选、缩放适配、主题联动；最多 600 节点截断防止大项目卡顿 |
| `src/views/MapView.tsx` | 全项目三类链接加载（`list_log_links` / `list_anomaly_evidence` / `list_deliverable_sources`），`lazy()` 按需加载图谱；保留全文检索与四种质检视图；版本漂移与未决矛盾明确标注 v8 能力边界 |
| `src/app/AppContext.tsx` | 导出 `editorThemeResolved`；`createSqlScript(dialectOverride?)` 支持方言覆盖 |
| `vite.config.ts` | `manualChunks` 拆分 `editor` / `graph`，`RelationGraph` 按需加载 |
| `package.json` / `package-lock.json` | 引入 CodeMirror 6 与 Cytoscape.js；锁定 npm 官方源解析地址 |
| `README.md` / `docs/KNOWN_ISSUES.md` | 同步已引入依赖与 APM-013 状态 |

## 2. 关键实现要点

- **Markdown `[[` 补全**：`from: context.pos` + 自定义 `apply(view)` 从光标向前匹配 `\[\[[^\]\n]*$` 并替换整段为 `[[type:id|label]]`。使用 `from: context.pos - raw.length` 会被 Markdown 语法树阻断开补全；`updateListener` 检测新增 `[[` 后 `queueMicrotask(() => startCompletion(view))` 弹出浮层。
- **链接加载**：P1 仅加载选中日志的链接，导致图谱 0 条边；P2 按项目遍历所有日志、异常与成果草稿，合并为统一 `ProjectLink[]`。
- **主题联动**：图谱节点/边颜色动态读取 CSS 变量，切换亮色 / 暗色 / 石墨主题即时生效；编辑器语法高亮支持 4 套独立主题。
- **安全边界**：SQL 仅存储文本，不执行、不连库；Markdown 预览为纯文本渲染，无 `dangerouslySetInnerHTML`。

## 3. QA 自检

| 项目 | 结果 |
|---|---|
| `npm run build` | 通过 |
| `npm test` | 20 passed |
| 命令接线审计 | `81 commands, 81 wired, 0 unwired: []` |
| Playwright 图谱冒烟 | `GRAPH_CANVAS 3`、`GRAPH_LEGEND 6 节点 · 3 条边`、`QUALITY_ALL 6`、`ISOLATED 1 ['收入完整性核查']` |
| Playwright `[[` 补全冒烟 | `WIKI_TOOLTIP 1`、`WIKI_OPTIONS ['收入明细.xlsx资料', '银行对账单.pdf资料']`、`AFTER_APPLY '核对 [[asset:a2|收入明细.xlsx]]'`、`ERRORS []` |
| `package-lock.json` 源校验 | `mirrors.tencent.com` 0 处，`"resolved": "http://` 0 处 |

## 4. 已知边界

- **schema v8 限制**：链接版本绑定 `target_version_no` / `target_sha256`、矛盾登记卡、四项健康度真实计算与版本漂移真实告警依赖 S2 v9 模型，当前质检视图仅给出边界说明，不伪造数据。
- **构建体积**：`editor` 与 `graph` 已拆包并按需加载，但仍有 `>500 kB` chunk warning；Windows 安装包体积需在 CI 中复测，目标 ≤ 20 MB。
- **图谱规模**：当前上限 600 节点截断，大规模项目 N 度展开性能待 S3 实测。
- **二维码光学分享**：仍按合规决策冻结，未在 UI 中启用。
