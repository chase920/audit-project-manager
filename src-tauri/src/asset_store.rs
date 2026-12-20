use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_IMPORT_BYTES: u64 = 512 * 1024 * 1024;
static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetImportResult {
    pub status: String,
    pub asset_id: Option<String>,
    pub original_name: String,
    pub relative_path: Option<String>,
    pub size_bytes: u64,
    pub sha256: String,
    pub media_type: String,
    pub category: String,
    pub duplicate_asset_id: Option<String>,
}

fn project_root(path: &str) -> Result<PathBuf, String> {
    let root = Path::new(path);
    let metadata = fs::symlink_metadata(root).map_err(|e| format!("无法读取项目目录：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let root = root
        .canonicalize()
        .map_err(|e| format!("无法解析项目目录：{e}"))?;
    let audit = root.join(".audit");
    let audit_meta = fs::symlink_metadata(&audit).map_err(|e| format!("项目尚未初始化：{e}"))?;
    if audit_meta.file_type().is_symlink() || !audit_meta.is_dir() {
        return Err("项目元数据目录无效。".into());
    }
    let database = audit.join("project.db");
    let database_meta =
        fs::symlink_metadata(&database).map_err(|e| format!("项目数据库不存在：{e}"))?;
    if database_meta.file_type().is_symlink() || !database_meta.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    Ok(root)
}

fn category(value: &str) -> Result<&'static str, String> {
    match value.trim() {
        "公共" | "公共资料" => Ok("公共资料"),
        "专门" | "专门资料" => Ok("专门资料"),
        "未分类" | "" => Ok("未分类"),
        _ => Err("资料分类仅支持：公共资料、专门资料、未分类。".into()),
    }
}

fn detect_media_type(path: &Path, prefix: &[u8]) -> Result<&'static str, String> {
    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let media = match extension.as_str() {
        "pdf" if prefix.starts_with(b"%PDF-") => "application/pdf",
        "png" if prefix.starts_with(b"\x89PNG\r\n\x1a\n") => "image/png",
        "jpg" | "jpeg" if prefix.starts_with(&[0xff, 0xd8, 0xff]) => "image/jpeg",
        "gif" if prefix.starts_with(b"GIF87a") || prefix.starts_with(b"GIF89a") => "image/gif",
        "docx" | "xlsx" | "pptx" | "zip" if prefix.starts_with(b"PK\x03\x04") => {
            match extension.as_str() {
                "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                "pptx" => {
                    "application/vnd.openxmlformats-officedocument.presentationml.presentation"
                }
                _ => "application/zip",
            }
        }
        "txt" | "csv" | "sql" | "md" | "json" => {
            if prefix.contains(&0) || std::str::from_utf8(prefix).is_err() {
                return Err("文本文件内容不是有效 UTF-8，或包含二进制空字节。".into());
            }
            match extension.as_str() {
                "csv" => "text/csv",
                "sql" => "text/x-sql",
                "md" => "text/markdown",
                "json" => "application/json",
                _ => "text/plain",
            }
        }
        _ => return Err("暂不支持该文件类型，或文件内容签名与扩展名不匹配。".into()),
    };
    Ok(media)
}

