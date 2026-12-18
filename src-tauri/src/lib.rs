mod project_store;
mod project_open;
mod asset_import;
mod asset_versions;
mod daily_logs;
mod sql_scripts;
mod sql_export;
mod anomalies;
mod sql_validation;
mod deliverables;
mod project_insights;
mod project_reports;
mod evidence_links;
mod project_backup;
mod audit_tasks;
mod document_preview;
mod document_text_preview;
mod project_catalog;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            create_project, open_project, import_asset, list_assets, search_assets,
            list_asset_versions, update_asset, restore_asset_version, list_daily_logs,
            save_daily_log, link_asset_to_log, list_log_assets, list_asset_logs,
            unlink_asset_from_log, save_sql_script, list_sql_scripts,
            list_sql_script_versions, record_sql_external_run, list_sql_run_records,
            add_sql_run_artifact, list_sql_run_artifacts, amend_sql_run,
            list_sql_run_amendments, export_sql_bundle,
            list_anomalies, save_anomaly, link_anomaly_evidence, list_anomaly_evidence, unlink_anomaly_evidence, validate_sql_structure,
            list_deliverables, list_deliverable_versions, save_deliverable, restore_deliverable_version,
            get_project_stats, search_project, check_project_integrity, list_recent_activity, export_project_summary, export_integrity_report, export_evidence_register, export_audit_task_register, list_evidence_entities, list_evidence_links, create_evidence_link, delete_evidence_link,
            create_project_backup, restore_project_backup, read_project_pdf, read_project_document, build_project_catalog, export_project_file_catalog,
            list_audit_tasks, save_audit_task, change_audit_task_status, list_audit_task_events,
            link_audit_task_evidence, unlink_audit_task_evidence, list_audit_task_evidence
        ])
        .run(tauri::generate_context!())
        .expect("error while running Audit Project Manager");
}

#[derive(serde::Serialize)]
struct ProjectCreated { id: String, name: String, path: String, database_path: String }

#[tauri::command]
fn create_project(name: String, project_path: String) -> Result<ProjectCreated, String> {
    let name = name.trim();
    if name.is_empty() { return Err("项目名称不能为空".to_string()); }
    let created = project_store::create_project(&std::path::PathBuf::from(project_path), name)?;
    Ok(ProjectCreated {
        id: created.id, name: created.name,
        path: created.path.to_string_lossy().into_owned(),
        database_path: created.database_path.to_string_lossy().into_owned(),
    })
}

#[derive(serde::Serialize)]
struct ProjectOpened { id: String, name: String, path: String, database_path: String }

#[tauri::command]
fn open_project(project_path: String) -> Result<ProjectOpened, String> {
    let opened = project_open::open_project(&std::path::PathBuf::from(project_path))?;
    Ok(ProjectOpened {
        id: opened.id, name: opened.name,
        path: opened.path.to_string_lossy().into_owned(),
        database_path: opened.database_path.to_string_lossy().into_owned(),
    })
}

#[derive(serde::Serialize)]
struct AssetImported {
    id: String, name: String, relative_path: String, sha256: String,
    size_bytes: u64, version_number: i64,
}

#[tauri::command]
fn import_asset(project_path: String, source_path: String, category: String, change_note: Option<String>) -> Result<AssetImported, String> {
    let imported = asset_import::import_asset(
        &std::path::PathBuf::from(project_path), &std::path::PathBuf::from(source_path),
        &category, change_note.as_deref(),
    )?;
    Ok(AssetImported {
        id: imported.id, name: imported.name, relative_path: imported.relative_path,
        sha256: imported.sha256, size_bytes: imported.size_bytes, version_number: imported.version_number,
    })
}

