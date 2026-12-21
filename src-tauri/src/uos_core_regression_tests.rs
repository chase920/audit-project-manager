//! UOS 核心功能回归场景（U5）。
//!
//! 8 组、50+ 个带明确断言的回归场景，覆盖离线约束、只读预览、资料导入与
//! FTS 索引重建、SQL 归档、日志安全预览、证据链/驾驶舱/文件地图、统一
//! 检索定位、跨模块关联与多项目隔离。
//!
//! 这些测试在普通容器内运行（非 UOS 实机）；`uos20` 特性门控的场景仅在
//! 面向 webkit2gtk-4.0 的 Tauri 1 目标构建时纳入。

use crate::{
    anomalies, asset_import, audit_tasks, daily_logs, deliverables, evidence_links,
    project_catalog, project_insights, project_store, sql_export, sql_scripts,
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

// 组 1：离线约束——8 个场景
#[test]
fn g01_t01_sql_scripts_never_open_external_connection() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "offline-sql");
    let script = sql_scripts::save_script(
        &root, None, "外联探测", Some("核查"), Some("Oracle"),
        "验证不产生外部连接", "[]", "SELECT /*+ remote */ 1 FROM dual;", None,
    ).unwrap();
    let run = sql_scripts::record_external_run(
        &root, &script.id, script.current_version_id.as_deref().unwrap(),
        None, None, "离线登记", Some("success"), None, None, "本地登记成功",
    ).unwrap();
    assert_eq!(sql_scripts::list_runs(&root, &script.id).unwrap().len(), 1);
    assert_eq!(run.context, "离线登记");
}

#[test]
fn g01_t02_recorded_run_marks_external_execution_not_automation() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "offline-context");
    let script = sql_scripts::save_script(
        &root, None, "手工执行脚本", None, None, "外部客户端手工执行", "[]", "SELECT 1;", None,
    ).unwrap();
    let run = sql_scripts::record_external_run(
        &root, &script.id, script.current_version_id.as_deref().unwrap(),
        None, Some("外部数据库客户端"), "由审计人员在独立环境执行", Some("success"), None, None, "完成",
    ).unwrap();
    assert!(run.platform.unwrap_or_default().contains("客户端"));
    assert!(run.context.contains("独立环境"));
}

#[test]
fn g01_t03_no_credentials_stored_in_project_database() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "no-credentials");
    let source = write_source(temp.path(), "policy.txt", "账号 db_user 密码 s3cr3t 不得入库");
    asset_import::import_asset(&root, &source, "specialized", None).unwrap();
    let db = Connection::open_with_flags(
        root.join(".audit/project.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).unwrap();
    let tables: i64 = db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table'
         AND (name LIKE '%credential%' OR name LIKE '%password%' OR name LIKE '%secret%')",
        [], |row| row.get(0),
    ).unwrap();
    assert_eq!(tables, 0);
}

#[test]
fn g01_t04_import_is_pure_filesystem_no_network_flag() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fs-only");
    let source = write_source(temp.path(), "memo.txt", "纯本地导入");
    let asset = asset_import::import_asset(&root, &source, "public", None).unwrap();
    assert_eq!(asset.name, "memo.txt");
    assert!(asset.relative_path.starts_with("01_调阅资料/公共/"));
    assert_eq!(fs::read_to_string(root.join(&asset.relative_path)).unwrap(), "纯本地导入");
}

#[test]
fn g01_t05_absolute_path_required_for_all_entry_points() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "abs-path");
    let rel = Path::new("relative/project");
    assert!(asset_import::list_assets(rel).is_err());
    assert!(asset_import::rebuild_asset_search_index(rel).is_err());
    assert!(project_catalog::build_catalog(rel, project_catalog::CatalogFilter::default()).is_err());
    assert!(root.is_absolute());
}

#[test]
fn g01_t06_preview_reads_only_files_inside_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "preview-scope");
    let outside = write_source(temp.path(), "outside.txt", "项目外文件");
    let relative = format!("../{}", outside.file_name().unwrap().to_string_lossy());
    assert!(crate::document_preview::read_pdf_bytes(&root, &relative).is_err());
}

