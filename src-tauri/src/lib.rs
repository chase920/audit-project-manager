mod app_registry;
mod asset_store;
mod project_store;
mod sql_store;

use app_registry::ProfileRecord;
use project_store::ProjectRecord;
use std::collections::HashMap;
use tauri::{AppHandle, Emitter};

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
async fn import_assets_from_directory(
    app: AppHandle,
    batch_id: String,
    project_path: String,
    source_directory: String,
    category: String,
    duplicate_policy: String,
) -> Result<asset_store::AssetBatchResult, String> {
    let cancelled = asset_store::register_asset_import(&batch_id)?;
    let task_id = batch_id.clone();
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = asset_store::import_assets_from_directory_with_progress(
            &project_path,
            &source_directory,
            &category,
            &duplicate_policy,
            &task_id,
            &cancelled,
            |progress| {
                let _ = app_handle.emit("asset-import-progress", progress);
            },
        );
        asset_store::finish_asset_import(&task_id);
        result
    })
    .await
    .map_err(|error| format!("批量导入任务执行失败：{error}"))?
}

#[tauri::command]
fn cancel_asset_directory_import(batch_id: String) -> Result<bool, String> {
    asset_store::cancel_asset_import(&batch_id)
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
            compare_asset_versions,
            import_assets_from_directory,
            cancel_asset_directory_import,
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
            validate_sql_text
        ])
        .run(tauri::generate_context!())
        .expect("error while running Audit Project Manager");
}
