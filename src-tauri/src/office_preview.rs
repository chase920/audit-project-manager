use serde::Serialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use zip::ZipArchive;

const MAX_OFFICE_FILE_BYTES: u64 = 30 * 1024 * 1024;
const MAX_XML_ENTRY_BYTES: u64 = 8 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 256;
const MAX_DOCX_TEXT_CHARS: usize = 100_000;
const MAX_XLSX_ROWS: usize = 50;
const MAX_XLSX_COLUMNS: usize = 20;
const MAX_XLSX_CELLS: usize = MAX_XLSX_ROWS * MAX_XLSX_COLUMNS;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OfficePreview {
    pub format: String,
    pub paragraphs: Vec<String>,
    pub sheets: Vec<SheetPreview>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SheetPreview {
    pub name: String,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}

pub(crate) fn resolve_project_file_path(
    project_path: &Path,
    relative_path: &str,
    allowed_extensions: &[&str],
    unsupported_message: &str,
    max_bytes: u64,
    size_error_message: &str,
) -> Result<(PathBuf, PathBuf), String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root_metadata =
        fs::symlink_metadata(project_path).map_err(|error| format!("无法检查项目目录：{error}"))?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err("项目目录不能是符号链接或特殊文件".into());
    }
    let root = project_path
        .canonicalize()
        .map_err(|error| format!("无法访问项目目录：{error}"))?;
    let metadata_dir = root.join(".audit");
    let metadata = fs::symlink_metadata(&metadata_dir)
        .map_err(|error| format!("无法检查项目元数据目录：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目元数据目录不能是符号链接".into());
    }
    let database = metadata_dir.join("project.db");
    let database_metadata =
        fs::symlink_metadata(&database).map_err(|error| format!("无法检查项目数据库：{error}"))?;
    if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
        return Err("项目数据库必须是普通文件".into());
    }

    let relative = Path::new(relative_path);
    if relative_path.trim().is_empty()
        || relative_path.contains('\\')
        || relative.is_absolute()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err("预览文件路径无效或包含越界路径".into());
    }
    let extension = relative
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    if !allowed_extensions.contains(&extension.to_ascii_lowercase().as_str()) {
        return Err(unsupported_message.into());
    }

    let mut current = root.clone();
    let components: Vec<_> = relative.components().collect();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(part) = component else {
            return Err("预览路径包含不安全的目录项".into());
        };
        current.push(part);
        let entry = fs::symlink_metadata(&current)
            .map_err(|error| format!("无法读取 Office 文件路径：{error}"))?;
        if entry.file_type().is_symlink() {
            return Err("预览路径包含符号链接，拒绝读取".into());
        }
        if index + 1 < components.len() && !entry.is_dir() {
            return Err("预览路径中的目录项不是文件夹".into());
        }
        if index + 1 == components.len() && !entry.is_file() {
            return Err("预览目标必须是普通文件".into());
        }
    }
    let canonical = current
        .canonicalize()
        .map_err(|error| format!("无法访问 Office 文件：{error}"))?;
    if !canonical.starts_with(&root) {
        return Err("Office 文件路径超出项目目录".into());
    }
    let size = fs::metadata(&canonical)
        .map_err(|error| format!("无法读取 Office 文件属性：{error}"))?
        .len();
    if size == 0 {
        return Err("Office 文件为空".into());
    }
    if size > max_bytes {
        return Err(size_error_message.into());
    }
    Ok((root, canonical))
}

fn resolve_office_path(
    project_path: &Path,
    relative_path: &str,
) -> Result<(PathBuf, PathBuf), String> {
    resolve_project_file_path(
        project_path,
        relative_path,
        &[
            "doc", "dot", "docx", "dotx", "docm", "dotm", "xls", "xlsx", "xltx", "xlsm", "xltm",
            "xlsb", "ppt", "pps", "pptx", "ppsx", "potx", "pptm", "ppsm", "potm", "wps", "wpt",
            "et", "ett", "dps", "dpt",
        ],
        "当前仅支持本地 Office 预览格式（DOCX/XLSX/PPTX 及兼容的 WPS OOXML 容器）",
        MAX_OFFICE_FILE_BYTES,
        "Office 文件超过 30 MB 预览上限",
    )
}

