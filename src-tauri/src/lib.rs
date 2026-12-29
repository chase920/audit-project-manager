mod anomaly_store;
mod app_registry;
mod asset_store;
mod audit_log_store;
mod backup_store;
mod deliverable_store;
mod document_preview;
mod font_compat;
mod health_store;
mod knowledge_store;
mod office_preview;
mod project_store;
mod report_export;
mod report_templates;
mod search_store;
mod sidecar_store;
mod snippet_store;
mod sql_store;
mod summary_store;
mod suspicion_store;
mod timeline_store;

#[cfg(test)]
mod integration_tests;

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
    if !health_store::SEMANTIC_RELATION_TYPES.contains(&relation_type.as_str()) {
        return Err(format!(
            "relation_type 必须是七类受控语义之一：{}",
            health_store::SEMANTIC_RELATION_TYPES.join(" / ")
        ));
    }
    anomaly_store::link_anomaly_evidence(
        &project_path,
        &anomaly_id,
        &target_type,
        &target_id,
        &relation_type,
    )
}

#[tauri::command]
fn get_project_health(project_path: String) -> Result<health_store::ProjectHealth, String> {
    health_store::get_project_health(&project_path)
}

#[tauri::command]
fn update_evidence_link_status(
    project_path: String,
    link_id: String,
    status: String,
) -> Result<(), String> {
    health_store::update_evidence_link_status(&project_path, &link_id, &status)
}

#[tauri::command]
fn bind_evidence_link_version(
    project_path: String,
    link_id: String,
    target_version_no: i64,
    target_sha256: String,
) -> Result<(), String> {
    health_store::bind_evidence_link_version(
        &project_path,
        &link_id,
        target_version_no,
        &target_sha256,
    )
}

#[tauri::command]
fn get_contradiction_cards(
    project_path: String,
) -> Result<Vec<health_store::ContradictionCard>, String> {
    health_store::get_contradiction_cards(&project_path)
}

#[tauri::command]
fn upsert_contradiction_card(
    project_path: String,
    input: health_store::ContradictionCardInput,
) -> Result<health_store::ContradictionCard, String> {
    health_store::upsert_contradiction_card(&project_path, input)
}

#[tauri::command]
fn get_deliverable_contradiction_gate(
    project_path: String,
    deliverable_id: String,
) -> Result<health_store::DeliverableContradictionGate, String> {
    health_store::get_deliverable_contradiction_gate(&project_path, &deliverable_id)
}

#[tauri::command]
fn export_sidecar_metadata(
    project_path: String,
) -> Result<sidecar_store::SidecarExportResult, String> {
    sidecar_store::export_sidecar_metadata(&project_path)
}

#[tauri::command]
fn export_evidence_pack(
    project_path: String,
    deliverable_id: String,
    output_dir: String,
) -> Result<sidecar_store::EvidencePackResult, String> {
    sidecar_store::export_evidence_pack(&project_path, &deliverable_id, &output_dir)
}

#[tauri::command]
fn promote_log_entry(
    project_path: String,
    input: knowledge_store::PromoteLogInput,
) -> Result<knowledge_store::PromoteResult, String> {
    knowledge_store::promote_log_entry(&project_path, &input)
}

#[tauri::command]
fn list_compiled_pages(
    project_path: String,
    kind: String,
) -> Result<Vec<knowledge_store::CompiledPage>, String> {
    knowledge_store::list_compiled_pages(&project_path, &kind)
}

#[tauri::command]
fn get_compiled_page(
    project_path: String,
    page_id: String,
) -> Result<knowledge_store::CompiledPage, String> {
    knowledge_store::get_compiled_page(&project_path, &page_id)
}

#[tauri::command]
fn update_compiled_page(
    project_path: String,
    page_id: String,
    input: knowledge_store::CompiledPageUpdate,
) -> Result<knowledge_store::CompiledPage, String> {
    knowledge_store::update_compiled_page(&project_path, &page_id, &input)
}

#[tauri::command]
fn list_knowledge_changes(
    project_path: String,
    event_type: String,
    limit: i64,
) -> Result<Vec<knowledge_store::KnowledgeChange>, String> {
    knowledge_store::list_knowledge_changes(&project_path, &event_type, limit)
}

#[tauri::command]
fn export_knowledge_change_log_markdown(project_path: String) -> Result<String, String> {
    knowledge_store::export_knowledge_change_log_markdown(&project_path)
}

#[tauri::command]
fn create_material_summary(
    project_path: String,
    input: summary_store::MaterialSummaryInput,
) -> Result<summary_store::SummaryCreateResult, String> {
    summary_store::create_material_summary(&project_path, &input)
}

#[tauri::command]
fn list_material_summaries(
    project_path: String,
    asset_id: String,
) -> Result<Vec<summary_store::MaterialSummary>, String> {
    summary_store::list_material_summaries(&project_path, &asset_id)
}

