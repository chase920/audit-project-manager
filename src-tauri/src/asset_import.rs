use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, serde::Serialize)]
pub struct ImportedAsset {
    pub id: String,
    pub name: String,
    pub relative_path: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub version_number: i64,
}

pub fn import_asset(
    project_path: &Path,
    source_path: &Path,
    category: &str,
    change_note: Option<&str>,
) -> Result<ImportedAsset, String> {
    if !project_path.is_absolute() || !source_path.is_absolute() {
        return Err("项目路径和资料文件路径必须是绝对路径".into());
    }
    let category_folder = match category {
        "public" => "公共",
        "specialized" => "专门",
        _ => return Err("资料类别仅支持 public 或 specialized".into()),
    };

    let project_metadata = fs::symlink_metadata(project_path)
        .map_err(|e| format!("无法检查项目目录：{e}"))?;
    if project_metadata.file_type().is_symlink() || !project_metadata.is_dir() {
        return Err("项目路径必须是普通目录，不能是符号链接或特殊文件".into());
    }
    let project_root = project_path.canonicalize()
        .map_err(|e| format!("无法访问项目目录：{e}"))?;
    let source = source_path.canonicalize()
        .map_err(|e| format!("无法访问待导入文件：{e}"))?;
    if !source.is_file() {
        return Err("只能导入普通文件".into());
    }

    let audit_dir = project_root.join(".audit");
    ensure_existing_real_directory(&audit_dir, "项目元数据目录")?;
    let database_path = audit_dir.join("project.db");
    ensure_regular_non_symlink_file(&database_path, "项目数据库")?;

    let original_name = source.file_name()
        .ok_or_else(|| "无法识别文件名".to_string())?
        .to_string_lossy()
        .into_owned();
    validate_file_signature(&source, &original_name)?;
    let safe_name = sanitize_filename(&original_name);
    let id = format!("ast-{}", unique_suffix());
    let relative_path = format!("01_调阅资料/{category_folder}/{id}_{safe_name}");
    let destination = project_root.join(&relative_path);
    let snapshot_relative = format!(".audit/versions/assets/{id}/v1");
    let snapshot = project_root.join(&snapshot_relative);
    let temp_destination = destination.with_extension("importing");
    let temp_snapshot = snapshot.with_extension("importing");

    create_project_directory_tree(&project_root, Path::new("01_调阅资料").join(category_folder).as_path())
        .map_err(|e| format!("无法安全创建资料目录：{e}"))?;
    create_project_directory_tree(&project_root, Path::new(".audit/versions/assets").join(&id).as_path())
        .map_err(|e| format!("无法安全创建版本快照目录：{e}"))?;

    let copy_result = copy_and_hash(&source, &temp_destination);
    let (sha256, size_bytes) = match copy_result {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_file(&temp_destination);
            return Err(error);
        }
    };

    if let Err(error) = fs::copy(&temp_destination, &temp_snapshot) {
        let _ = fs::remove_file(&temp_destination);
        return Err(format!("无法创建资料版本快照：{error}"));
    }

    if let Err(error) = fs::rename(&temp_destination, &destination) {
        let _ = fs::remove_file(&temp_destination);
        let _ = fs::remove_file(&temp_snapshot);
        return Err(format!("无法保存导入资料：{error}"));
    }
    if let Err(error) = fs::rename(&temp_snapshot, &snapshot) {
        let _ = fs::remove_file(&destination);
        let _ = fs::remove_file(&temp_snapshot);
        return Err(format!("无法保存资料版本快照：{error}"));
    }

    let db_result = (|| -> Result<(), String> {
        let mut connection = Connection::open(&database_path)
            .map_err(|e| format!("无法打开项目数据库：{e}"))?;
        connection.pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| format!("无法启用数据库完整性约束：{e}"))?;
        let transaction = connection.transaction()
            .map_err(|e| format!("无法启动资料导入事务：{e}"))?;
        let media_type = Path::new(&original_name)
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase());
        transaction.execute(
            "INSERT INTO assets(id, name, relative_path, media_type, category, size_bytes, sha256)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, original_name, relative_path, media_type, category, size_bytes as i64, sha256],
        ).map_err(|e| format!("无法登记资料信息：{e}"))?;
        transaction.execute(
            "INSERT INTO asset_versions(id, asset_id, version_number, sha256, snapshot_path, size_bytes, change_note)
             VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6)",
            params![format!("ver-{id}-1"), id, sha256, snapshot_relative, size_bytes as i64, change_note.unwrap_or("首次导入")],
        ).map_err(|e| format!("无法登记资料版本：{e}"))?;
        transaction.execute(
            "INSERT INTO search_documents(id, entity_type, entity_id, title, body)
             VALUES (?1, 'asset', ?2, ?3, ?4)",
            params![format!("search-{id}"), id, original_name, format!("{relative_path} {category}")],
        ).map_err(|e| format!("无法建立资料搜索索引：{e}"))?;
        transaction.commit().map_err(|e| format!("无法提交资料导入事务：{e}"))?;
        Ok(())
    })();

    if let Err(error) = db_result {
        let _ = fs::remove_file(&destination);
        let _ = fs::remove_file(&snapshot);
        return Err(error);
    }

    Ok(ImportedAsset {
        id,
        name: original_name,
        relative_path,
        sha256,
        size_bytes,
        version_number: 1,
    })
}

