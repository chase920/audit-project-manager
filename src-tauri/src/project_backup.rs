use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MANIFEST_NAME: &str = ".audit-backup-manifest.json";
const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct BackupManifest {
    format_version: u32,
    created_at_unix_ms: u128,
    files: Vec<BackupFile>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BackupFile {
    path: String,
    size_bytes: u64,
    sha256: String,
}

#[derive(Debug, Serialize)]
pub struct BackupResult {
    pub path: String,
    pub file_count: usize,
    pub total_bytes: u64,
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()
}

fn validate_project_root(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    if !root.is_dir() {
        return Err("所选目录不是有效的审计项目".into());
    }
    let audit_dir = root.join(".audit");
    let audit_metadata = fs::symlink_metadata(&audit_dir)
        .map_err(|e| format!("无法读取项目元数据目录：{e}"))?;
    if audit_metadata.file_type().is_symlink() || !audit_metadata.is_dir() {
        return Err("项目元数据目录不能是符号链接或特殊文件".into());
    }
    let database = audit_dir.join("project.db");
    let database_metadata = fs::symlink_metadata(&database)
        .map_err(|e| format!("无法读取项目数据库：{e}"))?;
    if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
        return Err("项目数据库必须是项目目录内的普通文件".into());
    }
    Ok(root)
}

fn checkpoint_database(root: &Path) -> Result<(), String> {
    let db_path = root.join(".audit/project.db");
    let connection = Connection::open(&db_path).map_err(|e| format!("无法准备项目数据库备份：{e}"))?;
    let busy: i64 = connection.query_row("PRAGMA wal_checkpoint(FULL)", [], |row| row.get(0))
        .map_err(|e| format!("无法完成 SQLite 备份检查点：{e}"))?;
    if busy != 0 {
        return Err("项目数据库仍有未完成事务，请稍后重试备份".into());
    }
    drop(connection);
    Ok(())
}

fn validate_project_snapshot(root: &Path) -> Result<(), String> {
    let report = crate::project_insights::integrity(root)?;
    if !report.issues.is_empty() {
        return Err(format!("项目完整性检查未通过，拒绝生成或恢复备份：{}", report.issues.join("；")));
    }
    Ok(())
}

fn hash_file(path: &Path) -> Result<(u64, String), String> {
    let mut file = fs::File::open(path).map_err(|e| format!("无法读取备份文件 {}：{e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut size = 0_u64;
    loop {
        let read = file.read(&mut buffer).map_err(|e| format!("读取备份文件失败：{e}"))?;
        if read == 0 { break; }
        size = size.checked_add(read as u64).ok_or("备份文件过大")?;
        hasher.update(&buffer[..read]);
    }
    Ok((size, format!("{:x}", hasher.finalize())))
}

fn collect_files(root: &Path, current: &Path, output: &mut Vec<BackupFile>) -> Result<(), String> {
    let mut entries = fs::read_dir(current)
        .map_err(|e| format!("无法枚举备份目录：{e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取备份目录项失败：{e}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| format!("读取文件类型失败：{e}"))?;
        if kind.is_symlink() {
            return Err(format!("项目包含符号链接，出于安全考虑不能备份：{}", path.display()));
        }
        if kind.is_dir() {
            collect_files(root, &path, output)?;
        } else if kind.is_file() {
            let relative = path.strip_prefix(root).map_err(|_| "备份文件路径越界")?;
            let relative_text = relative.to_str().ok_or("项目包含无法表示的文件名，无法生成跨平台备份")?;
            if relative.components().any(|part| part.as_os_str().to_string_lossy().contains('\\')) {
                return Err("项目文件名包含反斜杠，无法生成跨平台备份".into());
            }
            let (size_bytes, sha256) = hash_file(&path)?;
            output.push(BackupFile { path: relative_text.replace("\\", "/"), size_bytes, sha256 });
        } else {
            return Err(format!("项目包含不支持的特殊文件：{}", path.display()));
        }
    }
    Ok(())
}

fn safe_relative_path(value: &str) -> Result<PathBuf, String> {
    let path = Path::new(value);
    if value.contains('\\') || path.as_os_str().is_empty() || path.is_absolute()
        || path.components().any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(format!("备份清单包含不安全的相对路径：{value}"));
    }
    Ok(path.to_path_buf())
}

/// Resolve a manifest entry without following symlinks at any path component.
/// Hashing a manifest target before this check could otherwise read outside the
/// backup directory when an attacker replaces a listed file with a symlink.
fn resolve_manifest_file(backup_root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let root = backup_root.canonicalize()
        .map_err(|e| format!("无法解析备份目录：{e}"))?;
    let mut current = root.clone();
    let components: Vec<_> = relative.components().collect();
    if components.is_empty() {
        return Err("备份清单包含空文件路径".into());
    }
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(part) = component else {
            return Err("备份清单包含不安全的路径项".into());
        };
        current.push(part);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|e| format!("无法读取备份文件 {}：{e}", current.display()))?;
        if metadata.file_type().is_symlink() {
            return Err(format!("备份文件路径包含符号链接，拒绝读取：{}", current.display()));
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err("备份清单文件的中间路径项不是目录".into());
        }
        if index + 1 == components.len() && !metadata.is_file() {
            return Err("备份清单目标必须是普通文件".into());
        }
    }
    let canonical = current.canonicalize()
        .map_err(|e| format!("无法解析备份文件路径：{e}"))?;
    if !canonical.starts_with(&root) {
        return Err("备份清单文件超出备份目录，拒绝读取".into());
    }
    Ok(canonical)
}

