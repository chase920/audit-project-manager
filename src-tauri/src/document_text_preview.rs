use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_DOCUMENT_PREVIEW_BYTES: u64 = 50 * 1024 * 1024;
const ZIP_SIGNATURE: &[u8] = b"PK\x03\x04";

fn resolve_document_path(project_path: &Path, relative_path: &str) -> Result<(PathBuf, PathBuf, String), String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root_canonical = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let root_meta = fs::symlink_metadata(project_path).map_err(|e| format!("无法检查项目目录：{e}"))?;
    if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
        return Err("项目路径必须是普通目录".into());
    }
    let audit_meta = fs::symlink_metadata(root_canonical.join(".audit"))
        .map_err(|_| "该目录不是有效的审计项目".to_string())?;
    if audit_meta.file_type().is_symlink() || !audit_meta.is_dir() {
        return Err("项目元数据目录不能是符号链接".into());
    }
    let db_meta = fs::symlink_metadata(root_canonical.join(".audit/project.db"))
        .map_err(|_| "未找到审计项目数据库".to_string())?;
    if db_meta.file_type().is_symlink() || !db_meta.is_file() {
        return Err("项目数据库必须是普通文件".into());
    }
    let root = root_canonical;

    let relative = Path::new(relative_path);
    if relative_path.trim().is_empty()
        || relative_path.contains('\\')
        || relative_path.contains('\0')
        || relative.is_absolute()
        || relative.components().any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err("预览文件路径无效或包含越界路径".into());
    }
    let extension = relative
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(extension.as_str(), "docx" | "xlsx") {
        return Err("当前仅支持 DOCX / XLSX 文件预览".into());
    }

    let candidate = root.join(relative);
    let mut current = root.clone();
    let components: Vec<_> = relative.components().collect();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(part) = component else {
            return Err("预览文件路径包含不安全的目录项".into());
        };
        current.push(part);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|e| format!("无法读取项目文档路径：{e}"))?;
        if metadata.file_type().is_symlink() {
            return Err("预览文件路径包含符号链接，拒绝读取".into());
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err("预览文件路径中的目录项不是文件夹".into());
        }
        if index + 1 == components.len() && !metadata.is_file() {
            return Err("预览目标必须是项目目录内的普通文件".into());
        }
    }
    let canonical = candidate.canonicalize().map_err(|e| format!("无法访问文档文件：{e}"))?;
    if !canonical.starts_with(&root) {
        return Err("文档文件路径超出项目目录，拒绝读取".into());
    }
    let metadata = fs::metadata(&canonical).map_err(|e| format!("无法读取文档文件属性：{e}"))?;
    if metadata.len() == 0 {
        return Err("文档文件为空".into());
    }
    if metadata.len() > MAX_DOCUMENT_PREVIEW_BYTES {
        return Err("文档文件超过 50 MB 预览上限，请使用外部办公软件查看".into());
    }
    Ok((root, canonical, extension))
}

pub fn read_document_bytes(project_path: &Path, relative_path: &str) -> Result<Vec<u8>, String> {
    let (_root, candidate, extension) = resolve_document_path(project_path, relative_path)?;
    // 通过已校验的逐级路径读取，缩小检查与读取之间的窗口（拒绝在扫描后逃逸为符号链接）。
    let mut file = fs::File::open(&candidate).map_err(|e| format!("无法打开文档文件：{e}"))?;
    let opened_meta = file.metadata().map_err(|e| format!("无法读取文档文件属性：{e}"))?;
    if !opened_meta.is_file() {
        return Err("预览目标必须是项目目录内的普通文件".into());
    }
    use std::io::Read;
    let mut bytes = Vec::with_capacity(opened_meta.len().min(MAX_DOCUMENT_PREVIEW_BYTES) as usize);
    (&mut file)
        .take(MAX_DOCUMENT_PREVIEW_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("读取文档文件失败：{e}"))?;
    if bytes.len() as u64 > MAX_DOCUMENT_PREVIEW_BYTES {
        return Err("文档文件超过 50 MB 预览上限，请使用外部办公软件查看".into());
    }
    let window = bytes.len().min(8);
    if window < 4 || &bytes[..4] != ZIP_SIGNATURE {
        return Err(if extension == "docx" {
            "文件内容不符合 DOCX 文档格式".into()
        } else {
            "文件内容不符合 XLSX 表格格式".into()
        });
    }
    // OOXML 包必须包含核心内容部件，避免把任意 ZIP 冒充成文档
    let has_content_part = contains_subslice(&bytes, b"[Content_Types].xml");
    if !has_content_part {
        return Err("文件内容不符合 Office 文档格式".into());
    }
    if extension == "docx" && !contains_subslice(&bytes, b"word/document.xml") {
        return Err("文件内容不符合 DOCX 文档格式".into());
    }
    if extension == "xlsx" && !contains_subslice(&bytes, b"xl/workbook.xml") {
        return Err("文件内容不符合 XLSX 表格格式".into());
    }
    Ok(bytes)
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// Tauri 1 (UOS 20) has no raw IPC responses, so document bytes are base64-encoded there.
#[cfg(feature = "uos20")]
pub fn read_document(project_path: &Path, relative_path: &str) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    Ok(STANDARD.encode(read_document_bytes(project_path, relative_path)?))
}