#[tauri::command]
fn list_assets(project_path: String) -> Result<Vec<asset_import::ImportedAsset>, String> {
    asset_import::list_assets(&std::path::PathBuf::from(project_path))
}
#[tauri::command]
fn search_assets(project_path: String, query: String) -> Result<Vec<asset_import::ImportedAsset>, String> {
    asset_import::search_assets(&std::path::PathBuf::from(project_path), &query)
}
#[tauri::command]
fn list_asset_versions(project_path: String, asset_id: String) -> Result<Vec<asset_versions::AssetVersion>, String> {
    asset_versions::list_asset_versions(&std::path::PathBuf::from(project_path), &asset_id)
}
#[tauri::command]
fn list_daily_logs(project_path: String) -> Result<Vec<daily_logs::DailyLog>, String> {
    daily_logs::list_daily_logs(std::path::Path::new(&project_path))
}
#[tauri::command]
fn save_daily_log(project_path: String, id: Option<String>, log_date: String, title: String, content: String) -> Result<daily_logs::DailyLog, String> {
    daily_logs::save_daily_log(std::path::Path::new(&project_path), id.as_deref(), &log_date, &title, &content)
}
#[tauri::command]
fn link_asset_to_log(project_path: String, log_id: String, asset_id: String) -> Result<(), String> {
    daily_logs::link_asset_to_log(std::path::Path::new(&project_path), &log_id, &asset_id)
}
#[tauri::command]
fn list_log_assets(project_path: String, log_id: String) -> Result<Vec<daily_logs::LinkedAsset>, String> {
    daily_logs::list_log_assets(std::path::Path::new(&project_path), &log_id)
}
#[tauri::command]
fn list_asset_logs(project_path: String, asset_id: String) -> Result<Vec<daily_logs::DailyLog>, String> {
    daily_logs::list_asset_logs(std::path::Path::new(&project_path), &asset_id)
}
#[tauri::command]
fn unlink_asset_from_log(project_path: String, log_id: String, asset_id: String) -> Result<(), String> {
    daily_logs::unlink_asset_from_log(std::path::Path::new(&project_path), &log_id, &asset_id)
}
#[tauri::command]
fn restore_asset_version(project_path: String, asset_id: String, version_id: String) -> Result<asset_import::ImportedAsset, String> {
    asset_versions::restore_asset_version(std::path::Path::new(&project_path), &asset_id, &version_id)
}
#[tauri::command]
fn update_asset(project_path: String, asset_id: String, source_path: String, change_note: Option<String>) -> Result<asset_import::ImportedAsset, String> {
    asset_versions::update_asset(std::path::Path::new(&project_path), &asset_id, std::path::Path::new(&source_path), change_note.as_deref())
}

#[tauri::command]
fn save_sql_script(
    project_path: String, id: Option<String>, title: String, category: Option<String>,
    dialect: Option<String>, purpose: String, tags_json: String, content: String,
    change_note: Option<String>,
) -> Result<sql_scripts::SqlScript, String> {
    sql_scripts::save_script(std::path::Path::new(&project_path), id.as_deref(), &title,
        category.as_deref(), dialect.as_deref(), &purpose, &tags_json, &content, change_note.as_deref())
}
#[tauri::command]
fn list_sql_scripts(project_path: String, query: Option<String>) -> Result<Vec<sql_scripts::SqlScript>, String> {
    sql_scripts::list_scripts(std::path::Path::new(&project_path), query.as_deref())
}
#[tauri::command]
fn list_sql_script_versions(project_path: String, script_id: String) -> Result<Vec<sql_scripts::SqlScriptVersion>, String> {
    sql_scripts::list_versions(std::path::Path::new(&project_path), &script_id)
}
#[tauri::command]
fn record_sql_external_run(
    project_path: String, script_id: String, version_id: String, executed_at: Option<String>,
    platform: Option<String>, context: String, outcome: Option<String>, elapsed_ms: Option<i64>,
    row_count: Option<i64>, summary: String,
) -> Result<sql_scripts::SqlRunRecord, String> {
    sql_scripts::record_external_run(std::path::Path::new(&project_path), &script_id, &version_id,
        executed_at.as_deref(), platform.as_deref(), &context, outcome.as_deref(), elapsed_ms, row_count, &summary)
}
#[tauri::command]
fn list_sql_run_records(project_path: String, script_id: String) -> Result<Vec<sql_scripts::SqlRunRecord>, String> {
    sql_scripts::list_runs(std::path::Path::new(&project_path), &script_id)
}
#[tauri::command]
fn add_sql_run_artifact(project_path: String, run_id: String, source_path: String) -> Result<sql_scripts::SqlRunArtifact, String> {
    sql_scripts::add_run_artifact(std::path::Path::new(&project_path), &run_id, std::path::Path::new(&source_path))
}
#[tauri::command]
fn list_sql_run_artifacts(project_path: String, run_id: String) -> Result<Vec<sql_scripts::SqlRunArtifact>, String> {
    sql_scripts::list_run_artifacts(std::path::Path::new(&project_path), &run_id)
}
#[tauri::command]
fn amend_sql_run(project_path: String, run_id: String, amendment: String, reason: String) -> Result<(), String> {
    sql_scripts::amend_run(std::path::Path::new(&project_path), &run_id, &amendment, &reason)
}

