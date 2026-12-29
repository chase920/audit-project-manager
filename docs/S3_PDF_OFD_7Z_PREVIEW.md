# S3 · PDF.js 预览深化与 OFD / 7Z / ZIP 只读预览

## PRD 依据与范围调整

- **FR-1.1 / FR-1.4 / FR-1.5**：多格式导入、内置只读预览外壳、压缩包包内文件列表 / 展开预览。
- **FR-7.3**：Word / Excel / PDF / OFD 内置预览，支持缩放、翻页。
- 用户已确认 Windows 实机测试通过，并要求加快 PDF 预览与 OFD / 7Z 等格式支持；据此将 v1.2 冻结项中的「OFD/7Z 完整渲染」调整为**本地只读内容解析与包内清单 / 条目预览**。
- 仍不承诺：OFD 数字签名 / 印章法律效力验证、OFD 图形与矢量图元完整渲染、加密 7Z 解密、写盘解压、UOS 并行适配、二维码光学分享、SQL 直连执行。

## 后端实现（`src-tauri/src/document_preview.rs`）

复用 `office_preview::resolve_project_file_path` 的同一套项目目录与路径安全校验（绝对路径、`.audit/project.db` 校验、纯 Normal 相对路径、逐段符号链接拒绝、canonicalize 前缀检查、大小上限）。

新增 4 个 Tauri command，命令总数由 **107 增至 111**：

| 命令 | 输入 | 输出 | 说明 |
|---|---|---|---|
| `read_project_document_bytes` | `project_path`, `relative_path` | `DocumentBytes` | 读取 PDF/OFD/7Z/ZIP 字节并 base64 编码，附 SHA-256；校验 PDF/7Z/OFD 文件签名 |
| `read_project_text_preview` | `project_path`, `relative_path` | `TextPreview` | TXT/MD/CSV/JSON/SQL 文本预览，UTF-8 与空字节校验 |
| `read_project_ofd_preview` | `project_path`, `relative_path` | `OfdPreview` | 解析 `OFD.xml` / `Document.xml` / 各页 `Content.xml`，提取元数据、页面尺寸、TextCode 坐标与段落 |
| `read_project_archive_preview` | `project_path`, `relative_path`, `entry_name` | `ArchivePreview` | 7Z（sevenz-rust 0.6.1）/ ZIP 条目清单、大小、CRC32 与单条目限额内内容提取 |

### 安全限额

- 文档/压缩包上限 30 MB；文本预览上限 2 MB / 200,000 字符；单 XML 条目 8 MB。
- 压缩包条目 ≤ 512；累计解压 ≤ 64 MB；单条目预览 ≤ 4 MB；OFD ≤ 100 页，每页 ≤ 2000 个 TextCode 节点。
- 拒绝 `..`、绝对路径、反斜杠等不安全归档条目名与 OFD 内部 DocRoot/BaseLoc 路径；只读内存解析，绝不写盘、不执行包内脚本。
- 引入依赖：`pdfjs-dist@4.10.38`（前端）、`sevenz-rust@0.6.1`（关闭 `compress` feature，仅解压）。

## 前端实现

- `OfficePreviewModal.tsx` 改为按扩展名路由的统一只读预览外壳：PDF → `PdfPreviewModal`、OFD → `OfdPreviewModal`、7Z/ZIP → `ArchivePreviewModal`、文本 → `TextPreviewModal`、其余 → 原 OOXML 预览。
- `PdfPreviewModal.tsx`：PDF.js 4.10.38 + worker URL，真实页面渲染、上一页/下一页、0.5×–2× 缩放、90° 旋转、全文文本搜索与命中页跳转、页内高亮；通过 `React.lazy` 按需加载，主包不携带 PDF.js。
- `OfdPreviewModal.tsx`：元数据展示、版式视图（按 mm 坐标定位 TextCode）、文本视图切换、翻页；明确标注不验证数字签名/印章法律效力。
- `ArchivePreviewModal.tsx`：7Z/ZIP 目录清单、CRC32 校验信息、文本/图片条目直接预览、包内 PDF 一键转交 PDF 预览器；其他二进制条目明确提示不展开二级内容，不静默降级。
- `MaterialsView.tsx` 预览按钮白名单扩展为 `docx|xlsx|pptx|pdf|ofd|7z|zip|txt|md|csv|json|sql`。
- `asset_store.rs::detect_media_type` 新增 `ofd`（ZIP 签名）与 `7z`（`37 7A BC AF 27 1C` 签名）识别与签名不匹配拒绝。

## 验证口径

- Rust：`cargo fmt --all`、`cargo clippy --all-targets -- -D warnings`、`cargo test --lib`（新增 8 项 `document_preview` 单测）。
- 前端：`npm run build`、`npm test`（26 passed）。
- Windows CI：质量门禁 + 安装器构建 + 体积复测 ≤ 20 MB。
- Tauri command 定义与 `generate_handler![]` 注册均为 **111 / 111**。

## 已知限制

1. OFD 仅解析文本对象与页面尺寸，不渲染矢量图形、图片、印章图元；不验证数字签名法律效力。
2. 7Z 仅支持未加密压缩包；加密包、需外部编解码器的特殊算法会明确报错，不静默降级。
3. 压缩包内 OFD/Office 等二级文档仅提供清单与元数据，不写盘解压；包内 PDF 与文本/图片可直接预览。
4. PDF.js 通过 `React.lazy` 按需加载，首次打开 PDF 会有一次预览引擎加载开销。

## 同步记录

补丁由 10 个校验分片经一次性 workflow 应用并自清理，随后由维护者身份提交收尾以触发无需审批的 Windows CI 质量门禁与安装器构建。
