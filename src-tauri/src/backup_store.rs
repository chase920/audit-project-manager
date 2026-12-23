use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const MAX_ENTRIES: usize = 100_000;
const MAX_TOTAL_BYTES: u64 = 50 * 1024 * 1024 * 1024;

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn id() -> String {
    format!(
        "backup-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub purpose: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub schema_version: u32,
    pub app_version: String,
    pub project_id: String,
    pub backup_id: String,
    pub created_at: String,
    pub project_schema_version: i64,
    pub entries: Vec<BackupEntry>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub backup_id: String,
    pub backup_path: String,
    pub manifest_sha256: String,
    pub file_count: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub project_id: String,
    pub destination_path: String,
    pub restored_files: usize,
    pub total_bytes: u64,
    pub source_schema_version: i64,
    pub resulting_schema_version: i64,
}

fn is_windows_lock_error(error: &str) -> bool {
    cfg!(windows)
        && (error.contains("os error 5")
            || error.contains("os error 32")
            || error.contains("Access is denied")
            || error.contains("being used by another process"))
}

fn retry_windows_lock<T>(mut operation: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    let mut last_error = String::new();
    for attempt in 0..10 {
        match operation() {
            Ok(value) => return Ok(value),
            Err(error) => {
                if !is_windows_lock_error(&error) || attempt == 9 {
                    return Err(error);
                }
                last_error = error;
                std::thread::sleep(Duration::from_millis(40 * (attempt + 1)));
            }
        }
    }
    Err(last_error)
}

fn sqlite_database_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(stripped) = text.strip_prefix(r"\\?\") {
            return stripped.to_owned();
        }
    }
    text.into_owned()
}

fn hash_file(path: &Path) -> Result<(u64, String), String> {
    let mut file = File::open(path).map_err(|e| format!("打开文件用于校验失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("读取文件用于校验失败：{e}"))?;
        if read == 0 {
            break;
        }
        total = total.checked_add(read as u64).ok_or("文件大小溢出。")?;
        hasher.update(&buffer[..read]);
    }
    Ok((total, format!("{:x}", hasher.finalize())))
}

fn safe_relative_path(value: &str) -> Result<PathBuf, String> {
    let normalized = value.replace('\\', "/");
    let path = Path::new(&normalized);
    if normalized.trim().is_empty()
        || path.is_absolute()
        || normalized.contains(':')
        || normalized.starts_with("//")
        || normalized.contains('\0')
        || normalized
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err("备份清单包含空路径或绝对路径。".into());
    }
    for component in path.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(format!("备份清单包含不安全路径：{value}"));
        }
    }
    Ok(path.to_path_buf())
}

fn is_excluded(relative: &Path) -> bool {
    let text = relative.to_string_lossy().replace('\\', "/");
    text == ".audit/project.db"
        || text == ".audit/project.db-wal"
        || text == ".audit/project.db-shm"
        || text.starts_with(".audit/index/")
        || text.starts_with(".audit/tmp/")
}

fn collect_project_files(
    root: &Path,
    current: &Path,
    output: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|e| format!("读取项目目录失败：{e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err(format!("项目包含符号链接，备份已拒绝：{}", path.display()));
        }
        let relative = path.strip_prefix(root).map_err(|e| e.to_string())?;
        if is_excluded(relative) {
            continue;
        }
        if metadata.is_dir() {
            collect_project_files(root, &path, output)?;
        } else if metadata.is_file() {
            output.push(relative.to_path_buf());
        } else {
            return Err(format!("项目包含不支持的特殊文件：{}", path.display()));
        }
    }
    Ok(())
}

fn write_file_synced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // Windows 上对只读句柄调用 FlushFileBuffers 会返回 os error 5，必须用写句柄落盘并同步。
    let mut file =
        File::create(path).map_err(|e| format!("创建备份文件失败 {}：{e}", path.display()))?;
    file.write_all(bytes)
        .map_err(|e| format!("写入备份文件失败 {}：{e}", path.display()))?;
    file.sync_all()
        .map_err(|e| format!("同步备份文件失败 {}：{e}", path.display()))?;
    Ok(())
}

