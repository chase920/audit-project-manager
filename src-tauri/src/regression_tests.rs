use crate::{
    anomalies, asset_import, audit_tasks, daily_logs, deliverables, evidence_links,
    project_backup, project_open, project_store, sql_export, sql_scripts,
};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

fn new_project(parent: &Path, name: &str) -> PathBuf {
    let root = parent.join(name);
    project_store::create_project(&root, name).unwrap();
    root
}

#[test]
fn schema_upgrade_is_idempotent_and_preserves_existing_module_data() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "legacy-upgrade");

    daily_logs::save_daily_log(&root, None, "2026-12-16", "迁移前日志一", "第一条历史记录").unwrap();
    daily_logs::save_daily_log(&root, None, "2026-12-17", "迁移前日志二", "第二条历史记录").unwrap();

    let evidence_source = temp.path().join("source-evidence.txt");
    fs::write(&evidence_source, "原始证据内容").unwrap();
    let _asset = asset_import::import_asset(&root, &evidence_source, "specialized", None).unwrap();

    let script = sql_scripts::save_script(
        &root, None, "迁移前 SQL", Some("核查"), Some("Oracle"),
        "验证旧项目数据", "[]", "SELECT 1;", Some("迁移前创建"),
    ).unwrap();

    // The first call advances the schema; the second must be harmless.
    audit_tasks::list_tasks(&root, None, None).unwrap();
    audit_tasks::list_tasks(&root, None, None).unwrap();
    let opened = project_open::open_project(&root).unwrap();

    let logs = daily_logs::list_daily_logs(&opened.path).unwrap();
    assert_eq!(logs.len(), 2);
    assert!(logs.iter().any(|log| log.title == "迁移前日志一" && log.content == "第一条历史记录"));
    assert!(logs.iter().any(|log| log.title == "迁移前日志二" && log.content == "第二条历史记录"));
    assert_eq!(asset_import::list_assets(&opened.path).unwrap().len(), 1);
    assert_eq!(sql_scripts::list_versions(&opened.path, &script.id).unwrap().len(), 1);

    let db = Connection::open_with_flags(&opened.database_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let migration_count: i64 = db.query_row(
        "SELECT COUNT(*) FROM schema_migrations WHERE version BETWEEN 2 AND 5", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(migration_count, 4);
}

#[test]
fn sql_run_history_and_result_files_survive_full_project_backup_restore() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sql-backup-source");
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();

    let script = sql_scripts::save_script(
        &root, None, "客户余额核对", Some("数据核查"), Some("Oracle"),
        "核对余额汇总", "[]", "SELECT customer_id, balance FROM balances;", Some("初版"),
    ).unwrap();
    let run = sql_scripts::record_external_run(
        &root, &script.id, script.current_version_id.as_deref().unwrap(),
        Some("2026-12-17T09:00:00Z"), Some("外部数据库客户端"),
        "由审计人员在独立环境执行并登记", Some("success"), Some(480), Some(2), "返回两条记录",
    ).unwrap();
    sql_scripts::amend_run(&root, &run.id, "补充说明：已排除测试账户", "复核发现口径需说明").unwrap();

    let result_source = temp.path().join("balance-result.csv");
    fs::write(&result_source, "customer_id,balance\nC001,100\nC002,200\n").unwrap();
    let artifact = sql_scripts::add_run_artifact(&root, &run.id, &result_source).unwrap();

    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);

    let runs = sql_scripts::list_runs(&restored_root, &script.id).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].script_version_id, run.script_version_id);
    let artifacts = sql_scripts::list_run_artifacts(&restored_root, &run.id).unwrap();
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].sha256, artifact.sha256);
    assert_eq!(fs::read_to_string(restored_root.join(&artifacts[0].relative_path)).unwrap(),
        "customer_id,balance\nC001,100\nC002,200\n");
    assert_eq!(sql_export::list_amendments(&restored_root, &run.id).unwrap().len(), 1);
}

#[test]
fn task_history_and_evidence_relations_remain_append_only_after_restore() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "task-history-source");
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();

    let source = temp.path().join("audit-proof.txt");
    fs::write(&source, "被核查的原始证据").unwrap();
    let evidence = asset_import::import_asset(&root, &source, "specialized", None).unwrap();
    let task = audit_tasks::save_task(
        &root, None, "REG-RESTORE-01", "恢复后的任务历史", "数据核查", "审计人员",
        "high", None, None, "验证恢复后历史不可修改", "",
    ).unwrap();
    audit_tasks::change_status(&root, &task.id, "in_progress", "开始测试").unwrap();
    audit_tasks::link_evidence(&root, &task.id, &evidence.id).unwrap();

    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);
    let events = audit_tasks::list_events(&restored_root, &task.id).unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(audit_tasks::list_evidence(&restored_root, &task.id).unwrap().len(), 1);

    let db = Connection::open(restored_root.join(".audit/project.db")).unwrap();
    assert!(db.execute(
        "UPDATE audit_task_events SET note='tampered' WHERE task_id=?1", [&task.id],
    ).is_err());
}