/// Reject known file extensions whose contents clearly do not match the declared format.
/// Unknown and text-oriented formats remain importable; this is a consistency check, not
/// a malware scanner or a full document parser.
fn validate_file_signature(path: &Path, filename: &str) -> Result<(), String> {
    let extension = Path::new(filename)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let expected = match extension.as_str() {
        "pdf" => "PDF",
        "png" => "PNG",
        "jpg" | "jpeg" => "JPEG",
        "gif" => "GIF",
        "zip" | "docx" | "docm" | "xlsx" | "xlsm" | "pptx" | "pptm"
        | "odt" | "ods" | "odp" | "ofd" => "ZIP/Office Open XML container",
        "7z" => "7-Zip",
        "doc" | "xls" | "ppt" => "OLE compound document",
        "rtf" => "RTF",
        "gz" | "gzip" => "GZIP",
        _ => return Ok(()),
    };

    let mut file = File::open(path).map_err(|e| format!("无法检查资料文件格式：{e}"))?;
    let mut header = [0u8; 8];
    let count = file.read(&mut header)
        .map_err(|e| format!("读取资料文件头失败：{e}"))?;
    let bytes = &header[..count];
    let matches = match expected {
        "PDF" => bytes.starts_with(b"%PDF-"),
        "PNG" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "JPEG" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "GIF" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "ZIP/Office Open XML container" => {
            bytes.starts_with(b"PK\x03\x04")
                || bytes.starts_with(b"PK\x05\x06")
                || bytes.starts_with(b"PK\x07\x08")
        }
        "7-Zip" => bytes.starts_with(b"7z\xbc\xaf\x27\x1c"),
        "OLE compound document" => bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        "RTF" => bytes.starts_with(b"{\rtf"),
        "GZIP" => bytes.starts_with(&[0x1f, 0x8b]),
        _ => true,
    };
    if matches {
        Ok(())
    } else {
        Err(format!("文件扩展名与实际文件签名不一致：{filename}（预期格式：{expected}）。请核实原始文件，避免误导入。"))
    }
}

/// Verify that an existing directory is a real directory, not a symlink.
fn ensure_existing_real_directory(path: &Path, label: &str) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|e| format!("{label}不存在或无法访问：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!("{label}必须是普通目录，不能是符号链接"));
    }
    Ok(())
}

/// Create project-relative directories one component at a time and reject symlinks.
fn create_project_directory_tree(root: &Path, relative: &Path) -> Result<(), String> {
    if relative.is_absolute() || relative.components().any(|part| {
        matches!(part, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_))
    }) {
        return Err("项目目录路径不安全".into());
    }
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let std::path::Component::Normal(name) = component else {
            return Err("项目目录路径包含非法组件".into());
        };
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(format!("检测到非普通目录或符号链接：{}", current.display()));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&current)
                    .map_err(|e| format!("创建目录失败：{e}"))?;
                let metadata = fs::symlink_metadata(&current)
                    .map_err(|e| format!("检查新建目录失败：{e}"))?;
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err(format!("新建目录校验失败：{}", current.display()));
                }
            }
            Err(error) => return Err(format!("检查目录失败：{error}")),
        }
    }
    Ok(())
}

fn ensure_regular_non_symlink_file(path: &Path, label: &str) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|e| format!("{label}不存在或无法访问：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(format!("{label}必须是普通文件，不能是符号链接"));
    }
    Ok(())
}

