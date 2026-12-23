# UI P1 重构交付记录（Apple HIG 落地版）

> 基线：`develop @ 375cce1`（S1 前端接线收口，81/81 Rust command 接线）
> 依据：`/workspace/审计项目管理器_UI设计规范.md` v1.0 + `/workspace/auditlink_ui_preview.html`
> 前置条件：用户确认 Windows 上可以使用 → S1 实机可用性通过，解除 UI P1/P2 冻结

## 1. 信息架构重构

旧版 `src/App.tsx`（1158 行单体、单页长滚动）+ `src/IntegratedWorkbenches.tsx`（5 tab）已拆分为：

| 文件 | 职责 |
|---|---|
| `src/app/AppContext.tsx` | 共享业务状态、数据加载与 34 项业务动作；主题/编辑器设置与抽屉/命令面板状态 |
| `src/App.tsx` | 薄壳层：240px 侧边栏、8 模块导航、项目切换器、56px 顶栏、31px 状态栏、`Ctrl+K` 命令面板、详情抽屉、弹窗与预览挂载 |
| `src/views/OverviewView.tsx` | 总览：项目驾驶舱、阶段任务、项目概况与空状态引导 |
| `src/views/MaterialsView.tsx` | 调阅资料：公共/专门归类、导入、批量元数据、版本历史、元数据维护、预览 |
| `src/views/SqlView.tsx` | SQL 工作台：脚本、版本、人工运行记录、版本 diff/恢复/导出（复用 `SqlWorkbench`） |
| `src/views/LogsView.tsx` | 检查日志：模板、Markdown 编辑器、`[[` 对象补全、双向链接与反链 |
| `src/views/AnomaliesView.tsx` | 异常与证据（复用 `AnomalyWorkbench`）+ 状态机与证据链说明 |
| `src/views/DeliverablesView.tsx` | 项目成果：证据链三段视图、模板与复核链、外部来源追溯（复用 `DeliverableWorkbench`） |
| `src/views/MapView.tsx` | 文件地图：六类对象分布、四种质检视图、全文检索 |
| `src/views/KnowledgeView.tsx` | 知识库与备份：备份创建/校验/恢复、决策记录与变更日志入口 |

原 5 tab 归位：异常事项 →「异常与证据」、SQL 版本 →「SQL 工作台」、全文检索 →「文件地图」、成果草稿 →「项目成果」、备份恢复 →「知识库与备份」。`IntegratedWorkbenches.tsx` 已删除。

## 2. 视觉系统

- 三主题令牌（`light` / `dark` / `graphite`）与高保真原型逐项对齐，新增 `--danger-soft` / `--warning-soft` / `--success-soft` / `--info-soft` / `--script-soft` / `--entry-soft`。
- 排版：Display 26px / Title 18px / Section 14px / Body 13px / Caption 11px / Mono 12.5px；删除全部 9px、10px 字号。
- 间距按 8pt 栅格，圆角控件 8px / 卡片 12px / 弹窗与抽屉 16px；`prefers-reduced-motion` 生效。
- 移除 `body { min-width: 760px }`，落地 1440 / 1200 / 1024 / 820 / 720 响应式断点；侧边栏在 1024px 以下折叠为 64px 图标栏。
- 主题策略：支持「跟随系统」实时响应；编辑器独立主题（跟随 UI / 亮色 / 暗色 / 护眼 / 高对比）+ 字号 12–18px + 行高 1.4–2.0，均与 UI 主题解耦并持久化。

## 3. 交互与可访问性

- 三栏工作台：列表栏 300px / 内容区自适应 / 详情抽屉 360px；抽屉支持连续下钻与 `Esc` 关闭，不新开页面。
- `Ctrl+K` / `⌘K` 命令面板：模块跳转、项目切换、新建/打开项目、主题切换、设置/资料，支持 ↑↓/Enter/Esc。
- 列表栏可折叠，为 SQL diff、证据链视图让出空间。
- 统一的 `focus-visible` 2px 强调色焦点环、语义 `<button>`、`role="status"` 提示与 `aria-label`。
- 修复旧版 `OfficePreviewModal` 位于 `return` 表达式之外导致预览窗口无法渲染的问题。

## 4. QA 自检

| 检查项 | 结果 |
|---|---|
| 81 Rust command 接线零回退 | 通过（81 commands / 81 wired / 0 unwired） |
| 三主题令牌与原型一致 | 通过 |
| 无 ≤10px 字号、无硬编码主题色 | 通过（最小 11px Caption，内联颜色 0 处） |
| 无 `min-width:760px` | 通过 |
| `npm run build` | 通过（tsc -b + vite build） |
| `npm test` | 通过（20 passed） |
| 1440×900 真实渲染冒烟 | 通过，三栏工作台与 8 模块导航正常 |

## 5. 已知边界（P2 / v9 依赖，不伪装已实现）

- SQL 编辑器仍为 textarea（CodeMirror 6 语法高亮待 P2）；日志 `[[` 补全为基础浮层，未含拼音检索。
- 文件地图为文本化关系视图；Cytoscape.js 力导向图、版本绑定 `target_sha256`、矛盾登记卡与完整健康度计算依赖 PRD v1.2 的 S2 v9 模型迁移。
- 二维码光学分享（Decimen Optical Transfer）仍按合规决策冻结，未纳入本轮。
