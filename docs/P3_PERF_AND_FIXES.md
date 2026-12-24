# P3 · S3 性能实测与三项缺陷修复

日期：2026-12-24
基线：`develop @ eddcf51`（PR #120，UI P2）
范围：S3 性能实测（体积 / 冷启动 / 万级检索 / 大项目图谱）+ 用户反馈的 3 项 UI 缺陷修复

## 1. S3 性能实测结果

### 1.1 安装包与前端体积

| 项目 | 体积 | gzip | 门槛 | 结论 |
|---|---|---|---|---|
| `dist/assets/index-*.js` | 480.55 kB | 139.91 kB | — | 通过 |
| `dist/assets/editor-*.js`（CodeMirror 6 分包） | 625.92 kB | 216.81 kB | — | 通过 |
| `dist/assets/graph-*.js`（Cytoscape.js 分包） | 451.96 kB | 144.85 kB | — | 通过 |
| `dist/assets/RelationGraph-*.js`（`lazy()`） | 5.89 kB | 2.42 kB | — | 通过 |
| `dist/assets/index-*.css` | 29.85 kB | 6.21 kB | — | 通过 |
| Windows NSIS `setup.exe` | 3,626,588 B（3.46 MiB） | — | ≤ 20 MB | 通过 |
| Windows MSI `zh-CN.msi` | 4,968,448 B（4.74 MiB） | — | ≤ 20 MB | 通过 |

> 安装包数值取自 `test-build-latest @ eddcf51`；本轮未新增第三方依赖，SQL 格式化为零依赖纯 JS 模块。

### 1.2 冷启动与首屏（Chromium 代理实测）

| 指标 | 实测值 |
|---|---|
| DOMContentLoaded → `.app` 挂载 | 143.6 – 303.3 ms |
| 切换至 SQL 工作台 | 72.3 – 99.4 ms |
| 620 资料 + 40 日志加载后 600 节点 / 1154 边图谱首次渲染（优化后） | 525.7 ms |
| Windows 实机冷启动 ≤ 2 秒 | 待实机复核（当前以浏览器首屏作为代理指标） |

### 1.3 万级文件检索（Rust release，10,000 条资料）

| 操作 | 耗时 | 门槛 | 结论 |
|---|---|---|---|
| 全量索引重建（10,000 条） | 226.45 ms | — | 通过 |
| 中文子串 `LIKE` 检索（50 命中 + snippet） | 5.16 ms | ≤ 1 s | 通过 |
| 中文标题精确检索 | 4.54 ms | ≤ 1 s | 通过 |
| 英文 FTS5 短语检索 | 0.79 ms | ≤ 1 s | 通过 |

实测方法：临时 `#[cfg(test)]` 基准模块调用 `rebuild_search_index` / `search_project`，`cargo test --release` 运行后已删除，未进入交付代码。

### 1.4 大项目图谱实测（600 节点 / 1154 边）

实测暴露并修复了两处性能与可用性问题：

1. **简单截断导致跨类边归零**：原 `nodes.slice(0, 600)` 在 620 份资料 + 40 条日志场景下截出 600 个纯「资料」节点，所有以日志为起点的证据链边被过滤，显示 `0 条边`。
   - 修复：按六类对象配额抽样（每类 100），优先保留有链接节点，再按有链接优先补足剩余配额。
   - 复测结果：`600 节点 · 1154 条边`，六类对象与跨类边完整可见。
2. **逐元素 `getComputedStyle` + 大图默认力导向阻塞主线程**：原样式函数对 1754 个元素逐一读取 CSS 变量，且默认 `cose` 布局，首次渲染 **5017.4 ms**。
   - 修复：Effect 内一次性缓存主题色变量；超过 250 节点默认 `breadthfirst` 层次布局，力导向标注「大图较慢」并调优 `nodeRepulsion`/`numIter`。
   - 复测结果：首次渲染 **525.7 ms**（9.5× 提升）；层次 304.8 ms / 环形 268.9 ms / 手动力导向 1990.5 ms。

## 2. 用户反馈缺陷修复

### APM-014（RESOLVED）：选中光标漂移与 SQL 工作台标题被遮挡

- 根因：
  1. `.cm-host` 外层 `overflow:auto` 与 CodeMirror 内部 `.cm-scroller` 形成双滚动容器；
  2. CodeMirror 的 `scrollIntoView` 连带滚动所有可滚动祖先（`.content`），使 `.page-head h1` 滚至 `top=-83`（落在顶栏下方），并造成行命中坐标错位；
  3. `--editor-line-height` 为无单位倍数，12.5×1.4 = 17.5px 等小数行高在高 DPI 下存在亚像素偏差。
- 修复：
  - 移除 `.cm-host` 的 `overflow:auto`，由 `.cm-scroller` 独立滚动并设 `overscroll-behavior: contain`；
  - 编辑器聚焦期间锁定 `.content` 滚动基线，仅当用户在其外部滚轮时解除锁定；
  - 新增整数像素变量 `--editor-line-height-px = round(fontSize × lineHeight)`，统一编辑器与外层行高。
- 回归验证：1.0 / 1.25 DPI × (12.5/1.6、12/1.4、16/2.0) 共 56 次逐行点击，行命中与光标归属 100% 一致；`.content.scrollTop = 0`，`h1Top = 80 ≥ topbarBottom = 56`。

### APM-015（RESOLVED）：SQL 语句缺少自动换行与缩进整理

- 实现：`src/lib/sqlFormatter.js`（零新依赖，离线纯文本变换）+ `.d.ts` + 6 项单元测试；不连接数据库、不执行 SQL。
- 能力：关键字大写、子句换行、SELECT/WHERE/ON 列表缩进、CASE 层级缩进、`BETWEEN ... AND` 同行保留、字符串/注释/引号标识符原样保留、多语句分号分隔、幂等。
- 三条入口：粘贴 SQL 自动整理、工具栏「格式化 SQL」按钮、`Ctrl+Shift+F` 快捷键。
- 回归验证：三条路径输出一致；26 项 `node --test` 全部通过。

## 3. 已知边界与后续

- Windows 实机冷启动（≤ 2 秒）与 125% DPI 显示缩放仍需在安装后复核。
- 手动切换 600 节点力导向布局约 2 秒；后续可补「以某节点为中心展开 N 度关系」（PRD FR-5.1）与 Web Worker 布局。
- `vite build` 仍有 `>500 kB` chunk warning，不影响构建与安装包体积。
- schema v8 下链接版本绑定 `target_version_no` / `target_sha256`、矛盾登记卡、四项健康度真实计算仍待 S2 v9 迁移。
