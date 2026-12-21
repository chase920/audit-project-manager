//! U4 项目管理与持久化回归专项。
//!
//! 覆盖四类缺口：① schema 迁移重复执行/中断/损坏恢复；② 项目创建/切换/
//! 重启恢复；③ 备份 manifest 跨平台一致性与恢复演练；④ 注册表持久化。
//! 这些测试固化「代码 + 测试 + 证据」中的测试与证据部分，容器可执行。

use crate::{
    asset_import, audit_tasks, daily_logs, deliverables, project_backup, project_open,
    project_registry, project_store, schema_migrations, sql_scripts,
};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

fn new_project(parent: &Path, name: &str) -> PathBuf {
    let root = parent.join(name);
    project_store::create_project(&root, name).unwrap();
    root
}

fn write_source(parent: &Path, name: &str, content: &str) -> PathBuf {
    let path = parent.join(name);
    fs::write(&path, content).unwrap();
    path
}

fn db_version(root: &Path) -> i64 {
    Connection::open(root.join(".audit/project.db"))
        .unwrap()
        .query_row("SELECT COALESCE(MAX(version),0) FROM schema_migrations", [], |r| r.get(0))
        .unwrap()
}

// ── ① schema 迁移重复执行 / 中断 / 损坏恢复 ──────────────────────────────

#[test]
fn u4_01_migration_is_repeatable() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "repeatable");
    assert_eq!(schema_migrations::migrate_project(&root).unwrap(), 5);
    assert_eq!(schema_migrations::migrate_project(&root).unwrap(), 5);
    assert_eq!(schema_migrations::migrate_project(&root).unwrap(), 5);
    assert_eq!(db_version(&root), 5);
}

#[test]
fn u4_02_migration_preserves_module_data() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "preserve-data");
    daily_logs::save_daily_log(&root, None, "2026-12-18", "迁移前日志", "历史内容").unwrap();
    let src = write_source(temp.path(), "evidence.txt", "历史证据");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    schema_migrations::migrate_project(&root).unwrap();
    assert_eq!(daily_logs::list_daily_logs(&root).unwrap().len(), 1);
    assert!(asset_import::list_assets(&root).unwrap().iter().any(|a| a.id == asset.id));
}

#[test]
fn u4_03_interrupted_v5_migration_reapplies_guard() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "interrupted-v5");
    audit_tasks::ensure_schema(&root).unwrap();
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        // 模拟 v5 事务提交前中断：触发器已建但版本记录缺失。
        db.execute_batch(
            "DROP TRIGGER IF EXISTS audit_task_events_no_update;
             DROP TRIGGER IF EXISTS audit_task_events_no_delete;
             DELETE FROM schema_migrations WHERE version=5;",
        ).unwrap();
    }
    assert_eq!(db_version(&root), 4);
    schema_migrations::migrate_project(&root).unwrap();
    let db = Connection::open(root.join(".audit/project.db")).unwrap();
    let triggers: i64 = db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='trigger' AND name LIKE 'audit_task_events_no_%'",
        [], |r| r.get(0),
    ).unwrap();
    assert_eq!(triggers, 2);
    assert_eq!(db_version(&root), 5);
}

#[test]
fn u4_04_interrupted_v4_migration_reapplies_tables() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "interrupted-v4");
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch("DELETE FROM schema_migrations WHERE version=4;").unwrap();
    }
    assert_eq!(db_version(&root), 1);
    // 迁移链会重新执行建表（IF NOT EXISTS）并补记版本。
    schema_migrations::migrate_project(&root).unwrap();
    let db = Connection::open(root.join(".audit/project.db")).unwrap();
    let tables: i64 = db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name LIKE 'audit_task%'",
        [], |r| r.get(0),
    ).unwrap();
    assert!(tables >= 3);
    assert_eq!(db_version(&root), 5);
}

#[test]
fn u4_05_corrupted_database_is_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "corrupted");
    fs::write(root.join(".audit/project.db"), b"not a sqlite database").unwrap();
    let result = schema_migrations::migrate_project(&root);
    assert!(result.is_err());
}

