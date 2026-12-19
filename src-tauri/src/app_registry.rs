use crate::project_store::ProjectRecord;
use rusqlite::{params, Connection};
use std::{fs, path::PathBuf, time::Duration};
use tauri::{AppHandle, Manager};

const REGISTRY_SCHEMA_VERSION: i64 = 1;

fn registry_path(app: &AppHandle) -> Result<PathBuf, String> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法定位应用数据目录：{error}"))?;
    fs::create_dir_all(&directory)
        .map_err(|error| format!("无法创建应用数据目录：{error}"))?;

    let path = directory.join("project-registry.sqlite");
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err("项目注册表路径不是普通文件。".into());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("检查项目注册表失败：{error}")),
    }
    Ok(path)
}

fn open_registry(app: &AppHandle) -> Result<Connection, String> {
    let path = registry_path(app)?;
    let mut connection = Connection::open(path)
        .map_err(|error| format!("打开项目注册表失败：{error}"))?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(|error| format!("设置注册表并发等待时间失败：{error}"))?;

    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| format!("读取注册表版本失败：{error}"))?;
    if version > REGISTRY_SCHEMA_VERSION {
        return Err(format!(
            "项目注册表版本 {version} 高于当前应用支持版本 {REGISTRY_SCHEMA_VERSION}。"
        ));
    }
    if version == 0 {
        let transaction = connection
            .transaction()
            .map_err(|error| format!("启动项目注册表初始化事务失败：{error}"))?;
        transaction
            .execute_batch(
                "CREATE TABLE projects (
                    project_id TEXT PRIMARY KEY NOT NULL,
                    project_path TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL,
                    audit_period TEXT,
                    dialect TEXT NOT NULL,
                    tags_json TEXT NOT NULL DEFAULT '[]',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    last_opened_at TEXT NOT NULL
                );
                CREATE INDEX idx_projects_last_opened
                    ON projects(last_opened_at DESC);",
            )
            .map_err(|error| format!("初始化项目注册表失败：{error}"))?;
        transaction
            .pragma_update(None, "user_version", REGISTRY_SCHEMA_VERSION)
            .map_err(|error| format!("更新项目注册表版本失败：{error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("提交项目注册表初始化失败：{error}"))?;
    }
    Ok(connection)
}

pub fn register_project(app: &AppHandle, project: &ProjectRecord) -> Result<(), String> {
    let connection = open_registry(app)?;
    connection
        .execute(
            "INSERT INTO projects (
                project_id, project_path, name, audit_period, dialect, tags_json,
                created_at, updated_at, last_opened_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%s', 'now'))
            ON CONFLICT(project_id) DO UPDATE SET
                project_path = excluded.project_path,
                name = excluded.name,
                audit_period = excluded.audit_period,
                dialect = excluded.dialect,
                tags_json = excluded.tags_json,
                updated_at = excluded.updated_at,
                last_opened_at = excluded.last_opened_at",
            params![
                project.id,
                project.folder_path,
                project.name,
                project.audit_period,
                project.dialect,
                serde_json::to_string(&project.tags).map_err(|error| error.to_string())?,
                project.created_at,
                project.updated_at,
            ],
        )
        .map_err(|error| format!("登记项目失败：{error}"))?;
    Ok(())
}

pub fn list_projects(app: &AppHandle) -> Result<Vec<ProjectRecord>, String> {
    let path = registry_path(app)?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let connection = open_registry(app)?;
    let mut statement = connection
        .prepare(
            "SELECT project_id, name, project_path, audit_period, dialect,
                    tags_json, created_at, updated_at
             FROM projects ORDER BY last_opened_at DESC, updated_at DESC",
        )
        .map_err(|error| format!("准备项目列表查询失败：{error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(|error| format!("读取项目列表失败：{error}"))?;

    rows.map(|row| {
        let (id, name, folder_path, audit_period, dialect, tags_json, created_at, updated_at) =
            row.map_err(|error| format!("读取项目列表记录失败：{error}"))?;
        Ok(ProjectRecord {
            id,
            name,
            folder_path,
            audit_period,
            dialect,
            tags: serde_json::from_str(&tags_json)
                .map_err(|error| format!("项目注册表标签数据损坏：{error}"))?,
            created_at,
            updated_at,
        })
    })
    .collect()
}