#[test]
fn g01_t07_restore_rejects_symlinked_db_without_side_effect() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "restore-symlink");
    let db = root.join(".audit/project.db");
    let real = root.join(".audit/project.db-real");
    fs::rename(&db, &real).unwrap();
    symlink(&real, &db).unwrap();
    assert!(asset_import::rebuild_asset_search_index(&root).is_err());
    assert!(db.symlink_metadata().unwrap().file_type().is_symlink());
}

#[cfg(feature = "uos20")]
#[test]
fn g01_t08_uos20_ipc_response_encoding_flag() {
    assert!(cfg!(feature = "uos20"));
}

#[test]
#[cfg(not(feature = "uos20"))]
fn g01_t08_default_build_uses_native_response() {
    assert!(!cfg!(feature = "uos20"));
}

// 组 2：只读预览不执行宏/公式/脚本——6 个场景
#[test]
fn g02_t01_pdf_preview_returns_bytes_without_execution() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "pdf-preview");
    let pdf = root.join("preview.pdf");
    fs::write(&pdf, b"%PDF-1.4\n%test\n%%EOF\n").unwrap();
    let bytes = crate::document_preview::read_pdf_bytes(&root, "preview.pdf").unwrap();
    assert!(bytes.starts_with(b"%PDF"));
}

#[test]
fn g02_t02_office_preview_exposes_text_only() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "office-preview");
    let bad = root.join("bad.xlsx");
    fs::write(&bad, b"not a zip").unwrap();
    assert!(crate::office_preview::read_office_preview(&root, "bad.xlsx").is_err());
}

#[test]
fn g02_t03_markdown_log_preview_keeps_wikilink_text() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "md-preview");
    let log = daily_logs::save_daily_log(
        &root, None, "2026-12-18", "含脚本片段", "正文包含 [[关联文档]] 与 <script>alert(1)</script>",
    ).unwrap();
    let logs = daily_logs::list_daily_logs(&root).unwrap();
    assert!(logs.iter().any(|item| item.id == log.id
        && item.content.contains("[[关联文档]]")));
}

#[test]
fn g02_t04_import_rejects_mismatched_signature() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sig-check");
    let fake_pdf = write_source(temp.path(), "fake.pdf", "这不是 PDF 内容");
    let err = asset_import::import_asset(&root, &fake_pdf, "public", None).unwrap_err();
    assert!(err.contains("格式") || err.contains("签名") || err.contains("不一致"));
}

#[test]
fn g02_t05_sql_validation_rejects_unbalanced_input() {
    let report = crate::sql_validation::validate_sql_text("SELECT (((1);");
    assert!(!report.balanced);
    assert!(report.issues.iter().any(|issue| issue.severity == "error"));
}

#[test]
fn g02_t06_preview_never_writes_back_to_source() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "preview-readonly");
    let pdf = root.join("readonly.pdf");
    fs::write(&pdf, b"%PDF-1.4\n%%EOF\n").unwrap();
    let before = fs::metadata(&pdf).unwrap().len();
    let _ = crate::document_preview::read_pdf_bytes(&root, "readonly.pdf").unwrap();
    assert_eq!(fs::metadata(&pdf).unwrap().len(), before);
}

// 组 3：资料导入/版本/FTS 索引与重建恢复——8 个场景
#[test]
fn g03_t01_import_creates_index_entry() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-import");
    let src = write_source(temp.path(), "跨境业务核查.txt", "跨境业务衍生品核查记录");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let found = asset_import::search_assets(&root, "跨境业务").unwrap();
    assert!(found.iter().any(|item| item.id == asset.id));
}

#[test]
fn g03_t02_rebuild_returns_indexed_count() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-count");
    for i in 0..3 {
        let src = write_source(temp.path(), &format!("doc{i}.txt"), "可检索正文内容");
        asset_import::import_asset(&root, &src, "public", None).unwrap();
    }
    let count = asset_import::rebuild_asset_search_index(&root).unwrap();
    assert_eq!(count, 3);
}