pub fn list_assets(project_path: &Path) -> Result<Vec<ImportedAsset>, String> {
    let connection = open_project_database(project_path)?;
    let mut statement = connection.prepare(
        "SELECT a.id, a.name, a.relative_path, COALESCE(a.sha256, ''),
                a.size_bytes, COALESCE(MAX(v.version_number), 1)
         FROM assets a LEFT JOIN asset_versions v ON v.asset_id = a.id
         GROUP BY a.id ORDER BY a.created_at DESC"
    ).map_err(|e| format!("无法查询资料列表：{e}"))?;
    let rows = statement.query_map([], map_asset)
        .map_err(|e| format!("无法读取资料列表：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取资料记录失败：{e}"))
}

pub fn search_assets(project_path: &Path, query: &str) -> Result<Vec<ImportedAsset>, String> {
    let needle = query.trim();
    if needle.chars().count() < 3 {
        return Ok(Vec::new());
    }
    let connection = open_project_database(project_path)?;
    let match_expression = format!("\"{}\"", needle.replace('"', "\"\""));
    let mut statement = connection.prepare(
        "SELECT a.id, a.name, a.relative_path, COALESCE(a.sha256, ''),
                a.size_bytes, COALESCE(MAX(v.version_number), 1)
         FROM search_documents_fts f
         JOIN search_documents d ON d.rowid = f.rowid
         JOIN assets a ON a.id = d.entity_id
         LEFT JOIN asset_versions v ON v.asset_id = a.id
         WHERE search_documents_fts MATCH ?1 AND d.entity_type = 'asset'
         GROUP BY a.id ORDER BY a.created_at DESC"
    ).map_err(|e| format!("无法准备资料搜索：{e}"))?;
    let rows = statement.query_map([match_expression], map_asset)
        .map_err(|e| format!("资料搜索条件无效：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取搜索结果失败：{e}"))
}

/// Rebuild the asset portion of the full-text search index.
///
/// An FTS5 external-content table can drift from its content table when a
/// project was previously edited by an older build or an interrupted
/// transaction. This function reconciles the sources of truth inside a single
/// transaction: it drops index rows whose asset no longer exists, inserts rows
/// for assets that are missing one, and refreshes rows whose title/body no
/// longer match the asset metadata. It then issues the FTS5 `rebuild` command
/// and returns the number of indexed assets.
pub fn rebuild_asset_search_index(project_path: &Path) -> Result<usize, String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize()
        .map_err(|e| format!("无法访问项目目录：{e}"))?;
    let audit_dir = root.join(".audit");
    ensure_existing_real_directory(&audit_dir, "项目元数据目录")?;
    let database_path = audit_dir.join("project.db");
    ensure_regular_non_symlink_file(&database_path, "项目数据库")?;

    let mut connection = Connection::open(&database_path)
        .map_err(|e| format!("无法打开项目数据库：{e}"))?;
    connection.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("无法启用数据库完整性约束：{e}"))?;
    let transaction = connection.transaction()
        .map_err(|e| format!("无法启动索引重建事务：{e}"))?;

    // 1. Drop index rows whose asset has been deleted.
    transaction.execute(
        "DELETE FROM search_documents
         WHERE entity_type = 'asset'
           AND entity_id NOT IN (SELECT id FROM assets)",
        [],
    ).map_err(|e| format!("无法清理失效搜索索引：{e}"))?;

    // 2. Insert rows for assets that are missing an index entry.
    transaction.execute(
        "INSERT INTO search_documents(id, entity_type, entity_id, title, body)
         SELECT 'search-' || a.id, 'asset', a.id, a.name,
                COALESCE(a.relative_path, '') || ' ' || COALESCE(a.category, '')
         FROM assets a
         WHERE NOT EXISTS (
             SELECT 1 FROM search_documents d
             WHERE d.entity_type = 'asset' AND d.entity_id = a.id
         )",
        [],
    ).map_err(|e| format!("无法补齐缺失搜索索引：{e}"))?;

    // 3. Refresh rows whose title/body drifted from the asset metadata.
    transaction.execute(
        "UPDATE search_documents
         SET title = (SELECT name FROM assets WHERE id = entity_id),
             body = (SELECT COALESCE(relative_path, '') || ' ' || COALESCE(category, '')
                     FROM assets WHERE id = entity_id),
             updated_at = CURRENT_TIMESTAMP
         WHERE entity_type = 'asset'
           AND (title <> (SELECT name FROM assets WHERE id = entity_id)
                OR body <> (SELECT COALESCE(relative_path, '') || ' ' || COALESCE(category, '')
                            FROM assets WHERE id = entity_id))",
        [],
    ).map_err(|e| format!("无法纠正过期搜索索引：{e}"))?;

    // 4. Rebuild the FTS5 external-content index from the reconciled table.
    transaction.execute(
        "INSERT INTO search_documents_fts(search_documents_fts) VALUES('rebuild')",
        [],
    ).map_err(|e| format!("无法重建全文索引：{e}"))?;

    let count: i64 = transaction.query_row(
        "SELECT COUNT(*) FROM search_documents WHERE entity_type = 'asset'",
        [], |row| row.get(0),
    ).map_err(|e| format!("无法统计索引资料数：{e}"))?;

    transaction.commit().map_err(|e| format!("无法提交索引重建事务：{e}"))?;
    Ok(count.max(0) as usize)
}