fn read_zip_entry(archive: &mut ZipArchive<File>, name: &str) -> Result<String, String> {
    let entry = archive
        .by_name(name)
        .map_err(|_| format!("Office 文件缺少必要内容：{name}"))?;
    if entry.size() > MAX_XML_ENTRY_BYTES {
        return Err(format!(
            "Office XML 内容超过 {} MB 上限",
            MAX_XML_ENTRY_BYTES / (1024 * 1024)
        ));
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry
        .take(MAX_XML_ENTRY_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("读取 Office XML 内容失败：{error}"))?;
    if bytes.len() as u64 > MAX_XML_ENTRY_BYTES {
        return Err("Office XML 内容超过大小限制".into());
    }
    String::from_utf8(bytes).map_err(|_| "Office XML 内容不是有效 UTF-8".into())
}

pub(crate) fn decode_xml(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find(';') else {
            output.push('&');
            rest = after;
            continue;
        };
        let entity = &after[..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(character) = decoded {
            output.push(character);
        } else {
            output.push('&');
            output.push_str(entity);
            output.push(';');
        }
        rest = &after[end + 1..];
    }
    output.push_str(rest);
    output
}

pub(crate) fn find_opening_tag(xml: &str, tag: &str, from: usize) -> Option<usize> {
    let opening = format!("<{tag}");
    let mut offset = from;
    while let Some(relative) = xml[offset..].find(&opening) {
        let start = offset + relative;
        let boundary = xml.as_bytes().get(start + opening.len()).copied();
        if matches!(
            boundary,
            Some(b'>') | Some(b'/') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n')
        ) {
            return Some(start);
        }
        offset = start + opening.len();
    }
    None
}

fn text_nodes(xml: &str, tag: &str) -> Vec<String> {
    let closing = format!("</{tag}>");
    let mut values = Vec::new();
    let mut offset = 0usize;
    while let Some(start) = find_opening_tag(xml, tag, offset) {
        let Some(open_end_relative) = xml[start..].find('>') else {
            break;
        };
        let content_start = start + open_end_relative + 1;
        let content = &xml[content_start..];
        let Some(close) = content.find(&closing) else {
            break;
        };
        values.push(decode_xml(&content[..close]));
        offset = content_start + close + closing.len();
    }
    values
}

pub(crate) fn elements<'a>(xml: &'a str, tag: &str) -> Vec<(&'a str, &'a str)> {
    let closing = format!("</{tag}>");
    let mut result = Vec::new();
    let mut offset = 0usize;
    while let Some(start) = find_opening_tag(xml, tag, offset) {
        let Some(open_end_relative) = xml[start..].find('>') else {
            break;
        };
        let open_end = start + open_end_relative + 1;
        let opening_tag = &xml[start..open_end];
        if opening_tag.ends_with("/>") {
            result.push((opening_tag, ""));
            offset = open_end;
            continue;
        }
        let content = &xml[open_end..];
        let Some(close) = content.find(&closing) else {
            break;
        };
        result.push((opening_tag, &content[..close]));
        offset = open_end + close + closing.len();
    }
    result
}

fn blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    elements(xml, tag)
        .into_iter()
        .map(|(_, content)| content)
        .collect()
}

pub(crate) fn attribute(tag: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{name}={quote}");
        if let Some(start) = tag.find(&needle) {
            let value = &tag[start + needle.len()..];
            if let Some(end) = value.find(quote) {
                return Some(decode_xml(&value[..end]));
            }
        }
    }
    None
}

