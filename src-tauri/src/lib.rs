mod anomaly_store;
mod app_registry;
mod asset_store;
mod audit_log_store;
mod backup_store;
mod deliverable_store;
mod project_store;
mod search_store;
mod sql_store;

#[cfg(test)]
mod integration_tests;
mod office_preview;

use app_registry::ProfileRecord;
use project_store::ProjectRecord;
use std::collections::HashMap;
use tauri::AppHandle;

#[tauri::command]
fn initialize_project(
    app: AppHandle,
    path: String,
    id: String,
    name: String,
    audit_period: Option<String>,
    dialect: String,
    tags: Vec<String>,
) -> Result<ProjectRecord, String> {
    let mut project = project_store::initialize_project(
        &path,
        &id,
        &name,
        audit_period.as_deref(),
        &dialect,
        &tags,
    )?;
    app_registry::register_project(&app, &project)?;
    project.checklist = app_registry::load_project_checklist(&app, &project.id)?;
    Ok(project)
}

#[tauri::command]
fn open_project(app: AppHandle, path: String) -> Result<ProjectRecord, String> {
    let mut project = project_store::open_project(&path)?;
    app_registry::register_project(&app, &project)?;
    project.checklist = app_registry::load_project_checklist(&app, &project.id)?;
    Ok(project)
}

#[tauri::command]
fn list_projects(app: AppHandle) -> Result<Vec<ProjectRecord>, String> {
    app_registry::list_projects(&app)
}

#[tauri::command]
fn get_profile(app: AppHandle) -> Result<ProfileRecord, String> {
    app_registry::load_profile(&app)
}

#[tauri::command]
fn save_profile(app: AppHandle, profile: ProfileRecord) -> Result<ProfileRecord, String> {
    app_registry::save_profile(&app, &profile)
}

#[tauri::command]
fn save_project_checklist(
    app: AppHandle,
    project_id: String,
    checklist: HashMap<String, bool>,
) -> Result<HashMap<String, bool>, String> {
    app_registry::save_project_checklist(&app, &project_id, &checklist)
}

#[tauri::command]
fn get_active_project(app: AppHandle) -> Result<Option<String>, String> {
    app_registry::get_active_project(&app)
}

#[tauri::command]
fn set_active_project(
    app: AppHandle,
    project_id: Option<String>,
) -> Result<Option<String>, String> {
    app_registry::set_active_project(&app, project_id.as_deref())
}

#[tauri::command]
fn list_assets(project_path: String) -> Result<Vec<asset_store::AssetRecord>, String> {
    asset_store::list_assets(&project_path)
}

#[tauri::command]
fn list_asset_versions(
    project_path: String,
    asset_id: String,
) -> Result<Vec<asset_store::AssetVersionRecord>, String> {
    asset_store::list_asset_versions(&project_path, &asset_id)
}

#[tauri::command]
fn add_asset_version(
    project_path: String,
    asset_id: String,
    source_path: String,
    note: String,
) -> Result<asset_store::AssetVersionRecord, String> {
    asset_store::add_asset_version(&project_path, &asset_id, &source_path, &note)
}

#[tauri::command]
fn restore_asset_version(
    project_path: String,
    asset_id: String,
    version_no: u32,
) -> Result<asset_store::AssetVersionRecord, String> {
    asset_store::restore_asset_version(&project_path, &asset_id, version_no)
}

#[tauri::command]
fn import_assets_from_directory(
    project_path: String,
    source_directory: String,
    category: String,
    duplicate_policy: String,
) -> Result<asset_store::AssetBatchResult, String> {
    asset_store::import_assets_from_directory(
        &project_path,
        &source_directory,
        &category,
        &duplicate_policy,
    )
}

#[tauri::command]
fn create_duplicate_reference(
    project_path: String,
    asset_id: String,
    source_path: String,
    sha256: String,
) -> Result<asset_store::AssetDuplicateReference, String> {
    asset_store::create_duplicate_reference(&project_path, &asset_id, &source_path, &sha256)
}

#[tauri::command]
fn list_duplicate_references(
    project_path: String,
    asset_id: String,
) -> Result<Vec<asset_store::AssetDuplicateReference>, String> {
    asset_store::list_duplicate_references(&project_path, &asset_id)
}

#[tauri::command]
fn import_asset(
    project_path: String,
    source_path: String,
    category: String,
) -> Result<asset_store::AssetImportResult, String> {
    asset_store::import_asset(&project_path, &source_path, &category)
}

#[tauri::command]
fn get_asset_metadata(
    project_path: String,
    asset_id: String,
) -> Result<asset_store::AssetMetadataRecord, String> {
    asset_store::get_asset_metadata(&project_path, &asset_id)
}