fn copy_tree(source: &Path, destination: &Path, skip_manifest: bool) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|e| format!("无法创建临时目录：{e}"))?;
    for entry in fs::read_dir(source).map_err(|e| format!("无法读取源目录：{e}"))? {
        let entry = entry.map_err(|e| format!("读取目录项失败：{e}"))?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let kind = entry.file_type().map_err(|e| format!("读取文件类型失败：{e}"))?;
        if skip_manifest && from.file_name().and_then(|v| v.to_str()) == Some(MANIFEST_NAME) {
            continue;
        }
        if kind.is_symlink() {
            return Err(format!("拒绝复制符号链接：{}", from.display()));
        }
        if kind.is_dir() {
            copy_tree(&from, &to, skip_manifest)?;
        } else if kind.is_file() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
            }
            fs::copy(&from, &to).map_err(|e| format!("复制文件失败 {}：{e}", from.display()))?;
        } else {
            return Err(format!("不支持复制特殊文件：{}", from.display()));
        }
    }
    Ok(())
}

fn temporary_sibling(destination: &Path, label: &str) -> Result<PathBuf, String> {
    let parent = destination.parent().ok_or("目标路径缺少父目录")?;
    let name = destination.file_name().and_then(|v| v.to_str()).ok_or("目标目录名称无效")?;
    Ok(parent.join(format!(".{name}.{label}-{:x}", now_ms())))
}

fn ensure_destination_outside(root: &Path, parent: &Path) -> Result<(), String> {
    let canonical_parent = parent.canonicalize().map_err(|e| format!("无法访问目标父目录：{e}"))?;
    if canonical_parent.starts_with(root) {
        return Err("备份或恢复目标不能放在原项目目录内部".into());
    }
    Ok(())
}

/// Creates a self-verifying directory backup. The SQL database is checkpointed,
/// but no user SQL is executed and no external database connection is opened.
pub fn create_backup(project_path: &Path, destination_parent: &Path) -> Result<BackupResult, String> {
    let root = validate_project_root(project_path)?;
    if !destination_parent.is_absolute() || !destination_parent.is_dir() {
        return Err("请选择一个已存在的备份目标文件夹".into());
    }
    if root.join(MANIFEST_NAME).exists() {
        return Err(format!("项目根目录已存在保留文件名 {MANIFEST_NAME}，请先改名后备份"));
    }
    ensure_destination_outside(&root, destination_parent)?;
    checkpoint_database(&root)?;

    let parent = destination_parent.canonicalize().map_err(|e| format!("无法访问备份目标：{e}"))?;
    let destination = parent.join(format!("审计项目备份-{:x}", now_ms()));
    if destination.exists() { return Err("备份目标已存在，请稍后重试".into()); }
    let temporary = temporary_sibling(&destination, "tmp")?;
    fs::create_dir(&temporary).map_err(|e| format!("无法独占创建备份临时目录：{e}"))?;

    let result = (|| {
        copy_tree(&root, &temporary, false)?;
        validate_project_snapshot(&temporary)?;
        let mut files = Vec::new();
        collect_files(&temporary, &temporary, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let total_bytes = files.iter().try_fold(0_u64, |sum, file| sum.checked_add(file.size_bytes))
            .ok_or("备份总大小超出支持范围")?;
        let manifest = BackupManifest { format_version: FORMAT_VERSION, created_at_unix_ms: now_ms(), files };
        let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| format!("生成备份清单失败：{e}"))?;
        let mut file = fs::File::create(temporary.join(MANIFEST_NAME)).map_err(|e| format!("写入备份清单失败：{e}"))?;
        file.write_all(&manifest_bytes).map_err(|e| format!("保存备份清单失败：{e}"))?;
        file.sync_all().map_err(|e| format!("刷新备份清单失败：{e}"))?;
        drop(file);
        fs::rename(&temporary, &destination).map_err(|e| format!("无法完成备份目录提交：{e}"))?;
        Ok(BackupResult { path: destination.to_string_lossy().into_owned(), file_count: manifest.files.len(), total_bytes })
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&temporary); }
    result
}