#[tauri::command]
fn confirm_material_summary(
    project_path: String,
    summary_id: String,
    input: summary_store::SummaryConfirmInput,
) -> Result<summary_store::MaterialSummary, String> {
    summary_store::confirm_material_summary(&project_path, &summary_id, &input)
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
fn rebuild_project_search_index(project_path: String) -> Result<usize, String> {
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

#[tauri::command]
fn create_suspicion_item(
    project_path: String,
    input: suspicion_store::SuspicionInput,
) -> Result<suspicion_store::SuspicionCreateResult, String> {
    suspicion_store::create_suspicion_item(&project_path, &input)
}

#[tauri::command]
fn list_suspicion_items(
    project_path: String,
    status_filter: String,
) -> Result<Vec<suspicion_store::SuspicionRecord>, String> {
    suspicion_store::list_suspicion_items(&project_path, &status_filter)
}

#[tauri::command]
fn promote_suspicion_to_anomaly(
    project_path: String,
    suspicion_id: String,
    input: suspicion_store::PromoteSuspicionInput,
) -> Result<suspicion_store::PromoteSuspicionResult, String> {
    suspicion_store::promote_suspicion_to_anomaly(&project_path, &suspicion_id, &input)
}

#[tauri::command]
fn get_object_timeline(
    project_path: String,
    entity_type: String,
    entity_id: String,
) -> Result<Vec<timeline_store::TimelineEvent>, String> {
    timeline_store::get_object_timeline(&project_path, &entity_type, &entity_id)
}

#[tauri::command]
fn save_sql_snippet(
    project_path: String,
    input: snippet_store::SnippetInput,
) -> Result<snippet_store::SqlSnippet, String> {
    snippet_store::save_sql_snippet(&project_path, &input)
}

#[tauri::command]
fn list_sql_snippets(
    project_path: String,
    category_filter: String,
) -> Result<Vec<snippet_store::SqlSnippet>, String> {
    snippet_store::list_sql_snippets(&project_path, &category_filter)
}

#[tauri::command]
fn delete_sql_snippet(project_path: String, snippet_id: String) -> Result<bool, String> {
    snippet_store::delete_sql_snippet(&project_path, &snippet_id)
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
            report_ofd_7z_assessment,
            compare_sql_script_versions,
            restore_sql_script_version,
            export_sql_script_bundle,
            create_anomaly,
            get_anomaly,
            list_anomalies,
            update_anomaly,
            transition_anomaly_status,
            link_anomaly_evidence,
            list_anomaly_evidence,
            list_anomaly_history,
            get_anomaly_dashboard,
            rebuild_project_search_index,
            search_project,
            list_deliverable_templates,
            save_deliverable_template,
            create_deliverable_draft,
            update_deliverable_draft,
            get_deliverable_draft,
            list_deliverable_drafts,
            list_deliverable_sources,
            list_deliverable_status_history,
            transition_deliverable_draft,
            export_deliverable_draft_manifest,
            create_project_backup,
            verify_project_backup,
            restore_project_backup,
            read_project_office_preview,
            get_project_health,
            update_evidence_link_status,
            bind_evidence_link_version,
            get_contradiction_cards,
            upsert_contradiction_card,
            get_deliverable_contradiction_gate,
            export_sidecar_metadata,
            export_evidence_pack,
            promote_log_entry,
            list_compiled_pages,
            get_compiled_page,
            update_compiled_page,
            list_knowledge_changes,
            export_knowledge_change_log_markdown,
            create_material_summary,
            list_material_summaries,
            confirm_material_summary,
            create_suspicion_item,
            list_suspicion_items,
            promote_suspicion_to_anomaly,
            get_object_timeline,
            save_sql_snippet,
            list_sql_snippets,
            delete_sql_snippet,
            read_project_document_bytes,
            read_project_text_preview,
            read_project_ofd_preview,
            read_project_archive_preview
        ])
        .run(tauri::generate_context!())
        .expect("error while running Audit Project Manager");
}

#[tauri::command]
fn read_project_office_preview(
    project_path: String,
    relative_path: String,
) -> Result<office_preview::OfficePreview, String> {
    office_preview::read_office_preview(std::path::Path::new(&project_path), &relative_path)
}

#[tauri::command]
fn read_project_document_bytes(
    project_path: String,
    relative_path: String,
) -> Result<document_preview::DocumentBytes, String> {
    document_preview::read_document_bytes(std::path::Path::new(&project_path), &relative_path)
}

#[tauri::command]
fn read_project_text_preview(
    project_path: String,
    relative_path: String,
) -> Result<document_preview::TextPreview, String> {
    document_preview::read_text_preview(std::path::Path::new(&project_path), &relative_path)
}

#[tauri::command]
fn read_project_ofd_preview(
    project_path: String,
    relative_path: String,
) -> Result<document_preview::OfdPreview, String> {
    document_preview::read_ofd_preview(std::path::Path::new(&project_path), &relative_path)
}

#[tauri::command]
fn read_project_archive_preview(
    project_path: String,
    relative_path: String,
    entry_name: String,
) -> Result<document_preview::ArchivePreview, String> {
    document_preview::read_archive_preview(
        std::path::Path::new(&project_path),
        &relative_path,
        &entry_name,
    )
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::{fs, path::Path, thread, time::Duration};

    pub(crate) fn remove_dir_all_retry(path: &Path) {
        for attempt in 0..20 {
            match fs::remove_dir_all(path) {
                Ok(()) => return,
                Err(error) => {
                    let transient =
                        cfg!(windows) && matches!(error.raw_os_error(), Some(5) | Some(32));
                    if !transient || attempt == 19 {
                        panic!("清理测试目录失败 {}：{error}", path.display());
                    }
                    thread::sleep(Duration::from_millis(30 * (attempt + 1)));
                }
            }
        }
    }
}