#[tauri::command]
fn update_asset_metadata(
    project_path: String,
    asset_id: String,
    metadata: asset_store::AssetMetadataUpdate,
) -> Result<asset_store::AssetMetadataRecord, String> {
    asset_store::update_asset_metadata(&project_path, &asset_id, &metadata)
}

#[tauri::command]
fn create_sql_script(
    project_path: String,
    title: String,
    dialect: String,
    category: String,
    content: String,
) -> Result<sql_store::SqlScriptRecord, String> {
    sql_store::create_sql_script(&project_path, &title, &dialect, &category, &content)
}

#[tauri::command]
fn list_sql_scripts(project_path: String) -> Result<Vec<sql_store::SqlScriptRecord>, String> {
    sql_store::list_sql_scripts(&project_path)
}

#[tauri::command]
fn list_sql_script_versions(
    project_path: String,
    script_id: String,
) -> Result<Vec<sql_store::SqlScriptVersionRecord>, String> {
    sql_store::list_sql_script_versions(&project_path, &script_id)
}

#[tauri::command]
fn create_sql_script_version(
    project_path: String,
    script_id: String,
    content: String,
    change_note: String,
) -> Result<sql_store::SqlScriptVersionRecord, String> {
    sql_store::create_sql_script_version(&project_path, &script_id, &content, &change_note)
}

#[tauri::command]
fn record_manual_sql_run(
    project_path: String,
    script_id: String,
    script_version_id: String,
    input: sql_store::SqlManualRunInput,
) -> Result<sql_store::SqlRunRecord, String> {
    sql_store::record_manual_sql_run(&project_path, &script_id, &script_version_id, &input)
}

#[tauri::command]
fn validate_sql_text(content: String) -> Result<sql_store::SqlValidationResult, String> {
    sql_store::validate_sql_text(&content)
}

#[tauri::command]
fn list_manual_sql_runs(
    project_path: String,
    script_id: String,
) -> Result<Vec<sql_store::SqlRunRecord>, String> {
    sql_store::list_manual_sql_runs(&project_path, &script_id)
}

#[tauri::command]
fn create_audit_log(
    project_path: String,
    input: audit_log_store::AuditLogInput,
) -> Result<audit_log_store::AuditLogRecord, String> {
    audit_log_store::create_audit_log(&project_path, &input)
}

#[tauri::command]
fn update_audit_log(
    project_path: String,
    log_id: String,
    input: audit_log_store::AuditLogInput,
) -> Result<audit_log_store::AuditLogRecord, String> {
    audit_log_store::update_audit_log(&project_path, &log_id, &input)
}

#[tauri::command]
fn get_audit_log(
    project_path: String,
    log_id: String,
) -> Result<audit_log_store::AuditLogRecord, String> {
    audit_log_store::get_audit_log(&project_path, &log_id)
}

#[tauri::command]
fn list_audit_logs(
    project_path: String,
    query: String,
    category: String,
) -> Result<Vec<audit_log_store::AuditLogRecord>, String> {
    audit_log_store::list_audit_logs(&project_path, &query, &category)
}

#[tauri::command]
fn list_log_links(
    project_path: String,
    log_id: String,
) -> Result<Vec<audit_log_store::LogLinkRecord>, String> {
    audit_log_store::list_log_links(&project_path, &log_id)
}

#[tauri::command]
fn list_log_backlinks(
    project_path: String,
    target_type: String,
    target_id: String,
) -> Result<Vec<audit_log_store::LogLinkRecord>, String> {
    audit_log_store::list_log_backlinks(&project_path, &target_type, &target_id)
}

#[tauri::command]
fn list_audit_log_templates(
    project_path: String,
) -> Result<Vec<audit_log_store::AuditLogTemplateRecord>, String> {
    audit_log_store::list_audit_log_templates(&project_path)
}

#[tauri::command]
fn save_audit_log_template(
    project_path: String,
    input: audit_log_store::AuditLogTemplateInput,
) -> Result<audit_log_store::AuditLogTemplateRecord, String> {
    audit_log_store::save_audit_log_template(&project_path, &input)
}

#[tauri::command]
fn render_audit_log_template(
    project_path: String,
    template_id: String,
    log_date: String,
) -> Result<String, String> {
    audit_log_store::render_audit_log_template(&project_path, &template_id, &log_date)
}

#[tauri::command]
fn compare_sql_script_versions(
    project_path: String,
    script_id: String,
    from_version_id: String,
    to_version_id: String,
) -> Result<sql_store::SqlVersionDiff, String> {
    sql_store::compare_sql_script_versions(
        &project_path,
        &script_id,
        &from_version_id,
        &to_version_id,
    )
}

