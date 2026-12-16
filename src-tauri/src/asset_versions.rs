use rusqlite::{params, Connection};
use std::path::Path;

#[derive(Debug, serde::Serialize)]
pub struct AssetVersion {
    pub id: String,
    pub asset_id: String,
    pub version_number: i64,
    pub sha256: String,
    pub snapshot_path: String,
    pub size_bytes: u64,
    pub change_note: Option<String>,
    pub created_at: String,
}

pub fn list_asset_versions(project_path: &Path, asset_id: &str) -> Result<Vec<AssetVersion>, String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize()
        .map_err(|e| format!("无法访问项目目录：{e}"))?;
    let database_path = root.join(".audit").join("project.db");
    if !database_path.is_file() {
        return Err("该目录不是有效的审计项目".into());
    }
    let connection = Connection::open_with_flags(
        &database_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).map_err(|e| format!("无法读取项目数据库：{e}"))?;

    let mut statement = connection.prepare(
        "SELECT v.id, v.asset_id, v.version_number, v.sha256, v.snapshot_path,
                v.size_bytes, v.change_note, v.created_at
         FROM asset_versions v
         INNER JOIN assets a ON a.id = v.asset_id
         WHERE v.asset_id = ?1
         ORDER BY v.version_number DESC"
    ).map_err(|e| format!("无法准备资料版本查询：{e}"))?;

    let rows = statement.query_map(params![asset_id], |row| {
        let size: i64 = row.get(5)?;
        Ok(AssetVersion {
            id: row.get(0)?,
            asset_id: row.get(1)?,
            version_number: row.get(2)?,
            sha256: row.get(3)?,
            snapshot_path: row.get(4)?,
            size_bytes: size.max(0) as u64,
            change_note: row.get(6)?,
            created_at: row.get(7)?,
        })
    }).map_err(|e| format!("无法读取资料版本：{e}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取资料版本记录失败：{e}"))
}


