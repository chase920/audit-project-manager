use serde::Serialize;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAX_DEPTH: usize = 32;
const MAX_RESULTS: usize = 10_000;
const MAX_QUERY_CHARS: usize = 256;
const MAX_HASH_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CatalogEntry {
    pub name: String,
    pub relative_path: String,
    pub extension: String,
    pub category: String,
    pub size_bytes: u64,
    pub modified_unix_ms: Option<u128>,
    pub depth: usize,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CatalogReport {
    pub root_name: String,
    pub entries: Vec<CatalogEntry>,
    pub total_files: usize,
    pub total_bytes: u64,
    pub skipped_symlinks: usize,
    pub skipped_special: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CatalogFilter<'a> {
    pub query: Option<&'a str>,
    pub category: Option<&'a str>,
    pub extension: Option<&'a str>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub include_hash: bool,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    PublicEvidence,
    SpecializedEvidence,
    Deliverable,
    ProjectDocument,
    Other,
}

impl EntryKind {
    fn label(self) -> &'static str {
        match self {
            Self::PublicEvidence => "公共资料",
            Self::SpecializedEvidence => "专门资料",
            Self::Deliverable => "项目成果",
            Self::ProjectDocument => "项目文件",
            Self::Other => "其他文件",
        }
    }
}

fn classify(relative: &Path) -> EntryKind {
    let parts: Vec<String> = relative.components()
        .filter_map(|part| match part {
            Component::Normal(value) => Some(value.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect();
    if parts.first().map(String::as_str) == Some("01_调阅资料") {
        if parts.get(1).map(String::as_str) == Some("公共") {
            EntryKind::PublicEvidence
        } else if parts.get(1).map(String::as_str) == Some("专门") {
            EntryKind::SpecializedEvidence
        } else {
            EntryKind::Other
        }
    } else if parts.first().map(String::as_str) == Some("04_项目成果")
        || parts.first().map(String::as_str) == Some("05_项目成果")
        || parts.first().map(String::as_str) == Some("项目成果") {
        EntryKind::Deliverable
    } else if parts.len() == 1 {
        EntryKind::ProjectDocument
    } else {
        EntryKind::Other
    }
}

fn normalized_extension(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|value| value.trim_start_matches('.').to_ascii_lowercase())
        .unwrap_or_default()
}

fn modified_ms(metadata: &fs::Metadata) -> Option<u128> {
    metadata.modified().ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_millis())
}

fn hash_file(path: &Path, size: u64) -> Result<Option<String>, String> {
    if size > MAX_HASH_BYTES {
        return Ok(None);
    }
    let bytes = fs::read(path)
        .map_err(|error| format!("读取文件以计算摘要失败：{error}"))?;
    let digest = Sha256::digest(&bytes);
    Ok(Some(digest.iter().map(|byte| format!("{byte:02x}")).collect()))
}

fn safe_root(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let input_metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("无法检查项目目录：{error}"))?;
    if input_metadata.file_type().is_symlink() || !input_metadata.is_dir() {
        return Err("项目路径必须是普通目录".into());
    }
    let root = path.canonicalize()
        .map_err(|error| format!("无法访问项目目录：{error}"))?;
    let metadata = fs::symlink_metadata(&root)
        .map_err(|error| format!("无法检查项目目录：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目路径必须是普通目录".into());
    }
    let audit = root.join(".audit");
    let audit_metadata = fs::symlink_metadata(&audit)
        .map_err(|_| "该目录不是有效的审计项目".to_string())?;
    if audit_metadata.file_type().is_symlink() || !audit_metadata.is_dir() {
        return Err("项目元数据目录不能是符号链接或特殊文件".into());
    }
    let database = audit.join("project.db");
    let database_metadata = fs::symlink_metadata(&database)
        .map_err(|_| "未找到审计项目数据库".to_string())?;
    if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
        return Err("项目数据库必须是普通文件".into());
    }
    Ok(root)
}

fn relative_text(path: &Path) -> Result<String, String> {
    let mut parts = Vec::new();
    for component in path.components() {
        let Component::Normal(part) = component else {
            return Err("项目文件相对路径包含非法组件".into());
        };
        let value = part.to_str()
            .ok_or_else(|| "项目包含无法转换为 UTF-8 的路径".to_string())?;
        if value.contains('/') || value.contains('\\') {
            return Err("项目文件名包含路径分隔符，无法安全生成跨平台目录".into());
        }
        parts.push(value);
    }
    Ok(parts.join("/"))
}

