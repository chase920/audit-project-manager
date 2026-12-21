mod app_registry;
mod asset_store;
mod audit_log_store;
mod font_compat;
mod project_store;
mod report_export;
mod report_templates;
mod sql_store;

#[cfg(test)]
mod project_persistence_regression;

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
fn search_assets(
    project_path: String,
    query: String,
) -> Result<Vec<asset_store::AssetRecord>, String> {
    asset_store::search_assets(&project_path, &query)
}

#[tauri::command]
fn rebuild_search_index(project_path: String) -> Result<usize, String> {
    asset_store::rebuild_asset_search_index(&project_path)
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
fn ensure_report_builtin_templates(project_path: String) -> Result<usize, String> {
    report_templates::ensure_builtin_templates(std::path::Path::new(&project_path))
}

#[tauri::command]
fn list_report_templates(
    project_path: String,
) -> Result<Vec<report_templates::ReportTemplate>, String> {
    report_templates::list_templates(std::path::Path::new(&project_path))
}

#[tauri::command]
fn save_report_template(
    project_path: String,
    id: Option<String>,
    name: String,
    category: String,
    description: String,
    body_markdown: String,
    change_note: String,
) -> Result<report_templates::ReportTemplate, String> {
    report_templates::save_template(
        std::path::Path::new(&project_path),
        id.as_deref(),
        &name,
        &category,
        &description,
        &body_markdown,
        &change_note,
    )
}

#[tauri::command]
fn list_report_template_versions(
    project_path: String,
    template_id: String,
) -> Result<Vec<String>, String> {
    report_templates::template_versions(std::path::Path::new(&project_path), &template_id)
}

#[tauri::command]
fn list_report_drafts(project_path: String) -> Result<Vec<report_templates::ReportDraft>, String> {
    report_templates::list_drafts(std::path::Path::new(&project_path))
}

#[tauri::command]
fn create_report_draft(
    project_path: String,
    template_id: String,
    title: String,
    prepared_by: String,
) -> Result<report_templates::ReportDraft, String> {
    report_templates::create_draft(
        std::path::Path::new(&project_path),
        &template_id,
        &title,
        &prepared_by,
    )
}

#[tauri::command]
fn update_report_draft(
    project_path: String,
    draft_id: String,
    content_markdown: String,
    editor: String,
) -> Result<report_templates::ReportDraft, String> {
    report_templates::update_draft(
        std::path::Path::new(&project_path),
        &draft_id,
        &content_markdown,
        &editor,
    )
}

#[tauri::command]
fn confirm_report_draft(
    project_path: String,
    draft_id: String,
    actor: String,
) -> Result<report_templates::ReportDraft, String> {
    report_templates::confirm_draft(std::path::Path::new(&project_path), &draft_id, &actor)
}

#[tauri::command]
fn submit_report_draft(
    project_path: String,
    draft_id: String,
    submitter: String,
) -> Result<report_templates::ReportDraft, String> {
    report_templates::submit_draft(std::path::Path::new(&project_path), &draft_id, &submitter)
}

#[tauri::command]
fn review_report_draft(
    project_path: String,
    draft_id: String,
    reviewer: String,
    approve: bool,
    note: String,
) -> Result<report_templates::ReportDraft, String> {
    report_templates::review_draft(
        std::path::Path::new(&project_path),
        &draft_id,
        &reviewer,
        approve,
        &note,
    )
}

#[tauri::command]
fn reopen_report_draft(
    project_path: String,
    draft_id: String,
    actor: String,
) -> Result<report_templates::ReportDraft, String> {
    report_templates::reopen_draft(std::path::Path::new(&project_path), &draft_id, &actor)
}

#[tauri::command]
fn list_report_draft_events(
    project_path: String,
    draft_id: String,
) -> Result<Vec<report_templates::DraftEvent>, String> {
    report_templates::draft_events(std::path::Path::new(&project_path), &draft_id)
}

#[tauri::command]
fn export_report_package(
    project_path: String,
    draft_id: String,
    output_path: String,
) -> Result<report_templates::ExportReceipt, String> {
    report_export::export_package(
        std::path::Path::new(&project_path),
        &draft_id,
        std::path::Path::new(&output_path),
    )
}

#[tauri::command]
fn verify_report_package(package_path: String) -> Result<Vec<String>, String> {
    report_export::verify_package(std::path::Path::new(&package_path))
}

#[tauri::command]
fn report_font_compatibility() -> Vec<font_compat::FontResolution> {
    report_templates::font_compatibility_report()
}

#[tauri::command]
fn report_ofd_7z_assessment() -> Vec<(String, String)> {
    report_export::ofd_7z_assessment()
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
            search_assets,
            rebuild_search_index,
            list_asset_versions,
            add_asset_version,
            restore_asset_version,
            compare_asset_versions,
            import_assets_from_directory,
            create_duplicate_reference,
            list_duplicate_references,
            get_asset_metadata,
            update_asset_metadata,
            bulk_update_asset_metadata,
            export_asset_manifest,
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
            render_audit_log_template,
            ensure_report_builtin_templates,
            list_report_templates,
            save_report_template,
            list_report_template_versions,
            list_report_drafts,
            create_report_draft,
            update_report_draft,
            confirm_report_draft,
            submit_report_draft,
            review_report_draft,
            reopen_report_draft,
            list_report_draft_events,
            export_report_package,
            verify_report_package,
            report_font_compatibility,
            report_ofd_7z_assessment
        ])
        .run(tauri::generate_context!())
        .expect("error while running Audit Project Manager");
}
