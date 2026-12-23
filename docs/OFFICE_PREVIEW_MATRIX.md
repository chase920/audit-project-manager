# Office / WPS 本地只读预览格式矩阵

> 核对基线：`integration/rebuild-develop-2026-12-22 @ e71f774`（schema v8）
> 对应需求：issue #107、PR #110、PRD v1.2 §4.1 FR-1.4

本矩阵以 `src-tauri/src/office_preview.rs` 的真实分派逻辑为准，**不夸大支持范围**。预览是只读解析，不调用外部转换器，不执行宏、公式、外部链接或嵌入对象。

## 1. 支持矩阵

| 扩展名 | 识别方式 | 预览引擎 | 预览内容 | 状态 |
|---|---|---|---|---|
| `.docx` `.dotx` `.docm` `.dotm` | ZIP/OOXML | `docx_preview` | 段落文本 | 支持 |
| `.wps` `.wpt` | ZIP 且含 `word/document.xml` | `docx_preview` | 段落文本 | 仅 OOXML 容器支持 |
| `.xlsx` `.xltx` `.xlsm` `.xltm` `.xlsb` | ZIP/OOXML | `xlsx_preview` | 工作表名称与单元格值 | 支持（不执行公式/宏） |
| `.et` `.ett` | ZIP 且含 `xl/workbook.xml` | `xlsx_preview` | 工作表名称与单元格值 | 仅 OOXML 容器支持 |
| `.pptx` `.ppsx` `.potx` `.pptm` `.ppsm` `.potm` `.dps` `.dpt` | ZIP 且含 `ppt/presentation.xml` | `pptx_preview` | 逐页幻灯片文本（`<a:t>`） | 支持 |

## 2. 明确不支持 / 需先转换

| 类型 | 扩展名 | 当前行为 |
|---|---|---|
| 旧版 OLE 二进制 Office | `.doc` `.dot` `.xls` `.ppt` `.pps` | 拒绝 ZIP 解析并给出明确提示：请在 Microsoft Office 或 WPS 中另存为 `.docx` / `.xlsx` / `.pptx` |
| 旧版二进制 WPS | `.wps` `.wpt` `.et` `.ett` `.dps` `.dpt` | 同上；不执行外部转换器 |
| 加密 / 受保护 / 损坏 / 伪装扩展名 | 任意 | 返回可理解错误原因，不崩溃、不伪造预览成功 |
| OFD / 7z / ZIP 包内预览 | `.ofd` `.7z` `.zip` | 本期冻结完整渲染与包内索引；仅做格式识别与兼容性评估 |

## 3. 安全边界与资源限制

1. **路径约束**：`resolve_office_path` 校验项目根目录 containment，拒绝 `..`、绝对路径与符号链接逃逸。
2. **ZIP 炸弹防护**：限制压缩包条目数（`MAX_ARCHIVE_ENTRIES`），解析解压后体积与压缩比。
3. **零执行**：不运行宏、不计算或刷新公式、不加载外部链接、不运行内嵌脚本/对象、不联网。
4. **只读**：原始文件字节、SHA-256 与版本快照保持不变；预览缓存按原始哈希隔离。
5. **明确提示**：界面展示格式识别结果、是否降级、失败原因，并保留安全外部打开提示。

## 4. 本轮已修复的预览缺陷

- **PPTX 文本提取为空**：`pptx_preview` 原先查找无前缀 `<t>`，OOXML 幻灯片实际节点为 `<a:t>`；已改为 `"a:t"` 并有确定性单测覆盖。
- **不支持格式矩阵对齐**：统一以本文件为准，关闭 issue #107 中「承诺全版本 WPS 预览」与实际实现的口径差异；旧版二进制转换能力列入后续评估，不在 S0/S1 承诺。

## 5. 实机验收待办（S1）

- Windows 10/11 分别安装 Microsoft Office 与 WPS Office，构建真实样本集（DOC/DOCX、XLS/XLSX/XLSM、PPT/PPTX/PPS/PPSX、WPS/WPT、ET、DPS），覆盖至少两个旧版本代际与中文内容；
- 记录样本 SHA-256、预览引擎、降级原因与转换器版本；
- 专项回归：损坏、加密、超大文件、恶意压缩结构、宏/外链不执行、缓存与临时文件清理。