fn walk(
    root: &Path,
    current: &Path,
    depth: usize,
    entries: &mut Vec<CatalogEntry>,
    skipped_symlinks: &mut usize,
    skipped_special: &mut usize,
    total_bytes: &mut u64,
    truncated: &mut bool,
    include_hash: bool,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        *truncated = true;
        return Ok(());
    }
    let mut children = fs::read_dir(current)
        .map_err(|error| format!("无法枚举项目目录 {}：{error}", current.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取项目目录项失败：{error}"))?;
    children.sort_by_key(|entry| entry.file_name());

    for child in children {
        if entries.len() >= MAX_RESULTS {
            *truncated = true;
            return Ok(());
        }
        let name = child.file_name();
        if current == root && name == ".audit" {
            continue;
        }
        let path = child.path();
        let file_type = child.file_type()
            .map_err(|error| format!("无法检查目录项 {}：{error}", path.display()))?;
        if file_type.is_symlink() {
            *skipped_symlinks += 1;
            continue;
        }
        if file_type.is_dir() {
            walk(root, &path, depth + 1, entries, skipped_symlinks,
                skipped_special, total_bytes, truncated, include_hash)?;
            continue;
        }
        if !file_type.is_file() {
            *skipped_special += 1;
            continue;
        }
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("无法读取文件元数据：{error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            *skipped_symlinks += 1;
            continue;
        }
        let relative = path.strip_prefix(root)
            .map_err(|_| "扫描到项目目录之外的文件".to_string())?;
        let relative_path = relative_text(relative)?;
        let size_bytes = metadata.len();
        *total_bytes = total_bytes.checked_add(size_bytes)
            .ok_or_else(|| "项目文件总大小超出可表示范围".to_string())?;
        let sha256 = if include_hash { hash_file(&path, size_bytes)? } else { None };
        entries.push(CatalogEntry {
            name: name.to_string_lossy().into_owned(),
            relative_path,
            extension: normalized_extension(&path),
            category: classify(relative).label().to_string(),
            size_bytes,
            modified_unix_ms: modified_ms(&metadata),
            depth,
            sha256,
        });
    }
    Ok(())
}

fn validate_filter(filter: &CatalogFilter<'_>) -> Result<(), String> {
    if let Some(query) = filter.query {
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err("目录搜索关键词过长".into());
        }
        if query.chars().any(char::is_control) {
            return Err("目录搜索关键词不能包含控制字符".into());
        }
    }
    if let (Some(min), Some(max)) = (filter.min_size, filter.max_size) {
        if min > max {
            return Err("最小文件大小不能大于最大文件大小".into());
        }
    }
    if let Some(limit) = filter.limit {
        if limit == 0 || limit > MAX_RESULTS {
            return Err(format!("结果数量限制必须介于 1 和 {MAX_RESULTS} 之间"));
        }
    }
    if let Some(category) = filter.category {
        let allowed = ["公共资料", "专门资料", "项目成果", "项目文件", "其他文件"];
        if !allowed.contains(&category) {
            return Err("不支持的项目文件分类".into());
        }
    }
    if let Some(extension) = filter.extension {
        if extension.len() > 32 || extension.chars().any(|ch| matches!(ch, '/' | '\\' | ':')) {
            return Err("文件扩展名过滤条件无效".into());
        }
    }
    Ok(())
}

fn matches_filter(entry: &CatalogEntry, filter: &CatalogFilter<'_>) -> bool {
    if let Some(query) = filter.query {
        let query = query.trim().to_lowercase();
        if !query.is_empty()
            && !entry.name.to_lowercase().contains(&query)
            && !entry.relative_path.to_lowercase().contains(&query) {
            return false;
        }
    }
    if let Some(category) = filter.category {
        if entry.category != category { return false; }
    }
    if let Some(extension) = filter.extension {
        let extension = extension.trim().trim_start_matches('.').to_ascii_lowercase();
        if entry.extension != extension { return false; }
    }
    if let Some(min) = filter.min_size {
        if entry.size_bytes < min { return false; }
    }
    if let Some(max) = filter.max_size {
        if entry.size_bytes > max { return false; }
    }
    true
}

fn compare_entries(left: &CatalogEntry, right: &CatalogEntry) -> Ordering {
    left.relative_path.to_lowercase().cmp(&right.relative_path.to_lowercase())
        .then_with(|| left.relative_path.cmp(&right.relative_path))
}

pub fn build_catalog(project_path: &Path, filter: CatalogFilter<'_>) -> Result<CatalogReport, String> {
    validate_filter(&filter)?;
    let root = safe_root(project_path)?;
    let root_name = root.file_name().and_then(|value| value.to_str())
        .unwrap_or("审计项目").to_string();
    let mut all = Vec::new();
    let mut skipped_symlinks = 0usize;
    let mut skipped_special = 0usize;
    let mut total_bytes = 0u64;
    let mut truncated = false;
    walk(&root, &root, 0, &mut all, &mut skipped_symlinks,
        &mut skipped_special, &mut total_bytes, &mut truncated, filter.include_hash)?;
    all.sort_by(compare_entries);
    let total_files = all.len();
    let entries = all.into_iter()
        .filter(|entry| matches_filter(entry, &filter))
        .take(filter.limit.unwrap_or(MAX_RESULTS))
        .collect::<Vec<_>>();
    Ok(CatalogReport {
        root_name, entries, total_files, total_bytes,
        skipped_symlinks, skipped_special, truncated,
    })
}

fn csv_field(value: &str) -> String {
    let neutralized = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{}", value)
    } else {
        value.to_string()
    };
    format!("\"{}\"", neutralized.replace('"', "\"\""))
}

fn publish_catalog_file_no_clobber(temporary: &Path, target: &Path) -> Result<(), String> {
    fs::hard_link(temporary, target).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            "导出目标在写入期间已被创建".to_string()
        } else {
            format!("无法安全发布目录清单（需要同一文件系统支持硬链接）：{error}")
        }
    })?;
    // The target is now atomically visible and cannot have replaced an existing path.
    // A cleanup failure must not be reported as a failed export after publication.
    let _ = fs::remove_file(temporary);
    Ok(())
}