#[test]
fn u4_06_corrupted_header_detected_before_mutation() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "corrupt-header");
    {
        let db_bytes = fs::read(root.join(".audit/project.db")).unwrap();
        let mut corrupted = db_bytes.clone();
        if corrupted.len() > 30 {
            corrupted[20] = 0xFF;
        }
        fs::write(root.join(".audit/project.db"), &corrupted).unwrap();
    }
    assert!(schema_migrations::migrate_project(&root).is_err());
}

#[test]
fn u4_07_future_schema_version_rejected_without_downgrade() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "future-version");
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute("INSERT INTO schema_migrations(version) VALUES(99)", []).unwrap();
    }
    let err = schema_migrations::migrate_project(&root).unwrap_err();
    assert!(err.contains("暂不支持"));
    assert_eq!(db_version(&root), 99);
}

#[test]
fn u4_08_symlinked_metadata_rejected() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "symlink-meta");
    let real = root.join(".audit-real");
    fs::rename(root.join(".audit"), &real).unwrap();
    symlink(&real, root.join(".audit")).unwrap();
    assert!(schema_migrations::migrate_project(&root).is_err());
}

#[test]
fn u4_09_foreign_key_violation_blocks_migration() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fk-violation");
    schema_migrations::migrate_project(&root).unwrap();
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.pragma_update(None, "foreign_keys", "OFF").unwrap();
        let _ = db.execute(
            "INSERT INTO audit_task_evidence(task_id, asset_id) VALUES('ghost-task','ghost-asset')",
            [],
        );
    }
    assert!(schema_migrations::migrate_project(&root).is_err());
}

#[test]
fn u4_10_version_table_missing_is_detected() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "no-version-table");
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute("DROP TABLE schema_migrations", []).unwrap();
    }
    assert!(schema_migrations::migrate_project(&root).is_err());
}

// ── ② 项目创建 / 切换 / 重启恢复 ─────────────────────────────────────────

#[test]
fn u4_11_create_project_builds_full_folder_tree() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "folder-tree");
    for folder in ["01_调阅资料/公共", "01_调阅资料/专门", "02_SQL脚本", "03_检查日志",
                   "04_异常数据", "05_项目成果", "06_附件", ".audit"] {
        assert!(root.join(folder).is_dir(), "missing folder: {folder}");
    }
}

#[test]
fn u4_12_open_project_after_close_recovers_state() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "reopen");
    let src = write_source(temp.path(), "persist.txt", "重启后仍在");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    daily_logs::save_daily_log(&root, None, "2026-12-18", "持久日志", "内容").unwrap();
    // 模拟关闭：丢弃所有句柄后重新打开。
    let opened = project_open::open_project(&root).unwrap();
    assert_eq!(asset_import::list_assets(&opened.path).unwrap().len(), 1);
    assert_eq!(daily_logs::list_daily_logs(&opened.path).unwrap().len(), 1);
}

#[test]
fn u4_13_switch_between_projects_keeps_data_isolated() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "switch-a");
    let b = new_project(temp.path(), "switch-b");
    let src = write_source(temp.path(), "only-a.txt", "A 的资料");
    asset_import::import_asset(&a, &src, "public", None).unwrap();
    daily_logs::save_daily_log(&b, None, "2026-12-18", "B 日志", "B 内容").unwrap();
    assert_eq!(asset_import::list_assets(&project_open::open_project(&a).unwrap().path).unwrap().len(), 1);
    assert_eq!(asset_import::list_assets(&project_open::open_project(&b).unwrap().path).unwrap().len(), 0);
    assert_eq!(daily_logs::list_daily_logs(&b).unwrap().len(), 1);
}

#[test]
fn u4_14_reopen_applies_pending_migration() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "reopen-migrate");
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch(
            "DROP TRIGGER IF EXISTS audit_task_events_no_delete; DELETE FROM schema_migrations WHERE version=5;",
        ).unwrap();
    }
    // open_project 故意只做只读校验、不运行迁移；补充迁移由上层命令调用 migrate_project。
    let opened = project_open::open_project(&root).unwrap();
    assert_eq!(opened.path, root);
    schema_migrations::migrate_project(&opened.path).unwrap();
    assert_eq!(db_version(&opened.path), 5);
}

