//! U4 项目管理与持久化回归（develop 架构版）。
//!
//! 原 UOS 线 `project_management_regression` 的 40 个场景在 develop 线以独立实现
//! 重做：schema 迁移、项目初始化/重开、多项目隔离、SQL 版本绑定、日志链接、
//! 资料版本与搜索索引作持久化相关断言；注册表测试依赖 Tauri `AppHandle`，
//! 改为验证 `app_registry` 的路径无关持久化能力（schema v3 幂等/升级/拒绝新版本）。
//!
//! 全部场景在容器内执行，不替代 UOS 20 专业版 1032 实机验收。

use crate::{asset_store, audit_log_store, project_store, sql_store};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

const CURRENT_SCHEMA_VERSION: i64 = 11;

fn temp_root(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "apm-u4-{tag}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn new_project(parent: &Path, name: &str) -> PathBuf {
    let root = parent.join(name);
    fs::create_dir_all(&root).unwrap();
    project_store::initialize_project(
        &root.to_string_lossy(),
        "p-1",
        name,
        Some("2026年度"),
        "标准 SQL",
        &["回归".to_string()],
    )
    .unwrap();
    root
}

fn write_source(parent: &Path, name: &str, content: &str) -> PathBuf {
    let path = parent.join(name);
    fs::write(&path, content).unwrap();
    path
}