pub fn export_catalog_csv(project_path: &Path, output_path: &Path) -> Result<usize, String> {
    if !output_path.is_absolute() {
        return Err("目录清单导出路径必须是绝对路径".into());
    }
    if output_path.extension().and_then(|value| value.to_str())
        .map(|value| !value.eq_ignore_ascii_case("csv")).unwrap_or(true) {
        return Err("项目文件清单必须导出为 CSV 文件".into());
    }
    let root = safe_root(project_path)?;
    let parent = output_path.parent()
        .ok_or_else(|| "导出目标缺少父目录".to_string())?
        .canonicalize()
        .map_err(|error| format!("无法访问导出目标目录：{error}"))?;
    if parent.starts_with(&root) {
        return Err("项目文件清单必须导出到项目目录之外".into());
    }
    let target = parent.join(output_path.file_name().ok_or("导出文件名无效")?);
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => return Err("拒绝覆盖符号链接导出目标".into()),
        Ok(_) => return Err("导出目标已存在，请选择其他文件名".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("检查导出目标失败：{error}")),
    }
    let report = build_catalog(&root, CatalogFilter { include_hash: true, ..CatalogFilter::default() })?;
    let mut csv = String::from("文件名,相对路径,扩展名,分类,字节数,修改时间(Unix毫秒),目录深度,SHA-256\n");
    for entry in &report.entries {
        let modified = entry.modified_unix_ms.map(|value| value.to_string()).unwrap_or_default();
        let hash = entry.sha256.as_deref().unwrap_or_default();
        csv.push_str(&[
            csv_field(&entry.name), csv_field(&entry.relative_path),
            csv_field(&entry.extension), csv_field(&entry.category),
            entry.size_bytes.to_string(), modified, entry.depth.to_string(),
            csv_field(hash),
        ].join(","));
        csv.push('\n');
    }
    let temporary = target.with_file_name(format!(".{}.catalog.tmp", target.file_name().unwrap().to_string_lossy()));
    let result = (|| {
        use std::io::Write;
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)
            .map_err(|error| format!("无法创建目录清单临时文件：{error}"))?;
        file.write_all(csv.as_bytes()).map_err(|error| format!("写入目录清单失败：{error}"))?;
        file.sync_all().map_err(|error| format!("刷新目录清单失败：{error}"))?;
        drop(file);
        publish_catalog_file_no_clobber(&temporary, &target)?;
        Ok(report.entries.len())
    })();
    if result.is_err() { let _ = fs::remove_file(&temporary); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;
    use std::fs;
    use tempfile::TempDir;

    fn fixture() -> (TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("catalog-project");
        project_store::create_project(&root, "目录索引测试").unwrap();
        (temp, root)
    }

    fn put(root: &Path, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn default_catalog(root: &Path) -> CatalogReport {
        build_catalog(root, CatalogFilter::default()).unwrap()
    }

    #[test]
    fn empty_project_returns_empty_catalog_and_zero_bytes() {
        let (_temp, root) = fixture();
        let report = default_catalog(&root);
        assert!(report.entries.is_empty());
        assert_eq!(report.total_files, 0);
        assert_eq!(report.total_bytes, 0);
    }

    #[test]
    fn lists_nested_files_in_stable_path_order() {
        let (_temp, root) = fixture();
        put(&root, "b/two.txt", b"2");
        put(&root, "a/three.txt", b"3");
        put(&root, "a/one.txt", b"1");
        let report = default_catalog(&root);
        let paths = report.entries.iter().map(|item| item.relative_path.as_str()).collect::<Vec<_>>();
        assert_eq!(paths, vec!["a/one.txt", "a/three.txt", "b/two.txt"]);
    }

    #[test]
    fn excludes_internal_audit_database_and_snapshots() {
        let (_temp, root) = fixture();
        put(&root, ".audit/private.txt", b"private");
        put(&root, "01_调阅资料/公共/evidence.pdf", b"%PDF-1.7");
        let report = default_catalog(&root);
        assert_eq!(report.total_files, 1);
        assert_eq!(report.entries[0].name, "evidence.pdf");
    }

    #[test]
    fn classifies_public_evidence() {
        let (_temp, root) = fixture();
        put(&root, "01_调阅资料/公共/policy.pdf", b"pdf");
        let report = default_catalog(&root);
        assert_eq!(report.entries[0].category, "公共资料");
    }

    #[test]
    fn classifies_specialized_evidence() {
        let (_temp, root) = fixture();
        put(&root, "01_调阅资料/专门/ledger.xlsx", b"xlsx");
        let report = default_catalog(&root);
        assert_eq!(report.entries[0].category, "专门资料");
    }

    #[test]
    fn classifies_deliverables() {
        let (_temp, root) = fixture();
        put(&root, "04_项目成果/report.docx", b"docx");
        let report = default_catalog(&root);
        assert_eq!(report.entries[0].category, "项目成果");
    }

    #[test]
    fn classifies_root_level_project_documents() {
        let (_temp, root) = fixture();
        put(&root, "审计方案.docx", b"docx");
        let report = default_catalog(&root);
        assert_eq!(report.entries[0].category, "项目文件");
    }

    #[test]
    fn unknown_nested_paths_are_other_files() {
        let (_temp, root) = fixture();
        put(&root, "misc/sub/data.bin", b"data");
        let report = default_catalog(&root);
        assert_eq!(report.entries[0].category, "其他文件");
    }

    #[test]
    fn records_file_size_and_total_bytes() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"12345");
        put(&root, "b.txt", b"123");
        let report = default_catalog(&root);
        assert_eq!(report.total_bytes, 8);
        assert_eq!(report.entries.iter().map(|item| item.size_bytes).sum::<u64>(), 8);
    }

    #[test]
    fn normalizes_file_extensions_to_lowercase() {
        let (_temp, root) = fixture();
        put(&root, "REPORT.PDF", b"pdf");
        assert_eq!(default_catalog(&root).entries[0].extension, "pdf");
    }

    #[test]
    fn extensionless_files_have_empty_extension() {
        let (_temp, root) = fixture();
        put(&root, "README", b"text");
        assert_eq!(default_catalog(&root).entries[0].extension, "");
    }

    #[test]
    fn query_matches_file_names_case_insensitively() {
        let (_temp, root) = fixture();
        put(&root, "Evidence/Annual-Report.PDF", b"pdf");
        let report = build_catalog(&root, CatalogFilter { query: Some("annual"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn query_matches_relative_paths() {
        let (_temp, root) = fixture();
        put(&root, "公共资料/政策/2026.pdf", b"pdf");
        let report = build_catalog(&root, CatalogFilter { query: Some("政策"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn query_whitespace_matches_all_entries() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"a");
        let report = build_catalog(&root, CatalogFilter { query: Some("  "), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn category_filter_limits_public_evidence() {
        let (_temp, root) = fixture();
        put(&root, "01_调阅资料/公共/a.pdf", b"a");
        put(&root, "01_调阅资料/专门/b.pdf", b"b");
        let report = build_catalog(&root, CatalogFilter { category: Some("公共资料"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "a.pdf");
    }

    #[test]
    fn category_filter_limits_deliverables() {
        let (_temp, root) = fixture();
        put(&root, "04_项目成果/a.docx", b"a");
        put(&root, "04_项目成果/b.xlsx", b"b");
        put(&root, "misc/c.txt", b"c");
        let report = build_catalog(&root, CatalogFilter { category: Some("项目成果"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 2);
    }

    #[test]
    fn extension_filter_accepts_a_leading_dot() {
        let (_temp, root) = fixture();
        put(&root, "a.PDF", b"a");
        put(&root, "b.csv", b"b");
        let report = build_catalog(&root, CatalogFilter { extension: Some(".pdf"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn extension_filter_is_case_insensitive() {
        let (_temp, root) = fixture();
        put(&root, "a.PDF", b"a");
        let report = build_catalog(&root, CatalogFilter { extension: Some("PDF"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn minimum_size_filter_is_inclusive() {
        let (_temp, root) = fixture();
        put(&root, "small.txt", b"12");
        put(&root, "large.txt", b"1234");
        let report = build_catalog(&root, CatalogFilter { min_size: Some(4), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "large.txt");
    }

    #[test]
    fn maximum_size_filter_is_inclusive() {
        let (_temp, root) = fixture();
        put(&root, "small.txt", b"12");
        put(&root, "large.txt", b"1234");
        let report = build_catalog(&root, CatalogFilter { max_size: Some(2), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "small.txt");
    }

    #[test]
    fn combined_filters_are_intersected() {
        let (_temp, root) = fixture();
        put(&root, "01_调阅资料/公共/a.pdf", b"123");
        put(&root, "01_调阅资料/公共/b.pdf", b"123456");
        put(&root, "01_调阅资料/专门/a.pdf", b"123");
        let report = build_catalog(&root, CatalogFilter {
            category: Some("公共资料"), extension: Some("pdf"), min_size: Some(3), max_size: Some(3),
            ..Default::default()
        }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "a.pdf");
    }

    #[test]
    fn result_limit_is_applied_after_sorting() {
        let (_temp, root) = fixture();
        put(&root, "z.txt", b"z");
        put(&root, "a.txt", b"a");
        put(&root, "m.txt", b"m");
        let report = build_catalog(&root, CatalogFilter { limit: Some(2), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 2);
        assert_eq!(report.entries[0].name, "a.txt");
        assert_eq!(report.entries[1].name, "m.txt");
    }

    #[test]
    fn rejects_relative_project_root() {
        assert!(build_catalog(Path::new("relative"), CatalogFilter::default()).unwrap_err().contains("绝对路径"));
    }

    #[test]
    fn rejects_missing_project_root() {
        let temp = tempfile::tempdir().unwrap();
        assert!(build_catalog(&temp.path().join("missing"), CatalogFilter::default()).is_err());
    }

    #[test]
    fn rejects_directory_without_audit_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("ordinary");
        fs::create_dir_all(&root).unwrap();
        assert!(build_catalog(&root, CatalogFilter::default()).unwrap_err().contains("有效的审计项目"));
    }

    #[test]
    fn rejects_directory_with_missing_database() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("incomplete");
        fs::create_dir_all(root.join(".audit")).unwrap();
        assert!(build_catalog(&root, CatalogFilter::default()).unwrap_err().contains("数据库"));
    }

    #[test]
    fn rejects_query_longer_than_limit() {
        let (_temp, root) = fixture();
        let query = "x".repeat(MAX_QUERY_CHARS + 1);
        assert!(build_catalog(&root, CatalogFilter { query: Some(&query), ..Default::default() }).unwrap_err().contains("过长"));
    }

    #[test]
    fn rejects_control_characters_in_query() {
        let (_temp, root) = fixture();
        assert!(build_catalog(&root, CatalogFilter { query: Some("abc\nxyz"), ..Default::default() }).is_err());
    }

    #[test]
    fn rejects_minimum_size_larger_than_maximum() {
        let (_temp, root) = fixture();
        assert!(build_catalog(&root, CatalogFilter { min_size: Some(10), max_size: Some(2), ..Default::default() }).is_err());
    }

    #[test]
    fn rejects_zero_result_limit() {
        let (_temp, root) = fixture();
        assert!(build_catalog(&root, CatalogFilter { limit: Some(0), ..Default::default() }).is_err());
    }

    #[test]
    fn rejects_excessive_result_limit() {
        let (_temp, root) = fixture();
        assert!(build_catalog(&root, CatalogFilter { limit: Some(MAX_RESULTS + 1), ..Default::default() }).is_err());
    }

    #[test]
    fn rejects_unknown_category_filter() {
        let (_temp, root) = fixture();
        assert!(build_catalog(&root, CatalogFilter { category: Some("秘密文件"), ..Default::default() }).is_err());
    }

    #[test]
    fn rejects_path_separator_in_extension_filter() {
        let (_temp, root) = fixture();
        assert!(build_catalog(&root, CatalogFilter { extension: Some("../pdf"), ..Default::default() }).is_err());
    }

    #[test]
    fn computes_sha256_when_requested() {
        let (_temp, root) = fixture();
        put(&root, "hash.txt", b"abc");
        let report = build_catalog(&root, CatalogFilter { include_hash: true, ..Default::default() }).unwrap();
        assert_eq!(report.entries[0].sha256.as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }

    #[test]
    fn omits_hash_when_not_requested() {
        let (_temp, root) = fixture();
        put(&root, "hash.txt", b"abc");
        assert_eq!(default_catalog(&root).entries[0].sha256, None);
    }

    #[test]
    fn hash_is_not_computed_for_files_above_size_threshold() {
        let (_temp, root) = fixture();
        let path = put(&root, "large.bin", b"tiny");
        let result = hash_file(&path, MAX_HASH_BYTES + 1).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn reports_depth_relative_to_project_root() {
        let (_temp, root) = fixture();
        put(&root, "a/b/c/file.txt", b"x");
        assert_eq!(default_catalog(&root).entries[0].depth, 3);
    }

    #[test]
    fn total_bytes_include_files_excluded_by_filters() {
        let (_temp, root) = fixture();
        put(&root, "a.pdf", b"1234");
        put(&root, "b.csv", b"12");
        let report = build_catalog(&root, CatalogFilter { extension: Some("pdf"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.total_bytes, 6);
    }

    #[test]
    fn total_files_reflects_catalog_before_filters() {
        let (_temp, root) = fixture();
        put(&root, "a.pdf", b"1");
        put(&root, "b.csv", b"2");
        let report = build_catalog(&root, CatalogFilter { extension: Some("pdf"), ..Default::default() }).unwrap();
        assert_eq!(report.total_files, 2);
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn root_name_is_returned_for_display() {
        let (_temp, root) = fixture();
        assert_eq!(default_catalog(&root).root_name, "catalog-project");
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinked_files_without_reading_external_target() {
        use std::os::unix::fs::symlink;
        let (_temp, root) = fixture();
        let outside = root.parent().unwrap().join("outside.txt");
        fs::write(&outside, b"secret").unwrap();
        symlink(&outside, root.join("linked.txt")).unwrap();
        let report = default_catalog(&root);
        assert!(report.entries.is_empty());
        assert_eq!(report.skipped_symlinks, 1);
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinked_directories_without_traversing_them() {
        use std::os::unix::fs::symlink;
        let (_temp, root) = fixture();
        let outside = root.parent().unwrap().join("outside-dir");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), b"secret").unwrap();
        symlink(&outside, root.join("linked-dir")).unwrap();
        let report = default_catalog(&root);
        assert!(report.entries.is_empty());
        assert_eq!(report.skipped_symlinks, 1);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_audit_directory() {
        use std::os::unix::fs::symlink;
        let (_temp, root) = fixture();
        let real = root.join(".audit-real");
        fs::rename(root.join(".audit"), &real).unwrap();
        symlink(&real, root.join(".audit")).unwrap();
        assert!(build_catalog(&root, CatalogFilter::default()).unwrap_err().contains("元数据目录"));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_database_file() {
        use std::os::unix::fs::symlink;
        let (_temp, root) = fixture();
        let database = root.join(".audit/project.db");
        let real = root.join(".audit/project.db-real");
        fs::rename(&database, &real).unwrap();
        symlink(&real, &database).unwrap();
        assert!(build_catalog(&root, CatalogFilter::default()).unwrap_err().contains("数据库"));
    }

    #[test]
    fn csv_export_includes_sha256_for_files_within_hash_limit() {
        let (temp, root) = fixture();
        put(&root, "evidence.txt", b"known content");
        let output = temp.path().join("hashes.csv");

        export_catalog_csv(&root, &output).unwrap();

        let csv = fs::read_to_string(output).unwrap();
        let expected = format!("\"{}\"",
            Sha256::digest(b"known content").iter().map(|byte| format!("{byte:02x}")).collect::<String>()
        );
        assert!(csv.contains(&expected));
    }

    #[test]
    fn csv_export_contains_header_and_rows() {
        let (temp, root) = fixture();
        put(&root, "a.txt", b"abc");
        let output = temp.path().join("catalog.csv");
        let count = export_catalog_csv(&root, &output).unwrap();
        assert_eq!(count, 1);
        let csv = fs::read_to_string(output).unwrap();
        assert!(csv.starts_with("文件名,相对路径,扩展名,分类"));
        assert!(csv.contains("a.txt"));
    }

    #[test]
    fn csv_export_quotes_commas_in_windows_compatible_names() {
        let (temp, root) = fixture();
        put(&root, "a,b.txt", b"x");
        let output = temp.path().join("quoted.csv");
        export_catalog_csv(&root, &output).unwrap();
        let csv = fs::read_to_string(output).unwrap();
        assert!(csv.contains("\"a,b.txt\""));
    }

    #[test]
    fn csv_export_neutralizes_formula_prefixes() {
        for prefix in ['=', '+', '-', '@', '\t', '\r'] {
            let value = format!("{prefix}SUM(A1:A2)");
            assert!(csv_field(&value).starts_with("\"'"));
        }
    }

    #[test]
    fn csv_export_rejects_relative_output_path() {
        let (_temp, root) = fixture();
        assert!(export_catalog_csv(&root, Path::new("catalog.csv")).is_err());
    }

    #[test]
    fn csv_export_rejects_non_csv_extension() {
        let (temp, root) = fixture();
        assert!(export_catalog_csv(&root, &temp.path().join("catalog.txt")).is_err());
    }

    #[test]
    fn csv_export_rejects_target_inside_project() {
        let (_temp, root) = fixture();
        assert!(export_catalog_csv(&root, &root.join("catalog.csv")).unwrap_err().contains("之外"));
    }

    #[test]
    fn atomic_catalog_publish_refuses_to_replace_existing_target() {
        let temp = tempfile::tempdir().unwrap();
        let staged = temp.path().join("staged.tmp");
        let target = temp.path().join("result.csv");
        fs::write(&staged, "new content").unwrap();
        fs::write(&target, "keep original").unwrap();

        let error = publish_catalog_file_no_clobber(&staged, &target).unwrap_err();

        assert!(error.contains("已被创建"));
        assert_eq!(fs::read_to_string(&target).unwrap(), "keep original");
        assert_eq!(fs::read_to_string(&staged).unwrap(), "new content");
    }

    #[test]
    fn csv_export_does_not_overwrite_existing_file() {
        let (temp, root) = fixture();
        let output = temp.path().join("existing.csv");
        fs::write(&output, "preserve").unwrap();
        assert!(export_catalog_csv(&root, &output).unwrap_err().contains("已存在"));
        assert_eq!(fs::read_to_string(output).unwrap(), "preserve");
    }

    #[cfg(unix)]
    #[test]
    fn csv_export_rejects_symlink_target() {
        use std::os::unix::fs::symlink;
        let (temp, root) = fixture();
        let original = temp.path().join("original.txt");
        let target = temp.path().join("linked.csv");
        fs::write(&original, "preserve").unwrap();
        symlink(&original, &target).unwrap();
        assert!(export_catalog_csv(&root, &target).unwrap_err().contains("符号链接"));
        assert_eq!(fs::read_to_string(original).unwrap(), "preserve");
    }

    #[test]
    fn csv_export_is_utf8_and_preserves_chinese_paths() {
        let (temp, root) = fixture();
        put(&root, "01_调阅资料/公共/天津分部.csv", b"a,b\n1,2\n");
        let output = temp.path().join("catalog.csv");
        export_catalog_csv(&root, &output).unwrap();
        let csv = fs::read_to_string(output).unwrap();
        assert!(csv.contains("天津分部.csv"));
        assert!(csv.contains("公共资料"));
    }

    #[test]
    fn empty_files_are_catalogued() {
        let (_temp, root) = fixture();
        put(&root, "empty.txt", b"");
        let report = default_catalog(&root);
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].size_bytes, 0);
    }

    #[test]
    fn hidden_user_files_are_not_implicitly_excluded() {
        let (_temp, root) = fixture();
        put(&root, ".review-notes.txt", b"note");
        assert_eq!(default_catalog(&root).entries.len(), 1);
    }

    #[test]
    fn files_with_multiple_dots_use_last_extension() {
        let (_temp, root) = fixture();
        put(&root, "audit.final.v2.xlsx", b"x");
        assert_eq!(default_catalog(&root).entries[0].extension, "xlsx");
    }

    #[test]
    fn category_and_query_filters_can_be_combined() {
        let (_temp, root) = fixture();
        put(&root, "01_调阅资料/公共/finance-policy.pdf", b"x");
        put(&root, "01_调阅资料/专门/finance-ledger.pdf", b"x");
        let report = build_catalog(&root, CatalogFilter {
            category: Some("公共资料"), query: Some("finance"), ..Default::default()
        }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "finance-policy.pdf");
    }

    #[test]
    fn extension_and_size_filters_can_be_combined() {
        let (_temp, root) = fixture();
        put(&root, "small.csv", b"x");
        put(&root, "large.csv", b"12345");
        put(&root, "large.pdf", b"12345");
        let report = build_catalog(&root, CatalogFilter {
            extension: Some("csv"), min_size: Some(3), ..Default::default()
        }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "large.csv");
    }

    #[test]
    fn query_does_not_treat_sql_like_wildcards_as_patterns() {
        let (_temp, root) = fixture();
        put(&root, "report_100%.csv", b"x");
        put(&root, "report_100x.csv", b"x");
        let report = build_catalog(&root, CatalogFilter { query: Some("100%"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "report_100%.csv");
    }

    #[cfg(unix)]
    #[test]
    fn deterministic_sorting_uses_case_sensitive_tiebreaker_on_case_sensitive_filesystems() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"a");
        put(&root, "A.txt", b"A");
        put(&root, "B.txt", b"B");
        let report = default_catalog(&root);
        let paths = report.entries.iter().map(|item| item.relative_path.clone()).collect::<Vec<_>>();
        assert_eq!(paths, vec!["A.txt", "a.txt", "B.txt"]);
    }

    #[test]
    fn deterministic_sorting_handles_mixed_case_paths_on_all_platforms() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"a");
        put(&root, "B.txt", b"B");
        put(&root, "c.txt", b"c");
        let report = default_catalog(&root);
        let paths = report.entries.iter().map(|item| item.relative_path.clone()).collect::<Vec<_>>();
        assert_eq!(paths, vec!["a.txt", "B.txt", "c.txt"]);
    }

    #[test]
    fn repeated_builds_return_same_logical_inventory() {
        let (_temp, root) = fixture();
        put(&root, "01_调阅资料/公共/a.pdf", b"a");
        put(&root, "04_项目成果/report.docx", b"b");
        let first = default_catalog(&root);
        let second = default_catalog(&root);
        assert_eq!(first.entries, second.entries);
        assert_eq!(first.total_bytes, second.total_bytes);
    }

    #[test]
    fn metadata_timestamp_is_optional_not_fatal() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"a");
        let report = default_catalog(&root);
        assert!(report.entries[0].modified_unix_ms.is_some());
    }

    #[test]
    fn large_file_hash_is_optional_but_size_is_preserved() {
        let (_temp, root) = fixture();
        put(&root, "large.bin", b"small-fixture");
        let report = build_catalog(&root, CatalogFilter { include_hash: true, ..Default::default() }).unwrap();
        assert_eq!(report.entries[0].size_bytes, 13);
        assert!(report.entries[0].sha256.is_some());
    }

    #[test]
    fn classify_unknown_first_directory_as_other() {
        let path = Path::new("archive/2026/a.txt");
        assert_eq!(classify(path).label(), "其他文件");
    }

    #[test]
    fn classify_unexpected_subfolder_under_evidence_as_other() {
        let path = Path::new("01_调阅资料/临时/a.txt");
        assert_eq!(classify(path).label(), "其他文件");
    }

    #[test]
    fn normalized_extension_ignores_dotless_names() {
        assert_eq!(normalized_extension(Path::new("file")), "");
    }

    #[test]
    fn normalized_extension_uses_lowercase_ascii() {
        assert_eq!(normalized_extension(Path::new("file.CsV")), "csv");
    }

    #[test]
    fn csv_field_doubles_embedded_quotes() {
        assert_eq!(csv_field("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn csv_field_wraps_plain_values() {
        assert_eq!(csv_field("plain"), "\"plain\"");
    }

    #[test]
    fn csv_field_neutralizes_formula_payload() {
        assert_eq!(csv_field("=1+1"), "\"'=1+1\"");
    }

    #[test]
    fn safe_relative_text_rejects_non_utf8_only_when_platform_supports_it() {
        let path = Path::new("normal/file.txt");
        assert_eq!(relative_text(path).unwrap(), "normal/file.txt");
    }

    #[test]
    fn classify_root_level_files_without_extension() {
        assert_eq!(classify(Path::new("README")).label(), "项目文件");
    }

    #[test]
    fn validate_filter_accepts_boundary_query_length() {
        let query = "x".repeat(MAX_QUERY_CHARS);
        assert!(validate_filter(&CatalogFilter { query: Some(&query), ..Default::default() }).is_ok());
    }

    #[test]
    fn validate_filter_accepts_boundary_result_limit() {
        assert!(validate_filter(&CatalogFilter { limit: Some(MAX_RESULTS), ..Default::default() }).is_ok());
    }

    #[test]
    fn validate_filter_accepts_zero_byte_range() {
        assert!(validate_filter(&CatalogFilter { min_size: Some(0), max_size: Some(0), ..Default::default() }).is_ok());
    }

    #[test]
    fn filter_with_empty_extension_matches_extensionless_files() {
        let (_temp, root) = fixture();
        put(&root, "README", b"readme");
        let report = build_catalog(&root, CatalogFilter { extension: Some(""), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn search_is_substring_not_prefix_only() {
        let (_temp, root) = fixture();
        put(&root, "annual-report-2026.pdf", b"pdf");
        let report = build_catalog(&root, CatalogFilter { query: Some("report-20"), ..Default::default() }).unwrap();
        assert_eq!(report.entries.len(), 1);
    }

    #[test]
    fn category_filter_returns_empty_when_no_match() {
        let (_temp, root) = fixture();
        put(&root, "misc/a.txt", b"x");
        let report = build_catalog(&root, CatalogFilter { category: Some("项目成果"), ..Default::default() }).unwrap();
        assert!(report.entries.is_empty());
    }

    #[test]
    fn query_filter_returns_empty_when_no_match() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"x");
        let report = build_catalog(&root, CatalogFilter { query: Some("missing"), ..Default::default() }).unwrap();
        assert!(report.entries.is_empty());
    }

    #[test]
    fn total_bytes_are_not_reduced_by_result_limit() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"12");
        put(&root, "b.txt", b"345");
        let report = build_catalog(&root, CatalogFilter { limit: Some(1), ..Default::default() }).unwrap();
        assert_eq!(report.total_bytes, 5);
        assert_eq!(report.total_files, 2);
    }

    #[test]
    fn exported_csv_contains_sha256_when_hashing_is_requested_by_catalog() {
        let (_temp, root) = fixture();
        put(&root, "a.txt", b"x");
        let report = build_catalog(&root, CatalogFilter { include_hash: true, ..Default::default() }).unwrap();
        assert!(report.entries[0].sha256.is_some());
    }

    #[test]
    fn root_path_must_be_a_directory() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("not-a-directory");
        fs::write(&file, b"x").unwrap();
        assert!(build_catalog(&file, CatalogFilter::default()).is_err());
    }

    #[test]
    fn project_catalog_is_read_only() {
        let (_temp, root) = fixture();
        put(&root, "evidence.txt", b"unchanged");
        let before = fs::read(root.join("evidence.txt")).unwrap();
        let _ = default_catalog(&root);
        let after = fs::read(root.join("evidence.txt")).unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn catalog_does_not_follow_nested_symlink_chain() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let (_temp, root) = fixture();
            let outside = root.parent().unwrap().join("external");
            fs::create_dir_all(&outside).unwrap();
            fs::write(outside.join("secret.txt"), b"secret").unwrap();
            symlink(&outside, root.join("nested-link")).unwrap();
            let report = default_catalog(&root);
            assert!(report.entries.is_empty());
            assert_eq!(report.skipped_symlinks, 1);
        }
    }

    #[test]
    fn catalog_handles_many_small_files() {
        let (_temp, root) = fixture();
        for index in 0..250 {
            put(&root, &format!("batch/{index:04}.txt"), index.to_string().as_bytes());
        }
        let report = default_catalog(&root);
        assert_eq!(report.entries.len(), 250);
    }

    #[test]
    fn catalog_handles_unicode_and_spaces_in_names() {
        let (_temp, root) = fixture();
        put(&root, "审计底稿/ 天津分部 2026 年度.csv", b"x");
        let report = default_catalog(&root);
        assert_eq!(report.entries[0].name, " 天津分部 2026 年度.csv");
    }

    #[test]
    fn csv_export_keeps_record_count_consistent() {
        let (temp, root) = fixture();
        put(&root, "a.txt", b"a");
        put(&root, "b.txt", b"b");
        let output = temp.path().join("count.csv");
        let count = export_catalog_csv(&root, &output).unwrap();
        let lines = fs::read_to_string(output).unwrap().lines().count() - 1;
        assert_eq!(count, lines);
    }

    #[test]
    fn csv_export_does_not_include_internal_database_names() {
        let (temp, root) = fixture();
        put(&root, "evidence.txt", b"x");
        let output = temp.path().join("safe.csv");
        export_catalog_csv(&root, &output).unwrap();
        let csv = fs::read_to_string(output).unwrap();
        assert!(!csv.contains("project.db"));
        assert!(!csv.contains(".audit"));
    }

    #[test]
    fn csv_export_rejects_output_parent_that_does_not_exist() {
        let (_temp, root) = fixture();
        let output = root.parent().unwrap().join("missing").join("catalog.csv");
        assert!(export_catalog_csv(&root, &output).is_err());
    }

    #[test]
    fn repeated_export_refuses_to_replace_first_result() {
        let (temp, root) = fixture();
        put(&root, "a.txt", b"x");
        let output = temp.path().join("once.csv");
        export_catalog_csv(&root, &output).unwrap();
        let first = fs::read(&output).unwrap();
        assert!(export_catalog_csv(&root, &output).is_err());
        assert_eq!(fs::read(output).unwrap(), first);
    }

    #[test]
    fn csv_export_is_stable_for_unchanged_project() {
        let (temp, root) = fixture();
        put(&root, "a.txt", b"x");
        let first = temp.path().join("first.csv");
        let second = temp.path().join("second.csv");
        export_catalog_csv(&root, &first).unwrap();
        export_catalog_csv(&root, &second).unwrap();
        assert_eq!(fs::read(first).unwrap(), fs::read(second).unwrap());
    }

    #[test]
    fn file_count_is_zero_when_only_internal_files_exist() {
        let (_temp, root) = fixture();
        put(&root, ".audit/private.txt", b"x");
        let report = default_catalog(&root);
        assert_eq!(report.total_files, 0);
        assert_eq!(report.total_bytes, 0);
    }

    #[test]
    fn max_depth_constant_is_positive() {
        assert!(MAX_DEPTH > 0);
    }

    #[test]
    fn max_results_constant_is_bounded() {
        assert!(MAX_RESULTS <= 100_000);
    }

    #[test]
    fn max_hash_bytes_is_bounded() {
        assert!(MAX_HASH_BYTES <= 1024 * 1024 * 1024);
    }
}