#[cfg(not(feature = "uos20"))]
pub fn read_document(project_path: &Path, relative_path: &str) -> Result<tauri::ipc::Response, String> {
    Ok(tauri::ipc::Response::new(read_document_bytes(project_path, relative_path)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;

    fn minimal_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        // 用最简 ZIP 存储结构构造测试样本，不依赖额外 crate。
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        for (name, data) in entries {
            let offset = out.len() as u32;
            let crc = crc32(data);
            let name_bytes = name.as_bytes();
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&0u16.to_le_bytes()); // method: stored
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&0u16.to_le_bytes()); // date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(data);

            central.extend_from_slice(b"PK\x01\x02");
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }
        let central_start = out.len() as u32;
        out.extend_from_slice(&central);
        let central_size = out.len() as u32 - central_start;
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&central_size.to_le_bytes());
        out.extend_from_slice(&central_start.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for byte in data {
            crc ^= *byte as u32;
            for _ in 0..8 {
                if crc & 1 == 1 {
                    crc = (crc >> 1) ^ 0xEDB8_8320;
                } else {
                    crc >>= 1;
                }
            }
        }
        !crc
    }

    fn docx_bytes() -> Vec<u8> {
        minimal_zip(&[
            ("[Content_Types].xml", b"<Types/>"),
            ("word/document.xml", b"<w:document/>"),
        ])
    }

    fn xlsx_bytes() -> Vec<u8> {
        minimal_zip(&[
            ("[Content_Types].xml", b"<Types/>"),
            ("xl/workbook.xml", b"<workbook/>"),
        ])
    }

    #[test]
    fn reads_docx_and_xlsx_from_the_project() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "文档预览测试").unwrap();
        fs::write(root.join("01_调阅资料").join("报告.docx"), docx_bytes()).unwrap();
        fs::write(root.join("01_调阅资料").join("台账.xlsx"), xlsx_bytes()).unwrap();
        assert_eq!(read_document_bytes(&root, "01_调阅资料/报告.docx").unwrap(), docx_bytes());
        assert_eq!(read_document_bytes(&root, "01_调阅资料/台账.xlsx").unwrap(), xlsx_bytes());
    }

    #[test]
    fn rejects_traversal_absolute_and_unsupported_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "文档路径安全测试").unwrap();
        assert!(read_document_bytes(&root, "../outside.docx").unwrap_err().contains("越界"));
        assert!(read_document_bytes(&root, ".audit/project.db").unwrap_err().contains("仅支持"));
        assert!(read_document_bytes(&root, "01_调阅资料/a.pdf").unwrap_err().contains("仅支持"));
        assert!(read_document_bytes(&root, "/outside.docx").is_err());
        assert!(read_document_bytes(&root, "C:/outside.docx").is_err());
    }

    #[test]
    fn rejects_wrong_content_and_empty_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "文档内容校验测试").unwrap();
        fs::write(root.join("fake.docx"), b"not a zip").unwrap();
        fs::write(root.join("empty.xlsx"), b"").unwrap();
        fs::write(root.join("zip-list.docx"), minimal_zip(&[("readme.txt", b"hi")])).unwrap();
        fs::write(root.join("wrong.docx"), xlsx_bytes()).unwrap();
        assert!(read_document_bytes(&root, "fake.docx").unwrap_err().contains("DOCX 文档格式"));
        assert!(read_document_bytes(&root, "empty.xlsx").unwrap_err().contains("为空"));
        assert!(read_document_bytes(&root, "zip-list.docx").unwrap_err().contains("Office 文档格式"));
        assert!(read_document_bytes(&root, "wrong.docx").unwrap_err().contains("DOCX 文档格式"));
    }
}