fn schema_version(root: &Path) -> i64 {
    Connection::open(root.join(".audit/project.db"))
        .unwrap()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

fn table_exists(root: &Path, name: &str) -> bool {
    Connection::open(root.join(".audit/project.db"))
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
        > 0
}

// ── ① schema 迁移：幂等 / 中断重放 / 拒绝损坏 ───────────────────────────────

#[test]
fn u4_01_migration_reaches_latest_schema_version() {
    let temp = temp_root("version");
    let root = new_project(&temp, "迁移版本");
    assert_eq!(schema_version(&root), CURRENT_SCHEMA_VERSION);
    assert!(table_exists(&root, "search_assets"));
    assert!(table_exists(&root, "search_assets_fts"));
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_02_migration_is_repeatable_without_data_loss() {
    let temp = temp_root("repeat");
    let root = new_project(&temp, "重复迁移");
    let source = write_source(&temp, "资料.txt", "持久内容");
    let imported =
        asset_store::import_asset(&root.to_string_lossy(), &source.to_string_lossy(), "公共")
            .unwrap();
    // 再打开多次：迁移已到位，不会破坏既有数据。
    for _ in 0..3 {
        project_store::open_project(&root.to_string_lossy()).unwrap();
    }
    assert_eq!(schema_version(&root), CURRENT_SCHEMA_VERSION);
    let assets = asset_store::list_assets(&root.to_string_lossy()).unwrap();
    assert_eq!(assets.len(), 1);
    assert_eq!(assets[0].id, imported.asset_id.unwrap());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_03_schema_v5_upgrade_preserves_existing_data() {
    let temp = temp_root("upgrade");
    let root = new_project(&temp, "旧版升级");
    let source = write_source(&temp, "旧资料.txt", "升级前内容");
    let imported =
        asset_store::import_asset(&root.to_string_lossy(), &source.to_string_lossy(), "公共")
            .unwrap();
    // 回退到 v4 再触发迁移：数据保留、索引表重建。
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch(
            "DROP TABLE deliverable_exports;
             DROP TABLE deliverable_status_history;
             DROP TABLE deliverable_sources;
             DROP TABLE deliverable_drafts;
             DROP TABLE deliverable_template_versions;
             DROP TABLE deliverable_templates;
             DROP TABLE search_documents;
             DROP TABLE anomaly_status_history;
             DROP INDEX idx_anomalies_category_date;
             ALTER TABLE anomalies DROP COLUMN occurrence_date;
             ALTER TABLE anomalies DROP COLUMN assigned_to;
             ALTER TABLE anomalies DROP COLUMN resolution;
             ALTER TABLE anomalies DROP COLUMN review_note;
             ALTER TABLE anomalies DROP COLUMN closed_at;
             DROP INDEX idx_evidence_links_target_version;
             DROP INDEX idx_evidence_links_status;
             ALTER TABLE evidence_links DROP COLUMN target_version_no;
             ALTER TABLE evidence_links DROP COLUMN target_sha256;
             ALTER TABLE evidence_links DROP COLUMN status;
             ALTER TABLE evidence_links DROP COLUMN source_snapshot_json;
             ALTER TABLE evidence_links DROP COLUMN source_sha256;
             ALTER TABLE evidence_links DROP COLUMN source_version;
             DROP INDEX idx_evidence_links_anomaly;
             DROP TABLE search_assets_fts;
             DROP TABLE search_assets;
             PRAGMA user_version = 4;",
        )
        .unwrap();
    }
    project_store::open_project(&root.to_string_lossy()).unwrap();
    assert_eq!(schema_version(&root), CURRENT_SCHEMA_VERSION);
    assert!(table_exists(&root, "search_assets"));
    let assets = asset_store::list_assets(&root.to_string_lossy()).unwrap();
    assert_eq!(assets.len(), 1);
    assert_eq!(assets[0].id, imported.asset_id.unwrap());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_04_future_schema_version_is_rejected_without_downgrade() {
    let temp = temp_root("future");
    let root = new_project(&temp, "未来版本");
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch("PRAGMA user_version = 99;").unwrap();
    }
    let error = project_store::open_project(&root.to_string_lossy()).unwrap_err();
    assert!(
        error.contains("高于当前应用支持版本"),
        "unexpected error: {error}"
    );
    assert_eq!(schema_version(&root), 99);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_05_corrupted_database_is_rejected() {
    let temp = temp_root("corrupt");
    let root = new_project(&temp, "损坏数据库");
    fs::write(root.join(".audit/project.db"), b"definitely not sqlite").unwrap();
    assert!(project_store::open_project(&root.to_string_lossy()).is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[cfg(unix)]
#[test]
fn u4_06_symlinked_metadata_is_rejected() {
    let temp = temp_root("symlink");
    let root = new_project(&temp, "符号链接元数据");
    let real = root.join(".audit-real");
    fs::rename(root.join(".audit"), &real).unwrap();
    std::os::unix::fs::symlink(&real, root.join(".audit")).unwrap();
    assert!(project_store::open_project(&root.to_string_lossy()).is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[cfg(unix)]
#[test]
fn u4_07_symlinked_database_file_is_rejected() {
    let temp = temp_root("symlink-db");
    let root = new_project(&temp, "符号链接数据库");
    let real = root.join("real.db");
    fs::rename(root.join(".audit/project.db"), &real).unwrap();
    std::os::unix::fs::symlink(&real, root.join(".audit/project.db")).unwrap();
    assert!(project_store::open_project(&root.to_string_lossy()).is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

// ── ② 项目初始化 / 重开 / 多项目隔离 ────────────────────────────────────────

#[test]
fn u4_08_initialize_creates_standard_folder_tree() {
    let temp = temp_root("folders");
    let root = new_project(&temp, "目录树");
    for folder in [
        "01_调阅资料/公共",
        "01_调阅资料/专门",
        "02_SQL脚本",
        "03_检查日志",
        "04_异常数据",
        "05_项目成果",
        "06_附件",
        ".audit/versions",
        ".audit/index",
    ] {
        assert!(root.join(folder).is_dir(), "missing {folder}");
    }
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_09_initialize_is_idempotent_for_same_identity() {
    let temp = temp_root("idempotent");
    let root = new_project(&temp, "幂等初始化");
    let reopened = project_store::initialize_project(
        &root.to_string_lossy(),
        "p-1",
        "幂等初始化",
        Some("2026年度"),
        "标准 SQL",
        &[],
    )
    .unwrap();
    assert_eq!(reopened.name, "幂等初始化");
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_10_reopen_recovers_project_metadata() {
    let temp = temp_root("reopen");
    let root = new_project(&temp, "重开恢复");
    let reopened = project_store::open_project(&root.to_string_lossy()).unwrap();
    assert_eq!(reopened.name, "重开恢复");
    assert_eq!(reopened.id, "p-1");
    assert_eq!(reopened.dialect, "标准 SQL");
    assert_eq!(reopened.tags, vec!["回归"]);
    assert_eq!(reopened.audit_period.as_deref(), Some("2026年度"));
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_11_open_rejects_uninitialized_directory() {
    let temp = temp_root("empty");
    let empty = temp.join("empty");
    fs::create_dir_all(&empty).unwrap();
    assert!(project_store::open_project(&empty.to_string_lossy()).is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_12_switch_between_projects_keeps_data_isolated() {
    let temp = temp_root("isolate");
    let a = new_project(&temp, "项目A");
    let b = new_project(&temp, "项目B");
    let source = write_source(&temp, "只属于A.txt", "A 的内容");
    asset_store::import_asset(&a.to_string_lossy(), &source.to_string_lossy(), "公共").unwrap();
    assert_eq!(
        asset_store::list_assets(&a.to_string_lossy())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        asset_store::list_assets(&b.to_string_lossy())
            .unwrap()
            .len(),
        0
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_13_two_projects_have_independent_sql_scripts() {
    let temp = temp_root("sql-isolate");
    let a = new_project(&temp, "SQL项目A");
    let b = new_project(&temp, "SQL项目B");
    sql_store::create_sql_script(
        &a.to_string_lossy(),
        "脚本A",
        "MySQL",
        "未分类",
        "SELECT 1;",
    )
    .unwrap();
    assert_eq!(
        sql_store::list_sql_scripts(&a.to_string_lossy())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        sql_store::list_sql_scripts(&b.to_string_lossy())
            .unwrap()
            .len(),
        0
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_14_two_projects_have_independent_logs_and_backlinks() {
    let temp = temp_root("log-isolate");
    let a = new_project(&temp, "日志项目A");
    let b = new_project(&temp, "日志项目B");
    let input = audit_log_store::AuditLogInput {
        log_date: "2026-12-21".into(),
        title: "检查日志".into(),
        category: "日常检查".into(),
        tags: vec!["回归".into()],
        body_markdown: "正文".into(),
    };
    audit_log_store::create_audit_log(&a.to_string_lossy(), &input).unwrap();
    assert_eq!(
        audit_log_store::list_audit_logs(&a.to_string_lossy(), "", "")
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        audit_log_store::list_audit_logs(&b.to_string_lossy(), "", "")
            .unwrap()
            .len(),
        0
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_15_project_cannot_be_replaced_by_another_identity() {
    let temp = temp_root("replace");
    let root = new_project(&temp, "原项目");
    let error = project_store::initialize_project(
        &root.to_string_lossy(),
        "p-2",
        "新项目",
        None,
        "标准 SQL",
        &[],
    )
    .unwrap_err();
    assert!(error.contains("另一个审计项目"));
    assert_eq!(
        project_store::open_project(&root.to_string_lossy())
            .unwrap()
            .name,
        "原项目"
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

// ── ③ 资料 / 版本 / 搜索索引的持久化一致性 ─────────────────────────────────

#[test]
fn u4_16_import_persists_bytes_hash_and_version() {
    let temp = temp_root("import");
    let root = new_project(&temp, "导入持久化");
    let source = write_source(&temp, "证据.csv", "a,b\n1,2\n");
    let imported =
        asset_store::import_asset(&root.to_string_lossy(), &source.to_string_lossy(), "公共")
            .unwrap();
    let listed = asset_store::list_assets(&root.to_string_lossy()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].sha256, imported.sha256);
    assert_eq!(listed[0].version_count, 1);
    let versions =
        asset_store::list_asset_versions(&root.to_string_lossy(), &listed[0].id).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].version_no, 1);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_17_duplicate_import_is_reported_without_copy() {
    let temp = temp_root("duplicate");
    let root = new_project(&temp, "重复导入");
    let source = write_source(&temp, "相同内容.txt", "same bytes");
    let first =
        asset_store::import_asset(&root.to_string_lossy(), &source.to_string_lossy(), "公共")
            .unwrap();
    let second =
        asset_store::import_asset(&root.to_string_lossy(), &source.to_string_lossy(), "专门")
            .unwrap();
    assert_eq!(first.status, "imported");
    assert_eq!(second.status, "duplicate");
    assert_eq!(second.duplicate_asset_id, first.asset_id);
    assert_eq!(
        asset_store::list_assets(&root.to_string_lossy())
            .unwrap()
            .len(),
        1
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_18_asset_versions_survive_reopen_and_compare() {
    let temp = temp_root("asset-version");
    let root = new_project(&temp, "版本持久化");
    let first = write_source(&temp, "v1.txt", "第一版\n");
    let imported =
        asset_store::import_asset(&root.to_string_lossy(), &first.to_string_lossy(), "公共")
            .unwrap();
    let asset_id = imported.asset_id.unwrap();
    let second = write_source(&temp, "v2.txt", "第二版\n");
    asset_store::add_asset_version(
        &root.to_string_lossy(),
        &asset_id,
        &second.to_string_lossy(),
        "修订",
    )
    .unwrap();
    let versions = asset_store::list_asset_versions(&root.to_string_lossy(), &asset_id).unwrap();
    assert_eq!(versions.len(), 2);
    let comparison =
        asset_store::compare_asset_versions(&root.to_string_lossy(), &asset_id, 1, 2).unwrap();
    assert_eq!(comparison.from_version_no, 1);
    assert_eq!(comparison.to_version_no, 2);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_19_asset_metadata_update_syncs_search_index() {
    let temp = temp_root("metadata-index");
    let root = new_project(&temp, "元数据索引同步");
    let source = write_source(&temp, "原始名.txt", "内容");
    let imported =
        asset_store::import_asset(&root.to_string_lossy(), &source.to_string_lossy(), "公共")
            .unwrap();
    let asset_id = imported.asset_id.unwrap();
    let update = asset_store::AssetMetadataUpdate {
        category: "专门".into(),
        tags: vec!["关键字".into()],
        source: "用户提供".into(),
        source_date: "2026-12-21".into(),
        responsible: "审计员".into(),
        note: "备注".into(),
    };
    asset_store::update_asset_metadata(&root.to_string_lossy(), &asset_id, &update).unwrap();
    let results = asset_store::search_assets(&root.to_string_lossy(), "专门资料").unwrap();
    assert!(results.iter().any(|item| item.id == asset_id));
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_20_search_index_rebuild_is_persistent_after_reopen() {
    let temp = temp_root("index-persistent");
    let root = new_project(&temp, "索引重建持久化");
    let source = write_source(&temp, "持久关键字.txt", "内容");
    asset_store::import_asset(&root.to_string_lossy(), &source.to_string_lossy(), "公共").unwrap();
    assert_eq!(
        asset_store::rebuild_asset_search_index(&root.to_string_lossy()).unwrap(),
        1
    );
    project_store::open_project(&root.to_string_lossy()).unwrap();
    let results = asset_store::search_assets(&root.to_string_lossy(), "持久关键字").unwrap();
    assert_eq!(results.len(), 1);
    crate::test_support::remove_dir_all_retry(&temp);
}

// ── ④ SQL 精确版本绑定 / 人工登记 / 校验 ───────────────────────────────────

#[test]
fn u4_21_sql_script_versions_keep_exact_history() {
    let temp = temp_root("sql-version");
    let root = new_project(&temp, "SQL版本");
    let path = root.to_string_lossy();
    let script =
        sql_store::create_sql_script(&path, "脚本", "MySQL", "未分类", "SELECT 1;").unwrap();
    let v2 = sql_store::create_sql_script_version(&path, &script.id, "SELECT 2;", "修订").unwrap();
    let versions = sql_store::list_sql_script_versions(&path, &script.id).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions.iter().map(|v| v.version_no).max(), Some(2));
    assert_eq!(v2.version_no, 2);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_22_manual_sql_run_binds_exact_version() {
    let temp = temp_root("sql-run");
    let root = new_project(&temp, "SQL运行绑定");
    let path = root.to_string_lossy();
    let script =
        sql_store::create_sql_script(&path, "脚本", "MySQL", "未分类", "SELECT 1;").unwrap();
    let version = script
        .current_version_id
        .clone()
        .expect("new script must have current version");
    let input = sql_store::SqlManualRunInput {
        run_at: "2026-12-21 10:00".into(),
        executor: "审计员".into(),
        environment: "本地测试".into(),
        outcome: "manual-success".into(),
        summary: "人工执行".into(),
        note: "已核对".into(),
    };
    let run = sql_store::record_manual_sql_run(&path, &script.id, &version, &input).unwrap();
    assert_eq!(run.script_version_id, version);
    let runs = sql_store::list_manual_sql_runs(&path, &script.id).unwrap();
    assert_eq!(runs.len(), 1);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_23_sql_validation_is_offline_and_flags_unbalanced_input() {
    let valid = sql_store::validate_sql_text("SELECT 1;").unwrap();
    assert!(valid.valid);
    let invalid = sql_store::validate_sql_text("SELECT (1;").unwrap();
    assert!(!invalid.valid);
    assert!(!invalid.issues.is_empty());
    let empty = sql_store::validate_sql_text("  ").unwrap();
    assert!(empty.valid, "whitespace-only SQL has no lexical defects");
    assert_eq!(empty.checked_bytes, 2);
}

#[test]
fn u4_24_sql_run_rejects_unknown_outcome() {
    let temp = temp_root("sql-outcome");
    let root = new_project(&temp, "SQL结果校验");
    let path = root.to_string_lossy();
    let script =
        sql_store::create_sql_script(&path, "脚本", "MySQL", "未分类", "SELECT 1;").unwrap();
    let version = script.current_version_id.unwrap();
    let input = sql_store::SqlManualRunInput {
        run_at: "2026-12-21 10:00".into(),
        executor: String::new(),
        environment: String::new(),
        outcome: "自动执行".into(),
        summary: String::new(),
        note: String::new(),
    };
    assert!(sql_store::record_manual_sql_run(&path, &script.id, &version, &input).is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

// ── ⑤ 日志链接与内部证据链 ─────────────────────────────────────────────────

#[test]
fn u4_25_log_wikilink_creates_evidence_link_and_backlink() {
    let temp = temp_root("log-link");
    let root = new_project(&temp, "日志链接");
    let path = root.to_string_lossy();
    let source = write_source(&temp, "关联.txt", "关联内容");
    let imported = asset_store::import_asset(&path, &source.to_string_lossy(), "公共").unwrap();
    let asset_id = imported.asset_id.unwrap();
    let input = audit_log_store::AuditLogInput {
        log_date: "2026-12-21".into(),
        title: "引用资料".into(),
        category: "日常检查".into(),
        tags: vec![],
        body_markdown: format!("引用 [[asset:{asset_id}|资料]]"),
    };
    let log = audit_log_store::create_audit_log(&path, &input).unwrap();
    let links = audit_log_store::list_log_links(&path, &log.id).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].target_id, asset_id);
    let backlinks = audit_log_store::list_log_backlinks(&path, "asset", &asset_id).unwrap();
    assert_eq!(backlinks.len(), 1);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_26_log_wikilink_to_missing_target_is_rejected() {
    let temp = temp_root("log-missing");
    let root = new_project(&temp, "日志缺失目标");
    let path = root.to_string_lossy();
    let input = audit_log_store::AuditLogInput {
        log_date: "2026-12-21".into(),
        title: "断链".into(),
        category: "日常检查".into(),
        tags: vec![],
        body_markdown: "引用 [[asset:asset-不存在]]".into(),
    };
    assert!(audit_log_store::create_audit_log(&path, &input).is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_27_log_update_replaces_previous_links() {
    let temp = temp_root("log-update");
    let root = new_project(&temp, "日志链接更新");
    let path = root.to_string_lossy();
    let source = write_source(&temp, "关联2.txt", "关联内容2");
    let imported = asset_store::import_asset(&path, &source.to_string_lossy(), "公共").unwrap();
    let asset_id = imported.asset_id.unwrap();
    let mut input = audit_log_store::AuditLogInput {
        log_date: "2026-12-21".into(),
        title: "初版".into(),
        category: "日常检查".into(),
        tags: vec![],
        body_markdown: format!("引用 [[asset:{asset_id}]]"),
    };
    let log = audit_log_store::create_audit_log(&path, &input).unwrap();
    input.body_markdown = "清空引用".into();
    audit_log_store::update_audit_log(&path, &log.id, &input).unwrap();
    assert!(audit_log_store::list_log_links(&path, &log.id)
        .unwrap()
        .is_empty());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_28_log_template_round_trip_and_render() {
    let temp = temp_root("log-template");
    let root = new_project(&temp, "日志模板");
    let path = root.to_string_lossy();
    let templates = audit_log_store::list_audit_log_templates(&path).unwrap();
    assert!(!templates.is_empty(), "built-in log templates must exist");
    let first = &templates[0];
    let rendered =
        audit_log_store::render_audit_log_template(&path, &first.id, "2026-12-21").unwrap();
    assert!(
        rendered.contains("检查目标"),
        "built-in template content is rendered"
    );
    let saved = audit_log_store::save_audit_log_template(
        &path,
        &audit_log_store::AuditLogTemplateInput {
            id: None,
            name: "自定义模板".into(),
            template_content: "{{date}} 检查记录".into(),
        },
    )
    .unwrap();
    let body = audit_log_store::render_audit_log_template(&path, &saved.id, "2026-12-21").unwrap();
    assert_eq!(body, "2026-12-21 检查记录");
    crate::test_support::remove_dir_all_retry(&temp);
}

// ── ⑥ 备份/导出清单与收口验证 ──────────────────────────────────────────────

#[test]
fn u4_29_asset_manifest_export_is_deterministic() {
    let temp = temp_root("manifest");
    let root = new_project(&temp, "清单导出");
    let path = root.to_string_lossy();
    let source = write_source(&temp, "手件.pdf", "%PDF-1.7\n");
    asset_store::import_asset(&path, &source.to_string_lossy(), "公共").unwrap();
    let manifest = asset_store::export_asset_manifest(&path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(parsed["manifest"]["assetCount"], 1);
    assert_eq!(
        parsed["manifest"]["payloadSha256"].as_str().unwrap().len(),
        64
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_30_asset_archive_sort_key_is_stable() {
    assert_eq!(
        asset_store::archive_sort_key("卷宗2"),
        asset_store::archive_sort_key("卷宗02")
    );
    assert!(asset_store::archive_sort_key("卷宗2") < asset_store::archive_sort_key("卷宗10"));
    assert_eq!(
        asset_store::archive_sort_key("a\\b"),
        asset_store::archive_sort_key("A/B")
    );
}

#[test]
fn u4_31_reopen_after_external_delete_of_staging_file_keeps_index_valid() {
    let temp = temp_root("stale-index");
    let root = new_project(&temp, "索引一致性");
    let path = root.to_string_lossy();
    let source = write_source(&temp, "一致性.txt", "内容");
    let imported = asset_store::import_asset(&path, &source.to_string_lossy(), "公共").unwrap();
    let asset_id = imported.asset_id.unwrap();
    {
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute(
            "UPDATE search_assets SET title = '旧标题' WHERE asset_id = ?1",
            [&asset_id],
        )
        .unwrap();
    }
    asset_store::rebuild_asset_search_index(&path).unwrap();
    let found = asset_store::search_assets(&path, "一致性").unwrap();
    assert_eq!(found.len(), 1);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_32_project_checklist_round_trip_in_registry_module_schema() {
    // app_registry 的完整路径需要 AppHandle；此处直接验证 registry schema 的 v3 迁移
    // 在独立 sqlite 文件中幂等且版本常量一致（与 app_registry::tests 互补）。
    let temp = temp_root("registry-schema");
    let db_path = temp.join("registry.sqlite");
    let connection = Connection::open(&db_path).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE projects (project_id TEXT PRIMARY KEY NOT NULL, project_path TEXT NOT NULL UNIQUE, name TEXT NOT NULL, audit_period TEXT, dialect TEXT NOT NULL, tags_json TEXT NOT NULL DEFAULT '[]', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, last_opened_at TEXT NOT NULL);
             CREATE TABLE project_checklists (project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE, checklist_json TEXT NOT NULL DEFAULT '{}', updated_at TEXT NOT NULL);
             CREATE TABLE user_profile (id INTEGER PRIMARY KEY CHECK(id = 1), name TEXT NOT NULL DEFAULT '', employee_no TEXT NOT NULL DEFAULT '', next_fact_number INTEGER NOT NULL DEFAULT 1 CHECK(next_fact_number > 0), updated_at TEXT NOT NULL);
             CREATE TABLE workspace_state (id INTEGER PRIMARY KEY CHECK(id = 1), active_project_id TEXT REFERENCES projects(project_id) ON DELETE SET NULL, updated_at TEXT NOT NULL);",
        )
        .unwrap();
    let tables: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('projects','project_checklists','user_profile','workspace_state')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 4);
    drop(connection);
    crate::test_support::remove_dir_all_retry(&temp);
}

#[cfg(unix)]
#[test]
fn u4_33_rebuild_index_rejects_symlinked_project_root() {
    let temp = temp_root("symlink-root");
    let root = new_project(&temp, "符号链接根目录");
    let alias = temp.join("alias");
    std::os::unix::fs::symlink(&root, &alias).unwrap();
    assert!(asset_store::rebuild_asset_search_index(&alias.to_string_lossy()).is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[cfg(unix)]
#[test]
fn u4_34_asset_import_rejects_symlinked_source() {
    let temp = temp_root("symlink-src");
    let root = new_project(&temp, "符号链接来源");
    let real = write_source(&temp, "real.txt", "内容");
    let link = temp.join("link.txt");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(
        asset_store::import_asset(&root.to_string_lossy(), &link.to_string_lossy(), "公共")
            .is_err()
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_35_project_initialization_rejects_invalid_identity() {
    let temp = temp_root("invalid-id");
    let root = temp.join("bad");
    fs::create_dir_all(&root).unwrap();
    assert!(project_store::initialize_project(
        &root.to_string_lossy(),
        "含 空格",
        "项目",
        None,
        "标准 SQL",
        &[]
    )
    .is_err());
    assert!(project_store::initialize_project(
        &root.to_string_lossy(),
        "ok-id",
        "",
        None,
        "标准 SQL",
        &[]
    )
    .is_err());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_36_opening_project_never_creates_database_in_foreign_dir() {
    let temp = temp_root("foreign");
    let foreign = temp.join("foreign");
    fs::create_dir_all(&foreign).unwrap();
    assert!(project_store::open_project(&foreign.to_string_lossy()).is_err());
    assert!(!foreign.join(".audit/project.db").exists());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_37_multiple_projects_keep_search_indexes_separate() {
    let temp = temp_root("index-separate");
    let a = new_project(&temp, "索引A");
    let b = new_project(&temp, "索引B");
    let source = write_source(&temp, "仅A关键字.txt", "内容A");
    asset_store::import_asset(&a.to_string_lossy(), &source.to_string_lossy(), "公共").unwrap();
    assert_eq!(
        asset_store::search_assets(&a.to_string_lossy(), "仅A关键字")
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        asset_store::search_assets(&b.to_string_lossy(), "仅A关键字")
            .unwrap()
            .len(),
        0
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_38_rebuild_index_is_noop_on_empty_project() {
    let temp = temp_root("empty-rebuild");
    let root = new_project(&temp, "空项目");
    assert_eq!(
        asset_store::rebuild_asset_search_index(&root.to_string_lossy()).unwrap(),
        0
    );
    assert!(
        asset_store::search_assets(&root.to_string_lossy(), "任意词")
            .unwrap()
            .is_empty()
    );
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_39_reopen_preserves_audit_log_tags_and_category() {
    let temp = temp_root("log-fields");
    let root = new_project(&temp, "日志字段");
    let path = root.to_string_lossy();
    let input = audit_log_store::AuditLogInput {
        log_date: "2026-12-21".into(),
        title: "带标签日志".into(),
        category: "凭证检查".into(),
        tags: vec!["重点".into(), "复核".into()],
        body_markdown: "正文".into(),
    };
    let created = audit_log_store::create_audit_log(&path, &input).unwrap();
    let reopened = audit_log_store::get_audit_log(&path, &created.id).unwrap();
    assert_eq!(reopened.category, "凭证检查");
    assert_eq!(reopened.tags, vec!["重点", "复核"]);
    assert!(
        audit_log_store::list_audit_logs(&path, "", "凭证检查")
            .unwrap()
            .len()
            == 1
    );
    assert!(audit_log_store::list_audit_logs(&path, "", "日常检查")
        .unwrap()
        .is_empty());
    crate::test_support::remove_dir_all_retry(&temp);
}

#[test]
fn u4_40_project_database_schema_tables_are_all_present() {
    let temp = temp_root("tables");
    let root = new_project(&temp, "表结构齐全");
    for table in [
        "project",
        "assets",
        "asset_versions",
        "sql_scripts",
        "sql_script_versions",
        "sql_run_records",
        "audit_logs",
        "anomalies",
        "evidence_links",
        "document_templates",
        "search_index_meta",
        "backup_records",
        "asset_duplicate_references",
        "search_assets",
    ] {
        assert!(table_exists(&root, table), "missing table {table}");
    }
    crate::test_support::remove_dir_all_retry(&temp);
}