#[tauri::command]
fn list_sql_run_amendments(project_path: String, run_id: String) -> Result<Vec<sql_export::SqlRunAmendment>, String> {
    sql_export::list_amendments(std::path::Path::new(&project_path), &run_id)
}
#[tauri::command]
fn export_sql_bundle(project_path: String, output_path: String) -> Result<String, String> {
    sql_export::export_bundle(std::path::Path::new(&project_path), std::path::Path::new(&output_path))
}

#[tauri::command]
fn list_anomalies(project_path: String, query: Option<String>, status: Option<String>) -> Result<Vec<anomalies::Anomaly>, String> {
    anomalies::list_anomalies(std::path::Path::new(&project_path), query.as_deref(), status.as_deref())
}
#[tauri::command]
fn save_anomaly(project_path: String, id: Option<String>, title: String, category: Option<String>, status: String, description: String) -> Result<anomalies::Anomaly, String> {
    anomalies::save_anomaly(std::path::Path::new(&project_path), id.as_deref(), &title, category.as_deref(), &status, &description)
}
#[tauri::command]
fn link_anomaly_evidence(project_path: String, anomaly_id: String, asset_id: String) -> Result<(), String> {
    anomalies::link_evidence(std::path::Path::new(&project_path), &anomaly_id, &asset_id)
}
#[tauri::command]
fn list_anomaly_evidence(project_path: String, anomaly_id: String) -> Result<Vec<anomalies::AnomalyEvidence>, String> {
    anomalies::list_evidence(std::path::Path::new(&project_path), &anomaly_id)
}
#[tauri::command]
fn unlink_anomaly_evidence(project_path: String, anomaly_id: String, asset_id: String) -> Result<(), String> {
    anomalies::unlink_evidence(std::path::Path::new(&project_path), &anomaly_id, &asset_id)
}

#[tauri::command]
fn validate_sql_structure(content: String) -> sql_validation::SqlValidationReport {
    sql_validation::validate_sql_text(&content)
}

#[tauri::command]
fn list_deliverables(project_path: String) -> Result<Vec<deliverables::Deliverable>, String> {
    deliverables::list(std::path::Path::new(&project_path))
}
#[tauri::command]
fn list_deliverable_versions(project_path: String, deliverable_id: String) -> Result<Vec<deliverables::DeliverableVersion>, String> {
    deliverables::versions(std::path::Path::new(&project_path), &deliverable_id)
}
#[tauri::command]
fn save_deliverable(project_path: String, id: Option<String>, title: String, status: String, description: String, source_path: String, change_note: Option<String>) -> Result<deliverables::Deliverable, String> {
    deliverables::save(std::path::Path::new(&project_path), id.as_deref(), &title, &status, &description, std::path::Path::new(&source_path), change_note.as_deref())
}
#[tauri::command]
fn restore_deliverable_version(project_path: String, deliverable_id: String, version_id: String) -> Result<deliverables::Deliverable, String> {
    deliverables::restore(std::path::Path::new(&project_path), &deliverable_id, &version_id)
}

#[tauri::command]
fn get_project_stats(project_path: String) -> Result<project_insights::ProjectStats, String> {
    project_insights::stats(std::path::Path::new(&project_path))
}