#[tauri::command]
fn restore_sql_script_version(
    project_path: String,
    script_id: String,
    version_id: String,
    change_note: String,
) -> Result<sql_store::SqlScriptVersionRecord, String> {
    sql_store::restore_sql_script_version(&project_path, &script_id, &version_id, &change_note)
}

#[tauri::command]
fn export_sql_script_bundle(project_path: String, script_id: String) -> Result<String, String> {
    sql_store::export_sql_script_bundle(&project_path, &script_id)
}

#[tauri::command]
fn compare_asset_versions(
    project_path: String,
    asset_id: String,
    from_version_no: u32,
    to_version_no: u32,
) -> Result<asset_store::AssetVersionComparison, String> {
    asset_store::compare_asset_versions(&project_path, &asset_id, from_version_no, to_version_no)
}

#[tauri::command]
fn bulk_update_asset_metadata(
    project_path: String,
    asset_ids: Vec<String>,
    category: String,
    tags: Vec<String>,
) -> Result<usize, String> {
    asset_store::bulk_update_asset_metadata(&project_path, &asset_ids, &category, &tags)
}

#[tauri::command]
fn export_asset_manifest(project_path: String) -> Result<String, String> {
    asset_store::export_asset_manifest(&project_path)
}

#[tauri::command]
fn create_anomaly(
    project_path: String,
    input: anomaly_store::AnomalyInput,
) -> Result<anomaly_store::AnomalyRecord, String> {
    anomaly_store::create_anomaly(&project_path, &input)
}

#[tauri::command]
fn get_anomaly(
    project_path: String,
    anomaly_id: String,
) -> Result<anomaly_store::AnomalyRecord, String> {
    anomaly_store::get_anomaly(&project_path, &anomaly_id)
}

#[tauri::command]
fn list_anomalies(
    project_path: String,
    query: String,
    category: String,
    status: String,
) -> Result<Vec<anomaly_store::AnomalyRecord>, String> {
    anomaly_store::list_anomalies(&project_path, &query, &category, &status)
}

#[tauri::command]
fn update_anomaly(
    project_path: String,
    anomaly_id: String,
    update: anomaly_store::AnomalyUpdate,
) -> Result<anomaly_store::AnomalyRecord, String> {
    anomaly_store::update_anomaly(&project_path, &anomaly_id, &update)
}

#[tauri::command]
fn transition_anomaly_status(
    project_path: String,
    anomaly_id: String,
    input: anomaly_store::StatusTransitionInput,
) -> Result<anomaly_store::AnomalyRecord, String> {
    anomaly_store::transition_anomaly_status(&project_path, &anomaly_id, &input)
}

#[tauri::command]
fn link_anomaly_evidence(
    project_path: String,
    anomaly_id: String,
    target_type: String,
    target_id: String,
    relation_type: String,
) -> Result<anomaly_store::AnomalyEvidenceRecord, String> {
    anomaly_store::link_anomaly_evidence(
        &project_path,
        &anomaly_id,
        &target_type,
        &target_id,
        &relation_type,
    )
}

#[tauri::command]
fn list_anomaly_evidence(
    project_path: String,
    anomaly_id: String,
) -> Result<Vec<anomaly_store::AnomalyEvidenceRecord>, String> {
    anomaly_store::list_anomaly_evidence(&project_path, &anomaly_id)
}

#[tauri::command]
fn list_anomaly_history(
    project_path: String,
    anomaly_id: String,
) -> Result<Vec<anomaly_store::AnomalyHistoryRecord>, String> {
    anomaly_store::list_anomaly_history(&project_path, &anomaly_id)
}

#[tauri::command]
fn rebuild_search_index(project_path: String) -> Result<usize, String> {
    search_store::rebuild_search_index(&project_path)
}