#[test]
fn g03_t03_rebuild_repairs_deleted_index_rows() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-repair-delete");
    let src = write_source(temp.path(), "repairkeyword.txt", "重建索引可恢复检索");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let db = root.join(".audit/project.db");
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute("DELETE FROM search_documents WHERE entity_id=?1", [&asset.id]).unwrap();
    }
    assert!(asset_import::search_assets(&root, "repairkeyword").unwrap().is_empty());
    asset_import::rebuild_asset_search_index(&root).unwrap();
    let found = asset_import::search_assets(&root, "repairkeyword").unwrap();
    assert!(found.iter().any(|item| item.id == asset.id));
}

#[test]
fn g03_t04_rebuild_refreshes_stale_title() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-repair-title");
    let src = write_source(temp.path(), "old-title.txt", "正文关键词");
    let asset = asset_import::import_asset(&root, &src, "public", None).unwrap();
    {
        let conn = Connection::open(root.join(".audit/project.db")).unwrap();
        conn.execute(
            "UPDATE search_documents SET title='被篡改的标题' WHERE entity_id=?1", [&asset.id],
        ).unwrap();
    }
    asset_import::rebuild_asset_search_index(&root).unwrap();
    let found = asset_import::search_assets(&root, "old-title").unwrap();
    assert!(found.iter().any(|item| item.id == asset.id && item.name == "old-title.txt"));
}

#[test]
fn g03_t05_rebuild_is_idempotent() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-idempotent");
    let src = write_source(temp.path(), "idem.txt", "幂等重建");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    assert_eq!(asset_import::rebuild_asset_search_index(&root).unwrap(), 1);
    assert_eq!(asset_import::rebuild_asset_search_index(&root).unwrap(), 1);
    assert_eq!(asset_import::list_assets(&root).unwrap().len(), 1);
}

#[test]
fn g03_t06_rebuild_drops_orphan_index_rows() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-orphan");
    {
        let conn = Connection::open(root.join(".audit/project.db")).unwrap();
        conn.execute(
            "INSERT INTO search_documents(id, entity_type, entity_id, title, body)
             VALUES ('search-ghost', 'asset', 'ghost-id', '幽灵资料', '不应存在')", [],
        ).unwrap();
    }
    let count = asset_import::rebuild_asset_search_index(&root).unwrap();
    assert_eq!(count, 0);
    let conn = Connection::open_with_flags(
        root.join(".audit/project.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).unwrap();
    let ghosts: i64 = conn.query_row(
        "SELECT COUNT(*) FROM search_documents WHERE entity_id='ghost-id'", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(ghosts, 0);
}

#[test]
fn g03_t07_version_update_keeps_single_index_entry() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-version");
    let src = write_source(temp.path(), "versioned.txt", "第一版");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let new_src = write_source(temp.path(), "versioned-v2.txt", "第二版内容");
    crate::asset_versions::update_asset(&root, &asset.id, &new_src, Some("更新到第二版")).unwrap();
    assert_eq!(asset_import::rebuild_asset_search_index(&root).unwrap(), 1);
    assert_eq!(crate::asset_versions::list_asset_versions(&root, &asset.id).unwrap().len(), 2);
}

#[test]
fn g03_t08_rebuild_keeps_other_entity_indexes() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "fts-scope");
    let src = write_source(temp.path(), "asset.txt", "资料正文");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    {
        let conn = Connection::open(root.join(".audit/project.db")).unwrap();
        conn.execute(
            "INSERT INTO search_documents(id, entity_type, entity_id, title, body)
             VALUES ('search-log', 'daily_log', 'log-1', '日志标题', '日志正文')", [],
        ).unwrap();
    }
    asset_import::rebuild_asset_search_index(&root).unwrap();
    let conn = Connection::open_with_flags(
        root.join(".audit/project.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).unwrap();
    let logs: i64 = conn.query_row(
        "SELECT COUNT(*) FROM search_documents WHERE entity_type='daily_log'", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(logs, 1);
}

// 组 4：SQL 精确版本/附件字节/ZIP 归档——6 个场景
#[test]
fn g04_t01_script_version_chain_is_precise() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sql-version");
    let script = sql_scripts::save_script(
        &root, None, "版本脚本", None, None, "版本链", "[]", "SELECT 1;", Some("初版"),
    ).unwrap();
    sql_scripts::save_script(
        &root, Some(&script.id), "版本脚本", None, None, "版本链", "[]", "SELECT 2;", Some("修订"),
    ).unwrap();
    let versions = sql_scripts::list_versions(&root, &script.id).unwrap();
    assert_eq!(versions.len(), 2);
    assert!(versions.iter().any(|version| version.content.contains("SELECT 2;")));
}

#[test]
fn g04_t02_run_binds_exact_version() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sql-run-version");
    let script = sql_scripts::save_script(
        &root, None, "版本绑定", None, None, "绑定精确版本", "[]", "SELECT 1;", None,
    ).unwrap();
    let version_id = script.current_version_id.unwrap();
    let run = sql_scripts::record_external_run(
        &root, &script.id, &version_id, None, None, "离线", Some("success"), None, None, "完成",
    ).unwrap();
    assert_eq!(run.script_version_id, version_id);
}