#[tauri::command]
fn search_project(project_path: String, query: String, entity_type: Option<String>) -> Result<Vec<project_insights::ProjectSearchResult>, String> {
    project_insights::search(std::path::Path::new(&project_path), &query, entity_type.as_deref())
}

#[tauri::command]
fn check_project_integrity(project_path: String) -> Result<project_insights::IntegrityReport, String> {
    project_insights::integrity(std::path::Path::new(&project_path))
}

#[tauri::command]
fn list_recent_activity(project_path: String, limit: Option<i64>) -> Result<Vec<project_insights::ActivityItem>, String> {
    project_insights::recent_activity(std::path::Path::new(&project_path), limit.unwrap_or(15))
}

#[tauri::command]
fn export_project_summary(project_path: String, output_path: String) -> Result<String, String> {
    project_reports::export_summary(std::path::Path::new(&project_path), std::path::Path::new(&output_path))
}

#[tauri::command]
fn export_integrity_report(project_path: String, output_path: String) -> Result<String, String> {
    project_reports::export_integrity_report(std::path::Path::new(&project_path), std::path::Path::new(&output_path))
}

#[tauri::command]
fn export_evidence_register(project_path: String, output_path: String) -> Result<String, String> {
    project_reports::export_evidence_register(std::path::Path::new(&project_path), std::path::Path::new(&output_path))
}

#[tauri::command]
fn export_audit_task_register(project_path: String, output_path: String) -> Result<String, String> {
    project_reports::export_audit_task_register(
        std::path::Path::new(&project_path),
        std::path::Path::new(&output_path),
    )
}

#[tauri::command]
fn list_evidence_entities(project_path: String) -> Result<Vec<evidence_links::EvidenceEntity>, String> {
    evidence_links::list_entities(std::path::Path::new(&project_path))
}

#[tauri::command]
fn list_evidence_links(project_path: String) -> Result<Vec<evidence_links::EvidenceLink>, String> {
    evidence_links::list_links(std::path::Path::new(&project_path))
}

#[tauri::command]
fn create_evidence_link(project_path: String, source_type: String, source_id: String, target_type: String, target_id: String, relation: String) -> Result<evidence_links::EvidenceLink, String> {
    evidence_links::create_link(std::path::Path::new(&project_path), &source_type, &source_id, &target_type, &target_id, &relation)
}

#[tauri::command]
fn delete_evidence_link(project_path: String, link_id: String) -> Result<(), String> {
    evidence_links::delete_link(std::path::Path::new(&project_path), &link_id)
}

#[cfg(feature = "uos20")]
type PdfPayload = String;

#[cfg(not(feature = "uos20"))]
type PdfPayload = tauri::ipc::Response;

#[tauri::command]
fn read_project_pdf(project_path: String, relative_path: String) -> Result<PdfPayload, String> {
    document_preview::read_pdf(
        std::path::Path::new(&project_path),
        &relative_path,
    )
}

#[cfg(feature = "uos20")]
type DocumentPayload = String;

#[cfg(not(feature = "uos20"))]
type DocumentPayload = tauri::ipc::Response;

#[tauri::command]
fn read_project_document(project_path: String, relative_path: String) -> Result<DocumentPayload, String> {
    document_text_preview::read_document(
        std::path::Path::new(&project_path),
        &relative_path,
    )
}

#[tauri::command]
fn create_project_backup(project_path: String, destination_parent: String) -> Result<project_backup::BackupResult, String> {
    project_backup::create_backup(
        std::path::Path::new(&project_path),
        std::path::Path::new(&destination_parent),
    )
}

#[tauri::command]
fn restore_project_backup(backup_path: String, destination_parent: String) -> Result<project_backup::BackupResult, String> {
    project_backup::restore_backup(
        std::path::Path::new(&backup_path),
        std::path::Path::new(&destination_parent),
    )
}

#[tauri::command]
fn list_audit_tasks(project_path: String, status: Option<String>, query: Option<String>) -> Result<Vec<audit_tasks::AuditTask>, String> {
    audit_tasks::list_tasks(std::path::Path::new(&project_path), status.as_deref(), query.as_deref())
}

