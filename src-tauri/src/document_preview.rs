use crate::office_preview::{attribute, decode_xml, elements, resolve_project_file_path};
use serde::Serialize;
use sevenz_rust::{Password, SevenZReader};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

const MAX_DOCUMENT_BYTES: u64 = 30 * 1024 * 1024;
const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 200_000;
const MAX_XML_ENTRY_BYTES: u64 = 8 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 512;
const MAX_TOTAL_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRY_PREVIEW_BYTES: usize = 4 * 1024 * 1024;
const MAX_OFD_PAGES: usize = 100;
const MAX_OFD_TEXT_NODES_PER_PAGE: usize = 2000;

const TEXT_EXTENSIONS: &[&str] = &["txt", "md", "csv", "json", "sql", "xml", "log"];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DocumentBytes {
    pub format: String,
    pub media_type: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub base64: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TextPreview {
    pub format: String,
    pub content: String,
    pub size_bytes: u64,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OfdTextNode {
    pub x_mm: f64,
    pub y_mm: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OfdPagePreview {
    pub index: usize,
    pub page_id: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub paragraphs: Vec<String>,
    pub text_nodes: Vec<OfdTextNode>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OfdPreview {
    pub format: String,
    pub document_type: String,
    pub title: String,
    pub author: String,
    pub creation_date: String,
    pub page_count: usize,
    pub pages: Vec<OfdPagePreview>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ArchiveEntryPreview {
    pub name: String,
    pub size_bytes: u64,
    pub compressed_size_bytes: u64,
    pub is_directory: bool,
    pub crc32: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ArchiveEntryContent {
    pub name: String,
    pub format: String,
    pub media_type: String,
    pub size_bytes: u64,
    pub text: String,
    pub base64: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ArchivePreview {
    pub format: String,
    pub entry_count: usize,
    pub truncated: bool,
    pub entries: Vec<ArchiveEntryPreview>,
    pub content: Option<ArchiveEntryContent>,
}

fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        output.push(ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        output.push(ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[(triple & 0x3f) as usize] as char);
        } else {
            output.push('=');
        }
    }
    output
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn extension_of(path: &str) -> String {
    path.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

fn media_type_of(extension: &str) -> &'static str {
    match extension {
        "pdf" => "application/pdf",
        "ofd" => "application/vnd.ofd-document",
        "7z" => "application/x-7z-compressed",
        "zip" => "application/zip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "sql" => "text/x-sql",
        "xml" => "application/xml",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

fn safe_entry_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name.contains('\\')
        && !name.starts_with('/')
        && !name.split('/').any(|part| part == "..")
}

fn read_entry_bytes<R: Read + ?Sized>(
    reader: &mut R,
    limit: usize,
) -> Result<(Vec<u8>, bool), String> {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 16 * 1024];
    loop {
        let count = reader
            .read(&mut chunk)
            .map_err(|error| format!("读取压缩条目失败：{error}"))?;
        if count == 0 {
            return Ok((bytes, false));
        }
        if bytes.len() + count > limit {
            let remaining = limit.saturating_sub(bytes.len());
            bytes.extend_from_slice(&chunk[..remaining]);
            return Ok((bytes, true));
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
}

fn build_entry_content(
    name: &str,
    bytes: Vec<u8>,
    truncated: bool,
    text_decoded: bool,
) -> ArchiveEntryContent {
    let extension = extension_of(name);
    let media_type = media_type_of(&extension);
    let is_text = text_decoded && TEXT_EXTENSIONS.contains(&extension.as_str());
    let text = if is_text {
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        String::new()
    };
    let base64 = if is_text {
        String::new()
    } else {
        base64_encode(&bytes)
    };
    ArchiveEntryContent {
        name: name.to_string(),
        format: extension,
        media_type: media_type.to_string(),
        size_bytes: bytes.len() as u64,
        text,
        base64,
        truncated,
    }
}

pub fn read_document_bytes(
    project_path: &Path,
    relative_path: &str,
) -> Result<DocumentBytes, String> {
    let (_root, path) = resolve_project_file_path(
        project_path,
        relative_path,
        &["pdf", "ofd", "7z", "zip"],
        "当前字节预览仅支持 PDF / OFD / 7Z / ZIP 格式",
        MAX_DOCUMENT_BYTES,
        "文档超过 30 MB 预览上限",
    )?;
    let bytes = std::fs::read(&path).map_err(|error| format!("无法读取文档：{error}"))?;
    let extension = extension_of(relative_path);
    if extension == "pdf" && !bytes.starts_with(b"%PDF-") {
        return Err("PDF 文件签名无效，文件可能已损坏或被伪装。".into());
    }
    if extension == "7z" && !bytes.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return Err("7Z 文件签名无效，文件可能已损坏或被伪装。".into());
    }
    if extension == "ofd" && !bytes.starts_with(b"PK\x03\x04") {
        return Err("OFD 文件不是有效的 ZIP/OFD 容器。".into());
    }
    Ok(DocumentBytes {
        media_type: media_type_of(&extension).to_string(),
        format: extension,
        size_bytes: bytes.len() as u64,
        sha256: sha256_hex(&bytes),
        base64: base64_encode(&bytes),
    })
}

pub fn read_text_preview(project_path: &Path, relative_path: &str) -> Result<TextPreview, String> {
    let (_root, path) = resolve_project_file_path(
        project_path,
        relative_path,
        &["txt", "md", "csv", "json", "sql"],
        "当前文本预览仅支持 TXT / MD / CSV / JSON / SQL 格式",
        MAX_TEXT_BYTES,
        "文本文件超过 2 MB 预览上限",
    )?;
    let bytes = std::fs::read(&path).map_err(|error| format!("无法读取文本文件：{error}"))?;
    let mut content = String::from_utf8(bytes.clone())
        .map_err(|_| "文本文件不是有效 UTF-8，无法安全预览".to_string())?;
    if content.contains('\0') {
        return Err("文本文件包含二进制空字节，拒绝按文本预览".into());
    }
    let mut truncated = bytes.len() as u64 > MAX_TEXT_BYTES;
    if content.chars().count() > MAX_TEXT_CHARS {
        content = content.chars().take(MAX_TEXT_CHARS).collect();
        truncated = true;
    }
    Ok(TextPreview {
        format: extension_of(relative_path),
        content,
        size_bytes: bytes.len() as u64,
        truncated,
    })
}

fn zip_xml_entry(archive: &mut ZipArchive<File>, name: &str) -> Result<String, String> {
    let entry = archive
        .by_name(name)
        .map_err(|_| format!("OFD 文件缺少必要内容：{name}"))?;
    if entry.size() > MAX_XML_ENTRY_BYTES {
        return Err("OFD XML 内容超过 8 MB 上限".into());
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry
        .take(MAX_XML_ENTRY_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("读取 OFD XML 失败：{error}"))?;
    if bytes.len() as u64 > MAX_XML_ENTRY_BYTES {
        return Err("OFD XML 内容超过大小限制".into());
    }
    String::from_utf8(bytes).map_err(|_| "OFD XML 内容不是有效 UTF-8".into())
}

fn tag_text(xml: &str, tag: &str) -> String {
    let variants = if xml.contains(&format!("<ofd:{tag}")) {
        vec![format!("ofd:{tag}"), tag.to_string()]
    } else {
        vec![tag.to_string(), format!("ofd:{tag}")]
    };
    for name in variants {
        let matches = elements(xml, &name);
        if let Some((_, content)) = matches.into_iter().next() {
            return decode_xml(content).trim().to_string();
        }
    }
    String::new()
}

fn ofd_safe_relative(input: &str) -> Result<String, String> {
    if input.trim().is_empty()
        || input.contains('\\')
        || input.starts_with('/')
        || input
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err("OFD 文档内部结构包含不安全路径".into());
    }
    Ok(input.to_string())
}

fn ofd_text_nodes(content_xml: &str) -> Vec<OfdTextNode> {
    let tags = if content_xml.contains("<ofd:TextCode") {
        vec!["ofd:TextCode", "TextCode"]
    } else {
        vec!["TextCode", "ofd:TextCode"]
    };
    let mut nodes = Vec::new();
    for tag in tags {
        for (open_tag, body) in elements(content_xml, tag) {
            let text = decode_xml(body);
            if text.trim().is_empty() {
                continue;
            }
            let x_mm = attribute(open_tag, "X")
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(0.0);
            let y_mm = attribute(open_tag, "Y")
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(0.0);
            nodes.push(OfdTextNode { x_mm, y_mm, text });
            if nodes.len() >= MAX_OFD_TEXT_NODES_PER_PAGE {
                return nodes;
            }
        }
        if !nodes.is_empty() {
            break;
        }
    }
    nodes
}

fn ofd_paragraphs(nodes: &[OfdTextNode]) -> Vec<String> {
    if nodes.is_empty() {
        return Vec::new();
    }
    let has_coordinates = nodes
        .iter()
        .any(|node| node.x_mm != 0.0 || node.y_mm != 0.0);
    if !has_coordinates {
        return nodes
            .chunks(6)
            .map(|chunk| {
                chunk
                    .iter()
                    .map(|node| node.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
    }
    let mut lines: Vec<(i64, f64, String)> = Vec::new();
    for node in nodes {
        let row = (node.y_mm * 2.0).round() as i64;
        if let Some(existing) = lines.iter_mut().rev().find(|(y, _, _)| *y == row) {
            if node.x_mm < existing.1 {
                existing.1 = node.x_mm;
                existing.2 = format!("{}{}", node.text, existing.2);
            } else {
                existing.2.push_str(&node.text);
            }
        } else {
            lines.push((row, node.x_mm, node.text.clone()));
        }
    }
    lines.sort_by_key(|(row, _, _)| *row);
    lines.into_iter().map(|(_, _, text)| text).collect()
}

pub fn read_ofd_preview(project_path: &Path, relative_path: &str) -> Result<OfdPreview, String> {
    let (_root, path) = resolve_project_file_path(
        project_path,
        relative_path,
        &["ofd"],
        "当前仅支持 OFD 版式文件预览",
        MAX_DOCUMENT_BYTES,
        "OFD 文件超过 30 MB 预览上限",
    )?;
    let file = File::open(&path).map_err(|error| format!("无法打开 OFD 文件：{error}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("OFD 文件不是有效的 ZIP 容器：{error}"))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err("OFD 文件包含过多压缩条目".into());
    }
    let root_xml = zip_xml_entry(&mut archive, "OFD.xml")?;
    let doc_root = ofd_safe_relative(&tag_text(&root_xml, "DocRoot"))?;
    let document_type = tag_text(&root_xml, "DocumentType");
    let document_path = format!("{doc_root}/Document.xml");
    let document_xml = zip_xml_entry(&mut archive, &document_path)?;
    let title = tag_text(&document_xml, "Title");
    let author = tag_text(&document_xml, "Author");
    let creation_date = tag_text(&document_xml, "CreationDate");

    let width_mm = elements(&document_xml, "PageSize")
        .into_iter()
        .next()
        .and_then(|(tag, _)| attribute(tag, "Width"))
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(210.0);
    let height_mm = elements(&document_xml, "PageSize")
        .into_iter()
        .next()
        .and_then(|(tag, _)| attribute(tag, "Height"))
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(297.0);

    let mut page_defs = Vec::new();
    for tag_name in ["ofd:Page", "Page"] {
        for (open_tag, _) in elements(&document_xml, tag_name) {
            let page_id = attribute(open_tag, "ID").unwrap_or_default();
            if let Some(base_loc) = attribute(open_tag, "BaseLoc") {
                page_defs.push((page_id, ofd_safe_relative(&base_loc)?));
            }
        }
        if !page_defs.is_empty() {
            break;
        }
    }
    let mut truncated = page_defs.len() > MAX_OFD_PAGES;
    let mut pages = Vec::new();
    for (index, (page_id, base_loc)) in page_defs.iter().take(MAX_OFD_PAGES).enumerate() {
        let content_path = format!("{doc_root}/{base_loc}/Content.xml");
        let content_xml = match zip_xml_entry(&mut archive, &content_path) {
            Ok(xml) => xml,
            Err(_) => continue,
        };
        let nodes = ofd_text_nodes(&content_xml);
        if nodes.len() >= MAX_OFD_TEXT_NODES_PER_PAGE {
            truncated = true;
        }
        let paragraphs = ofd_paragraphs(&nodes);
        pages.push(OfdPagePreview {
            index: index + 1,
            page_id: page_id.clone(),
            width_mm,
            height_mm,
            paragraphs,
            text_nodes: nodes,
            truncated: false,
        });
    }
    if pages.len() > MAX_OFD_PAGES {
        truncated = true;
    }
    Ok(OfdPreview {
        format: "ofd".into(),
        document_type,
        title,
        author,
        creation_date,
        page_count: pages.len(),
        pages,
        truncated,
    })
}

fn sevenz_archive(path: &Path, requested_entry: &str) -> Result<ArchivePreview, String> {
    let file = File::open(path).map_err(|error| format!("无法打开 7Z 文件：{error}"))?;
    let len = file
        .metadata()
        .map_err(|error| format!("无法读取 7Z 文件属性：{error}"))?
        .len();
    let mut reader = SevenZReader::new(file, len, Password::empty())
        .map_err(|error| format!("无法解析 7Z 压缩包：{error}"))?;
    let mut entries = Vec::new();
    for item in reader.archive().files.iter() {
        if !safe_entry_name(item.name()) {
            continue;
        }
        entries.push(ArchiveEntryPreview {
            name: item.name().to_string(),
            size_bytes: item.size(),
            compressed_size_bytes: item.compressed_size,
            is_directory: item.is_directory(),
            crc32: if item.has_crc {
                format!("{:08x}", item.crc as u32)
            } else {
                String::new()
            },
        });
        if entries.len() >= MAX_ARCHIVE_ENTRIES {
            break;
        }
    }
    let entry_count = entries.len();
    let truncated = reader.archive().files.len() > MAX_ARCHIVE_ENTRIES;
    let mut content = None;
    let mut total_unpacked = 0_u64;
    let mut limit_reached = false;
    let requested = requested_entry.trim();
    reader
        .for_each_entries(|entry, data| {
            total_unpacked = total_unpacked.saturating_add(entry.size());
            if total_unpacked > MAX_TOTAL_UNPACKED_BYTES {
                limit_reached = true;
                return Ok(false);
            }
            if !requested.is_empty() && entry.name() == requested && content.is_none() {
                let (bytes, part_truncated) = read_entry_bytes(data, MAX_ENTRY_PREVIEW_BYTES)
                    .map_err(|error| sevenz_rust::Error::Other(error.into()))?;
                let mut item = build_entry_content(entry.name(), bytes, part_truncated, true);
                if limit_reached {
                    item.truncated = true;
                }
                content = Some(item);
            }
            Ok(true)
        })
        .map_err(|error| format!("解压 7Z 条目失败（可能为加密或不支持的压缩算法）：{error}"))?;
    Ok(ArchivePreview {
        format: "7z".into(),
        entry_count,
        truncated: truncated || limit_reached,
        entries,
        content,
    })
}

fn zip_archive(path: &Path, requested_entry: &str) -> Result<ArchivePreview, String> {
    let file = File::open(path).map_err(|error| format!("无法打开 ZIP 文件：{error}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("无法解析 ZIP 压缩包：{error}"))?;
    let mut entries = Vec::new();
    let truncated = archive.len() > MAX_ARCHIVE_ENTRIES;
    for index in 0..archive.len().min(MAX_ARCHIVE_ENTRIES) {
        let item = archive
            .by_index(index)
            .map_err(|error| format!("读取 ZIP 条目失败：{error}"))?;
        let name = item.name().to_string();
        if !safe_entry_name(&name) {
            continue;
        }
        entries.push(ArchiveEntryPreview {
            name,
            size_bytes: item.size(),
            compressed_size_bytes: item.compressed_size(),
            is_directory: item.is_dir(),
            crc32: format!("{:08x}", item.crc32()),
        });
    }
    let entry_count = entries.len();
    let requested = requested_entry.trim();
    let mut content = None;
    if !requested.is_empty() && safe_entry_name(requested) {
        if let Ok(mut item) = archive.by_name(requested) {
            if item.size() > MAX_ENTRY_PREVIEW_BYTES as u64 {
                return Err("该压缩包条目超过 4 MB 预览上限".into());
            }
            let (bytes, part_truncated) = read_entry_bytes(&mut item, MAX_ENTRY_PREVIEW_BYTES)?;
            content = Some(build_entry_content(requested, bytes, part_truncated, true));
        }
    }
    Ok(ArchivePreview {
        format: "zip".into(),
        entry_count,
        truncated,
        entries,
        content,
    })
}

pub fn read_archive_preview(
    project_path: &Path,
    relative_path: &str,
    entry_name: &str,
) -> Result<ArchivePreview, String> {
    let (_root, path) = resolve_project_file_path(
        project_path,
        relative_path,
        &["7z", "zip"],
        "当前压缩包预览仅支持 7Z / ZIP 格式",
        MAX_DOCUMENT_BYTES,
        "压缩包超过 30 MB 预览上限",
    )?;
    let extension = extension_of(relative_path);
    if extension == "7z" {
        sevenz_archive(&path, entry_name)
    } else {
        zip_archive(&path, entry_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use zip::write::FileOptions;
    use zip::ZipWriter;

    static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(1);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "apm-document-preview-{}-{}",
                std::process::id(),
                NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn project_with_file(name: &str, bytes: &[u8]) -> (TempDir, PathBuf) {
        let temp = TempDir::new();
        let root = temp.path().join("project");
        fs::create_dir_all(&root).unwrap();
        project_store::initialize_project(
            &root.to_string_lossy(),
            "document-preview",
            "文档预览",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        fs::write(root.join(name), bytes).unwrap();
        (temp, root)
    }

    fn zip_entries(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, content) in entries {
            writer.start_file(*name, FileOptions::default()).unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn reads_pdf_bytes_with_signature_and_hash() {
        let (_temp, root) = project_with_file("凭证.pdf", b"%PDF-1.7\n1 0 obj\n");
        let result = read_document_bytes(&root, "凭证.pdf").unwrap();
        assert_eq!(result.format, "pdf");
        assert_eq!(result.size_bytes, 17);
        assert_eq!(result.sha256, sha256_hex(b"%PDF-1.7\n1 0 obj\n"));
        assert_eq!(result.base64, base64_encode(b"%PDF-1.7\n1 0 obj\n"));
    }

    #[test]
    fn rejects_fake_pdf_signature() {
        let (_temp, root) = project_with_file("假凭证.pdf", b"NOT A PDF");
        assert!(read_document_bytes(&root, "假凭证.pdf")
            .unwrap_err()
            .contains("PDF 文件签名无效"));
    }

    #[test]
    fn parses_ofd_metadata_and_text_nodes() {
        let bytes = zip_entries(&[
            (
                "OFD.xml",
                r#"<ofd:OFD><ofd:DocumentType>公文</ofd:DocumentType><ofd:DocRoot>Doc_0</ofd:DocRoot></ofd:OFD>"#,
            ),
            (
                "Doc_0/Document.xml",
                r#"<ofd:Document><ofd:CommonData><ofd:Title>审计通知</ofd:Title><ofd:Author>审计局</ofd:Author><ofd:CreationDate>2026-12-29</ofd:CreationDate></ofd:CommonData><ofd:PageSize Width="210" Height="297"/><ofd:Pages><ofd:Page ID="1" BaseLoc="Pages/Page_0"/></ofd:Pages></ofd:Document>"#,
            ),
            (
                "Doc_0/Pages/Page_0/Content.xml",
                r#"<ofd:Page><ofd:Layer><ofd:TextObject><ofd:TextCode X="20" Y="30">审计 &amp; 复核</ofd:TextCode><ofd:TextCode X="60" Y="30">通知书</ofd:TextCode></ofd:TextObject></ofd:Layer></ofd:Page>"#,
            ),
        ]);
        let (_temp, root) = project_with_file("通知.ofd", &bytes);
        let result = read_ofd_preview(&root, "通知.ofd").unwrap();
        assert_eq!(result.title, "审计通知");
        assert_eq!(result.author, "审计局");
        assert_eq!(result.document_type, "公文");
        assert_eq!(result.page_count, 1);
        assert_eq!(result.pages[0].width_mm, 210.0);
        assert_eq!(result.pages[0].paragraphs, vec!["审计 & 复核通知书"]);
        assert_eq!(result.pages[0].text_nodes[0].x_mm, 20.0);
    }

    #[test]
    fn rejects_ofd_with_unsafe_doc_root() {
        let bytes = zip_entries(&[(
            "OFD.xml",
            "<ofd:OFD><ofd:DocRoot>../outside</ofd:DocRoot></ofd:OFD>",
        )]);
        let (_temp, root) = project_with_file("unsafe.ofd", &bytes);
        let error = read_ofd_preview(&root, "unsafe.ofd").unwrap_err();
        assert!(error.contains("不安全路径"), "实际错误：{error}");
    }

    #[test]
    fn lists_zip_entries_and_reads_text_content() {
        let bytes = zip_entries(&[
            ("清单.txt", "现金 100\n银行存款 200"),
            ("凭证/底稿.csv", "科目,金额\n现金,100"),
        ]);
        let (_temp, root) = project_with_file("证据包.zip", &bytes);
        let result = read_archive_preview(&root, "证据包.zip", "清单.txt").unwrap();
        assert_eq!(result.format, "zip");
        assert_eq!(result.entry_count, 2);
        assert_eq!(
            result.content.as_ref().unwrap().text,
            "现金 100\n银行存款 200"
        );
        assert_eq!(
            result
                .entries
                .iter()
                .find(|e| e.name == "凭证/底稿.csv")
                .unwrap()
                .crc32
                .len(),
            8
        );
    }

    #[test]
    fn rejects_unsafe_archive_entry_names() {
        let bytes = zip_entries(&[("../outside.txt", "secret")]);
        let (_temp, root) = project_with_file("bad.zip", &bytes);
        let result = read_archive_preview(&root, "bad.zip", "../outside.txt").unwrap();
        assert_eq!(result.entry_count, 0);
        assert!(result.content.is_none());
    }

    #[test]
    fn reads_text_preview_and_rejects_binary() {
        let (_temp, root) = project_with_file("笔记.md", "# 审计要点\n- 核对现金".as_bytes());
        let result = read_text_preview(&root, "笔记.md").unwrap();
        assert_eq!(result.format, "md");
        assert!(result.content.contains("核对现金"));
        fs::write(root.join("bin.txt"), [0x00, 0x01]).unwrap();
        assert!(read_text_preview(&root, "bin.txt")
            .unwrap_err()
            .contains("二进制空字节"));
    }

    #[test]
    fn base64_encoder_matches_standard_padding() {
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
    }
}
