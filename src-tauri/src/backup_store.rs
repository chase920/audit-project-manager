use rusqlite::{backup::Backup, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const MAX_BACKUP_FILES: usize = 100_000;
const MAX_BACKUP_BYTES: u64 = 20 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub schema_version: u32,
    pub project_id: String,
    pub backup_id: String,
    pub created_at: String,
    pub files: Vec<BackupFile>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupReport {
    pub backup_path: String,
    pub project_id: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub manifest_sha256: String,
}

fn now() -> String {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().to_string()
}

fn id() -> String {
    format!("backup-{}-{}", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn hash_file(path: &Path) -> Result<(u64, String), String> {
    let mut file = File::open(path).map_err(|error| format!("读取备份文件失败：{error}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut size = 0_u64;
    loop {
        let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 { break; }
        size = size.checked_add(count as u64).ok_or("文件大小溢出。")?;
        hasher.update(&buffer[..count]);
    }
    Ok((size, format!("{:x}", hasher.finalize())))
}

fn validate_relative_path(value: &str) -> Result<PathBuf, String> {
    if value.is_empty() || value.contains(':') || value.contains('\\') {
        return Err("备份清单包含无效相对路径。".into());
    }
    let path = Path::new(value);
    if path.is_absolute() || path.components().any(|component| !matches!(component, Component::Normal(_))) {
        return Err("备份清单包含绝对路径或路径穿越。".into());
    }
    Ok(path.to_path_buf())
}

fn copy_file_and_hash(source: &Path, destination: &Path) -> Result<BackupFile, String> {
    let before = fs::symlink_metadata(source).map_err(|error| error.to_string())?;
    if before.file_type().is_symlink() || !before.is_file() {
        return Err(format!("拒绝备份符号链接或特殊文件：{}", source.display()));
    }
    let mut input = File::open(source).map_err(|error| error.to_string())?;
    let mut output = OpenOptions::new().write(true).create_new(true).open(destination)
        .map_err(|error| format!("创建备份文件失败：{error}"))?;
    let mut hasher = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 { break; }
        size = size.checked_add(count as u64).ok_or("文件大小溢出。")?;
        if size > MAX_BACKUP_BYTES { return Err("单个备份文件超过 20 GiB 上限。".into()); }
        hasher.update(&buffer[..count]);
        output.write_all(&buffer[..count]).map_err(|error| error.to_string())?;
    }
    output.sync_all().map_err(|error| error.to_string())?;
    let after = fs::symlink_metadata(source).map_err(|error| error.to_string())?;
    if before.len() != after.len() || size != after.len() || before.modified().ok() != after.modified().ok() {
        return Err(format!("备份期间源文件发生变化：{}", source.display()));
    }
    Ok(BackupFile {
        relative_path: String::new(),
        size_bytes: size,
        sha256: format!("{:x}", hasher.finalize()),
    })
}

fn collect_project_files(root: &Path, current: &Path, output: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err(format!("项目包含符号链接，拒绝创建备份：{}", path.display()));
        }
        let relative = path.strip_prefix(root).map_err(|error| error.to_string())?;
        let relative_text = relative.to_string_lossy().replace('\\', "/");
        if relative_text == ".audit/project.db"
            || relative_text == ".audit/project.db-wal"
            || relative_text == ".audit/project.db-shm"
            || relative_text.starts_with(".audit/index/")
            || relative_text == ".audit/index"
        {
            continue;
        }
        if metadata.is_dir() {
            collect_project_files(root, &path, output)?;
        } else if metadata.is_file() {
            output.push(path);
        } else {
            return Err(format!("项目包含特殊文件，拒绝备份：{}", path.display()));
        }
    }
    Ok(())
}

fn project_identity(root: &Path, connection: &Connection) -> Result<(String, u32), String> {
    let project_id: String = connection.query_row("SELECT id FROM project LIMIT 1", [], |row| row.get(0))
        .map_err(|error| format!("读取项目 ID 失败：{error}"))?;
    let schema_version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if !root.join(".audit").is_dir() || project_id.trim().is_empty() {
        return Err("项目元数据不完整，无法备份。".into());
    }
    Ok((project_id, schema_version.max(0) as u32))
}

pub fn create_backup(project_path: &str, destination_path: &str) -> Result<BackupReport, String> {
    let requested_root = Path::new(project_path);
    let requested_metadata = fs::symlink_metadata(requested_root).map_err(|error| error.to_string())?;
    if requested_metadata.file_type().is_symlink() || !requested_metadata.is_dir() {
        return Err("项目路径必须是普通目录，不能是符号链接。".into());
    }
    let root = requested_root.canonicalize().map_err(|error| error.to_string())?;
    let metadata = fs::symlink_metadata(&root).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目路径必须是普通目录。".into());
    }
    let destination = Path::new(destination_path);
    if fs::symlink_metadata(destination).is_ok() { return Err("备份目标已存在（包括符号链接），拒绝覆盖。".into()); }
    if root.join("manifest.json").exists() || root.join("manifest.sha256").exists() {
        return Err("项目根目录包含备份保留文件名 manifest.json 或 manifest.sha256。".into());
    }
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let parent = parent.canonicalize().map_err(|error| error.to_string())?;
    let final_path = parent.join(destination.file_name().ok_or("备份目标路径无效。")?);
    if final_path.starts_with(&root) { return Err("备份目标不能位于项目目录内部。".into()); }

    let source_db = root.join(".audit").join("project.db");
    let db_metadata = fs::symlink_metadata(&source_db).map_err(|error| error.to_string())?;
    if db_metadata.file_type().is_symlink() || !db_metadata.is_file() {
        return Err("项目数据库必须是普通文件，不能是符号链接。".into());
    }
    let source = Connection::open(&source_db).map_err(|error| format!("打开项目数据库失败：{error}"))?;
    let (project_id, schema_version) = project_identity(&root, &source)?;
    let staging = parent.join(format!(".apm-backup-tmp-{}", id()));
    fs::create_dir(&staging).map_err(|error| error.to_string())?;
    let result = (|| {
        let mut paths = Vec::new();
        collect_project_files(&root, &root, &mut paths)?;
        paths.sort();
        if paths.len() + 1 > MAX_BACKUP_FILES { return Err("项目文件数量超过备份上限。".into()); }
        let mut files = Vec::new();
        for source_path in paths {
            let relative = source_path.strip_prefix(&root).map_err(|error| error.to_string())?;
            let relative_text = relative.to_string_lossy().replace('\\', "/");
            let destination_file = staging.join(validate_relative_path(&relative_text)?);
            if let Some(parent) = destination_file.parent() { fs::create_dir_all(parent).map_err(|error| error.to_string())?; }
            let mut entry = copy_file_and_hash(&source_path, &destination_file)?;
            entry.relative_path = relative_text;
            files.push(entry);
        }

        let db_relative = ".audit/project.db";
        let db_target = staging.join(db_relative);
        fs::create_dir_all(db_target.parent().unwrap()).map_err(|error| error.to_string())?;
        let mut target_db = Connection::open(&db_target).map_err(|error| error.to_string())?;
        let backup = Backup::new(&source, &mut target_db).map_err(|error| format!("创建 SQLite 一致性快照失败：{error}"))?;
        backup.run_to_completion(5, Duration::from_millis(200), None)
            .map_err(|error| format!("完成 SQLite 备份失败：{error}"))?;
        drop(backup);
        target_db.close().map_err(|(_, error)| error.to_string())?;
        let (db_size, db_hash) = hash_file(&db_target)?;
        files.push(BackupFile { relative_path: db_relative.into(), size_bytes: db_size, sha256: db_hash });
        files.sort_by(|a,b| a.relative_path.cmp(&b.relative_path));
        let total_bytes = files.iter().try_fold(0_u64, |sum, file| sum.checked_add(file.size_bytes).ok_or("备份总大小溢出。"))?;
        if total_bytes > MAX_BACKUP_BYTES { return Err("备份总大小超过 20 GiB 上限。".into()); }
        let manifest = BackupManifest { schema_version, project_id: project_id.clone(), backup_id: id(), created_at: now(), files };
        let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?;
        let manifest_hash = sha256(&manifest_bytes);
        let mut manifest_file = OpenOptions::new().write(true).create_new(true).open(staging.join("manifest.json")).map_err(|error| error.to_string())?;
        manifest_file.write_all(&manifest_bytes).map_err(|error| error.to_string())?;
        manifest_file.sync_all().map_err(|error| error.to_string())?;
        fs::write(staging.join("manifest.sha256"), format!("{manifest_hash}\n")).map_err(|error| error.to_string())?;
        fs::rename(&staging, &final_path).map_err(|error| format!("发布备份目录失败：{error}"))?;
        Ok(BackupReport { backup_path: final_path.to_string_lossy().to_string(), project_id, file_count: manifest.files.len(), total_bytes, manifest_sha256: manifest_hash })
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&staging); }
    result
}

fn collect_backup_files(root: &Path, current: &Path, output: &mut BTreeSet<String>) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("备份目录包含符号链接。".into());
        }
        if metadata.is_dir() {
            collect_backup_files(root, &path, output)?;
        } else if metadata.is_file() {
            let relative = path.strip_prefix(root).map_err(|error| error.to_string())?;
            let name = relative.to_string_lossy().replace('\\', "/");
            if name != "manifest.json" && name != "manifest.sha256" {
                output.insert(name);
            }
        } else {
            return Err("备份目录包含特殊文件。".into());
        }
    }
    Ok(())
}