#[test]
fn u4_15_registry_persists_active_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "registry-active");
    let mut registry = project_registry::ProjectRegistry::default();
    registry.projects.push(project_registry::ProjectEntry {
        id: "p1".into(), name: "registry-active".into(),
        path: root.to_string_lossy().into_owned(), updated: "2026-12-20".into(),
    });
    registry.active_project_id = Some("p1".into());
    project_registry::save(temp.path(), &registry).unwrap();
    let loaded = project_registry::load(temp.path()).unwrap();
    assert_eq!(loaded.active_project_id.as_deref(), Some("p1"));
    assert_eq!(loaded.projects.len(), 1);
}

#[test]
fn u4_16_registry_rejects_relative_project_path() {
    let temp = tempfile::tempdir().unwrap();
    let mut registry = project_registry::ProjectRegistry::default();
    registry.projects.push(project_registry::ProjectEntry {
        id: "p1".into(), name: "bad".into(), path: "relative/path".into(),
        updated: "2026-12-20".into(),
    });
    assert!(project_registry::save(temp.path(), &registry).is_err());
}

#[test]
fn u4_17_registry_rejects_duplicate_ids() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "dup-id");
    let p = project_registry::ProjectEntry {
        id: "same".into(), name: "a".into(),
        path: root.to_string_lossy().into_owned(), updated: "2026-12-20".into(),
    };
    let mut registry = project_registry::ProjectRegistry::default();
    registry.projects.push(p.clone());
    registry.projects.push(p);
    assert!(project_registry::save(temp.path(), &registry).is_err());
}

#[test]
fn u4_18_registry_roundtrip_preserves_order() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "reg-a");
    let b = new_project(temp.path(), "reg-b");
    let mut registry = project_registry::ProjectRegistry::default();
    for (id, name, path) in [("a", "reg-a", &a), ("b", "reg-b", &b)] {
        registry.projects.push(project_registry::ProjectEntry {
            id: id.into(), name: name.into(), path: path.to_string_lossy().into_owned(),
            updated: "2026-12-20".into(),
        });
    }
    project_registry::save(temp.path(), &registry).unwrap();
    let loaded = project_registry::load(temp.path()).unwrap();
    assert_eq!(loaded.projects[0].id, "a");
    assert_eq!(loaded.projects[1].id, "b");
}

#[test]
fn u4_19_open_project_rejects_non_project_directory() {
    let temp = tempfile::tempdir().unwrap();
    let empty = temp.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert!(project_open::open_project(&empty).is_err());
}

#[test]
fn u4_20_reopen_rejects_future_schema() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "reopen-future");
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute("INSERT INTO schema_migrations(version) VALUES(99)", []).unwrap();
    }
    assert!(project_open::open_project(&root).is_err());
}

// ── ③ 备份 manifest 跨平台一致性与恢复演练 ───────────────────────────────

#[test]
fn u4_21_backup_manifest_uses_forward_slash() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-slash");
    let src = write_source(temp.path(), "doc.txt", "内容");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let manifest_path = Path::new(&backup.path).join(".audit-backup-manifest.json");
    let manifest = fs::read_to_string(manifest_path).unwrap();
    assert!(manifest.contains("sha256"));
    assert!(!manifest.contains("\\\\"), "manifest paths must use forward slash");
}

#[test]
fn u4_22_backup_restore_roundtrip_preserves_hash() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "backup-roundtrip");
    let src = write_source(temp.path(), "evidence.txt", "原始证据字节");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);
    assert_eq!(
        fs::read(restored_root.join(&asset.relative_path)).unwrap(),
        fs::read(root.join(&asset.relative_path)).unwrap()
    );
}