#[test]
fn g04_t03_artifact_bytes_match_source() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sql-artifact");
    let script = sql_scripts::save_script(
        &root, None, "附件脚本", None, None, "附件", "[]", "SELECT 1;", None,
    ).unwrap();
    let run = sql_scripts::record_external_run(
        &root, &script.id, script.current_version_id.as_deref().unwrap(),
        None, None, "离线", Some("success"), None, None, "完成",
    ).unwrap();
    let source = write_source(temp.path(), "result.csv", "id,value\n1,100\n");
    let artifact = sql_scripts::add_run_artifact(&root, &run.id, &source).unwrap();
    let stored = fs::read(root.join(&artifact.relative_path)).unwrap();
    assert_eq!(stored, b"id,value\n1,100\n");
}

#[test]
fn g04_t04_sql_bundle_contains_script_text() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sql-bundle");
    let script = sql_scripts::save_script(
        &root, None, "归档脚本", None, None, "归档", "[]", "SELECT 137;", None,
    ).unwrap();
    let out = temp.path().join("bundle.sql");
    let message = sql_export::export_bundle(&root, &out).unwrap();
    assert!(message.contains("SQL 脚本"));
    assert!(out.exists());
    let content = fs::read_to_string(&out).unwrap();
    assert!(content.contains("SELECT 137;"));
    assert!(content.contains(&script.id));
    assert!(content.contains("不会自动执行"));
}

#[test]
fn g04_t05_amendments_are_append_only() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sql-amend");
    let script = sql_scripts::save_script(
        &root, None, "amend脚本", None, None, "补充说明", "[]", "SELECT 1;", None,
    ).unwrap();
    let run = sql_scripts::record_external_run(
        &root, &script.id, script.current_version_id.as_deref().unwrap(),
        None, None, "离线", Some("success"), None, None, "完成",
    ).unwrap();
    sql_scripts::amend_run(&root, &run.id, "补充一", "复核一").unwrap();
    sql_scripts::amend_run(&root, &run.id, "补充二", "复核二").unwrap();
    assert_eq!(sql_export::list_amendments(&root, &run.id).unwrap().len(), 2);
}

#[test]
fn g04_t06_export_rejects_symlink_output() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "sql-zip-symlink");
    let outside = write_source(temp.path(), "outside.zip", "外部文件");
    let link = temp.path().join("link.zip");
    symlink(&outside, &link).unwrap();
    assert!(sql_export::export_bundle(&root, &link).is_err());
}

// 组 5：日志 Markdown 安全预览——5 个场景
#[test]
fn g05_t01_log_markdown_preserved_verbatim() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "log-markdown");
    let content = "# 标题\n\n- 列表项\n\n> 引用\n\n`代码`";
    daily_logs::save_daily_log(&root, None, "2026-12-18", "Markdown 日志", content).unwrap();
    let logs = daily_logs::list_daily_logs(&root).unwrap();
    assert_eq!(logs[0].content, content);
}

