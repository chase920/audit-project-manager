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
    fn returns_empty_list_for_unknown_asset() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "空版本测试").unwrap();
        assert!(list_asset_versions(&root, "missing-asset").unwrap().is_empty());
    }
}