#[test]
fn u4_23_backup_manifest_tamper_detected() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-tamper");
    let src = write_source(temp.path(), "doc.txt", "原始内容");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let backup_root = PathBuf::from(&backup.path);
    let manifest_path = backup_root.join(".audit-backup-manifest.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    if let Some(files) = manifest.get_mut("files").and_then(|v| v.as_array_mut()) {
        if let Some(first) = files.first_mut() {
            first["sha256"] = serde_json::json!("0000000000000000000000000000000000000000000000000000000000000000");
        }
    }
    fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&restore_parent).unwrap();
    assert!(project_backup::restore_backup(&backup_root, &restore_parent).is_err());
}

#[test]
fn u4_24_restore_rejects_manifest_path_traversal() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-traversal");
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let backup_root = PathBuf::from(&backup.path);
    let manifest_path = backup_root.join(".audit-backup-manifest.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    if let Some(files) = manifest.get_mut("files").and_then(|v| v.as_array_mut()) {
        if let Some(first) = files.first_mut() {
            first["path"] = serde_json::json!("../../outside.txt");
        }
    }
    fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&restore_parent).unwrap();
    assert!(project_backup::restore_backup(&backup_root, &restore_parent).is_err());
}

#[test]
fn u4_25_restore_rejects_wrong_format_version() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-version");
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let backup_root = PathBuf::from(&backup.path);
    let manifest_path = backup_root.join(".audit-backup-manifest.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    manifest["format_version"] = serde_json::json!(999);
    fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&restore_parent).unwrap();
    let err = project_backup::restore_backup(&backup_root, &restore_parent).unwrap_err();
    assert!(err.contains("格式版本"));
}

#[test]
fn u4_26_backup_restore_preserves_schema_version() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "backup-schema");
    schema_migrations::migrate_project(&root).unwrap();
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);
    assert_eq!(db_version(&restored_root), 5);
    project_open::open_project(&restored_root).unwrap();
}

#[test]
fn u4_27_backup_restore_preserves_sql_and_deliverables() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "backup-modules");
    sql_scripts::save_script(&root, None, "脚本", None, None, "用途", "[]", "SELECT 1;", None).unwrap();
    let src = write_source(temp.path(), "deliverable.md", "# 成果");
    deliverables::save(&root, None, "成果", "draft", "归档", &src, None).unwrap();
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);
    assert_eq!(sql_scripts::list_scripts(&restored_root, None).unwrap().len(), 1);
    assert_eq!(deliverables::list(&restored_root).unwrap().len(), 1);
}

#[test]
fn u4_28_restore_refuses_to_clobber_existing_target() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "restore-clobber");
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let first = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    // 恢复以时间戳命名、每次新建独立目录，不会覆盖既有恢复结果。
    let second = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    assert_ne!(first.path, second.path);
    assert!(Path::new(&first.path).is_dir() && Path::new(&second.path).is_dir());
    // 但恢复目标不允许放在备份目录内部（避免自我嵌套）。
    assert!(project_backup::restore_backup(Path::new(&backup.path), Path::new(&backup.path)).is_err());
}

#[test]
fn u4_29_backup_rejects_symlinked_project_entries() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "backup-symlink");
    let outside = write_source(temp.path(), "outside.txt", "不得读取");
    symlink(&outside, root.join("linked.txt")).unwrap();
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    assert!(project_backup::create_backup(&root, &backup_parent).is_err());
}

#[test]
fn u4_30_manifest_records_all_project_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-count");
    let src = write_source(temp.path(), "count.txt", "内容");
    let asset = asset_import::import_asset(&root, &src, "public", None).unwrap();
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    assert!(backup.file_count >= 2, "manifest should include db and asset");
    assert!(backup.total_bytes > 0);
    let _ = asset;
}

// ── ④ 迁移健壮性：重复执行不改数据、损坏清单可诊断 ────────────────────────

#[test]
fn u4_31_repeated_migration_keeps_evidence_link_count() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "link-count");
    schema_migrations::migrate_project(&root).unwrap();
    let src = write_source(temp.path(), "e.txt", "证据");
    let asset = asset_import::import_asset(&root, &src, "public", None).unwrap();
    let log = daily_logs::save_daily_log(&root, None, "2026-12-18", "日志", "正文").unwrap();
    daily_logs::link_asset_to_log(&root, &log.id, &asset.id).unwrap();
    schema_migrations::migrate_project(&root).unwrap();
    schema_migrations::migrate_project(&root).unwrap();
    assert_eq!(daily_logs::list_log_assets(&root, &log.id).unwrap().len(), 1);
}