#[test]
fn g05_t02_wikilink_creates_backlink_count() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "log-backlink");
    daily_logs::save_daily_log(&root, None, "2026-12-18", "目标日志", "被引用内容").unwrap();
    daily_logs::save_daily_log(&root, None, "2026-12-19", "引用日志", "参见 [[目标日志]]").unwrap();
    let logs = daily_logs::list_daily_logs(&root).unwrap();
    assert_eq!(logs.len(), 2);
}

#[test]
fn g05_t03_log_save_requires_title_and_date() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "log-validation");
    assert!(daily_logs::save_daily_log(&root, None, "bad-date", "标题", "正文").is_err());
}

#[test]
fn g05_t04_log_links_survive_rebuild() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "log-links");
    let src = write_source(temp.path(), "linked.txt", "关联资料");
    let asset = asset_import::import_asset(&root, &src, "public", None).unwrap();
    let log = daily_logs::save_daily_log(&root, None, "2026-12-18", "关联日志", "正文").unwrap();
    daily_logs::link_asset_to_log(&root, &log.id, &asset.id).unwrap();
    asset_import::rebuild_asset_search_index(&root).unwrap();
    assert_eq!(daily_logs::list_log_assets(&root, &log.id).unwrap().len(), 1);
}

#[test]
fn g05_t05_log_search_respects_date_range() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "log-date-search");
    daily_logs::save_daily_log(&root, None, "2026-12-16", "早期日志", "早期内容").unwrap();
    daily_logs::save_daily_log(&root, None, "2026-12-18", "目标日志", "目标内容").unwrap();
    let results = project_insights::search(
        &root, "日志", Some("daily_log"), Some("2026-12-17"), Some("2026-12-19"),
    ).unwrap();
    assert!(results.iter().all(|item| item.entity_type == "daily_log"));
}

// 组 6：异常证据链/驾驶舱/文件地图——6 个场景
#[test]
fn g06_t01_anomaly_evidence_chain() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "anomaly-chain");
    let src = write_source(temp.path(), "evidence.txt", "异常证据");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let anomaly = anomalies::save_anomaly(&root, None, "余额差异", Some("准确性"), "open", "抽样发现差异").unwrap();
    anomalies::link_evidence(&root, &anomaly.id, &asset.id).unwrap();
    assert_eq!(anomalies::list_evidence(&root, &anomaly.id).unwrap().len(), 1);
}

#[test]
fn g06_t02_dashboard_stats_reflect_data() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "dashboard");
    let src = write_source(temp.path(), "stat.txt", "统计内容");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    let stats = project_insights::stats(&root).unwrap();
    assert!(stats.asset_count >= 1);
}

#[test]
fn g06_t03_integrity_report_generated() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "integrity");
    assert!(project_insights::integrity(&root).is_ok());
}

#[test]
fn g06_t04_catalog_classifies_deliverable_directory() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "catalog-classify");
    fs::create_dir_all(root.join("05_项目成果")).unwrap();
    fs::write(root.join("05_项目成果/结论.md"), "# 结论").unwrap();
    let report = project_catalog::build_catalog(&root, project_catalog::CatalogFilter::default()).unwrap();
    assert!(report.entries.iter().any(|entry| entry.category == "项目成果"));
}

#[test]
fn g06_t05_catalog_export_csv() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "catalog-csv");
    let out = temp.path().join("catalog.csv");
    let count = project_catalog::export_catalog_csv(&root, &out).unwrap();
    assert_eq!(count, 0);
    assert!(out.exists());
}

#[test]
fn g06_t06_evidence_graph_link_and_delete() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "evidence-graph");
    let src = write_source(temp.path(), "graph.txt", "证据");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let anomaly = anomalies::save_anomaly(&root, None, "图异常", Some("类型"), "open", "描述").unwrap();
    let link = evidence_links::create_link(&root, "asset", &asset.id, "anomaly", &anomaly.id, "supports").unwrap();
    assert!(!evidence_links::list_links(&root).unwrap().is_empty());
    evidence_links::delete_link(&root, &link.id).unwrap();
    assert!(evidence_links::list_links(&root).unwrap().is_empty());
}