#[tauri::command]
fn save_audit_task(project_path: String, id: Option<String>, code: String, title: String, category: String,
    owner: String, priority: String, planned_start: Option<String>, planned_end: Option<String>,
    description: String, conclusion: String) -> Result<audit_tasks::AuditTask, String> {
    audit_tasks::save_task(std::path::Path::new(&project_path), id.as_deref(), &code, &title, &category,
        &owner, &priority, planned_start.as_deref(), planned_end.as_deref(), &description, &conclusion)
}

#[tauri::command]
fn change_audit_task_status(project_path: String, task_id: String, status: String, note: String) -> Result<(), String> {
    audit_tasks::change_status(std::path::Path::new(&project_path), &task_id, &status, &note)
}

#[tauri::command]
fn list_audit_task_events(project_path: String, task_id: String) -> Result<Vec<audit_tasks::TaskEvent>, String> {
    audit_tasks::list_events(std::path::Path::new(&project_path), &task_id)
}

#[tauri::command]
fn link_audit_task_evidence(project_path: String, task_id: String, asset_id: String) -> Result<(), String> {
    audit_tasks::link_evidence(std::path::Path::new(&project_path), &task_id, &asset_id)
}

#[tauri::command]
fn unlink_audit_task_evidence(project_path: String, task_id: String, asset_id: String) -> Result<(), String> {
    audit_tasks::unlink_evidence(std::path::Path::new(&project_path), &task_id, &asset_id)
}

#[tauri::command]
fn list_audit_task_evidence(project_path: String, task_id: String) -> Result<Vec<audit_tasks::TaskEvidence>, String> {
    audit_tasks::list_evidence(std::path::Path::new(&project_path), &task_id)
}


#[tauri::command]
fn build_project_catalog(
    project_path: String,
    query: Option<String>,
    category: Option<String>,
    extension: Option<String>,
    min_size: Option<u64>,
    max_size: Option<u64>,
    include_hash: Option<bool>,
    limit: Option<usize>,
) -> Result<project_catalog::CatalogReport, String> {
    project_catalog::build_catalog(
        std::path::Path::new(&project_path),
        project_catalog::CatalogFilter {
            query: query.as_deref(),
            category: category.as_deref(),
            extension: extension.as_deref(),
            min_size,
            max_size,
            include_hash: include_hash.unwrap_or(false),
            limit,
        },
    )
}

#[tauri::command]
fn export_project_file_catalog(project_path: String, output_path: String) -> Result<usize, String> {
    project_catalog::export_catalog_csv(
        std::path::Path::new(&project_path),
        std::path::Path::new(&output_path),
    )
}

#[cfg(test)]
mod ipc_registry_tests {
    use super::*;
    use tauri::api::ipc::CallbackFn;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
    use tauri::Manager;

    fn build_test_app() -> tauri::App<tauri::test::MockRuntime> {
        mock_builder()
            .invoke_handler(tauri::generate_handler![
                create_project, open_project, import_asset, list_assets, search_assets,
                list_asset_versions, update_asset, restore_asset_version, list_daily_logs,
                save_daily_log, link_asset_to_log, list_log_assets, list_asset_logs,
                unlink_asset_from_log, save_sql_script, list_sql_scripts,
                list_sql_script_versions, record_sql_external_run, list_sql_run_records,
                add_sql_run_artifact, list_sql_run_artifacts, amend_sql_run,
                list_sql_run_amendments, export_sql_bundle,
                list_anomalies, save_anomaly, link_anomaly_evidence, list_anomaly_evidence, unlink_anomaly_evidence, validate_sql_structure,
                list_deliverables, list_deliverable_versions, save_deliverable, restore_deliverable_version,
                get_project_stats, search_project, check_project_integrity, list_recent_activity, export_project_summary, export_integrity_report, export_evidence_register, export_audit_task_register, list_evidence_entities, list_evidence_links, create_evidence_link, delete_evidence_link,
                create_project_backup, restore_project_backup, read_project_pdf, read_project_document, build_project_catalog, export_project_file_catalog,
                list_audit_tasks, save_audit_task, change_audit_task_status, list_audit_task_events,
                link_audit_task_evidence, unlink_audit_task_evidence, list_audit_task_evidence
            ])
            .build(mock_context(noop_assets()))
            .expect("failed to build mock app")
    }