fn docx_preview(archive: &mut ZipArchive<File>) -> Result<OfficePreview, String> {
    let xml = read_zip_entry(archive, "word/document.xml")?;
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let mut truncated = false;
    let mut total_chars = 0usize;
    let mut rest = xml.as_str();
    while !rest.is_empty() {
        let text_at = find_opening_tag(rest, "w:t", 0);
        let paragraph_at = rest.find("</w:p>");
        match (text_at, paragraph_at) {
            (Some(text), Some(paragraph)) if paragraph < text => {
                if !current.is_empty() {
                    paragraphs.push(std::mem::take(&mut current));
                }
                rest = &rest[paragraph + 6..];
            }
            (Some(text), _) => {
                let after = &rest[text..];
                let Some(open_end) = after.find('>') else {
                    break;
                };
                let content = &after[open_end + 1..];
                let Some(close) = content.find("</w:t>") else {
                    break;
                };
                let decoded = decode_xml(&content[..close]);
                let remaining = MAX_DOCX_TEXT_CHARS.saturating_sub(total_chars);
                let accepted: String = decoded.chars().take(remaining).collect();
                total_chars += accepted.chars().count();
                current.push_str(&accepted);
                if accepted.chars().count() < decoded.chars().count() {
                    truncated = true;
                    break;
                }
                rest = &content[close + 6..];
            }
            (None, Some(paragraph)) => {
                if !current.is_empty() {
                    paragraphs.push(std::mem::take(&mut current));
                }
                rest = &rest[paragraph + 6..];
            }
            (None, None) => break,
        }
        if paragraphs.len() >= 5000 {
            truncated = true;
            break;
        }
    }
    if !current.is_empty() && paragraphs.len() < 5000 {
        paragraphs.push(current);
    }
    Ok(OfficePreview {
        format: "docx".into(),
        paragraphs,
        sheets: Vec::new(),
        truncated,
    })
}

fn column_index(reference: &str) -> Option<usize> {
    let mut value = 0usize;
    let mut found = false;
    for byte in reference.bytes() {
        if !byte.is_ascii_alphabetic() {
            break;
        }
        found = true;
        value = value
            .checked_mul(26)?
            .checked_add((byte.to_ascii_uppercase() - b'A' + 1) as usize)?;
    }
    found.then_some(value.saturating_sub(1))
}

fn workbook_first_sheet(xml: &str) -> (String, String) {
    let (sheet_tag, _) = elements(xml, "sheet")
        .into_iter()
        .next()
        .unwrap_or(("", ""));
    let name = attribute(sheet_tag, "name").unwrap_or_else(|| "工作表 1".into());
    let relationship = attribute(sheet_tag, "r:id").unwrap_or_else(|| "rId1".into());
    (name, relationship)
}

fn worksheet_target(xml: &str, relationship: &str) -> Result<String, String> {
    for (rel_tag, _) in elements(xml, "Relationship") {
        if attribute(rel_tag, "Id").as_deref() == Some(relationship) {
            let target = attribute(rel_tag, "Target").ok_or("工作簿关系缺少目标路径")?;
            let normalized = target.trim_start_matches('/');
            if normalized
                .split('/')
                .any(|part| part == ".." || part.is_empty())
            {
                return Err("工作簿关系包含不安全路径".into());
            }
            return Ok(if normalized.starts_with("xl/") {
                normalized.to_string()
            } else {
                format!("xl/{normalized}")
            });
        }
    }
    Err("无法定位第一个工作表".into())
}