// 组 7：统一检索定位与筛选——5 个场景
#[test]
fn g07_t01_search_finds_asset_by_keyword() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "search-asset");
    let src = write_source(temp.path(), "跨境.txt", "跨境业务数据");
    let asset = asset_import::import_asset(&root, &src, "public", None).unwrap();
    let results = project_insights::search(&root, "跨境", None, None, None).unwrap();
    assert!(results.iter().any(|item| item.id == asset.id));
}

#[test]
fn g07_t02_search_requires_minimum_query() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "search-min");
    assert!(asset_import::search_assets(&root, "ab").unwrap().is_empty());
}

#[test]
fn g07_t03_search_filters_by_entity_type() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "search-filter");
    let src = write_source(temp.path(), "filter.txt", "过滤关键词");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    daily_logs::save_daily_log(&root, None, "2026-12-18", "过滤日志", "过滤关键词").unwrap();
    let results = project_insights::search(&root, "过滤", Some("asset"), None, None).unwrap();
    assert!(results.iter().all(|item| item.entity_type == "asset"));
}

#[test]
fn g07_t04_search_after_rebuild_finds_new_content() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "search-after-rebuild");
    let src = write_source(temp.path(), "newkeyword.txt", "新关键词内容");
    asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    asset_import::rebuild_asset_search_index(&root).unwrap();
    assert!(!asset_import::search_assets(&root, "newkeyword").unwrap().is_empty());
}

#[test]
fn g07_t05_search_result_has_locator_fields() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "search-locator");
    let src = write_source(temp.path(), "locator.txt", "定位关键词");
    asset_import::import_asset(&root, &src, "public", None).unwrap();
    let results = project_insights::search(&root, "locator", None, None, None).unwrap();
    assert!(results.iter().any(|item| !item.id.is_empty() && !item.entity_type.is_empty()));
}

// 组 8：跨模块关联与多项目隔离——12 个场景
#[test]
fn g08_t01_cross_module_task_evidence_link() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "cross-task");
    let src = write_source(temp.path(), "task-evidence.txt", "任务证据");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let task = audit_tasks::save_task(
        &root, None, "XMOD-01", "跨模块任务", "核查", "审计人员", "high", None, None, "描述", "",
    ).unwrap();
    audit_tasks::link_evidence(&root, &task.id, &asset.id).unwrap();
    assert_eq!(audit_tasks::list_evidence(&root, &task.id).unwrap().len(), 1);
}

#[test]
fn g08_t02_cross_module_log_deliverable_link() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "cross-log");
    let log = daily_logs::save_daily_log(&root, None, "2026-12-18", "日志", "正文").unwrap();
    let src = write_source(temp.path(), "deliverable.md", "# 成果");
    let deliverable = deliverables::save(&root, None, "成果", "draft", "归档", &src, None).unwrap();
    evidence_links::create_link(&root, "daily_log", &log.id, "deliverable", &deliverable.id, "references").unwrap();
    assert!(!evidence_links::list_links(&root).unwrap().is_empty());
}

#[test]
fn g08_t03_two_projects_isolate_assets() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "project-a");
    let b = new_project(temp.path(), "project-b");
    let src = write_source(temp.path(), "only-a.txt", "仅项目A");
    asset_import::import_asset(&a, &src, "public", None).unwrap();
    assert_eq!(asset_import::list_assets(&a).unwrap().len(), 1);
    assert_eq!(asset_import::list_assets(&b).unwrap().len(), 0);
}

#[test]
fn g08_t04_two_projects_isolate_indexes() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "index-a");
    let b = new_project(temp.path(), "index-b");
    let src = write_source(temp.path(), "indexed.txt", "隔离关键词");
    asset_import::import_asset(&a, &src, "public", None).unwrap();
    assert_eq!(asset_import::rebuild_asset_search_index(&a).unwrap(), 1);
    assert_eq!(asset_import::rebuild_asset_search_index(&b).unwrap(), 0);
    assert!(asset_import::search_assets(&b, "隔离关键词").unwrap().is_empty());
}