fn open_project_database(project_path: &Path) -> Result<Connection, String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize()
        .map_err(|e| format!("无法访问项目目录：{e}"))?;
    let audit_dir = root.join(".audit");
    ensure_existing_real_directory(&audit_dir, "项目元数据目录")?;
    let database_path = audit_dir.join("project.db");
    ensure_regular_non_symlink_file(&database_path, "项目数据库")?;
    Connection::open_with_flags(&database_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("无法读取项目数据库：{e}"))
}

fn map_asset(row: &rusqlite::Row<'_>) -> rusqlite::Result<ImportedAsset> {
    let size: i64 = row.get(4)?;
    Ok(ImportedAsset {
        id: row.get(0)?,
        name: row.get(1)?,
        relative_path: row.get(2)?,
        sha256: row.get(3)?,
        size_bytes: size.max(0) as u64,
        version_number: row.get(5)?,
    })
}

fn copy_and_hash(source: &Path, destination: &Path) -> Result<(String, u64), String> {
    let mut input = File::open(source).map_err(|e| format!("无法读取资料文件：{e}"))?;
    let mut output = File::create(destination).map_err(|e| format!("无法创建临时资料文件：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut size = 0u64;

    loop {
        let read = input.read(&mut buffer).map_err(|e| format!("读取资料文件失败：{e}"))?;
        if read == 0 { break; }
        output.write_all(&buffer[..read]).map_err(|e| format!("写入资料文件失败：{e}"))?;
        hasher.update(&buffer[..read]);
        size = size.checked_add(read as u64).ok_or_else(|| "文件过大".to_string())?;
    }
    output.sync_all().map_err(|e| format!("无法刷新资料文件：{e}"))?;
    let digest = hasher.finalize();
    let hash = digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    Ok((hash, size))
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name.chars()
        .filter(|ch| !ch.is_control() && !matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    let shortened: String = trimmed.chars().take(120).collect();
    if shortened.is_empty() { "未命名文件".into() } else { shortened }
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_nanos();
    format!("{nanos:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;
    use rusqlite::Connection;
    use std::fs;

    #[test]
    fn imports_file_with_sha256_and_first_version_snapshot() {
        let temp = tempfile::tempdir().unwrap();
        let project_root = temp.path().join("project");
        let source = temp.path().join("跨境业务.csv");
        fs::write(&source, b"account,amount\nA001,100\n").unwrap();
        project_store::create_project(&project_root, "专项审计").unwrap();

        let imported = import_asset(&project_root, &source, "public", None).unwrap();
        assert_eq!(imported.sha256, "e3cf282aaa6d394598f19785270c5fbe9a64d9980980734c7a4c5bf5d1e4afe5");
        assert_eq!(fs::read(project_root.join(&imported.relative_path)).unwrap(), b"account,amount\nA001,100\n");
        let snapshot = project_root.join(".audit/versions/assets").join(&imported.id).join("v1");
        assert_eq!(fs::read(snapshot).unwrap(), b"account,amount\nA001,100\n");

        let db = Connection::open(project_root.join(".audit/project.db")).unwrap();
        let versions: i64 = db.query_row(
            "SELECT COUNT(*) FROM asset_versions WHERE asset_id = ?1 AND version_number = 1",
            [&imported.id],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(versions, 1);

        let listed = list_assets(&project_root).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, imported.id);
        assert_eq!(listed[0].sha256, imported.sha256);
        let found = search_assets(&project_root, "跨境业务").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, imported.id);
        assert!(search_assets(&project_root, "跨境").unwrap().is_empty());
    }

    #[test]
    fn validates_known_file_signatures_and_keeps_unknown_formats_permissive() {
        let temp = tempfile::tempdir().unwrap();
        let pdf = temp.path().join("report.pdf");
        fs::write(&pdf, b"%PDF-1.7\n").unwrap();
        assert!(validate_file_signature(&pdf, "report.pdf").is_ok());

        let fake_pdf = temp.path().join("fake.pdf");
        fs::write(&fake_pdf, b"not a PDF document").unwrap();
        let error = validate_file_signature(&fake_pdf, "fake.pdf").unwrap_err();
        assert!(error.contains("文件扩展名与实际文件签名不一致"));

        let office = temp.path().join("evidence.xlsx");
        fs::write(&office, b"PK\x03\x04payload").unwrap();
        assert!(validate_file_signature(&office, "evidence.xlsx").is_ok());

        let unknown = temp.path().join("evidence.custom");
        fs::write(&unknown, b"arbitrary bytes").unwrap();
        assert!(validate_file_signature(&unknown, "evidence.custom").is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_project_root_before_import() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let project_root = temp.path().join("real-project");
        let alias = temp.path().join("project-alias");
        let source = temp.path().join("evidence.txt");
        fs::write(&source, b"evidence").unwrap();
        project_store::create_project(&project_root, "项目根目录符号链接测试").unwrap();
        symlink(&project_root, &alias).unwrap();

        let error = import_asset(&alias, &source, "public", None).unwrap_err();
        assert!(error.contains("符号链接"));
        assert_eq!(
            fs::read_dir(project_root.join("01_调阅资料/公共")).unwrap().count(),
            0,
        );
    }

    #[test]
    fn database_transaction_failure_removes_published_asset_and_snapshot_files() {
        let temp = tempfile::tempdir().unwrap();
        let project_root = temp.path().join("project");
        let source = temp.path().join("evidence.txt");
        fs::write(&source, b"evidence that must not be partially imported").unwrap();
        project_store::create_project(&project_root, "事务回滚清理测试").unwrap();

        let database = project_root.join(".audit/project.db");
        fs::remove_file(&database).unwrap();
        drop(Connection::open(&database).unwrap());

        let error = import_asset(&project_root, &source, "public", None).unwrap_err();
        assert!(error.contains("无法登记资料信息"));

        let public_directory = project_root.join("01_调阅资料/公共");
        assert_eq!(fs::read_dir(public_directory).unwrap().count(), 0);

        let versions_root = project_root.join(".audit/versions/assets");
        for asset_directory in fs::read_dir(versions_root).unwrap() {
            let asset_directory = asset_directory.unwrap();
            assert_eq!(fs::read_dir(asset_directory.path()).unwrap().count(), 0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_asset_directory_before_writing_outside_project() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let project_root = temp.path().join("project");
        let outside = temp.path().join("outside");
        let source = temp.path().join("evidence.txt");
        fs::write(&source, b"evidence").unwrap();
        project_store::create_project(&project_root, "专项审计").unwrap();
        fs::create_dir_all(&outside).unwrap();
        let public_dir = project_root.join("01_调阅资料/公共");
        fs::remove_dir_all(&public_dir).unwrap();
        symlink(&outside, &public_dir).unwrap();

        let error = import_asset(&project_root, &source, "public", None).unwrap_err();
        assert!(error.contains("符号链接"));
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_project_database() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let project_root = temp.path().join("project");
        let source = temp.path().join("evidence.txt");
        let outside_db = temp.path().join("outside.db");
        fs::write(&source, b"evidence").unwrap();
        fs::write(&outside_db, b"not a database").unwrap();
        project_store::create_project(&project_root, "专项审计").unwrap();
        let db = project_root.join(".audit/project.db");
        fs::remove_file(&db).unwrap();
        symlink(&outside_db, &db).unwrap();

        let error = import_asset(&project_root, &source, "public", None).unwrap_err();
        assert!(error.contains("符号链接"));
    }

    #[test]
    fn rejects_invalid_category_and_non_project_directory() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("input.txt");
        fs::write(&source, "hello").unwrap();
        let error = import_asset(temp.path(), &source, "other", None).unwrap_err();
        assert!(error.contains("资料类别"));
    }

    #[test]
    fn sanitizes_windows_unsafe_filename_characters() {
        assert_eq!(sanitize_filename("bad:name?.csv"), "badname.csv");
        assert_eq!(sanitize_filename(".."), "未命名文件");
    }
}