    fn invoke_cmd(
        window: &tauri::Window<tauri::test::MockRuntime>,
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, serde_json::Value> {
        get_ipc_response(window, tauri::InvokePayload {
            cmd: cmd.into(),
            tauri_module: None,
            callback: CallbackFn(0),
            error: CallbackFn(1),
            inner: args,
            invoke_key: Some(INVOKE_KEY.into()),
        })
    }

    #[test]
    fn every_registered_command_is_dispatched_including_pdf_and_document_preview() {
        let app = build_test_app();
        let window = app.get_window("main").expect("mock window");
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let project_path = root.to_string_lossy().into_owned();
        project_store::create_project(&root, "IPC 注册测试").unwrap();
        std::fs::write(root.join("01_调阅资料").join("样例.pdf"), b"%PDF-1.7\npreview").unwrap();

        // 关键回归：这几个命令曾经在字符串检索中“疑似缺失”，必须能真正分发到返回业务错误而不是 "command not found"。
        let pdf_err = invoke_cmd(&window, "read_project_pdf", serde_json::json!({
            "projectPath": project_path,
            "relativePath": "01_调阅资料/样例.pdf",
        }));
        match pdf_err {
            Ok(value) => {
                let encoded = value.as_str().expect("base64 payload");
                assert!(encoded.starts_with("JVBERi0xLjc") || encoded.len() > 10, "unexpected payload: {encoded}");
            }
            Err(err) => panic!("read_project_pdf not dispatched: {err}"),
        }

        let doc_err = invoke_cmd(&window, "read_project_document", serde_json::json!({
            "projectPath": project_path,
            "relativePath": "01_调阅资料/样例.pdf",
        }));
        match doc_err {
            Err(err) => assert!(
                err.as_str().unwrap_or_default().contains("仅支持 DOCX") || err.to_string().contains("仅支持 DOCX"),
                "unexpected error: {err}"
            ),
            Ok(value) => panic!("expected validation error, got {value}"),
        }

        // 全部命令：任何命令都不能返回 "command X not found"。
        let commands = [
            "create_project", "open_project", "import_asset", "list_assets", "search_assets",
            "list_asset_versions", "update_asset", "restore_asset_version", "list_daily_logs",
            "save_daily_log", "link_asset_to_log", "list_log_assets", "list_asset_logs",
            "unlink_asset_from_log", "save_sql_script", "list_sql_scripts",
            "list_sql_script_versions", "record_sql_external_run", "list_sql_run_records",
            "add_sql_run_artifact", "list_sql_run_artifacts", "amend_sql_run",
            "list_sql_run_amendments", "export_sql_bundle",
            "list_anomalies", "save_anomaly", "link_anomaly_evidence", "list_anomaly_evidence",
            "unlink_anomaly_evidence", "validate_sql_structure",
            "list_deliverables", "list_deliverable_versions", "save_deliverable", "restore_deliverable_version",
            "get_project_stats", "search_project", "check_project_integrity", "list_recent_activity",
            "export_project_summary", "export_integrity_report", "export_evidence_register",
            "export_audit_task_register", "list_evidence_entities", "list_evidence_links",
            "create_evidence_link", "delete_evidence_link",
            "create_project_backup", "restore_project_backup",
            "build_project_catalog", "export_project_file_catalog",
            "list_audit_tasks", "save_audit_task", "change_audit_task_status", "list_audit_task_events",
            "link_audit_task_evidence", "unlink_audit_task_evidence", "list_audit_task_evidence",
        ];
        for cmd in commands {
            let result = invoke_cmd(&window, cmd, serde_json::json!({ "projectPath": project_path }));
            if let Err(err) = result {
                let text = err.to_string();
                assert!(!text.contains("not found"), "command {cmd} is not registered: {text}");
            }
        }
        // 未知命令确实会被拒绝，保证上面的检测方式有效。
        let unknown = invoke_cmd(&window, "__definitely_not_a_command__", serde_json::json!({}));
        assert!(unknown.is_err());
    }
}