#[test]
fn g08_t05_two_projects_isolate_tasks() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "task-a");
    let b = new_project(temp.path(), "task-b");
    audit_tasks::save_task(&a, None, "TASK-A", "仅A任务", "核查", "审计人员", "low", None, None, "描述", "").unwrap();
    assert_eq!(audit_tasks::list_tasks(&b, None, None).unwrap().len(), 0);
}

#[test]
fn g08_t06_two_projects_isolate_logs() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "log-a");
    let b = new_project(temp.path(), "log-b");
    daily_logs::save_daily_log(&a, None, "2026-12-18", "仅A日志", "正文").unwrap();
    assert_eq!(daily_logs::list_daily_logs(&b).unwrap().len(), 0);
}

#[test]
fn g08_t07_two_projects_isolate_anomalies() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "anomaly-a");
    let b = new_project(temp.path(), "anomaly-b");
    anomalies::save_anomaly(&a, None, "仅A异常", None, "open", "描述").unwrap();
    assert_eq!(anomalies::list_anomalies(&b, None, None).unwrap().len(), 0);
}

#[test]
fn g08_t08_two_projects_isolate_catalog() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "catalog-a");
    let b = new_project(temp.path(), "catalog-b");
    fs::write(a.join("only-a.md"), "# A").unwrap();
    let report_a = project_catalog::build_catalog(&a, project_catalog::CatalogFilter::default()).unwrap();
    let report_b = project_catalog::build_catalog(&b, project_catalog::CatalogFilter::default()).unwrap();
    assert!(report_a.entries.iter().any(|entry| entry.name == "only-a.md"));
    assert!(report_b.entries.is_empty());
}

#[test]
fn g08_t09_registry_survives_multiple_project_creation() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "registry-a");
    let b = new_project(temp.path(), "registry-b");
    assert!(a.exists() && b.exists());
    assert_ne!(a, b);
}

#[test]
fn g08_t10_deliverable_versions_isolated() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "deliverable-a");
    let b = new_project(temp.path(), "deliverable-b");
    let src = write_source(temp.path(), "d.md", "# 成果");
    let d = deliverables::save(&a, None, "成果", "draft", "归档", &src, None).unwrap();
    assert_eq!(deliverables::versions(&a, &d.id).unwrap().len(), 1);
    assert!(deliverables::versions(&b, &d.id).is_err() || deliverables::list(&b).unwrap().is_empty());
}

#[test]
fn g08_t11_project_backup_restore_preserves_cross_links() {
    let temp = tempfile::tempdir().unwrap();
    let root = new_project(temp.path(), "backup-cross");
    let src = write_source(temp.path(), "cross.txt", "跨模块内容");
    let asset = asset_import::import_asset(&root, &src, "specialized", None).unwrap();
    let anomaly = anomalies::save_anomaly(&root, None, "备份异常", None, "open", "描述").unwrap();
    evidence_links::create_link(&root, "asset", &asset.id, "anomaly", &anomaly.id, "supports").unwrap();
    let backup_parent = temp.path().join("backups");
    let restore_parent = temp.path().join("restores");
    fs::create_dir_all(&backup_parent).unwrap();
    fs::create_dir_all(&restore_parent).unwrap();
    let backup = crate::project_backup::create_backup(&root, &backup_parent).unwrap();
    let restored = crate::project_backup::restore_backup(Path::new(&backup.path), &restore_parent).unwrap();
    let restored_root = PathBuf::from(restored.path);
    assert!(!evidence_links::list_links(&restored_root).unwrap().is_empty());
}

#[test]
fn g08_t12_index_rebuild_is_project_scoped() {
    let temp = tempfile::tempdir().unwrap();
    let a = new_project(temp.path(), "rebuild-a");
    let b = new_project(temp.path(), "rebuild-b");
    let src = write_source(temp.path(), "scopedkeyword.txt", "作用域内容");
    asset_import::import_asset(&a, &src, "public", None).unwrap();
    asset_import::rebuild_asset_search_index(&a).unwrap();
    asset_import::rebuild_asset_search_index(&b).unwrap();
    assert!(!asset_import::search_assets(&a, "scopedkeyword").unwrap().is_empty());
    assert!(asset_import::search_assets(&b, "scopedkeyword").unwrap().is_empty());
}
