use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_PDF_PREVIEW_BYTES: u64 = 50 * 1024 * 1024;

fn resolve_pdf_path(project_path: &Path, relative_path: &str) -> Result<(PathBuf, PathBuf), String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    if !root.join(".audit/project.db").is_file() {
        return Err("该目录不是有效的审计项目".into());
    }

    let relative = Path::new(relative_path);
    if relative_path.trim().is_empty()
        || relative_path.contains('\\')
        || relative.is_absolute()
        || relative.components().any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err("预览文件路径无效或包含越界路径".into());
    }
    if relative.extension().and_then(|value| value.to_str())
        .map(|value| !value.eq_ignore_ascii_case("pdf")).unwrap_or(true)
    {
        return Err("当前仅支持 PDF 文件预览".into());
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
            .map_err(|e| format!("无法读取项目 PDF 路径：{e}"))?;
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
    let canonical = candidate.canonicalize().map_err(|e| format!("无法访问 PDF 文件：{e}"))?;
    if !canonical.starts_with(&root) {
        return Err("PDF 文件路径超出项目目录，拒绝读取".into());
    }
    let metadata = fs::metadata(&canonical).map_err(|e| format!("无法读取 PDF 文件属性：{e}"))?;
    if metadata.len() == 0 {
        return Err("PDF 文件为空".into());
    }
    if metadata.len() > MAX_PDF_PREVIEW_BYTES {
        return Err("PDF 文件超过 50 MB 预览上限，请使用外部 PDF 阅读器查看".into());
    }
    Ok((root, canonical))
}

pub fn read_pdf_bytes(project_path: &Path, relative_path: &str) -> Result<Vec<u8>, String> {
    let (_root, path) = resolve_pdf_path(project_path, relative_path)?;
    let bytes = fs::read(&path).map_err(|e| format!("读取 PDF 文件失败：{e}"))?;
    let header_window = bytes.len().min(1024);
    if !bytes[..header_window].windows(5).any(|window| window == b"%PDF-") {
        return Err("文件内容不符合 PDF 文件格式".into());
    }
    Ok(bytes)
}

/// The UOS 20 build runs Tauri 1 on webkit2gtk-4.0, which has no raw IPC responses,
/// so the PDF is base64-encoded for that build only.
#[cfg(feature = "uos20")]
pub fn read_pdf(project_path: &Path, relative_path: &str) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    Ok(STANDARD.encode(read_pdf_bytes(project_path, relative_path)?))
}

#[cfg(not(feature = "uos20"))]
pub fn read_pdf(project_path: &Path, relative_path: &str) -> Result<tauri::ipc::Response, String> {
    Ok(tauri::ipc::Response::new(read_pdf_bytes(project_path, relative_path)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;

    #[test]
    fn reads_a_pdf_from_the_project_using_a_relative_path() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "PDF 预览测试").unwrap();
        fs::write(root.join("01_调阅资料").join("测试.PDF"), b"%PDF-1.7\\npreview").unwrap();
        let bytes = read_pdf_bytes(&root, "01_调阅资料/测试.PDF").unwrap();
        assert!(bytes.starts_with(b"%PDF-1.7"));
    }

    #[test]
    fn rejects_traversal_absolute_paths_and_non_pdf_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "PDF 路径安全测试").unwrap();
        assert!(read_pdf_bytes(&root, "../outside.pdf").unwrap_err().contains("越界"));
        assert!(read_pdf_bytes(&root, ".audit/project.db").unwrap_err().contains("仅支持 PDF"));
        assert!(read_pdf_bytes(&root, "/outside.pdf").is_err());
        assert!(read_pdf_bytes(&root, "C:/outside.pdf").is_err());
    }

    #[test]
    fn rejects_non_pdf_content_and_empty_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "PDF 文件头校验测试").unwrap();
        fs::write(root.join("not-pdf.pdf"), b"not a pdf").unwrap();
        fs::write(root.join("empty.pdf"), b"").unwrap();
        assert!(read_pdf_bytes(&root, "not-pdf.pdf").unwrap_err().contains("PDF 文件格式"));
        assert!(read_pdf_bytes(&root, "empty.pdf").unwrap_err().contains("为空"));
    }

    #[test]
    fn rejects_files_larger_than_the_preview_limit() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "PDF 大文件限制测试").unwrap();
        let path = root.join("large.pdf");
        fs::write(&path, b"%PDF-1.7").unwrap();
        fs::OpenOptions::new().write(true).open(&path).unwrap()
            .set_len(MAX_PDF_PREVIEW_BYTES + 1).unwrap();
        assert!(read_pdf_bytes(&root, "large.pdf").unwrap_err().contains("50 MB"));
    }
}