fn xlsx_preview(archive: &mut ZipArchive<File>) -> Result<OfficePreview, String> {
    let workbook = read_zip_entry(archive, "xl/workbook.xml")?;
    let relationships = read_zip_entry(archive, "xl/_rels/workbook.xml.rels")?;
    let (sheet_name, relationship) = workbook_first_sheet(&workbook);
    let sheet_path = worksheet_target(&relationships, &relationship)?;
    let worksheet = read_zip_entry(archive, &sheet_path)?;
    let shared = if archive
        .file_names()
        .any(|name| name == "xl/sharedStrings.xml")
    {
        let xml = read_zip_entry(archive, "xl/sharedStrings.xml")?;
        blocks(&xml, "si")
            .into_iter()
            .map(|item| text_nodes(item, "t").join(""))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut rows = Vec::new();
    let mut truncated = false;
    let mut cell_count = 0usize;
    for row in blocks(&worksheet, "row") {
        if rows.len() >= MAX_XLSX_ROWS {
            truncated = true;
            break;
        }
        let mut values = vec![String::new(); MAX_XLSX_COLUMNS];
        let mut cell_limit_reached = false;
        for (cell_tag, cell) in elements(row, "c") {
            if cell_count >= MAX_XLSX_CELLS {
                truncated = true;
                cell_limit_reached = true;
                break;
            }
            let reference = attribute(cell_tag, "r").unwrap_or_default();
            let Some(column) = column_index(&reference) else {
                continue;
            };
            if column >= MAX_XLSX_COLUMNS {
                truncated = true;
                continue;
            }
            let cell_type = attribute(cell_tag, "t").unwrap_or_default();
            let value = if cell_type == "inlineStr" {
                text_nodes(cell, "t").join("")
            } else {
                let raw = text_nodes(cell, "v").into_iter().next().unwrap_or_default();
                if cell_type == "s" {
                    raw.parse::<usize>()
                        .ok()
                        .and_then(|index| shared.get(index).cloned())
                        .unwrap_or_default()
                } else {
                    raw
                }
            };
            values[column] = value;
            cell_count += 1;
        }
        let last = values
            .iter()
            .rposition(|value| !value.is_empty())
            .map(|index| index + 1)
            .unwrap_or(0);
        values.truncate(last);
        rows.push(values);
        if cell_limit_reached {
            break;
        }
    }
    Ok(OfficePreview {
        format: "xlsx".into(),
        paragraphs: Vec::new(),
        sheets: vec![SheetPreview {
            name: sheet_name,
            rows,
            truncated,
        }],
        truncated,
    })
}

fn pptx_preview(archive: &mut ZipArchive<File>) -> Result<OfficePreview, String> {
    let mut slide_names: Vec<String> = archive
        .file_names()
        .filter(|name| name.starts_with("ppt/slides/slide") && name.ends_with(".xml"))
        .map(str::to_owned)
        .collect();
    slide_names.sort_by_key(|name| {
        name.trim_start_matches("ppt/slides/slide")
            .trim_end_matches(".xml")
            .parse::<usize>()
            .unwrap_or(usize::MAX)
    });
    if slide_names.is_empty() {
        return Err("演示文稿缺少可读取的幻灯片内容".into());
    }
    let mut paragraphs = Vec::new();
    let mut total_chars = 0usize;
    let mut truncated = false;
    for (index, name) in slide_names.iter().take(100).enumerate() {
        let xml = read_zip_entry(archive, name)?;
        let texts = text_nodes(&xml, "a:t");
        let text = texts.join(" ").trim().to_string();
        if !text.is_empty() {
            let remaining = MAX_DOCX_TEXT_CHARS.saturating_sub(total_chars);
            let accepted: String = text.chars().take(remaining).collect();
            total_chars += accepted.chars().count();
            paragraphs.push(format!("第 {} 张幻灯片：{}", index + 1, accepted));
            if accepted.chars().count() < text.chars().count() {
                truncated = true;
                break;
            }
        }
        if paragraphs.len() >= 1000 {
            truncated = true;
            break;
        }
    }
    if slide_names.len() > 100 {
        truncated = true;
    }
    Ok(OfficePreview {
        format: "pptx".into(),
        paragraphs,
        sheets: Vec::new(),
        truncated,
    })
}

pub fn read_office_preview(
    project_path: &Path,
    relative_path: &str,
) -> Result<OfficePreview, String> {
    let (_root, path) = resolve_office_path(project_path, relative_path)?;
    let file = File::open(path).map_err(|error| format!("无法打开 Office 文件：{error}"))?;
    let extension = relative_path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut archive = ZipArchive::new(file).map_err(|error| {
        if ["doc", "dot", "xls", "ppt", "pps", "wps", "wpt", "et", "ett", "dps", "dpt"].contains(&extension.as_str()) {
            format!("此文件属于旧版二进制 Office/WPS 容器，当前安全预览器不会执行外部转换器。请在 Microsoft Office 或 WPS 中另存为 DOCX/XLSX/PPTX 后预览。({error})")
        } else {
            format!("Office 文件不是有效的 ZIP 容器或 OOXML 结构：{error}")
        }
    })?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err("Office 文件包含过多压缩条目".into());
    }
    match extension.as_str() {
        "docx" | "dotx" | "docm" | "dotm" => docx_preview(&mut archive),
        "wps" | "wpt" if archive.file_names().any(|name| name == "word/document.xml") => docx_preview(&mut archive),
        "xlsx" | "xltx" | "xlsm" | "xltm" | "xlsb" => xlsx_preview(&mut archive),
        "et" | "ett" if archive.file_names().any(|name| name == "xl/workbook.xml") => xlsx_preview(&mut archive),
        "pptx" | "ppsx" | "potx" | "pptm" | "ppsm" | "potm" | "dps" | "dpt" => pptx_preview(&mut archive),
        "wps" | "wpt" | "et" | "ett" => Err("此 WPS 文件使用旧版二进制容器或非 OOXML ZIP 结构；当前安全预览不执行外部转换器，请先在 WPS 中另存为 DOCX/XLSX/PPTX。".into()),
        _ => Err("当前仅支持 DOCX/XLSX/PPTX 及兼容的 OOXML/WPS ZIP 容器；旧版 OLE 文件需先转换。".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;
    use std::io::{Cursor, Write};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(1);
    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "apm-office-preview-{}-{}",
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
    use zip::write::FileOptions;
    use zip::ZipWriter;

    fn archive(entries: &[(&str, &str)]) -> Vec<u8> {
        let cursor = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        for (name, content) in entries {
            writer.start_file(*name, FileOptions::default()).unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn project_with_file(name: &str, bytes: &[u8]) -> (TempDir, PathBuf) {
        let temp = TempDir::new();
        let root = temp.path().join("project");
        fs::create_dir_all(&root).unwrap();
        project_store::initialize_project(
            &root.to_string_lossy(),
            "office-preview",
            "Office 预览",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        fs::write(root.join(name), bytes).unwrap();
        (temp, root)
    }

    #[test]
    fn extracts_docx_paragraphs_and_decodes_xml_entities() {
        let bytes = archive(&[(
            "word/document.xml",
            r#"<w:document><w:body><w:p><w:r><w:t>审计 &amp; 复核</w:t></w:r></w:p><w:p><w:r><w:t>金额 &lt; 100</w:t></w:r></w:p></w:body></w:document>"#,
        )]);
        let (_temp, root) = project_with_file("底稿.docx", &bytes);
        let result = read_office_preview(&root, "底稿.docx").unwrap();
        assert_eq!(result.paragraphs, vec!["审计 & 复核", "金额 < 100"]);
    }

    #[test]
    fn extracts_multiple_docx_runs_in_one_paragraph() {
        let bytes = archive(&[(
            "word/document.xml",
            r#"<w:document><w:p><w:r><w:t>第一</w:t></w:r><w:r><w:t>部分</w:t></w:r></w:p></w:document>"#,
        )]);
        let (_temp, root) = project_with_file("runs.docx", &bytes);
        assert_eq!(
            read_office_preview(&root, "runs.docx").unwrap().paragraphs,
            vec!["第一部分"]
        );
    }

    #[test]
    fn returns_empty_docx_document_when_it_contains_no_text() {
        let bytes = archive(&[("word/document.xml", "<w:document><w:body/></w:document>")]);
        let (_temp, root) = project_with_file("empty.docx", &bytes);
        assert!(read_office_preview(&root, "empty.docx")
            .unwrap()
            .paragraphs
            .is_empty());
    }

    #[test]
    fn rejects_docx_missing_document_xml() {
        let bytes = archive(&[("word/styles.xml", "<w:styles/>")]);
        let (_temp, root) = project_with_file("missing.docx", &bytes);
        assert!(read_office_preview(&root, "missing.docx")
            .unwrap_err()
            .contains("缺少必要内容"));
    }

    #[test]
    fn rejects_invalid_zip_office_file() {
        let (_temp, root) = project_with_file("broken.docx", b"not zip");
        assert!(read_office_preview(&root, "broken.docx")
            .unwrap_err()
            .contains("ZIP 容器"));
    }

    #[test]
    fn reads_first_xlsx_sheet_and_shared_strings() {
        let bytes = archive(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="汇总" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/sharedStrings.xml",
                r#"<sst><si><t>科目</t></si><si><t>金额</t></si><si><t>现金</t></si></sst>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2"><v>100</v></c></row></sheetData></worksheet>"#,
            ),
        ]);
        let (_temp, root) = project_with_file("余额.xlsx", &bytes);
        let result = read_office_preview(&root, "余额.xlsx").unwrap();
        assert_eq!(result.sheets[0].name, "汇总");
        assert_eq!(
            result.sheets[0].rows,
            vec![vec!["科目", "金额"], vec!["现金", "100"]]
        );
    }

    #[test]
    fn reads_inline_xlsx_strings() {
        let bytes = archive(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="明细" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData><row><c r="A1" t="inlineStr"><is><t>项目名称</t></is></c></row></sheetData></worksheet>"#,
            ),
        ]);
        let (_temp, root) = project_with_file("inline.xlsx", &bytes);
        let result = read_office_preview(&root, "inline.xlsx").unwrap();
        assert_eq!(result.sheets[0].rows[0][0], "项目名称");
    }

    #[test]
    fn rejects_unsafe_workbook_relationship_target() {
        let bytes = archive(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="坏表" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="../outside.xml"/></Relationships>"#,
            ),
        ]);
        let (_temp, root) = project_with_file("unsafe.xlsx", &bytes);
        assert!(read_office_preview(&root, "unsafe.xlsx")
            .unwrap_err()
            .contains("不安全路径"));
    }

    #[test]
    fn rejects_parent_traversal_and_non_office_extensions() {
        let (_temp, root) = project_with_file("sample.docx", b"data");
        assert!(read_office_preview(&root, "../outside.docx")
            .unwrap_err()
            .contains("越界"));
        assert!(read_office_preview(&root, "sample.pdf")
            .unwrap_err()
            .contains("仅支持"));
    }

    #[test]
    fn rejects_empty_office_files() {
        let (_temp, root) = project_with_file("empty.xlsx", b"");
        assert!(read_office_preview(&root, "empty.xlsx")
            .unwrap_err()
            .contains("为空"));
    }

    #[test]
    fn rejects_office_files_over_size_limit() {
        let (_temp, root) = project_with_file("large.docx", b"PK");
        let file = root.join("large.docx");
        fs::OpenOptions::new()
            .write(true)
            .open(&file)
            .unwrap()
            .set_len(MAX_OFFICE_FILE_BYTES + 1)
            .unwrap();
        assert!(read_office_preview(&root, "large.docx")
            .unwrap_err()
            .contains("30 MB"));
    }

    #[test]
    fn limits_xlsx_preview_to_first_fifty_rows_and_twenty_columns() {
        let mut worksheet = String::from("<worksheet><sheetData>");
        for row in 1..=60 {
            worksheet.push_str(&format!(r#"<row r="{row}"><c r="A{row}"><v>{row}</v></c><c r="U{row}"><v>ignored</v></c></row>"#));
        }
        worksheet.push_str("</sheetData></worksheet>");
        let bytes = archive(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="限制测试" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            ("xl/worksheets/sheet1.xml", &worksheet),
        ]);
        let (_temp, root) = project_with_file("limits.xlsx", &bytes);
        let result = read_office_preview(&root, "limits.xlsx").unwrap();
        assert_eq!(result.sheets[0].rows.len(), MAX_XLSX_ROWS);
        assert!(result.truncated);
        assert_eq!(result.sheets[0].rows[0].len(), 1);
    }

    #[test]
    fn supports_uppercase_office_extensions() {
        let bytes = archive(&[(
            "word/document.xml",
            "<w:document><w:p><w:r><w:t>OK</w:t></w:r></w:p></w:document>",
        )]);
        let (_temp, root) = project_with_file("底稿.DOCX", &bytes);
        assert_eq!(
            read_office_preview(&root, "底稿.DOCX").unwrap().paragraphs,
            vec!["OK"]
        );
    }

    #[test]
    fn decodes_numeric_xml_entities() {
        assert_eq!(decode_xml("&#65; &#x4E2D;"), "A 中");
    }

    #[test]
    fn preserves_unknown_xml_entities_without_panicking() {
        assert_eq!(decode_xml("&custom;"), "&custom;");
    }

    #[test]
    fn converts_excel_column_references_to_zero_based_indexes() {
        assert_eq!(column_index("A1"), Some(0));
        assert_eq!(column_index("Z9"), Some(25));
        assert_eq!(column_index("AA1"), Some(26));
        assert_eq!(column_index("A"), Some(0));
        assert_eq!(column_index("1A"), None);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_office_preview_target() {
        use std::os::unix::fs::symlink;
        let (_temp, root) = project_with_file("real.docx", b"PK");
        let outside = root.with_file_name("outside.docx");
        fs::write(&outside, b"PK").unwrap();
        fs::remove_file(root.join("real.docx")).unwrap();
        symlink(&outside, root.join("real.docx")).unwrap();
        assert!(read_office_preview(&root, "real.docx")
            .unwrap_err()
            .contains("符号链接"));
    }
    #[test]
    fn extracts_docx_table_cells_without_confusing_table_tags_for_text_tags() {
        let bytes = archive(&[(
            "word/document.xml",
            r#"<w:document><w:body><w:tbl><w:tr><w:tc><w:p><w:r><w:t>表格单元格</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>"#,
        )]);
        let (_temp, root) = project_with_file("table.docx", &bytes);
        assert_eq!(
            read_office_preview(&root, "table.docx").unwrap().paragraphs,
            vec!["表格单元格"]
        );
    }

    #[test]
    fn enforces_total_docx_text_limit_across_paragraphs() {
        let text = "审".repeat(MAX_DOCX_TEXT_CHARS + 10);
        let xml = format!(
            "<w:document><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:document>",
            text
        );
        let bytes = archive(&[("word/document.xml", &xml)]);
        let (_temp, root) = project_with_file("long.docx", &bytes);
        let result = read_office_preview(&root, "long.docx").unwrap();
        assert!(result.truncated);
        assert_eq!(
            result
                .paragraphs
                .iter()
                .map(|p| p.chars().count())
                .sum::<usize>(),
            MAX_DOCX_TEXT_CHARS
        );
    }

    #[test]
    fn does_not_mark_docx_truncated_when_text_exactly_matches_limit() {
        let text = "审".repeat(MAX_DOCX_TEXT_CHARS);
        let xml = format!(
            "<w:document><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:document>",
            text
        );
        let bytes = archive(&[("word/document.xml", &xml)]);
        let (_temp, root) = project_with_file("exact-limit.docx", &bytes);
        let result = read_office_preview(&root, "exact-limit.docx").unwrap();
        assert!(!result.truncated);
        assert_eq!(
            result
                .paragraphs
                .iter()
                .map(|paragraph| paragraph.chars().count())
                .sum::<usize>(),
            MAX_DOCX_TEXT_CHARS,
        );
    }

    #[test]
    fn rejects_oversized_docx_xml_entry() {
        let text = "x".repeat(MAX_XML_ENTRY_BYTES as usize + 1);
        let xml = format!("<w:document>{}</w:document>", text);
        let bytes = archive(&[("word/document.xml", &xml)]);
        let (_temp, root) = project_with_file("oversized.docx", &bytes);
        assert!(read_office_preview(&root, "oversized.docx")
            .unwrap_err()
            .contains("8 MB"));
    }

    #[test]
    fn supports_explicit_xl_prefixed_relationship_targets() {
        let bytes = archive(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="总账" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="/xl/worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData><row><c r="A1"><v>期末余额</v></c></row></sheetData></worksheet>"#,
            ),
        ]);
        let (_temp, root) = project_with_file("ledger.xlsx", &bytes);
        let result = read_office_preview(&root, "ledger.xlsx").unwrap();
        assert_eq!(result.sheets[0].name, "总账");
        assert_eq!(result.sheets[0].rows[0][0], "期末余额");
    }

    #[test]
    fn rejects_xlsx_without_workbook_relationships() {
        let bytes = archive(&[(
            "xl/workbook.xml",
            r#"<workbook><sheets><sheet name="总账" r:id="rId1"/></sheets></workbook>"#,
        )]);
        let (_temp, root) = project_with_file("no-rel.xlsx", &bytes);
        assert!(read_office_preview(&root, "no-rel.xlsx")
            .unwrap_err()
            .contains("缺少必要内容"));
    }

    #[test]
    fn reads_wps_zip_container_with_wordprocessingml_payload() {
        let bytes = archive(&[(
            "word/document.xml",
            r#"<w:document><w:body><w:p><w:r><w:t>WPS 文档正文</w:t></w:r></w:p></w:body></w:document>"#,
        )]);
        let (_temp, root) = project_with_file("sample.wps", &bytes);
        let result = read_office_preview(&root, "sample.wps").unwrap();
        assert_eq!(result.format, "docx");
        assert_eq!(result.paragraphs, vec!["WPS 文档正文"]);
    }

    #[test]
    fn reads_et_zip_container_with_spreadsheet_payload() {
        let bytes = archive(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="ET 表格" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData><row><c r="A1" t="inlineStr"><is><t>ET 数据</t></is></c></row></sheetData></worksheet>"#,
            ),
        ]);
        let (_temp, root) = project_with_file("sample.et", &bytes);
        let result = read_office_preview(&root, "sample.et").unwrap();
        assert_eq!(result.format, "xlsx");
        assert_eq!(result.sheets[0].rows[0][0], "ET 数据");
    }

    #[test]
    fn extracts_text_from_powerpoint_slides() {
        let bytes = archive(&[
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld><p:sp><p:txBody><a:p><a:r><a:t>第一张幻灯片</a:t></a:r></a:p></p:txBody></p:sp></p:sld>"#,
            ),
            (
                "ppt/slides/slide2.xml",
                r#"<p:sld><p:sp><p:txBody><a:p><a:r><a:t>第二张幻灯片</a:t></a:r></a:p></p:txBody></p:sp></p:sld>"#,
            ),
        ]);
        let (_temp, root) = project_with_file("slides.pptx", &bytes);
        let result = read_office_preview(&root, "slides.pptx").unwrap();
        assert_eq!(result.format, "pptx");
        assert_eq!(result.paragraphs.len(), 2);
        assert!(result.paragraphs[0].contains("第一张幻灯片"));
        assert!(result.paragraphs[1].contains("第二张幻灯片"));
    }

    #[test]
    fn explains_legacy_ole_preview_conversion_requirement() {
        let ole = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
        let (_temp, root) = project_with_file("legacy.wps", &ole);
        let error = read_office_preview(&root, "legacy.wps").unwrap_err();
        assert!(error.contains("旧版二进制 Office/WPS"));
        assert!(error.contains("另存为 DOCX/XLSX/PPTX"));
    }
}