#[test]
fn backup_restore_preserves_anomaly_deliverable_log_and_typed_evidence_graph() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "cross-module-graph-source");
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();

    let evidence_source = temp.path().join("cross-module-evidence.txt");
    fs::write(&evidence_source, "原始审计证据").unwrap();
    let asset = asset_import::import_asset(&root, &evidence_source, "specialized", None).unwrap();

    let log = daily_logs::save_daily_log(
        &root, None, "2026-12-17", "跨模块工作记录", "记录异常核查及成果归档"
    ).unwrap();
    daily_logs::link_asset_to_log(&root, &log.id, &asset.id).unwrap();

    let anomaly = anomalies::save_anomaly(
        &root, None, "账面余额与明细不一致", Some("数据准确性"), "open", "抽样核对发现差异"
    ).unwrap();
    anomalies::link_evidence(&root, &anomaly.id, &asset.id).unwrap();

    let deliverable_source = temp.path().join("review-conclusion.md");
    fs::write(&deliverable_source, "# 复核结论\n已完成抽样复核。").unwrap();
    let deliverable = deliverables::save(
        &root, None, "余额差异复核结论", "draft", "归档复核结论",
        &deliverable_source, Some("首次归档")
    ).unwrap();

    evidence_links::create_link(
        &root, "asset", &asset.id, "anomaly", &anomaly.id, "supports"
    ).unwrap();
    evidence_links::create_link(
        &root, "daily_log", &log.id, "deliverable", &deliverable.id, "references"
    ).unwrap();

    let backup = project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);

    assert_eq!(daily_logs::list_daily_logs(&restored_root).unwrap().len(), 1);
    assert_eq!(daily_logs::list_log_assets(&restored_root, &log.id).unwrap().len(), 1);
    assert_eq!(anomalies::list_anomalies(&restored_root, None, None).unwrap().len(), 1);
    assert_eq!(anomalies::list_evidence(&restored_root, &anomaly.id).unwrap().len(), 1);
    assert_eq!(deliverables::list(&restored_root).unwrap().len(), 1);
    assert_eq!(deliverables::versions(&restored_root, &deliverable.id).unwrap().len(), 1);

    let links = evidence_links::list_links(&restored_root).unwrap();
    assert!(links.len() >= 2, "restored graph should retain both explicit relationships");
    assert!(links.iter().any(|link| link.source_type == "asset"
        && link.source_id == asset.id && link.target_type == "anomaly"
        && link.target_id == anomaly.id && link.relation == "supports"));
    assert!(links.iter().any(|link| link.source_type == "daily_log"
        && link.source_id == log.id && link.target_type == "deliverable"
        && link.target_id == deliverable.id && link.relation == "references"));
}

#[cfg(unix)]
#[test]
fn backup_rejects_symlinked_project_entries_without_creating_partial_output() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "symlink-source");
    let backup_parent = temp.path().join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let outside = temp.path().join("outside-secret.txt");
    fs::write(&outside, "不得被备份跟随读取").unwrap();
    symlink(&outside, root.join("linked-secret.txt")).unwrap();

    let error = project_backup::create_backup(&root, &backup_parent).unwrap_err();
    assert!(error.contains("符号链接"));
    assert_eq!(fs::read_dir(&backup_parent).unwrap().count(), 0);
}


#[cfg(unix)]
#[test]
fn opening_project_rejects_symlinked_metadata_directory() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "symlinked-metadata");
    let metadata = root.join(".audit");
    let real_metadata = root.join(".audit-real");
    fs::rename(&metadata, &real_metadata).unwrap();
    symlink(&real_metadata, &metadata).unwrap();

    let error = project_open::open_project(&root).unwrap_err();
    assert!(error.contains("符号链接"));
}

#[cfg(unix)]
#[test]
fn opening_project_rejects_symlinked_database_file() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "symlinked-database");
    let database = root.join(".audit/project.db");
    let real_database = root.join(".audit/project.db-real");
    fs::rename(&database, &real_database).unwrap();
    symlink(&real_database, &database).unwrap();

    let error = project_open::open_project(&root).unwrap_err();
    assert!(error.contains("符号链接"));
}

#[test]
fn opening_project_rejects_a_future_schema_version_without_migrating_it() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "future-schema");
    let database = root.join(".audit/project.db");
    let db = Connection::open(&database).unwrap();
    let original_version: i64 = db.query_row(
        "SELECT MAX(version) FROM schema_migrations", [], |row| row.get(0),
    ).unwrap();
    db.execute(
        "UPDATE schema_migrations SET version = 99 WHERE version = ?1",
        [original_version],
    ).unwrap();
    drop(db);

    let error = project_open::open_project(&root).unwrap_err();
    assert!(error.contains("暂不支持"));
    let db = Connection::open_with_flags(
        &database, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).unwrap();
    let stored_version: i64 = db.query_row(
        "SELECT MAX(version) FROM schema_migrations", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(stored_version, 99, "opening must not rewrite a future schema");
}