fn copy_and_hash(source: &Path, target: &Path) -> Result<(u64, String), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建备份子目录失败：{e}"))?;
    }
    let input = File::open(source).map_err(|e| format!("打开源文件失败：{e}"))?;
    let mut output = File::create(target).map_err(|e| format!("创建备份文件失败：{e}"))?;
    let mut reader = std::io::BufReader::new(input);
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|e| format!("读取源文件失败：{e}"))?;
        if read == 0 {
            break;
        }
        output
            .write_all(&buffer[..read])
            .map_err(|e| format!("写入备份文件失败：{e}"))?;
        hasher.update(&buffer[..read]);
        total = total.checked_add(read as u64).ok_or("文件大小溢出。")?;
    }
    output
        .sync_all()
        .map_err(|e| format!("同步备份文件失败：{e}"))?;
    Ok((total, format!("{:x}", hasher.finalize())))
}

fn project_root(path: &str) -> Result<PathBuf, String> {
    let root = Path::new(path);
    let metadata = fs::symlink_metadata(root).map_err(|e| format!("读取项目目录失败：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    root.canonicalize().map_err(|e| e.to_string())
}

fn validate_destination(path: &Path) -> Result<(PathBuf, String), String> {
    let name = path
        .file_name()
        .ok_or("目标路径必须包含目录名。")?
        .to_string_lossy()
        .to_string();
    let parent = path.parent().ok_or("目标路径必须有父目录。")?;
    let parent_meta =
        fs::symlink_metadata(parent).map_err(|e| format!("目标父目录必须已存在：{e}"))?;
    if parent_meta.file_type().is_symlink() || !parent_meta.is_dir() {
        return Err("目标父目录必须是普通目录，不能是符号链接。".into());
    }
    let parent = parent.canonicalize().map_err(|e| e.to_string())?;
    let target = parent.join(&name);
    if target.exists() || fs::symlink_metadata(&target).is_ok() {
        return Err("目标目录已存在，拒绝覆盖。".into());
    }
    Ok((target, name))
}

pub fn backup_project(project_path: &str, destination_path: &str) -> Result<BackupResult, String> {
    retry_windows_lock(|| backup_project_once(project_path, destination_path))
}

fn backup_project_once(project_path: &str, destination_path: &str) -> Result<BackupResult, String> {
    crate::project_store::open_project(project_path)?;
    let root = project_root(project_path)?;
    let (destination, name) = validate_destination(Path::new(destination_path))?;
    if destination.starts_with(&root) {
        return Err("备份目录不能位于被备份项目内部。".into());
    }
    let parent = destination.parent().ok_or("备份目标缺少父目录。")?;
    let temp = parent.join(format!(".{name}.tmp-{}", id()));
    fs::create_dir(&temp).map_err(|e| format!("创建备份临时目录失败：{e}"))?;
    let result = (|| {
        let mut paths = Vec::new();
        collect_project_files(&root, &root, &mut paths)?;
        paths.sort();
        let expected_paths = paths.clone();
        if paths.len() + 1 > MAX_ENTRIES {
            return Err("项目文件数量超过备份上限。".into());
        }
        let database = root.join(".audit").join("project.db");
        let database_metadata =
            fs::symlink_metadata(&database).map_err(|e| format!("读取项目数据库失败：{e}"))?;
        if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
            return Err("项目数据库必须是普通文件，不能是符号链接。".into());
        }
        let target_database = temp.join(".audit").join("project.db");
        fs::create_dir_all(target_database.parent().unwrap()).map_err(|e| e.to_string())?;
        let source_db = Connection::open(&database).map_err(|e| e.to_string())?;
        source_db
            .busy_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?;
        let vacuum_target = sqlite_database_path(&target_database);
        source_db
            .execute("VACUUM INTO ?1", [vacuum_target.as_str()])
            .map_err(|e| format!("创建一致性 SQLite 快照失败：{e}"))?;
        drop(source_db);

        let mut entries = Vec::with_capacity(paths.len() + 1);
        let (db_size, db_hash) = hash_file(&target_database)?;
        if db_size > MAX_TOTAL_BYTES {
            return Err("项目数据库超过 50 GiB 备份上限。".into());
        }
        entries.push(BackupEntry {
            relative_path: ".audit/project.db".into(),
            size_bytes: db_size,
            sha256: db_hash,
            purpose: "project-database-snapshot".into(),
        });
        let mut total_bytes = db_size;
        for relative in paths {
            let source = root.join(&relative);
            let target = temp.join(&relative);
            let source_before = hash_file(&source)?;
            let (size, hash) = copy_and_hash(&source, &target)?;
            let source_after = hash_file(&source)?;
            if source_before != (size, hash.clone()) || source_after != source_before {
                return Err(format!(
                    "源文件在备份期间发生变化，已中止备份：{}",
                    relative.display()
                ));
            }
            total_bytes = total_bytes.checked_add(size).ok_or("备份总大小溢出。")?;
            if total_bytes > MAX_TOTAL_BYTES {
                return Err("项目总大小超过 50 GiB 备份上限。".into());
            }
            entries.push(BackupEntry {
                relative_path: relative.to_string_lossy().replace('\\', "/"),
                size_bytes: size,
                sha256: hash,
                purpose: "project-file".into(),
            });
        }
        let mut paths_after = Vec::new();
        collect_project_files(&root, &root, &mut paths_after)?;
        paths_after.sort();
        if paths_after != expected_paths {
            return Err("项目文件清单在备份期间发生变化，已中止备份。".into());
        }
        entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
        let source_connection = Connection::open(&database).map_err(|e| e.to_string())?;
        let project_id: String = source_connection
            .query_row("SELECT id FROM project LIMIT 1", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let schema_version: i64 = source_connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| e.to_string())?;
        drop(source_connection);
        let manifest = BackupManifest {
            schema_version: 1,
            app_version: env!("CARGO_PKG_VERSION").into(),
            project_id,
            backup_id: id(),
            created_at: now(),
            project_schema_version: schema_version,
            entries,
        };
        let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        let manifest_hash = format!("{:x}", Sha256::digest(&manifest_bytes));
        write_file_synced(&temp.join("manifest.json"), &manifest_bytes)?;
        write_file_synced(&temp.join("manifest.sha256"), manifest_hash.as_bytes())?;
        fs::rename(&temp, &destination).map_err(|e| format!("发布备份目录失败：{e}"))?;
        let connection = Connection::open(&database).map_err(|e| e.to_string())?;
        connection.execute("INSERT INTO backup_records (id,backup_path,manifest_sha256,created_at,status,manifest_json) VALUES (?1,?2,?3,?4,'completed',?5)",
            params![manifest.backup_id,destination.to_string_lossy(),manifest_hash,manifest.created_at,String::from_utf8_lossy(&manifest_bytes).to_string()])
            .map_err(|e| format!("备份已创建于 {}，但写入项目备份历史失败：{e}",destination.display()))?;
        drop(connection);
        Ok(BackupResult {
            backup_id: manifest.backup_id,
            backup_path: destination.to_string_lossy().to_string(),
            manifest_sha256: manifest_hash,
            file_count: manifest.entries.len(),
            total_bytes,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    result
}

fn resolve_backup_file(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current).map_err(|e| format!("备份文件缺失：{e}"))?;
        if metadata.file_type().is_symlink() {
            return Err(format!("备份路径包含符号链接：{}", current.display()));
        }
    }
    let canonical = current.canonicalize().map_err(|e| e.to_string())?;
    if !canonical.starts_with(root) {
        return Err("备份路径超出备份目录。".into());
    }
    if !canonical.is_file() {
        return Err("备份条目不是普通文件。".into());
    }
    Ok(canonical)
}

fn collect_all_backup_files(
    root: &Path,
    current: &Path,
    output: &mut Vec<PathBuf>,
) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("备份目录包含符号链接。".into());
        }
        if metadata.is_dir() {
            collect_all_backup_files(root, &path, output)?;
        } else if metadata.is_file() {
            output.push(
                path.strip_prefix(root)
                    .map_err(|e| e.to_string())?
                    .to_path_buf(),
            );
        } else {
            return Err("备份目录包含特殊文件。".into());
        }
    }
    Ok(())
}

