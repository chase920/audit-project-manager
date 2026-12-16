mod project_store;
mod project_open;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![create_project, open_project])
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
