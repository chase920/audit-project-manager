mod project_store;
mod project_open;
mod asset_import;
mod asset_versions;
mod daily_logs;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![create_project, open_project, import_asset, list_assets, search_assets, list_asset_versions, update_asset, restore_asset_version, list_daily_logs, save_daily_log, link_asset_to_log, list_log_assets, list_asset_logs, unlink_asset_from_log])
        .run(tauri::generate_context!())
        .expect("error while running Audit Project Manager");
}

#[derive(serde::Serialize)]
struct ProjectCreated {
    id: String,
    name: String,
    path: String,
    database_path: String,
}

#[tauri::command]
fn create_project(name: String, project_path: String) -> Result<ProjectCreated, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("项目名称不能为空".to_string());
    }
    let path = std::path::PathBuf::from(project_path);
    let created = project_store::create_project(&path, name)?;
    Ok(ProjectCreated {
        id: created.id,
        name: created.name,
        path: created.path.to_string_lossy().into_owned(),
        database_path: created.database_path.to_string_lossy().into_owned(),
    })
}

#[derive(serde::Serialize)]
struct ProjectOpened {
    id: String,
    name: String,
    path: String,
    database_path: String,
}

#[tauri::command]
fn open_project(project_path: String) -> Result<ProjectOpened, String> {
    let path = std::path::PathBuf::from(project_path);
    let opened = project_open::open_project(&path)?;
    Ok(ProjectOpened {
        id: opened.id,
        name: opened.name,
        path: opened.path.to_string_lossy().into_owned(),
        database_path: opened.database_path.to_string_lossy().into_owned(),
    })
}

#[derive(serde::Serialize)]
struct AssetImported {
    id: String,
    name: String,
    relative_path: String,
    sha256: String,
    size_bytes: u64,
    version_number: i64,
}

#[tauri::command]
fn import_asset(
    project_path: String,
    source_path: String,
    category: String,
    change_note: Option<String>,
) -> Result<AssetImported, String> {
    let project = std::path::PathBuf::from(project_path);
    let source = std::path::PathBuf::from(source_path);
    let imported = asset_import::import_asset(
        &project,
        &source,
        &category,
        change_note.as_deref(),
    )?;
    Ok(AssetImported {
        id: imported.id,
        name: imported.name,
        relative_path: imported.relative_path,
        sha256: imported.sha256,
        size_bytes: imported.size_bytes,
        version_number: imported.version_number,
    })
}

#[tauri::command]
fn list_assets(project_path: String) -> Result<Vec<asset_import::ImportedAsset>, String> {
    let project = std::path::PathBuf::from(project_path);
    asset_import::list_assets(&project)
}

#[tauri::command]
fn search_assets(project_path: String, query: String) -> Result<Vec<asset_import::ImportedAsset>, String> {
    let project = std::path::PathBuf::from(project_path);
    asset_import::search_assets(&project, &query)
}

#[tauri::command]
fn list_asset_versions(project_path: String, asset_id: String) -> Result<Vec<asset_versions::AssetVersion>, String> {
    let project = std::path::PathBuf::from(project_path);
    asset_versions::list_asset_versions(&project, &asset_id)
}

#[tauri::command]
fn list_daily_logs(project_path: String) -> Result<Vec<daily_logs::DailyLog>, String> {
    daily_logs::list_daily_logs(std::path::Path::new(&project_path))
}

#[tauri::command]
fn save_daily_log(
    project_path: String,
    id: Option<String>,
    log_date: String,
    title: String,
    content: String,
) -> Result<daily_logs::DailyLog, String> {
    daily_logs::save_daily_log(
        std::path::Path::new(&project_path),
        id.as_deref(),
        &log_date,
        &title,
        &content,
    )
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
fn restore_asset_version(
    project_path: String,
    asset_id: String,
    version_id: String,
) -> Result<asset_import::ImportedAsset, String> {
    asset_versions::restore_asset_version(
        std::path::Path::new(&project_path),
        &asset_id,
        &version_id,
    )
}

#[tauri::command]
fn update_asset(
    project_path: String,
    asset_id: String,
    source_path: String,
    change_note: Option<String>,
) -> Result<asset_import::ImportedAsset, String> {
    asset_versions::update_asset(
        std::path::Path::new(&project_path),
        &asset_id,
        std::path::Path::new(&source_path),
        change_note.as_deref(),
    )
}