fn load_and_verify_manifest(backup_path: &Path) -> Result<(BackupManifest, String, u64), String> {
    let root_meta =
        fs::symlink_metadata(backup_path).map_err(|e| format!("读取备份目录失败：{e}"))?;
    if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
        return Err("备份源必须是普通目录。".into());
    }
    let root = backup_path.canonicalize().map_err(|e| e.to_string())?;
    let manifest_path = root.join("manifest.json");
    let hash_path = root.join("manifest.sha256");
    for path in [&manifest_path, &hash_path] {
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err("备份 manifest 文件缺失或不是普通文件。".into());
        }
    }
    let manifest_meta = fs::metadata(&manifest_path).map_err(|e| e.to_string())?;
    if manifest_meta.len() > 16 * 1024 * 1024 {
        return Err("备份 manifest 超过 16 MiB 上限。".into());
    }
    let bytes = fs::read(&manifest_path).map_err(|e| e.to_string())?;
    let expected = fs::read_to_string(&hash_path).map_err(|e| e.to_string())?;
    let manifest_hash = format!("{:x}", Sha256::digest(&bytes));
    if expected.trim() != manifest_hash {
        return Err("备份 manifest SHA-256 校验失败。".into());
    }
    let manifest: BackupManifest =
        serde_json::from_slice(&bytes).map_err(|e| format!("备份 manifest 格式无效：{e}"))?;
    if manifest.schema_version != 1 {
        return Err("不支持的备份 manifest 版本。".into());
    }
    if manifest.project_schema_version > crate::project_store::current_schema_version() {
        return Err("备份数据库来自更新版本的应用，拒绝恢复。".into());
    }
    if manifest.entries.is_empty() || manifest.entries.len() > MAX_ENTRIES {
        return Err("备份文件条目数量无效。".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut total = 0u64;
    for entry in &manifest.entries {
        let relative = safe_relative_path(&entry.relative_path)?;
        let normalized_key = relative.to_string_lossy().replace('\\', "/");
        if !seen.insert(normalized_key) {
            return Err("备份清单存在重复路径。".into());
        }
        let path = resolve_backup_file(&root, &relative)?;
        let (size, hash) = hash_file(&path)?;
        if size != entry.size_bytes || hash != entry.sha256 {
            return Err(format!("备份文件完整性校验失败：{}", entry.relative_path));
        }
        total = total.checked_add(size).ok_or("备份总大小溢出。")?;
        if total > MAX_TOTAL_BYTES {
            return Err("备份总大小超过 50 GiB 上限。".into());
        }
    }
    if !seen.contains(".audit/project.db") {
        return Err("备份缺少项目数据库快照。".into());
    }
    let mut actual_files = Vec::new();
    collect_all_backup_files(&root, &root, &mut actual_files)?;
    let actual_files_set: std::collections::BTreeSet<String> = actual_files
        .into_iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .filter(|p| p != "manifest.json" && p != "manifest.sha256")
        .collect();
    if actual_files_set != seen {
        return Err("备份目录存在未登记的额外文件或清单缺失文件。".into());
    }
    Ok((manifest, manifest_hash, total))
}

pub fn verify_backup(backup_path: &str) -> Result<BackupResult, String> {
    let (manifest, hash, total) = load_and_verify_manifest(Path::new(backup_path))?;
    Ok(BackupResult {
        backup_id: manifest.backup_id,
        backup_path: Path::new(backup_path).to_string_lossy().to_string(),
        manifest_sha256: hash,
        file_count: manifest.entries.len(),
        total_bytes: total,
    })
}

pub fn restore_project(backup_path: &str, destination_path: &str) -> Result<RestoreReport, String> {
    retry_windows_lock(|| restore_project_once(backup_path, destination_path))
}

fn restore_project_once(
    backup_path: &str,
    destination_path: &str,
) -> Result<RestoreReport, String> {
    let (manifest, _manifest_hash, total) = load_and_verify_manifest(Path::new(backup_path))?;
    let backup_root = Path::new(backup_path)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let (destination, name) = validate_destination(Path::new(destination_path))?;
    if destination.starts_with(&backup_root) {
        return Err("恢复目标不能位于备份包内部。".into());
    }
    let parent = destination.parent().ok_or("恢复目标缺少父目录。")?;
    let temp = parent.join(format!(".{name}.restore-{}", id()));
    fs::create_dir(&temp).map_err(|e| format!("创建恢复临时目录失败：{e}"))?;
    let result = (|| {
        for entry in &manifest.entries {
            let relative = safe_relative_path(&entry.relative_path)?;
            let source = resolve_backup_file(&backup_root, &relative)?;
            let target = temp.join(&relative);
            let (size, hash) = copy_and_hash(&source, &target)?;
            if size != entry.size_bytes || hash != entry.sha256 {
                return Err(format!("恢复写入后校验失败：{}", entry.relative_path));
            }
        }
        let database = temp.join(".audit").join("project.db");
        let connection =
            Connection::open(&database).map_err(|e| format!("打开恢复数据库失败：{e}"))?;
        let restored_project_id: String = connection
            .query_row("SELECT id FROM project LIMIT 1", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if restored_project_id != manifest.project_id {
            return Err("备份 manifest 项目 ID 与数据库不一致。".into());
        }
        let integrity: String = connection
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if integrity != "ok" {
            return Err(format!("SQLite 完整性检查失败：{integrity}"));
        }
        let mut fk = connection
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| e.to_string())?;
        let violations = fk
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        if !violations.is_empty() {
            return Err("恢复数据库存在外键完整性错误。".into());
        }
        drop(fk);
        drop(connection);
        let project =
            crate::project_store::open_project(temp.to_str().ok_or("恢复路径不是有效 UTF-8。")?)?;
        let resulting_schema_version = crate::project_store::current_schema_version();
        fs::rename(&temp, &destination).map_err(|e| format!("发布恢复项目失败：{e}"))?;
        Ok(RestoreReport {
            project_id: project.id,
            destination_path: destination.to_string_lossy().to_string(),
            restored_files: manifest.entries.len(),
            total_bytes: total,
            source_schema_version: manifest.project_schema_version,
            resulting_schema_version,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "apm-backup-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }
    fn project() -> PathBuf {
        let p = temp("project");
        crate::project_store::initialize_project(
            p.to_str().unwrap(),
            "backup-project",
            "备份项目",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        fs::create_dir_all(p.join("01_资料")).unwrap();
        fs::write(p.join("01_资料/银行.txt"), "bank evidence").unwrap();
        p
    }
    #[test]
    fn backup_creates_manifest_and_hashes() {
        let p = project();
        let out = temp("out").join("backup-one");
        let r = backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        assert_eq!(r.file_count, 2);
        assert_eq!(r.manifest_sha256.len(), 64);
        assert!(out.join("manifest.json").is_file());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(out.parent().unwrap());
    }
    #[test]
    fn verify_backup_accepts_intact_package() {
        let p = project();
        let out = temp("verify").join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        assert!(verify_backup(out.to_str().unwrap()).is_ok());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(out.parent().unwrap());
    }
    #[test]
    fn restore_recreates_project_and_files() {
        let p = project();
        let root = temp("restore");
        let backup = root.join("backup");
        backup_project(p.to_str().unwrap(), backup.to_str().unwrap()).unwrap();
        let target = root.join("restored");
        let report = restore_project(backup.to_str().unwrap(), target.to_str().unwrap()).unwrap();
        assert_eq!(report.project_id, "backup-project");
        assert_eq!(
            fs::read_to_string(target.join("01_资料/银行.txt")).unwrap(),
            "bank evidence"
        );
        assert!(target.join(".audit/project.db").is_file());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn refuses_existing_backup_destination() {
        let p = project();
        let out = temp("existing");
        assert!(backup_project(p.to_str().unwrap(), out.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&out);
    }
    #[test]
    fn refuses_existing_restore_destination() {
        let p = project();
        let root = temp("restore-exists");
        let backup = root.join("backup");
        backup_project(p.to_str().unwrap(), backup.to_str().unwrap()).unwrap();
        let target = root.join("target");
        fs::create_dir(&target).unwrap();
        assert!(restore_project(backup.to_str().unwrap(), target.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn detects_tampered_backup_file() {
        let p = project();
        let root = temp("tamper");
        let backup = root.join("backup");
        backup_project(p.to_str().unwrap(), backup.to_str().unwrap()).unwrap();
        fs::write(backup.join("01_资料/银行.txt"), "tampered").unwrap();
        assert!(verify_backup(backup.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn detects_manifest_tampering() {
        let p = project();
        let root = temp("manifest");
        let backup = root.join("backup");
        backup_project(p.to_str().unwrap(), backup.to_str().unwrap()).unwrap();
        fs::write(backup.join("manifest.json"), "{}").unwrap();
        assert!(verify_backup(backup.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn rejects_unsafe_manifest_path() {
        let m = BackupManifest {
            schema_version: 1,
            app_version: "x".into(),
            project_id: "p".into(),
            backup_id: "b".into(),
            created_at: "now".into(),
            project_schema_version: 1,
            entries: vec![BackupEntry {
                relative_path: "../escape".into(),
                size_bytes: 0,
                sha256: "0".repeat(64),
                purpose: "x".into(),
            }],
        };
        assert!(safe_relative_path(&m.entries[0].relative_path).is_err());
    }
    #[test]
    fn rejects_absolute_manifest_path() {
        assert!(safe_relative_path("C:/outside.txt").is_err());
        assert!(safe_relative_path("/etc/passwd").is_err());
    }
    #[test]
    fn rejects_duplicate_manifest_entries() {
        let p = project();
        let root = temp("dup");
        let backup = root.join("backup");
        backup_project(p.to_str().unwrap(), backup.to_str().unwrap()).unwrap();
        let path = backup.join("manifest.json");
        let mut m: BackupManifest = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        m.entries.push(m.entries[0].clone());
        let bytes = serde_json::to_vec_pretty(&m).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        fs::write(&path, bytes).unwrap();
        fs::write(backup.join("manifest.sha256"), hash).unwrap();
        assert!(verify_backup(backup.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn refuses_project_with_symlink() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let p = project();
            let outside = p.with_extension("outside");
            fs::write(&outside, "secret").unwrap();
            symlink(&outside, p.join("external-link")).unwrap();
            let out = temp("symlink").join("backup");
            assert!(backup_project(p.to_str().unwrap(), out.to_str().unwrap()).is_err());
            fs::remove_file(p.join("external-link")).unwrap();
            fs::remove_file(outside).unwrap();
            crate::test_support::remove_dir_all_retry(&p);
            crate::test_support::remove_dir_all_retry(out.parent().unwrap());
        }
    }
    #[test]
    fn backup_rejects_destination_inside_project() {
        let p = project();
        assert!(backup_project(p.to_str().unwrap(), p.join("backup").to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn restore_rejects_future_schema() {
        let p = project();
        let root = temp("future");
        let backup = root.join("backup");
        backup_project(p.to_str().unwrap(), backup.to_str().unwrap()).unwrap();
        let path = backup.join("manifest.json");
        let mut m: BackupManifest = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        m.project_schema_version = crate::project_store::current_schema_version() + 1;
        let bytes = serde_json::to_vec_pretty(&m).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        fs::write(&path, bytes).unwrap();
        fs::write(backup.join("manifest.sha256"), hash).unwrap();
        assert!(verify_backup(backup.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rejects_windows_backslash_traversal() {
        assert!(safe_relative_path("..\\\\escape.txt").is_err());
    }
    #[test]
    fn rejects_unc_manifest_paths() {
        assert!(safe_relative_path("\\\\\\\\server\\\\share\\\\file").is_err());
    }
    #[test]
    fn rejects_empty_manifest_paths() {
        assert!(safe_relative_path(" ").is_err());
    }
    #[test]
    fn rejects_dot_components() {
        assert!(safe_relative_path("folder/./file.txt").is_err());
    }
    #[test]
    fn backup_records_success_in_source_project() {
        let p = project();
        let root = temp("record");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        let db = Connection::open(p.join(".audit/project.db")).unwrap();
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM backup_records WHERE status='completed'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
        drop(db);
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn rejects_unregistered_extra_backup_file() {
        let p = project();
        let root = temp("extra");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        fs::write(out.join("extra.txt"), "not in manifest").unwrap();
        assert!(verify_backup(out.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn rejects_missing_manifest_entry_file() {
        let p = project();
        let root = temp("missing");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        fs::remove_file(out.join("01_资料/银行.txt")).unwrap();
        assert!(verify_backup(out.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn restore_rejects_manifest_project_id_mismatch() {
        let p = project();
        let root = temp("project-id");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        let path = out.join("manifest.json");
        let mut m: BackupManifest = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        m.project_id = "wrong-project".into();
        let bytes = serde_json::to_vec_pretty(&m).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        fs::write(&path, bytes).unwrap();
        fs::write(out.join("manifest.sha256"), hash).unwrap();
        assert!(restore_project(
            out.to_str().unwrap(),
            root.join("restored").to_str().unwrap()
        )
        .is_err());
        assert!(!root.join("restored").exists());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn restore_rejects_target_inside_backup_package() {
        let p = project();
        let root = temp("inside");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        assert!(restore_project(
            out.to_str().unwrap(),
            out.join("restored").to_str().unwrap()
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn refuses_backup_from_uninitialized_folder() {
        let p = temp("not-project");
        let out = temp("not-project-out").join("backup");
        assert!(backup_project(p.to_str().unwrap(), out.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(out.parent().unwrap());
    }
    #[test]
    fn rejects_symlink_inside_backup_package() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let p = project();
            let root = temp("backup-link");
            let out = root.join("backup");
            backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
            let outside = root.join("outside");
            fs::write(&outside, "x").unwrap();
            symlink(&outside, out.join("link")).unwrap();
            assert!(verify_backup(out.to_str().unwrap()).is_err());
            fs::remove_file(out.join("link")).unwrap();
            crate::test_support::remove_dir_all_retry(&p);
            crate::test_support::remove_dir_all_retry(&root);
        }
    }

    #[test]
    fn rejects_manifest_version_mismatch() {
        let p = project();
        let root = temp("manifest-version");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        let path = out.join("manifest.json");
        let mut m: BackupManifest = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        m.schema_version = 99;
        let bytes = serde_json::to_vec_pretty(&m).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        fs::write(&path, bytes).unwrap();
        fs::write(out.join("manifest.sha256"), hash).unwrap();
        assert!(verify_backup(out.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn rejects_duplicate_paths_after_separator_normalization() {
        let p = project();
        let root = temp("dup-normalized");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        let path = out.join("manifest.json");
        let mut m: BackupManifest = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let mut duplicate = m.entries[0].clone();
        duplicate.relative_path = duplicate.relative_path.replace('/', "\\\\");
        m.entries.push(duplicate);
        let bytes = serde_json::to_vec_pretty(&m).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        fs::write(&path, bytes).unwrap();
        fs::write(out.join("manifest.sha256"), hash).unwrap();
        assert!(verify_backup(out.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn rejects_symlink_backup_root() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let p = project();
            let root = temp("root-link");
            let out = root.join("backup");
            backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
            let link = root.join("link");
            symlink(&out, &link).unwrap();
            assert!(verify_backup(link.to_str().unwrap()).is_err());
            fs::remove_file(link).unwrap();
            crate::test_support::remove_dir_all_retry(&p);
            crate::test_support::remove_dir_all_retry(&root);
        }
    }
    #[test]
    fn rejects_restore_parent_symlink() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let root = temp("parent-link");
            let outside = temp("outside-parent");
            let link = root.join("link");
            symlink(&outside, &link).unwrap();
            assert!(validate_destination(&link.join("restored")).is_err());
            fs::remove_file(link).unwrap();
            crate::test_support::remove_dir_all_retry(&root);
            crate::test_support::remove_dir_all_retry(&outside);
        }
    }
    #[test]
    fn rejects_path_with_empty_segment() {
        assert!(safe_relative_path("folder//file.txt").is_err());
    }
    #[test]
    fn rejects_windows_drive_relative_path() {
        assert!(safe_relative_path("D:relative\\\\file.txt").is_err());
    }
    #[test]
    fn backup_contains_project_database_snapshot() {
        let p = project();
        let root = temp("db-snapshot");
        let out = root.join("backup");
        backup_project(p.to_str().unwrap(), out.to_str().unwrap()).unwrap();
        let m: BackupManifest =
            serde_json::from_slice(&fs::read(out.join("manifest.json")).unwrap()).unwrap();
        let db = m
            .entries
            .iter()
            .find(|e| e.relative_path == ".audit/project.db")
            .unwrap();
        assert_eq!(db.sha256.len(), 64);
        assert!(db.size_bytes > 0);
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn refuses_destination_parent_that_is_missing() {
        let p = project();
        let root = temp("missing-parent");
        let target = root.join("not-created").join("backup");
        assert!(backup_project(p.to_str().unwrap(), target.to_str().unwrap()).is_err());
        crate::test_support::remove_dir_all_retry(&p);
        crate::test_support::remove_dir_all_retry(&root);
    }
}