#[tauri::command]
fn search_project(
    project_path: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<search_store::SearchHit>, String> {
    search_store::search_project(&project_path, &query, limit.unwrap_or(50))
}

#[tauri::command]
fn get_anomaly_dashboard(project_path: String) -> Result<anomaly_store::AnomalyDashboard, String> {
    anomaly_store::get_anomaly_dashboard(&project_path)
}

#[tauri::command]
fn list_deliverable_templates(
    project_path: String,
) -> Result<Vec<deliverable_store::DeliverableTemplate>, String> {
    deliverable_store::list_templates(&project_path)
}

#[tauri::command]
fn save_deliverable_template(
    project_path: String,
    input: deliverable_store::DeliverableTemplateInput,
) -> Result<deliverable_store::DeliverableTemplate, String> {
    deliverable_store::save_template(&project_path, &input)
}

#[tauri::command]
fn create_deliverable_draft(
    project_path: String,
    input: deliverable_store::CreateDraftInput,
) -> Result<deliverable_store::DeliverableDraft, String> {
    deliverable_store::create_draft(&project_path, &input)
}

#[tauri::command]
fn update_deliverable_draft(
    project_path: String,
    draft_id: String,
    title: String,
    body: String,
) -> Result<deliverable_store::DeliverableDraft, String> {
    deliverable_store::update_draft(&project_path, &draft_id, &title, &body)
}

#[tauri::command]
fn get_deliverable_draft(
    project_path: String,
    draft_id: String,
) -> Result<deliverable_store::DeliverableDraft, String> {
    deliverable_store::get_draft(&project_path, &draft_id)
}

#[tauri::command]
fn list_deliverable_drafts(
    project_path: String,
) -> Result<Vec<deliverable_store::DeliverableDraft>, String> {
    deliverable_store::list_drafts(&project_path)
}

#[tauri::command]
fn list_deliverable_sources(
    project_path: String,
    draft_id: String,
) -> Result<Vec<deliverable_store::DeliverableSource>, String> {
    deliverable_store::list_sources(&project_path, &draft_id)
}

#[tauri::command]
fn list_deliverable_status_history(
    project_path: String,
    draft_id: String,
) -> Result<Vec<deliverable_store::DeliverableStatusEvent>, String> {
    deliverable_store::list_status_history(&project_path, &draft_id)
}

#[tauri::command]
fn transition_deliverable_draft(
    project_path: String,
    draft_id: String,
    to_status: String,
    actor: String,
    note: String,
) -> Result<deliverable_store::DeliverableDraft, String> {
    deliverable_store::transition_draft(&project_path, &draft_id, &to_status, &actor, &note)
}

#[tauri::command]
fn export_deliverable_draft_manifest(
    project_path: String,
    draft_id: String,
) -> Result<String, String> {
    deliverable_store::export_draft_manifest(&project_path, &draft_id)
}

#[tauri::command]
fn create_project_backup(
    project_path: String,
    destination_path: String,
) -> Result<backup_store::BackupResult, String> {
    backup_store::backup_project(&project_path, &destination_path)
}

#[tauri::command]
fn verify_project_backup(backup_path: String) -> Result<backup_store::BackupResult, String> {
    backup_store::verify_backup(&backup_path)
}

#[tauri::command]
fn restore_project_backup(
    backup_path: String,
    destination_path: String,
) -> Result<backup_store::RestoreReport, String> {
    backup_store::restore_project(&backup_path, &destination_path)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            initialize_project,
            open_project,
            list_projects,
            get_profile,
            save_profile,
            save_project_checklist,
            get_active_project,
            set_active_project,
            import_asset,
            list_assets,
            list_asset_versions,
            add_asset_version,
            restore_asset_version,
            import_assets_from_directory,
            create_duplicate_reference,
            list_duplicate_references,
            get_asset_metadata,
            update_asset_metadata,
            export_sql_script_bundle,
            restore_sql_script_version,
            compare_sql_script_versions,
            export_asset_manifest,
            bulk_update_asset_metadata,
            compare_asset_versions,
            create_sql_script,
            list_sql_scripts,
            list_sql_script_versions,
            create_sql_script_version,
            record_manual_sql_run,
            list_manual_sql_runs,
            validate_sql_text,
            create_audit_log,
            update_audit_log,
            get_audit_log,
            list_audit_logs,
            list_log_links,
            list_log_backlinks,
            list_audit_log_templates,
            save_audit_log_template,
            create_anomaly,
            get_anomaly,
            list_anomalies,
            update_anomaly,
            transition_anomaly_status,
            link_anomaly_evidence,
            list_anomaly_evidence,
            list_anomaly_history,
            get_anomaly_dashboard,
            export_deliverable_draft_manifest,
            restore_project_backup,
            verify_project_backup,
            create_project_backup,
            transition_deliverable_draft,
            list_deliverable_sources,
            list_deliverable_status_history,
            list_deliverable_drafts,
            get_deliverable_draft,
            update_deliverable_draft,
            create_deliverable_draft,
            save_deliverable_template,
            list_deliverable_templates,
            rebuild_search_index,
            search_project,
            render_audit_log_template,
            read_project_office_preview
        ])
        .run(tauri::generate_context!())
        .expect("error while running Audit Project Manager");
}

#[tauri::command]
fn read_project_office_preview(
    project_path: String,
    relative_path: String,
) -> Result<office_preview::OfficePreview, String> {
    office_preview::read_office_preview(
        std::path::Path::new(&project_path),
        &relative_path,
    )
}
