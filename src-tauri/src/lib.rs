mod project_store;

use project_store::ProjectRecord;

#[tauri::command]
fn initialize_project(
    path: String,
    id: String,
    name: String,
    audit_period: Option<String>,
    dialect: String,
    tags: Vec<String>,
) -> Result<ProjectRecord, String> {
    project_store::initialize_project(
        &path,
        &id,
        &name,
        audit_period.as_deref(),
        &dialect,
        &tags,
    )
}

#[tauri::command]
fn open_project(path: String) -> Result<ProjectRecord, String> {
    project_store::open_project(&path)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![initialize_project, open_project])
        .run(tauri::generate_context!())
        .expect("error while running Audit Project Manager");
}
