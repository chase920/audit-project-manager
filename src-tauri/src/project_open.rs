use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct OpenedProject {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub database_path: PathBuf,
}

/// Opens an existing project without modifying its database or executing user SQL.
pub fn open_project(path: &Path) -> Result<OpenedProject, String> {
    if !path.is_absolute() {
        return Err("项目目录必须是绝对路径".into());
    }
    if !path.is_dir() {
        return Err("所选目录不存在或不是文件夹".into());
    }
    let root = path.canonicalize().map_err(|e| format!("无法解析项目目录：{e}"))?;

    let audit_dir = root.join(".audit");
    let audit_metadata = std::fs::symlink_metadata(&audit_dir)
        .map_err(|_| "该目录不是有效的审计项目：未找到项目元数据目录".to_string())?;
    if audit_metadata.file_type().is_symlink() || !audit_metadata.is_dir() {
        return Err("项目元数据目录不能是符号链接或特殊文件".into());
    }
    let database_path = audit_dir.join("project.db");
    let database_metadata = std::fs::symlink_metadata(&database_path)
        .map_err(|_| "该目录不是有效的审计项目：未找到项目数据库".to_string())?;
    if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
        return Err("项目数据库必须是项目目录内的普通文件，不能使用符号链接".into());
    }

    let connection = Connection::open_with_flags(
        &database_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("无法读取项目数据库：{e}"))?;

    // SQLite may defer reporting a corrupt database until the first read.
    // Touch the schema before interpreting missing project tables as an
    // unsupported or uninitialized project.
    connection
        .query_row("SELECT COUNT(*) FROM sqlite_master", [], |row| row.get::<_, i64>(0))
        .map_err(|e| format!("无法读取项目数据库：{e}"))?;

    let version: i64 = connection
        .query_row(
            "SELECT MAX(version) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|_| "项目数据库结构不完整或尚未初始化".to_string())?;
    if !(1..=5).contains(&version) {
        return Err(format!("暂不支持该项目数据库版本：{version}"));
    }

    let (id, name): (String, String) = connection
        .query_row(
            "SELECT id, name FROM projects ORDER BY created_at LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| "项目数据库中缺少项目基本信息".to_string())?;

    if id.trim().is_empty() || name.trim().is_empty() {
        return Err("项目基本信息不完整".into());
    }

    Ok(OpenedProject {
        id,
        name,
        path: root,
        database_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;
    use std::fs;

    #[test]
    fn opens_an_existing_project_read_only() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("existing-project");
        let created = project_store::create_project(&root, "年度审计").unwrap();

        let opened = open_project(&root).unwrap();
        assert_eq!(opened.id, created.id);
        assert_eq!(opened.name, "年度审计");
        assert_eq!(opened.database_path, created.database_path.canonicalize().unwrap());

        // The project remains readable and unchanged after opening.
        let db = Connection::open(&opened.database_path).unwrap();
        let name: String = db.query_row(
            "SELECT name FROM projects WHERE id = ?1",
            [&opened.id],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(name, "年度审计");
    }

    #[test]
    fn rejects_a_directory_without_project_database() {
        let temp = tempfile::tempdir().unwrap();
        let error = open_project(temp.path()).unwrap_err();
        assert!(error.contains("不是有效的审计项目"));
    }

    #[test]
    fn rejects_a_corrupt_project_database() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("broken");
        fs::create_dir_all(root.join(".audit")).unwrap();
        fs::write(root.join(".audit/project.db"), b"not a sqlite database").unwrap();

        let error = open_project(&root).unwrap_err();
        assert!(error.contains("无法读取项目数据库"));
    }

    #[test]
    fn rejects_relative_project_paths() {
        let error = open_project(Path::new("relative/project")).unwrap_err();
        assert!(error.contains("绝对路径"));
    }
    #[test]
    fn schema_v1_upgrade_is_idempotent_and_preserves_existing_business_data() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("legacy-v3-project");
        project_store::create_project(&root, "旧项目迁移数据保全").unwrap();

        let evidence_source = temp.path().join("legacy-evidence.csv");
        fs::write(&evidence_source, "code,amount\nA01,250\n").unwrap();
        let evidence = crate::asset_import::import_asset(
            &root, &evidence_source, "specialized", None
        ).unwrap();
        let log = crate::daily_logs::save_daily_log(
            &root, None, "2026-12-16", "迁移前日志", "原有业务记录必须保留"
        ).unwrap();
        let script = crate::sql_scripts::save_script(
            &root, None, "迁移前 SQL", None, Some("SQLite"), "迁移兼容", "[]",
            "SELECT 250;", Some("旧项目脚本")
        ).unwrap();

        // Preserve the freshly created v1 database as the migration starting point.

        let before = Connection::open(&root.join(".audit/project.db")).unwrap();
        let before_version: i64 = before.query_row(
            "SELECT MAX(version) FROM schema_migrations", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(before_version, 1);
        drop(before);

        // The first task-module access applies the forward-only v2-v5 migration.
        crate::audit_tasks::list_tasks(&root, None, None).unwrap();
        // Repeated reads must not reapply migrations or duplicate records.
        crate::audit_tasks::list_tasks(&root, None, None).unwrap();
        crate::project_insights::integrity(&root).unwrap();

        let db = Connection::open_with_flags(
            root.join(".audit/project.db"), OpenFlags::SQLITE_OPEN_READ_ONLY
        ).unwrap();
        let version: i64 = db.query_row(
            "SELECT MAX(version) FROM schema_migrations", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(version, 5);
        let migration_count: i64 = db.query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version IN (4,5)", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(migration_count, 2);
        let asset_count: i64 = db.query_row(
            "SELECT COUNT(*) FROM assets WHERE id=?1", [&evidence.id], |row| row.get(0)
        ).unwrap();
        let log_count: i64 = db.query_row(
            "SELECT COUNT(*) FROM daily_logs WHERE id=?1", [&log.id], |row| row.get(0)
        ).unwrap();
        let script_count: i64 = db.query_row(
            "SELECT COUNT(*) FROM sql_scripts WHERE id=?1", [&script.id], |row| row.get(0)
        ).unwrap();
        assert_eq!((asset_count, log_count, script_count), (1, 1, 1));
        drop(db);

        let reopened = open_project(&root).unwrap();
        assert_eq!(reopened.name, "旧项目迁移数据保全");
        assert_eq!(crate::asset_import::list_assets(&root).unwrap().len(), 1);
        assert_eq!(crate::daily_logs::list_daily_logs(&root).unwrap().len(), 1);
        assert_eq!(crate::sql_scripts::list_scripts(&root, None).unwrap().len(), 1);
    }

    #[test]
    fn opens_a_project_after_audit_task_schema_v5_migration() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("links-v3-project");
        project_store::create_project(&root, "证据关联迁移测试").unwrap();
        crate::audit_tasks::list_tasks(&root, None, None).unwrap();
        let opened = open_project(&root).unwrap();
        assert_eq!(opened.name, "证据关联迁移测试");
        let db = Connection::open_with_flags(&opened.database_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let version: i64 = db.query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 5);
        let v2: i64 = db.query_row("SELECT COUNT(*) FROM schema_migrations WHERE version=2", [], |r| r.get(0)).unwrap();
        assert_eq!(v2, 1);
    }

    #[test]
    fn opens_a_project_after_deliverable_schema_v2_migration() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("migrated-project");
        project_store::create_project(&root, "成果版本迁移测试").unwrap();
        crate::deliverables::list(&root).unwrap();
        let opened = open_project(&root).unwrap();
        assert_eq!(opened.name, "成果版本迁移测试");
        let db = Connection::open_with_flags(&opened.database_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let version: i64 = db.query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 2);
    }

    #[test]
    fn opening_after_schema_upgrade_preserves_existing_daily_log_data() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("legacy-data");
        project_store::create_project(&root, "迁移数据保留测试").unwrap();
        crate::daily_logs::save_daily_log(
            &root, None, "2026-12-17", "迁移前日志", "这条记录必须完整保留",
        ).unwrap();

        crate::audit_tasks::list_tasks(&root, None, None).unwrap();
        let opened = open_project(&root).unwrap();
        let logs = crate::daily_logs::list_daily_logs(&opened.path).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].title, "迁移前日志");
        assert_eq!(logs[0].content, "这条记录必须完整保留");

        let db = Connection::open_with_flags(&opened.database_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let version: i64 = db.query_row(
            "SELECT MAX(version) FROM schema_migrations", [], |row| row.get(0),
        ).unwrap();
        assert_eq!(version, 5);
    }

    #[test]
    fn returns_a_canonical_project_path() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("canonical-project");
        project_store::create_project(&root, "规范路径测试").unwrap();
        let opened = open_project(&root).unwrap();
        assert_eq!(opened.path, root.canonicalize().unwrap());
        assert!(opened.database_path.starts_with(&opened.path));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_database_symlink_that_points_outside_the_project() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let external_root = temp.path().join("external-project");
        let project = project_store::create_project(&external_root, "外部数据库").unwrap();
        let link_root = temp.path().join("linked-project");
        fs::create_dir_all(link_root.join(".audit")).unwrap();
        symlink(&project.database_path, link_root.join(".audit/project.db")).unwrap();

        let error = open_project(&link_root).unwrap_err();
        assert!(error.contains("不能使用符号链接"));
    }
 
    #[cfg(unix)]
    #[test]
    fn rejects_a_symlinked_project_metadata_directory() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let external = temp.path().join("external");
        project_store::create_project(&external, "外部元数据").unwrap();
        let linked = temp.path().join("linked");
        fs::create_dir_all(&linked).unwrap();
        symlink(external.join(".audit"), linked.join(".audit")).unwrap();

        let error = open_project(&linked).unwrap_err();
        assert!(error.contains("项目元数据目录不能是符号链接"));
    }

    #[test]
    fn canonicalizes_dotdot_segments_before_returning_project_paths() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let nested = temp.path().join("nested");
        fs::create_dir_all(&nested).unwrap();
        project_store::create_project(&root, "点路径规范化").unwrap();

        let selected = nested.join("..").join("project");
        let opened = open_project(&selected).unwrap();
        assert_eq!(opened.path, root.canonicalize().unwrap());
        assert_eq!(opened.database_path, root.join(".audit/project.db").canonicalize().unwrap());
    }

}
