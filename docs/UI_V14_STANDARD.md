# UI v1.4 统一界面设计标准适配记录

日期：2026-12-25
依据：《小工具 · AI 界面修改提示词 v1.4》（审计部天津分部小工具统一界面设计标准 v1.4）
基线：`develop @ 2cb6bbb`（PR #121，P3 / S3 性能实测与三项缺陷修复）
范围：全量替换原 Apple HIG 风格（13px 正文 / 蓝色主色 / 8pt 栅格 / 字重 600·650）为 v1.4 标准；业务流程与文案不变。

## 1. 令牌映射

| 规范项 | v1.4 要求 | 落地令牌 / 实现 |
|---|---|---|
| 品牌红 | `#A71E32` / 悬停 `#8A1526` / 按下 `#6C0F1C` | `--brand-600` / `--brand-700` / `--brand-800`，仅用于 `.btn-primary`、当前选中、关键金额与必须处理异常 |
| 表面与底色 | 页面 `#FCFBF9`、卡片 `#FFFFFF`、次级 `#F5F2EE`、边框 `#E7E1DA`、控件边框 `#8F8580`、主文字 `#1C1918` | `--page` / `--surface` / `--surface-2` / `--line` / `--line-control` / `--ink` / `--ink-2` / `--ink-3` |
| 浅底克制 | 米白 `#F7F1E7`、浅红 `#FBEDEF`，同屏 ≤2 种、≤20% | 侧栏用 `--bg-rice`，提示条用 `--bg-blush`；实测 2 种、16.9% |
| 深色模式 | 页面 `#12100F`、卡片 `#1B1817`、主文字 `#F5F1EC`、主按钮 `#C22F43`、米白 `#211C17`、浅红 `#28191C` | `:root[data-theme="dark"]`；`graphite` 主题映射到同一组深色令牌，不引入新色系 |
| 字体 | Windows / UOS 系统黑体栈，不引 Web Font，字重仅 400 / 700 | `--font-ui` 全栈落地；停用自定义字体导入；字重仅 400 / 700 |
| 字号与字距 | 14 / 16 / 18 / 24 / 28 / 32 / 40–64px，`calc(Npx * var(--text-scale))`；中文大标题正字距 `0 ~ +0.015em`、行高 1.24–1.32 | `--fs-14`…`--fs-32`；页面标题 28px/700/1.30/0.01em；正文 16px/1.65；所有业务文字 ≥14px |
| 可读缩放 | 75%–150% 档位、Ctrl+滚轮、− / 百分比复位 / +、Ctrl+=/-/0、字号 1 / 1.11 / 1.22、持久化 | `--page-zoom` / `--text-scale`；`ReadabilityDock` 外置于缩放容器；`boc-ui-zoom` / `boc-ui-fontsize`；迁移旧 `apm-font-scale` |
| 空间与圆角 | 间距 4/8/12/16/24/32/48/64；控件高 32/40/48；圆角 6/10/14/20 | `--sp-1`…`--sp-16`、`--h-sm/md/lg`、`--r-xs/sm/md/lg` |
| 表单聚焦 | 中性墨线 `border-color: var(--ink); box-shadow: 0 0 0 1px var(--ink); outline: none` | 全局输入/文本域/下拉触发器统一；错误态仅未聚焦时用 `#B42318` |
| 下拉菜单 | 自定义 listbox，触发器与菜单 10px、选项 6px / 36px、间距 6px、选中浅红底 + 红字 + 勾选 | 新增 `src/components/Dropdown.tsx`，替换全项目 26 处原生 `<select>` |
| 图表配色 | 晴光·现代画廊 `--chart-1` → `--chart-8`、`--chart-other`；无红配绿 | CSS 令牌落地；`RelationGraph` 六类对象按 `--chart-1` → 6 取用，七类链接统一中性墨灰 + 三种线型 |
| 动效与无障碍 | 120/200/320ms、`cubic-bezier(.16,1,.3,1)`、仅 transform/opacity、WCAG 2.1 AA、触控目标 ≥44px | `--dur-*` / `--ease`；`prefers-reduced-motion`；`@media (pointer: coarse)` 提高最小点击高度 |
| 帮助与引导 | 右上角常驻 `? 帮助`；首次 ≤4 步非阻断引导、2–3 次轻提示、第 4 次静默 | 新增 `HelpOnboarding.tsx`；`boc-ui-visit-count` 持久化；帮助弹窗含 3 步指引、常见问题与重看引导 |
| 开发者信息 | 左下角、14px（紧凑特例 12px）、400、`--ink-3`、禁用主色红 | 侧栏底部 `审计部天津分部 审计项目开发团队`，`--text-meta: 12px` |