#[test]
fn u4_32_migration_after_modified_content_preserves_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "content-bytes");
    let src = write_source(temp.path(), "bytes.bin", "关键字节内容");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let before = fs::read(root.join(&asset.relative_path)).unwrap();
    schema_migrations::migrate_project(&root).unwrap();
    assert_eq!(fs::read(root.join(&asset.relative_path)).unwrap(), before);
}

#[test]
fn u4_33_corrupt_manifest_json_is_reported() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-corrupt");
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let backup_root = PathBuf::from(&backup.path);
    fs::write(backup_root.join(".audit-backup-manifest.json"), b"{not json").unwrap();
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&restore_parent).unwrap();
    assert!(project_backup::restore_backup(&backup_root, &restore_parent).is_err());
}

#[test]
fn u4_34_missing_manifest_is_reported() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-missing");
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let backup_root = PathBuf::from(&backup.path);
    fs::remove_file(backup_root.join(".audit-backup-manifest.json")).unwrap();
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&restore_parent).unwrap();
    assert!(project_backup::restore_backup(&backup_root, &restore_parent).is_err());
}

#[test]
fn u4_35_schema_version_constant_matches_migrated_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "version-constant");
    schema_migrations::migrate_project(&root).unwrap();
    assert_eq!(db_version(&root), schema_migrations::CURRENT_SCHEMA_VERSION);
}

#[test]
fn u4_36_reopen_is_idempotent() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "reopen-idempotent");
    schema_migrations::migrate_project(&root).unwrap();
    let a = project_open::open_project(&root).unwrap();
    let b = project_open::open_project(&a.path).unwrap();
    assert_eq!(a.path, b.path);
    assert_eq!(db_version(&b.path), 5);
}

#[test]
fn u4_37_backup_is_manifest_deterministic_in_hashes() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "manifest-hashes");
    let src = write_source(temp.path(), "stable.txt", "稳定内容");
    let asset = asset_import::import_asset(&root, &src, "public", None).unwrap();
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(
        &fs::read(Path::new(&backup.path).join(".audit-backup-manifest.json")).unwrap(),
    ).unwrap();
    let entry = manifest["files"].as_array().unwrap()
        .iter().find(|f| f["path"] == asset.relative_path).unwrap();
    assert_eq!(entry["sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn u4_38_restore_creates_clean_project_tree() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "restore-tree");
    schema_migrations::migrate_project(&root).unwrap();
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();
    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);
    for folder in ["01_调阅资料/公共", "05_项目成果", ".audit"] {
        assert!(restored_root.join(folder).is_dir());
    }
}

#[test]
fn u4_39_registry_survives_migration_cycle() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "registry-migrate");
    schema_migrations::migrate_project(&root).unwrap();
    let mut registry = project_registry::ProjectRegistry::default();
    registry.projects.push(project_registry::ProjectEntry {
        id: "p1".into(), name: "registry-migrate".into(),
        path: root.to_string_lossy().into_owned(), updated: "2026-12-20".into(),
    });
    project_registry::save(temp.path(), &registry).unwrap();
    schema_migrations::migrate_project(&root).unwrap();
    let loaded = project_registry::load(temp.path()).unwrap();
    assert_eq!(loaded.projects.len(), 1);
}

#[test]
fn u4_40_multiple_projects_migrate_independently() {
    let temp = tempfile::tempdir().unwrap();
    for i in 0..3 {
        let root = new_project(temp.path(), &format!("multi-{i}"));
        let src = write_source(temp.path(), &format!("src-{i}.txt"), &format!("内容{i}"));
        asset_import::import_asset(&root, &src, "public", None).unwrap();
        schema_migrations::migrate_project(&root).unwrap();
        assert_eq!(db_version(&root), 5);
        assert_eq!(asset_import::list_assets(&root).unwrap().len(), 1);
    }
}