pub fn update_asset(
    project_path: &Path,
    asset_id: &str,
    source_path: &Path,
    change_note: Option<&str>,
) -> Result<crate::asset_import::ImportedAsset, String> {
    use sha2::{Digest, Sha256};
    use std::fs::{self, File};
    use std::io::{Read, Write};
    use std::time::{SystemTime, UNIX_EPOCH};

    if !project_path.is_absolute() || !source_path.is_absolute() {
        return Err("项目路径和资料文件路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let source = source_path.canonicalize().map_err(|e| format!("无法访问更新文件：{e}"))?;
    if !source.is_file() { return Err("更新内容必须是普通文件".into()); }

    let database_path = root.join(".audit").join("project.db");
    if !database_path.is_file() { return Err("该目录不是有效的审计项目".into()); }
    let connection = Connection::open(&database_path).map_err(|e| format!("无法打开项目数据库：{e}"))?;
    let (relative_path, name, category, next_version): (String, String, String, i64) = connection.query_row(
        "SELECT a.relative_path, a.name, a.category, COALESCE(MAX(v.version_number), 0) + 1
         FROM assets a LEFT JOIN asset_versions v ON v.asset_id = a.id
         WHERE a.id = ?1 GROUP BY a.id",
        params![asset_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).map_err(|_| "找不到要更新的资料".to_string())?;

    let relative = Path::new(&relative_path);
    if relative.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
        return Err("资料存储路径不安全，已拒绝更新".into());
    }
    let destination = root.join(relative);
    let parent = destination.parent().ok_or("资料存储路径无效")?;
    let canonical_parent = parent.canonicalize().map_err(|e| format!("资料目录不存在：{e}"))?;
    if !canonical_parent.starts_with(&root) || !destination.is_file() {
        return Err("资料文件路径校验失败".into());
    }

    let transaction_dir = root.join(".audit").join("transactions");
    fs::create_dir_all(&transaction_dir).map_err(|e| format!("无法创建事务目录：{e}"))?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let stage = transaction_dir.join(format!("{asset_id}-{nonce:x}.stage"));
    let backup = transaction_dir.join(format!("{asset_id}-{nonce:x}.backup"));
    let snapshot_relative = format!(".audit/versions/assets/{asset_id}/v{next_version}");
    let snapshot = root.join(&snapshot_relative);
    fs::create_dir_all(snapshot.parent().unwrap()).map_err(|e| format!("无法创建版本目录：{e}"))?;

    let mut input = File::open(&source).map_err(|e| format!("无法读取更新文件：{e}"))?;
    let mut output = File::create(&stage).map_err(|e| format!("无法创建临时文件：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut size = 0u64;
    loop {
        let count = input.read(&mut buffer).map_err(|e| format!("读取更新文件失败：{e}"))?;
        if count == 0 { break; }
        output.write_all(&buffer[..count]).map_err(|e| format!("写入临时文件失败：{e}"))?;
        hasher.update(&buffer[..count]);
        size = size.checked_add(count as u64).ok_or("文件过大")?;
    }
    output.sync_all().map_err(|e| format!("刷新临时文件失败：{e}"))?;
    drop(output);
    let sha256 = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>();

    if let Err(e) = fs::copy(&destination, &backup) {
        let _ = fs::remove_file(&stage);
        return Err(format!("无法备份当前资料：{e}"));
    }
    if let Err(e) = fs::copy(&stage, &snapshot) {
        let _ = fs::remove_file(&stage); let _ = fs::remove_file(&backup);
        return Err(format!("无法保存新版本快照：{e}"));
    }
    if let Err(e) = fs::copy(&stage, &destination) {
        let _ = fs::remove_file(&stage); let _ = fs::remove_file(&backup); let _ = fs::remove_file(&snapshot);
        return Err(format!("无法替换当前资料：{e}"));
    }
    let db_result = (|| -> Result<(), String> {
        let mut db = Connection::open(&database_path).map_err(|e| e.to_string())?;
        db.pragma_update(None, "foreign_keys", "ON").map_err(|e| e.to_string())?;
        let tx = db.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO asset_versions(id, asset_id, version_number, sha256, snapshot_path, size_bytes, change_note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![format!("ver-{asset_id}-{next_version}"), asset_id, next_version, sha256, snapshot_relative, size as i64, change_note.unwrap_or("资料更新")],
        ).map_err(|e| format!("登记资料版本失败：{e}"))?;
        tx.execute(
            "UPDATE assets SET sha256 = ?1, size_bytes = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?3",
            params![sha256, size as i64, asset_id],
        ).map_err(|e| format!("更新资料索引失败：{e}"))?;
        tx.execute(
            "UPDATE search_documents SET title = ?1, body = ?2, updated_at = CURRENT_TIMESTAMP
             WHERE entity_type = 'asset' AND entity_id = ?3",
            params![name, format!("{relative_path} {category}"), asset_id],
        ).map_err(|e| format!("更新资料搜索索引失败：{e}"))?;
        tx.commit().map_err(|e| format!("提交资料版本失败：{e}"))?;
        Ok(())
    })();
    let _ = fs::remove_file(&stage);
    if let Err(error) = db_result {
        let rollback = fs::copy(&backup, &destination);
        let _ = fs::remove_file(&backup);
        let _ = fs::remove_file(&snapshot);
        if let Err(restore_error) = rollback {
            return Err(format!("{error}；且恢复原文件失败：{restore_error}，备份保留在 {}", backup.display()));
        }
        return Err(error);
    }
    let _ = fs::remove_file(&backup);
    Ok(crate::asset_import::ImportedAsset {
        id: asset_id.to_string(), name, relative_path, sha256, size_bytes: size, version_number: next_version,
    })
}


/// Restore a recorded snapshot by creating a new version; historical snapshots remain immutable.
pub fn restore_asset_version(
    project_path: &Path,
    asset_id: &str,
    version_id: &str,
) -> Result<crate::asset_import::ImportedAsset, String> {
    use rusqlite::OptionalExtension;

    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize()
        .map_err(|e| format!("无法访问项目目录：{e}"))?;
    let database_path = root.join(".audit").join("project.db");
    if !database_path.is_file() {
        return Err("该目录不是有效的审计项目".into());
    }
    let connection = Connection::open_with_flags(
        &database_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).map_err(|e| format!("无法读取项目数据库：{e}"))?;
    let recorded: Option<(String, i64)> = connection.query_row(
        "SELECT snapshot_path, version_number FROM asset_versions
         WHERE id = ?1 AND asset_id = ?2",
        params![version_id, asset_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional().map_err(|e| format!("查询历史版本失败：{e}"))?;
    let (snapshot_relative, version_number) = recorded
        .ok_or_else(|| "找不到指定的资料历史版本".to_string())?;

    let relative = Path::new(&snapshot_relative);
    if relative.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
        return Err("历史版本路径不安全，已拒绝恢复".into());
    }
    let expected_prefix = Path::new(".audit").join("versions").join("assets").join(asset_id);
    if !relative.starts_with(&expected_prefix) {
        return Err("历史版本不在该资料的受控快照目录中".into());
    }
    let versions_root = root.join(".audit").join("versions").join("assets")
        .canonicalize().map_err(|e| format!("历史版本目录不存在：{e}"))?;
    let snapshot = root.join(relative).canonicalize()
        .map_err(|e| format!("历史版本快照不可用：{e}"))?;
    if !snapshot.is_file() || !snapshot.starts_with(&versions_root) {
        return Err("历史版本快照路径校验失败".into());
    }

    update_asset(
        &root,
        asset_id,
        &snapshot,
        Some(&format!("恢复自 V{version_number}")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asset_import, project_store};
    use std::fs;

    #[test]
    fn lists_asset_versions_newest_first_with_snapshot_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let source = temp.path().join("evidence.txt");
        fs::write(&source, b"first version").unwrap();
        project_store::create_project(&root, "版本管理测试").unwrap();
        let asset = asset_import::import_asset(&root, &source, "public", Some("首次导入")).unwrap();

        let versions = list_asset_versions(&root, &asset.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].version_number, 1);
        assert_eq!(versions[0].sha256, asset.sha256);
        assert_eq!(versions[0].change_note.as_deref(), Some("首次导入"));
        assert_eq!(fs::read(root.join(&versions[0].snapshot_path)).unwrap(), b"first version");
    }


    #[test]
    fn update_creates_immutable_next_version_and_replaces_current_file() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let original = temp.path().join("original.txt");
        let replacement = temp.path().join("replacement.txt");
        fs::write(&original, b"original evidence").unwrap();
        fs::write(&replacement, b"updated evidence").unwrap();
        project_store::create_project(&root, "资料更新测试").unwrap();
        let asset = asset_import::import_asset(&root, &original, "public", None).unwrap();

        let updated = update_asset(&root, &asset.id, &replacement, Some("补充更新")).unwrap();
        assert_eq!(updated.version_number, 2);
        assert_eq!(fs::read(root.join(&asset.relative_path)).unwrap(), b"updated evidence");

        let versions = list_asset_versions(&root, &asset.id).unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].version_number, 2);
        assert_eq!(versions[1].version_number, 1);
        assert_eq!(fs::read(root.join(&versions[1].snapshot_path)).unwrap(), b"original evidence");
        assert_eq!(fs::read(root.join(&versions[0].snapshot_path)).unwrap(), b"updated evidence");
    }

    #[test]
    fn restoring_history_creates_a_new_version_without_mutating_snapshots() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let original = temp.path().join("original.txt");
        let replacement = temp.path().join("replacement.txt");
        fs::write(&original, b"version one").unwrap();
        fs::write(&replacement, b"version two").unwrap();
        project_store::create_project(&root, "历史版本恢复测试").unwrap();
        let asset = asset_import::import_asset(&root, &original, "public", None).unwrap();
        update_asset(&root, &asset.id, &replacement, Some("第二版")).unwrap();

        let before = list_asset_versions(&root, &asset.id).unwrap();
        let first_version_id = before.iter().find(|v| v.version_number == 1).unwrap().id.clone();
        let restored = restore_asset_version(&root, &asset.id, &first_version_id).unwrap();

        assert_eq!(restored.version_number, 3);
        assert_eq!(fs::read(root.join(&asset.relative_path)).unwrap(), b"version one");
        let after = list_asset_versions(&root, &asset.id).unwrap();
        assert_eq!(after.len(), 3);
        assert_eq!(after[0].version_number, 3);
        assert_eq!(after[0].change_note.as_deref(), Some("恢复自 V1"));
        assert_eq!(fs::read(root.join(&after[1].snapshot_path)).unwrap(), b"version two");
        assert_eq!(fs::read(root.join(&after[2].snapshot_path)).unwrap(), b"version one");
    }

    #[test]
    fn returns_empty_list_for_unknown_asset() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "空版本测试").unwrap();
        assert!(list_asset_versions(&root, "missing-asset").unwrap().is_empty());
    }
}