/// Restores a verified backup into a new directory; it never overwrites an existing project.
pub fn restore_backup(backup_path: &Path, destination_parent: &Path) -> Result<BackupResult, String> {
    if !backup_path.is_absolute() || !destination_parent.is_absolute() {
        return Err("备份和恢复路径必须是绝对路径".into());
    }
    // Inspect the selected path before canonicalization: canonicalize follows a
    // symlink and would otherwise erase evidence that the user selected one.
    let backup_metadata = fs::symlink_metadata(backup_path)
        .map_err(|e| format!("无法读取备份目录属性：{e}"))?;
    if backup_metadata.file_type().is_symlink() || !backup_metadata.is_dir() {
        return Err("备份根目录不能是符号链接或特殊文件".into());
    }
    let backup = backup_path.canonicalize().map_err(|e| format!("无法访问备份目录：{e}"))?;
    if !backup.is_dir() || !backup.join(MANIFEST_NAME).is_file() {
        return Err("所选目录不是有效的审计项目备份".into());
    }
    let manifest_kind = fs::symlink_metadata(backup.join(MANIFEST_NAME)).map_err(|e| format!("无法读取备份清单属性：{e}"))?;
    if manifest_kind.file_type().is_symlink() || !manifest_kind.is_file() {
        return Err("备份清单不能是符号链接或特殊文件".into());
    }
    if !destination_parent.is_dir() {
        return Err("请选择一个已存在的恢复目标父文件夹".into());
    }
    let canonical_restore_parent = destination_parent.canonicalize().map_err(|e| format!("无法访问恢复目标父目录：{e}"))?;
    if canonical_restore_parent.starts_with(&backup) {
        return Err("恢复目标不能放在备份目录内部".into());
    }
    let manifest_path = backup.join(MANIFEST_NAME);
    let bytes = fs::read(&manifest_path).map_err(|e| format!("无法读取备份清单：{e}"))?;
    let manifest: BackupManifest = serde_json::from_slice(&bytes).map_err(|e| format!("备份清单格式无效：{e}"))?;
    if manifest.format_version != FORMAT_VERSION {
        return Err(format!("不支持的备份格式版本：{}", manifest.format_version));
    }

    let mut expected = BTreeSet::new();
    let mut expected_casefolded = BTreeSet::new();
    let mut total_bytes = 0_u64;
    for item in &manifest.files {
        let relative = safe_relative_path(&item.path)?;
        if !expected.insert(item.path.clone()) {
            return Err(format!("备份清单存在重复文件：{}", item.path));
        }
        if !expected_casefolded.insert(item.path.to_lowercase()) {
            return Err(format!("备份文件名在大小写不敏感的文件系统上冲突：{}", item.path));
        }
        let file = resolve_manifest_file(&backup, &relative)?;
        let (size, hash) = hash_file(&file)?;
        if size != item.size_bytes || hash != item.sha256 {
            return Err(format!("备份文件校验失败，内容可能已损坏或被修改：{}", item.path));
        }
        total_bytes = total_bytes.checked_add(size).ok_or("备份总大小超出支持范围")?;
    }
    let mut actual = Vec::new();
    collect_files(&backup, &backup, &mut actual)?;
    actual.retain(|item| item.path != MANIFEST_NAME);
    let actual_paths: BTreeSet<String> = actual.into_iter().map(|item| item.path).collect();
    if actual_paths != expected {
        return Err("备份目录中的文件与清单不一致，拒绝恢复".into());
    }
    if !expected.contains(".audit/project.db") {
        return Err("备份中缺少项目数据库".into());
    }

    let parent = destination_parent.canonicalize().map_err(|e| format!("无法访问恢复目标：{e}"))?;
    let destination = parent.join(format!("恢复的审计项目-{:x}", now_ms()));
    if destination.exists() { return Err("恢复目标已存在，请稍后重试".into()); }
    let temporary = temporary_sibling(&destination, "restore-tmp")?;
    fs::create_dir(&temporary).map_err(|e| format!("无法独占创建恢复临时目录：{e}"))?;
    let result = (|| {
        copy_tree(&backup, &temporary, true)?;
        let db = Connection::open_with_flags(
            temporary.join(".audit/project.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ).map_err(|e| format!("恢复后的项目数据库无法打开：{e}"))?;
        db.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .map_err(|e| format!("恢复后的数据库完整性检查失败：{e}"))?
            .eq("ok").then_some(()).ok_or("恢复后的项目数据库完整性检查未通过")?;
        drop(db);
        validate_project_snapshot(&temporary)?;
        fs::rename(&temporary, &destination).map_err(|e| format!("无法提交恢复目录：{e}"))?;
        Ok(BackupResult { path: destination.to_string_lossy().into_owned(), file_count: manifest.files.len(), total_bytes })
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&temporary); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asset_import, audit_tasks, daily_logs, project_store};

    #[test]
    fn rejects_backup_manifest_path_traversal() {
        assert!(safe_relative_path("../outside.txt").is_err());
        assert!(safe_relative_path(".audit/../../outside.txt").is_err());
        assert!(safe_relative_path("/absolute/path").is_err());
        assert!(safe_relative_path(".audit/project.db").is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_manifest_entries_replaced_with_symlinks_before_hashing() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, "备份符号链接防护").unwrap();
        let payload = project.join("outside-check.txt");
        fs::write(&payload, "original").unwrap();

        let backup = create_backup(&project, &backup_parent).unwrap();
        let backup_root = PathBuf::from(backup.path);
        let listed_file = backup_root.join("outside-check.txt");
        fs::remove_file(&listed_file).unwrap();
        let external = temp.path().join("external-secret.txt");
        fs::write(&external, "must not be read through manifest").unwrap();
        symlink(&external, &listed_file).unwrap();

        let error = restore_backup(&backup_root, &restore_parent).unwrap_err();
        assert!(error.contains("符号链接"));
        assert_eq!(fs::read_to_string(&external).unwrap(), "must not be read through manifest");
        assert_eq!(fs::read_dir(&restore_parent).unwrap().count(), 0);
    }

    #[test]
    fn rejects_manifest_paths_with_windows_separator_traversal() {
        assert!(safe_relative_path("..\\\\outside.txt").is_err());
        assert!(safe_relative_path("folder\\\\..\\\\outside.txt").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_parent_directory_in_backup_manifest() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, "备份父目录符号链接防护").unwrap();
        fs::write(project.join("01_调阅资料/公共/nested.txt"), "project evidence").unwrap();

        let backup = create_backup(&project, &backup_parent).unwrap();
        let backup_root = PathBuf::from(backup.path);
        let original = backup_root.join("01_调阅资料");
        let moved = backup_root.join("01_调阅资料-real");
        fs::rename(&original, &moved).unwrap();
        let external = temp.path().join("outside-directory");
        fs::create_dir_all(external.join("公共")).unwrap();
        fs::write(external.join("公共/nested.txt"), "outside content").unwrap();
        symlink(&external, &original).unwrap();

        let error = restore_backup(&backup_root, &restore_parent).unwrap_err();
        assert!(error.contains("符号链接"));
        assert_eq!(fs::read_to_string(external.join("公共/nested.txt")).unwrap(), "outside content");
        assert_eq!(fs::read_dir(&restore_parent).unwrap().count(), 0);
    }

    #[test]
    fn backup_and_restore_preserve_project_database_and_files() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, "备份验收项目").unwrap();
        fs::write(project.join("03_检查日志/工作底稿.txt"), "原始底稿内容").unwrap();
        daily_logs::save_daily_log(&project, None, "2026-12-16", "备份测试日志", "需要完整保留").unwrap();
        let evidence_source=temp.path().join("task-evidence.txt");
        fs::write(&evidence_source,"任务证据原文").unwrap();
        let evidence=asset_import::import_asset(&project,&evidence_source,"specialized",None).unwrap();
        let task=audit_tasks::save_task(&project,None,"AUD-BACKUP-01","备份恢复任务","数据质量","负责人","high",None,None,"检查底稿","").unwrap();
        audit_tasks::change_status(&project,&task.id,"in_progress","备份前开始执行").unwrap();
        audit_tasks::link_evidence(&project,&task.id,&evidence.id).unwrap();

        let backup = create_backup(&project, &backup_parent).unwrap();
        fs::write(project.join("03_检查日志/工作底稿.txt"), "后续修改").unwrap();
        let restored = restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
        let restored_root = PathBuf::from(restored.path);
        assert_eq!(fs::read_to_string(restored_root.join("03_检查日志/工作底稿.txt")).unwrap(), "原始底稿内容");
        assert_eq!(daily_logs::list_daily_logs(&restored_root).unwrap().len(), 1);
        let restored_tasks=audit_tasks::list_tasks(&restored_root,None,None).unwrap();
        assert_eq!(restored_tasks.len(),1);
        assert_eq!(restored_tasks[0].status,"in_progress");
        assert_eq!(audit_tasks::list_events(&restored_root,&restored_tasks[0].id).unwrap().len(),3);
        assert_eq!(audit_tasks::list_evidence(&restored_root,&restored_tasks[0].id).unwrap().len(),1);
        assert!(restored_root.join(".audit/project.db").is_file());
        assert!(!restored_root.join(MANIFEST_NAME).exists());
    }

    #[test]
    fn refuses_to_backup_a_project_with_tampered_evidence() {
        let temp=tempfile::tempdir().unwrap();
        let project=temp.path().join("project");
        let backup_parent=temp.path().join("backups");
        fs::create_dir_all(&backup_parent).unwrap();
        project_store::create_project(&project,"篡改证据拒绝備份").unwrap();
        let source=temp.path().join("evidence.txt");fs::write(&source,"原始内容").unwrap();
        let asset=crate::asset_import::import_asset(&project,&source,"specialized",None).unwrap();
        fs::write(project.join(&asset.relative_path),"被篡改内容").unwrap();
        let error=create_backup(&project,&backup_parent).unwrap_err();
        assert!(error.contains("完整性检查未通过"));
        assert_eq!(fs::read_dir(&backup_parent).unwrap().count(),0);
    }

    #[test]
    fn rejects_backup_with_manifest_rewritten_around_tampered_project_evidence() {
        let temp=tempfile::tempdir().unwrap();
        let project=temp.path().join("project");
        let backup_parent=temp.path().join("backups");
        let restore_parent=temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project,"清单重写攻击测试").unwrap();
        let source=temp.path().join("proof.txt");fs::write(&source,"可信证据").unwrap();
        let asset=crate::asset_import::import_asset(&project,&source,"specialized",None).unwrap();
        let backup=create_backup(&project,&backup_parent).unwrap();
        let backup_root=PathBuf::from(&backup.path);
        fs::write(backup_root.join(&asset.relative_path),"篡改后的证据").unwrap();
        let (size,hash)=hash_file(&backup_root.join(&asset.relative_path)).unwrap();
        let manifest_path=backup_root.join(MANIFEST_NAME);
        let mut manifest:BackupManifest=serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
        let item=manifest.files.iter_mut().find(|item|item.path==asset.relative_path).unwrap();
        item.size_bytes=size;item.sha256=hash;
        fs::write(&manifest_path,serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
        let error=restore_backup(&backup_root,&restore_parent).unwrap_err();
        assert!(error.contains("完整性检查未通过"));
        assert_eq!(fs::read_dir(&restore_parent).unwrap().count(),0);
    }

    #[test]
    fn rejects_tampered_backup_before_restoring() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, "篡改测试").unwrap();
        fs::write(project.join("资料.txt"), "可信内容").unwrap();
        let backup = create_backup(&project, &backup_parent).unwrap();
        fs::write(Path::new(&backup.path).join("资料.txt"), "被修改内容").unwrap();
        let error = restore_backup(Path::new(&backup.path), &restore_parent).unwrap_err();
        assert!(error.contains("校验失败"));
        assert_eq!(fs::read_dir(&restore_parent).unwrap().count(), 0);
    }

    #[test]
    fn refuses_backup_inside_source_project() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        project_store::create_project(&project, "路径安全测试").unwrap();
        let error = create_backup(&project, &project).unwrap_err();
        assert!(error.contains("不能放在原项目目录内部"));
    }

    #[test]
    fn rejects_unlisted_backup_files() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, "备份目录一致性测试").unwrap();
        fs::write(project.join("底稿.txt"), "内容").unwrap();

        let backup = create_backup(&project, &backup_parent).unwrap();
        fs::write(Path::new(&backup.path).join("额外文件.txt"), "不在清单内").unwrap();
        let error = restore_backup(Path::new(&backup.path), &restore_parent).unwrap_err();
        assert!(error.contains("文件与清单不一致"));
        assert_eq!(fs::read_dir(&restore_parent).unwrap().count(), 0);
    }

    #[test]
    fn rejects_missing_files_before_restore() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, "缺失文件测试").unwrap();
        fs::write(project.join("底稿.txt"), "内容").unwrap();

        let backup = create_backup(&project, &backup_parent).unwrap();
        fs::remove_file(Path::new(&backup.path).join("底稿.txt")).unwrap();
        let error = restore_backup(Path::new(&backup.path), &restore_parent).unwrap_err();
        assert!(
            error.contains("无法读取备份文件") || error.contains("文件与清单不一致"),
            "missing backup entry should be rejected before restore: {error}"
        );
        assert_eq!(fs::read_dir(&restore_parent).unwrap().count(), 0);
    }

    #[test]
    fn rejects_reserved_manifest_name_in_source_project() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        fs::create_dir_all(&backup_parent).unwrap();
        project_store::create_project(&project, "清单文件名冲突测试").unwrap();
        fs::write(project.join(MANIFEST_NAME), "user file").unwrap();
        let error = create_backup(&project, &backup_parent).unwrap_err();
        assert!(error.contains("保留文件名"));
    }

    #[test]
    fn refuses_restore_inside_backup_directory() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        fs::create_dir_all(&backup_parent).unwrap();
        project_store::create_project(&project, "恢复路径安全测试").unwrap();
        let backup = create_backup(&project, &backup_parent).unwrap();
        let backup_root = PathBuf::from(&backup.path);
        let error = restore_backup(Path::new(&backup.path), &backup_root).unwrap_err();
        assert!(error.contains("不能放在备份目录内部"));
    }

    #[test]
    fn restores_backup_to_a_separate_sibling_directory() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        fs::create_dir_all(&backup_parent).unwrap();
        project_store::create_project(&project, "不覆盖测试").unwrap();
        let backup = create_backup(&project, &backup_parent).unwrap();
        let error = restore_backup(Path::new(&backup.path), &backup_parent).unwrap();
        assert!(Path::new(&error.path).is_dir());
    }
    #[cfg(unix)]
    #[test]
    fn refuses_to_checkpoint_or_backup_a_symlinked_metadata_directory() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let external = temp.path().join("external");
        project_store::create_project(&external, "外部项目元数据").unwrap();
        let linked = temp.path().join("linked-project");
        fs::create_dir_all(&linked).unwrap();
        symlink(external.join(".audit"), linked.join(".audit")).unwrap();
        let backup_parent = temp.path().join("backups");
        fs::create_dir_all(&backup_parent).unwrap();

        let error = create_backup(&linked, &backup_parent).unwrap_err();
        assert!(error.contains("项目元数据目录不能是符号链接"));
        assert_eq!(fs::read_dir(&backup_parent).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_to_checkpoint_a_symlinked_project_database() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let external = temp.path().join("external");
        let created = project_store::create_project(&external, "外部数据库").unwrap();
        let linked = temp.path().join("linked-project");
        fs::create_dir_all(linked.join(".audit")).unwrap();
        symlink(&created.database_path, linked.join(".audit/project.db")).unwrap();
        let backup_parent = temp.path().join("backups");
        fs::create_dir_all(&backup_parent).unwrap();

        let error = create_backup(&linked, &backup_parent).unwrap_err();
        assert!(error.contains("项目数据库必须是项目目录内的普通文件"));
        assert_eq!(fs::read_dir(&backup_parent).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_symlinked_backup_manifest_before_deserializing_it() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, "备份清单符号链接保护").unwrap();

        let backup = create_backup(&project, &backup_parent).unwrap();
        let backup_root = PathBuf::from(backup.path);
        let manifest = backup_root.join(MANIFEST_NAME);
        let external = temp.path().join("external-manifest.json");
        fs::rename(&manifest, &external).unwrap();
        symlink(&external, &manifest).unwrap();

        let error = restore_backup(&backup_root, &restore_parent).unwrap_err();
        assert!(error.contains("符号链接"));
        assert_eq!(fs::read_dir(&restore_parent).unwrap().count(), 0);
    }

}