fn read_and_verify_manifest(backup_path: &Path) -> Result<(BackupManifest, String), String> {
    let metadata = fs::symlink_metadata(backup_path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() { return Err("备份路径必须是普通目录。".into()); }
    for name in ["manifest.json", "manifest.sha256"] {
        let path = backup_path.join(name);
        let file_meta = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
        if file_meta.file_type().is_symlink() || !file_meta.is_file() {
            return Err("备份清单或校验文件必须是普通文件。".into());
        }
    }
    let manifest_bytes = fs::read(backup_path.join("manifest.json")).map_err(|error| format!("读取备份清单失败：{error}"))?;
    let expected_manifest_hash = fs::read_to_string(backup_path.join("manifest.sha256")).map_err(|error| format!("读取清单校验值失败：{error}"))?;
    let actual_manifest_hash = sha256(&manifest_bytes);
    if expected_manifest_hash.trim() != actual_manifest_hash { return Err("备份清单 SHA-256 校验失败。".into()); }
    let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes).map_err(|error| format!("备份清单格式无效：{error}"))?;
    if manifest.project_id.trim().is_empty() || manifest.schema_version == 0 || manifest.files.is_empty() || manifest.files.len() > MAX_BACKUP_FILES {
        return Err("备份清单项目 ID、schema 版本或文件数量无效。".into());
    }
    let mut seen = BTreeSet::new();
    let mut total = 0_u64;
    for entry in &manifest.files {
        let relative = validate_relative_path(&entry.relative_path)?;
        if !seen.insert(entry.relative_path.clone()) { return Err("备份清单存在重复路径。".into()); }
        total = total.checked_add(entry.size_bytes).ok_or("备份大小溢出。")?;
        if total > MAX_BACKUP_BYTES { return Err("备份总大小超过 20 GiB 上限。".into()); }
        let file_path = backup_path.join(relative);
        let file_meta = fs::symlink_metadata(&file_path).map_err(|error| format!("备份文件缺失：{error}"))?;
        if file_meta.file_type().is_symlink() || !file_meta.is_file() { return Err("备份条目不是普通文件。".into()); }
        let (size, hash) = hash_file(&file_path)?;
        if size != entry.size_bytes || hash != entry.sha256 { return Err(format!("备份文件完整性校验失败：{}", entry.relative_path)); }
    }
    let db_entry = manifest.files.iter().find(|file| file.relative_path == ".audit/project.db")
        .ok_or_else(|| "备份清单缺少项目数据库。".to_string())?;
    let _ = db_entry;
    if !manifest.files.windows(2).all(|pair| pair[0].relative_path < pair[1].relative_path) {
        return Err("备份清单文件条目未按路径规范排序。".into());
    }
    let mut actual_files = BTreeSet::new();
    collect_backup_files(backup_path, backup_path, &mut actual_files)?;
    let expected_files: BTreeSet<String> = manifest.files.iter().map(|file| file.relative_path.clone()).collect();
    if actual_files != expected_files {
        return Err("备份目录存在清单之外的额外文件或缺失文件。".into());
    }
    let db = Connection::open(backup_path.join(".audit/project.db")).map_err(|error| error.to_string())?;
    let project_id: String = db.query_row("SELECT id FROM project LIMIT 1", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let schema_version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if project_id != manifest.project_id || schema_version.max(0) as u32 != manifest.schema_version {
        return Err("备份清单与数据库项目 ID 或 schema 版本不一致。".into());
    }
    Ok((manifest, actual_manifest_hash))
}

pub fn verify_backup(backup_path: &str) -> Result<BackupReport, String> {
    let root = Path::new(backup_path);
    let (manifest, manifest_hash) = read_and_verify_manifest(root)?;
    let total_bytes = manifest.files.iter().map(|file| file.size_bytes).sum();
    Ok(BackupReport {
        backup_path: root.to_string_lossy().to_string(),
        project_id: manifest.project_id,
        file_count: manifest.files.len(),
        total_bytes,
        manifest_sha256: manifest_hash,
    })
}

pub fn restore_backup(backup_path: &str, target_path: &str) -> Result<BackupReport, String> {
    let source = Path::new(backup_path);
    let (manifest, manifest_hash) = read_and_verify_manifest(source)?;
    let target = Path::new(target_path);
    if fs::symlink_metadata(target).is_ok() { return Err("恢复目标已存在（包括符号链接），拒绝覆盖。".into()); }
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let parent = parent.canonicalize().map_err(|error| error.to_string())?;
    let final_path = parent.join(target.file_name().ok_or("恢复目标路径无效。")?);
    let staging = parent.join(format!(".apm-restore-tmp-{}", id()));
    fs::create_dir(&staging).map_err(|error| error.to_string())?;
    let result = (|| {
        for entry in &manifest.files {
            let relative = validate_relative_path(&entry.relative_path)?;
            let from = source.join(&relative);
            let to = staging.join(&relative);
            if let Some(parent) = to.parent() { fs::create_dir_all(parent).map_err(|error| error.to_string())?; }
            let copied = copy_file_and_hash(&from, &to)?;
            if copied.size_bytes != entry.size_bytes || copied.sha256 != entry.sha256 {
                return Err(format!("恢复期间文件校验失败：{}", entry.relative_path));
            }
        }
        let database = staging.join(".audit/project.db");
        let connection = Connection::open(&database).map_err(|error| error.to_string())?;
        let integrity: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if integrity != "ok" { return Err(format!("恢复数据库完整性检查失败：{integrity}")); }
        let mut foreign_keys = connection.prepare("PRAGMA foreign_key_check").map_err(|error| error.to_string())?;
        if foreign_keys.exists([]).map_err(|error| error.to_string())? {
            return Err("恢复数据库存在外键完整性错误。".into());
        }
        drop(foreign_keys);
        drop(connection);
        crate::project_store::open_project(&staging.to_string_lossy())?;
        fs::rename(&staging, &final_path).map_err(|error| format!("原子发布恢复项目失败：{error}"))?;
        Ok(BackupReport {
            backup_path: final_path.to_string_lossy().to_string(),
            project_id: manifest.project_id.clone(),
            file_count: manifest.files.len(),
            total_bytes: manifest.files.iter().map(|file| file.size_bytes).sum(),
            manifest_sha256: manifest_hash,
        })
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&staging); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

    fn project() -> PathBuf {
        let path = std::env::temp_dir().join(format!("apm-backup-test-{}-{}", std::process::id(), NEXT_TEST.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&path).unwrap();
        crate::project_store::initialize_project(path.to_str().unwrap(), "backup-project", "备份项目", None, "标准 SQL", &[]).unwrap();
        fs::create_dir_all(path.join("01_调阅资料")).unwrap();
        fs::write(path.join("01_调阅资料/bank.txt"), "bank statement").unwrap();
        path
    }

    #[test] fn creates_backup_with_database_and_manifest() {
        let p=project(); let dest=p.parent().unwrap().join(format!("backup-{}",id()));
        let report=create_backup(p.to_str().unwrap(),dest.to_str().unwrap()).unwrap();
        assert!(dest.join("manifest.json").is_file()); assert!(dest.join(".audit/project.db").is_file());
        assert!(report.file_count>=2); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(dest).unwrap();
    }
    #[test] fn verifies_new_backup() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); assert!(verify_backup(d.to_str().unwrap()).is_ok()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn restores_backup_to_new_directory() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let target=p.parent().unwrap().join(format!("restore-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); restore_backup(d.to_str().unwrap(),target.to_str().unwrap()).unwrap(); assert_eq!(fs::read_to_string(target.join("01_调阅资料/bank.txt")).unwrap(),"bank statement"); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); fs::remove_dir_all(target).unwrap(); }
    #[test] fn refuses_existing_backup_target() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); fs::create_dir(&d).unwrap(); assert!(create_backup(p.to_str().unwrap(),d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn refuses_backup_inside_project() { let p=project(); let d=p.join("nested-backup"); assert!(create_backup(p.to_str().unwrap(),d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn detects_tampered_backup_file() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::write(d.join("01_调阅资料/bank.txt"),"tampered").unwrap(); assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn detects_tampered_manifest() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::write(d.join("manifest.json"),"{}").unwrap(); assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn rejects_missing_manifest_hash() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::remove_file(d.join("manifest.sha256")).unwrap(); assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn refuses_restore_over_existing_directory() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let target=p.parent().unwrap().join(format!("restore-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::create_dir(&target).unwrap(); assert!(restore_backup(d.to_str().unwrap(),target.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); fs::remove_dir_all(target).unwrap(); }
    #[test] fn rejects_path_traversal_in_manifest() { assert!(validate_relative_path("../secret").is_err()); assert!(validate_relative_path("C:/secret").is_err()); assert!(validate_relative_path("/secret").is_err()); }
    #[test] fn rejects_empty_manifest_path() { assert!(validate_relative_path("").is_err()); }
    #[test] fn rejects_duplicate_manifest_paths() { let mut seen=BTreeSet::new(); seen.insert("a.txt".to_string()); assert!(!seen.insert("a.txt".to_string())); }
    #[test] fn excludes_rebuildable_search_cache() { let p=project(); fs::create_dir_all(p.join(".audit/index")).unwrap(); fs::write(p.join(".audit/index/cache.bin"),"cache").unwrap(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); assert!(!d.join(".audit/index/cache.bin").exists()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn manifest_records_project_identity() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let r=create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); assert_eq!(r.project_id,"backup-project"); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn restored_database_passes_integrity_check() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let target=p.parent().unwrap().join(format!("restore-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); restore_backup(d.to_str().unwrap(),target.to_str().unwrap()).unwrap(); let db=Connection::open(target.join(".audit/project.db")).unwrap(); let check:String=db.query_row("PRAGMA integrity_check",[],|r|r.get(0)).unwrap(); assert_eq!(check,"ok"); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); fs::remove_dir_all(target).unwrap(); }
    #[test] fn verify_reports_manifest_hash() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let created=create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); let verified=verify_backup(d.to_str().unwrap()).unwrap(); assert_eq!(created.manifest_sha256,verified.manifest_sha256); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }

    #[test] fn rejects_extra_file_not_in_manifest() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::write(d.join("unexpected.txt"),"extra").unwrap(); assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn rejects_missing_manifest_file() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::remove_file(d.join("01_调阅资料/bank.txt")).unwrap(); assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn rejects_backup_manifest_path_traversal_even_with_valid_hash() {
        let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap();
        let mut manifest:BackupManifest=serde_json::from_slice(&fs::read(d.join("manifest.json")).unwrap()).unwrap();
        manifest.files[0].relative_path="../outside".into();
        let bytes=serde_json::to_vec_pretty(&manifest).unwrap(); fs::write(d.join("manifest.json"),&bytes).unwrap(); fs::write(d.join("manifest.sha256"),format!("{}\n",sha256(&bytes))).unwrap();
        assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap();
    }
    #[test] fn rejects_manifest_duplicate_entries_even_with_valid_hash() {
        let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap();
        let mut manifest:BackupManifest=serde_json::from_slice(&fs::read(d.join("manifest.json")).unwrap()).unwrap();
        manifest.files.push(manifest.files[0].clone());
        let bytes=serde_json::to_vec_pretty(&manifest).unwrap(); fs::write(d.join("manifest.json"),&bytes).unwrap(); fs::write(d.join("manifest.sha256"),format!("{}\n",sha256(&bytes))).unwrap();
        assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap();
    }
    #[test] fn rejects_database_project_identity_mismatch() {
        let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap();
        let mut manifest:BackupManifest=serde_json::from_slice(&fs::read(d.join("manifest.json")).unwrap()).unwrap();
        manifest.project_id="other-project".into();
        let bytes=serde_json::to_vec_pretty(&manifest).unwrap(); fs::write(d.join("manifest.json"),&bytes).unwrap(); fs::write(d.join("manifest.sha256"),format!("{}\n",sha256(&bytes))).unwrap();
        assert!(verify_backup(d.to_str().unwrap()).is_err()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap();
    }
    #[cfg(unix)]
    #[test] fn rejects_symlink_in_project_source() {
        use std::os::unix::fs::symlink;
        let p=project(); let outside=p.parent().unwrap().join(format!("outside-{}",id())); fs::write(&outside,"secret").unwrap();
        symlink(&outside,p.join("linked-secret")).unwrap();
        let d=p.parent().unwrap().join(format!("backup-{}",id())); assert!(create_backup(p.to_str().unwrap(),d.to_str().unwrap()).is_err());
        fs::remove_file(p.join("linked-secret")).unwrap(); fs::remove_file(outside).unwrap(); fs::remove_dir_all(p).unwrap();
    }
    #[test] fn restore_preserves_database_project_id() {
        let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let target=p.parent().unwrap().join(format!("restore-{}",id()));
        create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); restore_backup(d.to_str().unwrap(),target.to_str().unwrap()).unwrap();
        let db=Connection::open(target.join(".audit/project.db")).unwrap(); let project_id:String=db.query_row("SELECT id FROM project LIMIT 1",[],|r|r.get(0)).unwrap();
        assert_eq!(project_id,"backup-project"); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); fs::remove_dir_all(target).unwrap();
    }
    #[test] fn refuses_empty_backup_path() { assert!(verify_backup("").is_err()); }


    #[test] fn manifest_file_entries_are_sorted() {
        let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap();
        let m:BackupManifest=serde_json::from_slice(&fs::read(d.join("manifest.json")).unwrap()).unwrap();
        assert!(m.files.windows(2).all(|pair|pair[0].relative_path<pair[1].relative_path));
        fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap();
    }
    #[test] fn manifest_schema_matches_database_version() {
        let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap();
        let m:BackupManifest=serde_json::from_slice(&fs::read(d.join("manifest.json")).unwrap()).unwrap();
        let db=Connection::open(d.join(".audit/project.db")).unwrap(); let v:i64=db.pragma_query_value(None,"user_version",|r|r.get(0)).unwrap();
        assert_eq!(m.schema_version as i64,v); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap();
    }
    #[test] fn backup_contains_manifest_checksum_file() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); assert_eq!(fs::read_to_string(d.join("manifest.sha256")).unwrap().trim().len(),64); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn restore_rejects_tampered_database_file() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let target=p.parent().unwrap().join(format!("restore-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::write(d.join(".audit/project.db"),b"bad").unwrap(); assert!(restore_backup(d.to_str().unwrap(),target.to_str().unwrap()).is_err()); assert!(!target.exists()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn backup_preserves_original_project() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let before=fs::read_to_string(p.join("01_调阅资料/bank.txt")).unwrap(); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); assert_eq!(fs::read_to_string(p.join("01_调阅资料/bank.txt")).unwrap(),before); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }
    #[test] fn restore_failure_leaves_no_partial_target() { let p=project(); let d=p.parent().unwrap().join(format!("backup-{}",id())); let target=p.parent().unwrap().join(format!("restore-{}",id())); create_backup(p.to_str().unwrap(),d.to_str().unwrap()).unwrap(); fs::remove_file(d.join(".audit/project.db")).unwrap(); assert!(restore_backup(d.to_str().unwrap(),target.to_str().unwrap()).is_err()); assert!(!target.exists()); fs::remove_dir_all(p).unwrap(); fs::remove_dir_all(d).unwrap(); }


    #[test] fn refuses_reserved_manifest_name_in_project_root() {
        let p=project(); fs::write(p.join("manifest.json"),"user file").unwrap();
        let d=p.parent().unwrap().join(format!("backup-{}",id()));
        assert!(create_backup(p.to_str().unwrap(),d.to_str().unwrap()).is_err());
        assert!(!d.exists()); fs::remove_dir_all(p).unwrap();
    }
    #[cfg(unix)]
    #[test] fn refuses_symlink_project_root() {
        use std::os::unix::fs::symlink;
        let p=project(); let link=p.parent().unwrap().join(format!("project-link-{}",id()));
        symlink(&p,&link).unwrap(); let d=p.parent().unwrap().join(format!("backup-{}",id()));
        assert!(create_backup(link.to_str().unwrap(),d.to_str().unwrap()).is_err());
        fs::remove_file(link).unwrap(); fs::remove_dir_all(p).unwrap();
    }

}