## 2. 文件改动清单

| 文件 | 改动 |
|---|---|
| `src/styles.css` | 全量 v1.4 令牌与样式重写，兼容语义别名映射到新令牌 |
| `src/components/Dropdown.tsx` | 新增自定义 listbox（键盘 ↑↓/Home/End/Enter/Esc、点击外部关闭、勾选态） |
| `src/components/ReadabilityDock.tsx` | 新增右下角缩放与字号控件（固定工具条，不随 zoom 变形） |
| `src/components/HelpOnboarding.tsx` | 新增右上角 `? 帮助`、帮助弹窗与渐进式引导 |
| `src/app/AppContext.tsx` | 新增 `pageZoom` / `textScaleKey` / `visitCount` / `helpOpen` / `tourStep`，停用自定义字体，Ctrl 滚轮与快捷键，编辑器最小字号 14px |
| `src/App.tsx` | 拆分固定工具条与 `.app-shell` 缩放容器，新增帮助、署名、设置弹窗合规化，顶栏主按钮降级 |
| `src/components/CodeEditor.tsx` | 4 套语法高亮主题对齐 v1.4 色板，字号 ≥14px，补全浮层 ≥14px，光标改中性墨线 |
| `src/components/RelationGraph.tsx` | 晴光色板六类色标、中性线型、图内文字 14px、绘图区纯白，布局下拉改 Dropdown |
| 8 个视图 + 3 个工作台 | 26 处原生 `<select>` 全量替换为 `Dropdown`；5 处多余红色主按钮降级为次要按钮，确保每视区 ≤1 个红色主按钮 |
| `README.md` / `docs/KNOWN_ISSUES.md` / 本文件 | 同步开发状态、APM-016 与规范记录 |

## 3. 验收自检结果

| 检查项 | 结果 |
|---|---|
| `npm run build` / `npm test` | 通过 / 26 passed |
| 命令接线 | `81 commands, 81 wired, 0 unwired: []` |
| 静态规范扫描 | 字号表达式 0 违规、字重 400/700 0 违规、负字距 0、旧色值 0、原生 `<select>` 0、<14px 硬编码 0 |
| 浏览器实测（亮色） | 品牌红 `#A71E32`、系统黑体栈、最小可见字号 14px、浅底 2 种 / 16.9% |
| 表单聚焦 | `rgb(28, 25, 24)` + `0 0 0 1px rgb(28, 25, 24)`，`outline: none` |
| Dropdown | listbox 打开、勾选图标、↑↓/Enter 切换、Esc 关闭并归还焦点 |
| 缩放与字号 | 1.1 / 1 / 1.1 / 1 与 `boc-ui-zoom` 持久化；`lg` / `1.11` / `boc-ui-fontsize` 持久化 |
| 帮助与引导 | 首次 4 步引导可跳过、帮助弹窗可打开、重看引导可用 |
| 弹窗与窄屏 | 帮助弹窗宽 440px / 圆角 20px；320px 视口无横向滚动（320/320） |
| 对比度 | 正文 17.48:1、辅助 6.73:1、品牌红/白 7.30:1、控件边界 3.60:1、图表珊瑚绯 3.59:1、深色辅助 8.19:1 |
| APM-014 回归 | SQL 编辑器点击第 2 行命中 `activeIndex=1`，`.content.scrollTop=0`，`h1Top=80 ≥ topbarBottom=56` |
| pageerror | 0 |

## 4. 已知边界与未达标项

1. **开发者署名姓名**：规范允许三种格式；因未提供具体人员姓名，暂用「审计部天津分部 审计项目开发团队」，待用户确认后替换。
2. **文件预览弹窗**：Office 预览属于宽幅独立工作区，保留 `min(1100px, 100%)` 宽度，未套用普通弹窗 440px 上限。
3. **深色品牌按钮对比度**：深色主按钮 `#C22F43` 配白字约 5.9:1，符合正文 ≥4.5:1；该色在深色卡片表面上的纯色对比为 3.18:1，仅用于按钮填充，不作为文字色。
4. **图表交互细节**：当前产品尚无独立统计图表（仅关系图谱），规范的折线 / 柱状 / 环形图与「查看数据表」等价结构待后续新增统计视图时落地；关系图谱已按晴光色板与 ≥14px 图内文字实现。
5. **批次使用次数**：`boc-ui-visit-count` 在应用启动时递增，首次引导在第 1 次、轻提示在第 2–3 次、第 4 次起静默；浏览器预览环境下刷新会计为一次新访问。
