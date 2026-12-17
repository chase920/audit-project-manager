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

    let database_path = path.join(".audit").join("project.db");
    if !database_path.is_file() {
        return Err("该目录不是有效的审计项目：未找到项目数据库".into());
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

    // A successful sqlite_master read does not guarantee that every table or
    // index page is readable. Run SQLite's bounded quick check before trusting
    // project metadata, while keeping the connection strictly read-only.
    let integrity: String = connection
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|e| format!("项目数据库完整性检查失败：{e}"))?;
    if integrity != "ok" {
        return Err(format!("项目数据库完整性检查未通过：{integrity}"));
    }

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
        path: path.to_path_buf(),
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
        assert_eq!(opened.database_path, created.database_path);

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
    fn opening_project_runs_read_only_sqlite_quick_check() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("quick-check-project");
        project_store::create_project(&root, "数据库完整性检查").unwrap();

        let opened = open_project(&root).unwrap();
        let db = Connection::open_with_flags(
            &opened.database_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        ).unwrap();
        let result: String = db.query_row("PRAGMA quick_check(1)", [], |row| row.get(0)).unwrap();
        assert_eq!(result, "ok");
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

}