fn hash_and_stage(source: &Path, staging: &Path, expected_size: u64) -> Result<String, String> {
    let mut input = File::open(source).map_err(|e| format!("无法读取源文件：{e}"))?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging)
        .map_err(|e| format!("无法创建导入暂存文件：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut copied = 0_u64;
    loop {
        let count = input
            .read(&mut buffer)
            .map_err(|e| format!("读取源文件失败：{e}"))?;
        if count == 0 {
            break;
        }
        copied = copied.checked_add(count as u64).ok_or("文件大小溢出。")?;
        if copied > MAX_IMPORT_BYTES || copied > expected_size {
            return Err("源文件大小发生变化或超过 512 MiB 导入上限。".into());
        }
        hasher.update(&buffer[..count]);
        output
            .write_all(&buffer[..count])
            .map_err(|e| format!("写入暂存文件失败：{e}"))?;
    }
    if copied != expected_size {
        return Err("源文件在导入期间发生变化，已取消导入。".into());
    }
    output
        .sync_all()
        .map_err(|e| format!("刷新暂存文件失败：{e}"))?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetRecord {
    pub id: String,
    pub original_name: String,
    pub relative_path: String,
    pub media_type: Option<String>,
    pub size_bytes: u64,
    pub sha256: String,
    pub category: String,
    pub imported_at: String,
    pub version_count: u32,
}

pub fn list_assets(project_path: &str) -> Result<Vec<AssetRecord>, String> {
    let root = project_root(project_path)?;
    let database = root.join(".audit").join("project.db");
    let connection = Connection::open(database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let mut statement = connection
        .prepare(
            "SELECT a.id, a.original_name, a.relative_path, a.media_type, a.size_bytes,
                a.sha256, a.category, a.imported_at, COUNT(v.id)
         FROM assets a LEFT JOIN asset_versions v ON v.asset_id = a.id
         WHERE a.deleted_at IS NULL
         GROUP BY a.id
         ORDER BY a.imported_at DESC, a.id DESC",
        )
        .map_err(|e| format!("准备资料列表查询失败：{e}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(AssetRecord {
                id: row.get(0)?,
                original_name: row.get(1)?,
                relative_path: row.get(2)?,
                media_type: row.get(3)?,
                size_bytes: row.get::<_, i64>(4)?.max(0) as u64,
                sha256: row.get(5)?,
                category: row.get(6)?,
                imported_at: row.get(7)?,
                version_count: row.get::<_, i64>(8)?.max(0) as u32,
            })
        })
        .map_err(|e| format!("查询资料列表失败：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取资料列表失败：{e}"))
}

pub fn import_asset(
    project_path: &str,
    source_path: &str,
    requested_category: &str,
) -> Result<AssetImportResult, String> {
    let root = project_root(project_path)?;
    let source = Path::new(source_path);
    let metadata = fs::symlink_metadata(source).map_err(|e| format!("无法读取待导入文件：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("仅允许导入普通文件，不允许符号链接或目录。".into());
    }
    let size = metadata.len();
    if size == 0 || size > MAX_IMPORT_BYTES {
        return Err("文件不能为空，且单文件不得超过 512 MiB。".into());
    }
    let name = source
        .file_name()
        .and_then(|v| v.to_str())
        .filter(|v| !v.trim().is_empty())
        .ok_or("无法识别源文件名。")?
        .to_string();
    let mut prefix = [0_u8; 8192];
    let mut probe = File::open(source).map_err(|e| format!("无法读取源文件：{e}"))?;
    let prefix_len = probe
        .read(&mut prefix)
        .map_err(|e| format!("读取文件签名失败：{e}"))?;
    let media_type = detect_media_type(source, &prefix[..prefix_len])?.to_string();
    let category = category(requested_category)?.to_string();

    let database = root.join(".audit").join("project.db");
    let mut connection =
        Connection::open(&database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("启动资料导入事务失败：{e}"))?;

    let assets_dir = root.join(".audit").join("assets");
    match fs::symlink_metadata(&assets_dir) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            return Err("资料存储目录无效。".into())
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&assets_dir).map_err(|e| format!("创建资料存储目录失败：{e}"))?;
        }
        Err(error) => return Err(format!("检查资料存储目录失败：{error}")),
    }

    let temp_id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let staging = assets_dir.join(format!(".import-{}-{temp_id}.tmp", std::process::id()));
    let hash = match hash_and_stage(source, &staging, size) {
        Ok(value) => value,
        Err(error) => {
            let _ = fs::remove_file(&staging);
            return Err(error);
        }
    };

    let duplicate: Option<(String, String)> = transaction
        .query_row(
            "SELECT id, original_name FROM assets WHERE sha256 = ?1 AND deleted_at IS NULL LIMIT 1",
            [&hash],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("检查重复资料失败：{e}"))?;
    if let Some((existing_id, _)) = duplicate {
        let _ = fs::remove_file(&staging);
        transaction
            .commit()
            .map_err(|e| format!("结束重复检测事务失败：{e}"))?;
        return Ok(AssetImportResult {
            status: "duplicate".into(),
            asset_id: None,
            original_name: name,
            relative_path: None,
            size_bytes: size,
            sha256: hash,
            media_type,
            category,
            duplicate_asset_id: Some(existing_id),
        });
    }

    let relative_path = format!(".audit/assets/{hash}");
    let destination = root.join(&relative_path);
    if destination.exists() {
        let _ = fs::remove_file(&staging);
        return Err("内容地址目标已存在但数据库无对应记录，拒绝覆盖并需进行完整性检查。".into());
    }
    if let Err(error) = fs::rename(&staging, &destination) {
        let _ = fs::remove_file(&staging);
        return Err(format!("发布原始资料失败：{error}"));
    }

    let timestamp = now();
    let id = format!(
        "asset-{}-{}",
        &hash[..16],
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
    );
    if let Err(error) = transaction.execute(
        "INSERT INTO assets (id, relative_path, original_name, media_type, size_bytes, sha256, category, imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, relative_path, name, media_type, size as i64, hash, category, timestamp],
    ) {
        let _ = fs::remove_file(&destination);
        return Err(format!("保存资料元数据失败，原始文件已回滚：{error}"));
    }
    let version_id = format!("{id}-v1");
    if let Err(error) = transaction.execute(
        "INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at)
         VALUES (?1, ?2, 1, ?3, ?4, ?5, '初始导入', ?6)",
        params![version_id, id, relative_path, size as i64, hash, timestamp],
    ) {
        let _ = fs::remove_file(&destination);
        return Err(format!("保存资料初始版本失败，原始文件已回滚：{error}"));
    }
    transaction.commit().map_err(|e| {
        let _ = fs::remove_file(&destination);
        format!("提交资料导入事务失败，原始文件已回滚：{e}")
    })?;

    Ok(AssetImportResult {
        status: "imported".into(),
        asset_id: Some(id),
        original_name: name,
        relative_path: Some(relative_path),
        size_bytes: size,
        sha256: hash,
        media_type,
        category,
        duplicate_asset_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);

    fn fixture() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "apm-asset-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join(".audit")).unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch("CREATE TABLE assets (id TEXT PRIMARY KEY, relative_path TEXT UNIQUE, original_name TEXT, media_type TEXT, size_bytes INTEGER, sha256 TEXT, category TEXT, metadata_json TEXT NOT NULL DEFAULT '{}', imported_at TEXT, deleted_at TEXT); CREATE TABLE asset_versions (id TEXT PRIMARY KEY, asset_id TEXT NOT NULL, version_no INTEGER NOT NULL, relative_path TEXT UNIQUE, size_bytes INTEGER, sha256 TEXT, note TEXT, created_at TEXT, UNIQUE(asset_id, version_no));").unwrap();
        drop(db);
        let source = root.with_extension("csv");
        fs::write(&source, b"evidence,amount\nA,100\n").unwrap();
        (root, source)
    }

    #[test]
    fn imports_text_file_and_preserves_original_bytes() {
        let (root, source) = fixture();
        let result =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        assert_eq!(result.status, "imported");
        assert_eq!(result.media_type, "text/csv");
        assert_eq!(
            fs::read(root.join(result.relative_path.unwrap())).unwrap(),
            fs::read(&source).unwrap()
        );
        fs::remove_file(source).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn duplicate_content_is_reported_without_second_copy() {
        let (root, source) = fixture();
        let first = import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let second =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "专门").unwrap();
        assert_eq!(first.status, "imported");
        assert_eq!(second.status, "duplicate");
        assert_eq!(second.duplicate_asset_id, first.asset_id);
        fs::remove_file(source).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lists_imported_assets_with_initial_version_count() {
        let (root, source) = fixture();
        import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let assets = list_assets(root.to_str().unwrap()).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(
            assets[0].original_name,
            source.file_name().unwrap().to_string_lossy()
        );
        assert_eq!(assets[0].version_count, 1);
        assert_eq!(assets[0].category, "公共资料");
        fs::remove_file(source).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_asset_catalog_returns_empty_list() {
        let (root, source) = fixture();
        let assets = list_assets(root.to_str().unwrap()).unwrap();
        assert!(assets.is_empty());
        fs::remove_file(source).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_extension_signature_mismatch() {
        let (root, source) = fixture();
        let fake = root.with_extension("pdf");
        fs::write(&fake, b"not a pdf").unwrap();
        assert!(import_asset(root.to_str().unwrap(), fake.to_str().unwrap(), "公共").is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(fake).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_unsupported_extension_and_invalid_category() {
        let (root, source) = fixture();
        let unsupported = root.with_extension("exe");
        fs::write(&unsupported, b"MZ").unwrap();
        assert!(import_asset(
            root.to_str().unwrap(),
            unsupported.to_str().unwrap(),
            "公共"
        )
        .is_err());
        assert!(import_asset(
            root.to_str().unwrap(),
            source.to_str().unwrap(),
            "../escape"
        )
        .is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(unsupported).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_files() {
        let (root, source) = fixture();
        let empty = root.with_extension("txt");
        fs::write(&empty, b"").unwrap();
        assert!(import_asset(root.to_str().unwrap(), empty.to_str().unwrap(), "未分类").is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(empty).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_source_symlinks() {
        use std::os::unix::fs::symlink;
        let (root, source) = fixture();
        let link = root.with_extension("link");
        symlink(&source, &link).unwrap();
        assert!(import_asset(root.to_str().unwrap(), link.to_str().unwrap(), "公共").is_err());
        fs::remove_file(link).unwrap();
        fs::remove_file(source).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_uninitialized_project_directory() {
        let root = std::env::temp_dir().join(format!(
            "apm-no-project-{}",
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        let source = root.with_extension("txt");
        fs::write(&source, b"hello").unwrap();
        assert!(import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").is_err());
        fs::remove_file(source).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_invalid_utf8_text_payload() {
        let (root, source) = fixture();
        let invalid = root.with_extension("txt");
        fs::write(&invalid, [0xff, 0xfe, 0xfd]).unwrap();
        assert!(import_asset(root.to_str().unwrap(), invalid.to_str().unwrap(), "公共").is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(invalid).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}
