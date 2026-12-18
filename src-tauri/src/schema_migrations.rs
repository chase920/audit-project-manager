use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;

pub const CURRENT_SCHEMA_VERSION: i64 = 5;

/// Upgrade a validated project through the existing forward-only v2-v5 migrations.
/// The module-specific migration steps remain the single source of truth; this
/// coordinator guarantees they run in dependency order before the project is used.
pub fn migrate_project(project: &Path) -> Result<i64, String> {
    if !project.is_absolute() {
        return Err("项目目录必须是绝对路径".into());
    }
    let metadata = fs::symlink_metadata(project)
        .map_err(|e| format!("无法访问项目目录：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目路径必须是普通目录，不能是符号链接".into());
    }
    let root = project.canonicalize()
        .map_err(|e| format!("无法解析项目目录：{e}"))?;
    let audit_dir = root.join(".audit");
    let audit_metadata = fs::symlink_metadata(&audit_dir)
        .map_err(|e| format!("无法访问项目元数据目录：{e}"))?;
    if audit_metadata.file_type().is_symlink() || !audit_metadata.is_dir() {
        return Err("项目元数据目录必须是普通目录，不能是符号链接".into());
    }
    let database_path = audit_dir.join("project.db");
    let database_metadata = fs::symlink_metadata(&database_path)
        .map_err(|e| format!("无法访问项目数据库：{e}"))?;
    if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
        return Err("项目数据库必须是普通文件，不能是符号链接".into());
    }

    // Preflight the version read-only so an unknown future schema is never
    // modified by an older module migration before it can reject the project.
    let preflight = Connection::open_with_flags(&database_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("无法只读检查项目数据库：{e}"))?;
    let initial_version: i64 = preflight.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    ).map_err(|e| format!("项目数据库结构版本不可读取：{e}"))?;
    if !(1..=CURRENT_SCHEMA_VERSION).contains(&initial_version) {
        return Err(format!("暂不支持项目数据库版本：{initial_version}"));
    }
    drop(preflight);

    // This call executes the ordered chain: deliverables v2, evidence links v3,
    // audit tasks v4, and append-only task history guards v5.
    crate::audit_tasks::ensure_schema(&root)?;

    let db = Connection::open_with_flags(&database_path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| format!("无法打开项目数据库进行结构升级：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("无法启用数据库外键约束：{e}"))?;
    let version: i64 = db.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    ).map_err(|e| format!("读取项目数据库版本失败：{e}"))?;
    if version != CURRENT_SCHEMA_VERSION {
        return Err(format!("项目数据库升级未达到当前版本：期望 {CURRENT_SCHEMA_VERSION}，实际 {version}"));
    }

    let mut foreign_keys = db.prepare("PRAGMA foreign_key_check")
        .map_err(|e| format!("准备数据库外键检查失败：{e}"))?;
    let mut violations = foreign_keys.query([])
        .map_err(|e| format!("执行数据库外键检查失败：{e}"))?;
    if violations.next().map_err(|e| format!("读取数据库外键检查结果失败：{e}"))?.is_some() {
        return Err("项目数据库存在外键完整性问题，已停止升级".into());
    }

    let integrity: String = db.query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|e| format!("项目数据库完整性检查失败：{e}"))?;
    if integrity != "ok" {
        return Err(format!("项目数据库完整性检查未通过：{integrity}"));
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{deliverables, evidence_links, project_store};

    fn version(root: &Path) -> i64 {
        Connection::open(root.join(".audit/project.db")).unwrap()
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn upgrades_a_new_project_from_v1_to_current_schema_and_is_idempotent() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("v1-project");
        project_store::create_project(&root, "v1 升级").unwrap();
        assert_eq!(version(&root), 1);

        assert_eq!(migrate_project(&root).unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(version(&root), CURRENT_SCHEMA_VERSION);
        assert_eq!(migrate_project(&root).unwrap(), CURRENT_SCHEMA_VERSION);
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        let migrations: i64 = db.query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| row.get(0)).unwrap();
        assert_eq!(migrations, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn upgrades_v2_and_preserves_existing_deliverables() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("v2-project");
        project_store::create_project(&root, "v2 升级").unwrap();
        deliverables::list(&root).unwrap();
        assert_eq!(version(&root), 2);
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute("INSERT INTO deliverables(id,title,status,description) VALUES ('del-legacy','历史成果','draft','保留内容')", []).unwrap();
        drop(db);

        migrate_project(&root).unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        let title: String = db.query_row("SELECT title FROM deliverables WHERE id='del-legacy'", [], |row| row.get(0)).unwrap();
        assert_eq!(title, "历史成果");
    }

    #[test]
    fn upgrades_v3_and_preserves_existing_evidence_links() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("v3-project");
        project_store::create_project(&root, "v3 升级").unwrap();
        deliverables::list(&root).unwrap();
        evidence_links::ensure_legacy_schema(&root).unwrap();
        assert_eq!(version(&root), 3);
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute("INSERT INTO links(id,source_type,source_id,target_type,target_id,relation) VALUES ('legacy-link','asset','a1','daily_log','l1','related')", []).unwrap();
        drop(db);

        migrate_project(&root).unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        let count: i64 = db.query_row("SELECT COUNT(*) FROM links WHERE id='legacy-link'", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn upgrades_v4_by_reapplying_the_append_only_history_guard() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("v4-project");
        project_store::create_project(&root, "v4 升级").unwrap();
        crate::audit_tasks::ensure_schema(&root).unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch("DROP TRIGGER audit_task_events_no_update; DROP TRIGGER audit_task_events_no_delete; DELETE FROM schema_migrations WHERE version=5;").unwrap();
        drop(db);
        assert_eq!(version(&root), 4);

        migrate_project(&root).unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        let triggers: i64 = db.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='trigger' AND name IN ('audit_task_events_no_update','audit_task_events_no_delete')", [], |row| row.get(0)).unwrap();
        assert_eq!(triggers, 2);
        assert_eq!(version(&root), 5);
    }

    #[test]
    fn rejects_unknown_future_schema_without_mutating_it() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("future-project");
        project_store::create_project(&root, "未来版本").unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute("INSERT INTO schema_migrations(version) VALUES (6)", []).unwrap();
        drop(db);

        let error = migrate_project(&root).unwrap_err();
        assert!(error.contains("暂不支持"));
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        let deliverable_table: i64 = db.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='deliverable_versions'",
            [],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(deliverable_table, 0);
        assert_eq!(version(&root), 6);
    }

    #[test]
    fn validates_paths_before_running_any_migration() {
        let temp = tempfile::tempdir().unwrap();
        let error = migrate_project(Path::new("relative/project")).unwrap_err();
        assert!(error.contains("绝对路径"));
        let empty = temp.path().join("not-a-project");
        fs::create_dir(&empty).unwrap();
        assert!(migrate_project(&empty).is_err());
    }
}
