use crate::project_store::ProjectRecord;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{AppHandle, Manager};

const REGISTRY_SCHEMA_VERSION: i64 = 3;

fn registry_path(app: &AppHandle) -> Result<PathBuf, String> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法定位应用数据目录：{error}"))?;
    fs::create_dir_all(&directory).map_err(|error| format!("无法创建应用数据目录：{error}"))?;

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
    open_registry_path(&path)
}

fn open_registry_path(path: &Path) -> Result<Connection, String> {
    let mut connection =
        Connection::open(path).map_err(|error| format!("打开项目注册表失败：{error}"))?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(|error| format!("设置注册表并发等待时间失败：{error}"))?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| format!("启用项目注册表外键约束失败：{error}"))?;

    loop {
        let current: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| format!("读取注册表版本失败：{error}"))?;
        if current > REGISTRY_SCHEMA_VERSION {
            return Err(format!(
                "项目注册表版本 {current} 高于当前应用支持版本 {REGISTRY_SCHEMA_VERSION}。"
            ));
        }
        if current == REGISTRY_SCHEMA_VERSION {
            break;
        }

        let next_version = current + 1;
        let migration_sql = match next_version {
            1 => {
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
                    ON projects(last_opened_at DESC);"
            }
            2 => {
                "CREATE TABLE project_checklists (
                    project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE,
                    checklist_json TEXT NOT NULL DEFAULT '{}',
                    updated_at TEXT NOT NULL
                );
                CREATE TABLE user_profile (
                    id INTEGER PRIMARY KEY CHECK(id = 1),
                    name TEXT NOT NULL DEFAULT '',
                    employee_no TEXT NOT NULL DEFAULT '',
                    next_fact_number INTEGER NOT NULL DEFAULT 1 CHECK(next_fact_number > 0),
                    updated_at TEXT NOT NULL
                );"
            }
            3 => {
                "CREATE TABLE workspace_state (
                    id INTEGER PRIMARY KEY CHECK(id = 1),
                    active_project_id TEXT REFERENCES projects(project_id) ON DELETE SET NULL,
                    updated_at TEXT NOT NULL
                );"
            }
            _ => return Err(format!("缺少项目注册表迁移 v{next_version}。")),
        };

        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("启动注册表迁移事务失败：{error}"))?;
        let locked_version: i64 = transaction
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| format!("读取事务内注册表版本失败：{error}"))?;
        if locked_version > REGISTRY_SCHEMA_VERSION {
            return Err(format!(
                "项目注册表版本 {locked_version} 高于当前应用支持版本 {REGISTRY_SCHEMA_VERSION}。"
            ));
        }
        if locked_version >= next_version {
            transaction
                .commit()
                .map_err(|error| format!("结束并发注册表迁移事务失败：{error}"))?;
            continue;
        }

        transaction
            .execute_batch(migration_sql)
            .map_err(|error| format!("执行项目注册表迁移 v{next_version} 失败：{error}"))?;
        transaction
            .pragma_update(None, "user_version", next_version)
            .map_err(|error| format!("更新项目注册表版本失败：{error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("提交项目注册表迁移失败：{error}"))?;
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
    connection
        .execute(
            "INSERT INTO workspace_state (id, active_project_id, updated_at)
             VALUES (1, ?1, strftime('%s', 'now'))
             ON CONFLICT(id) DO UPDATE SET
                active_project_id = excluded.active_project_id,
                updated_at = excluded.updated_at",
            [&project.id],
        )
        .map_err(|error| format!("保存当前项目选择失败：{error}"))?;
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
            "SELECT p.project_id, p.name, p.project_path, p.audit_period, p.dialect,
                    p.tags_json, p.created_at, p.updated_at,
                    COALESCE(c.checklist_json, '{}')
             FROM projects p
             LEFT JOIN project_checklists c ON c.project_id = p.project_id
             ORDER BY p.last_opened_at DESC, p.updated_at DESC",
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
                row.get::<_, String>(8)?,
            ))
        })
        .map_err(|error| format!("读取项目列表失败：{error}"))?;

    rows.map(|row| {
        let (
            id,
            name,
            folder_path,
            audit_period,
            dialect,
            tags_json,
            created_at,
            updated_at,
            checklist_json,
        ) = row.map_err(|error| format!("读取项目列表记录失败：{error}"))?;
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
            checklist: serde_json::from_str(&checklist_json)
                .map_err(|error| format!("项目驾驶舱数据损坏：{error}"))?,
        })
    })
    .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRecord {
    pub name: String,
    pub employee_no: String,
    pub next_fact_number: u32,
}

impl Default for ProfileRecord {
    fn default() -> Self {
        Self {
            name: String::new(),
            employee_no: String::new(),
            next_fact_number: 1,
        }
    }
}

fn load_profile_from(connection: &Connection) -> Result<ProfileRecord, String> {
    let row = connection
        .query_row(
            "SELECT name, employee_no, next_fact_number
             FROM user_profile WHERE id = 1",
            [],
            |row| {
                Ok(ProfileRecord {
                    name: row.get(0)?,
                    employee_no: row.get(1)?,
                    next_fact_number: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(|error| format!("读取个人资料失败：{error}"))?;
    Ok(row.unwrap_or_default())
}

fn save_profile_to(
    connection: &Connection,
    profile: &ProfileRecord,
) -> Result<ProfileRecord, String> {
    let name = profile.name.trim();
    let employee_no = profile.employee_no.trim();
    if name.chars().count() > 100 || employee_no.chars().count() > 64 {
        return Err("审计员姓名或员工号长度超出限制。".into());
    }
    if profile.next_fact_number == 0 {
        return Err("事实确认书编号必须大于 0。".into());
    }

    connection
        .execute(
            "INSERT INTO user_profile (id, name, employee_no, next_fact_number, updated_at)
             VALUES (1, ?1, ?2, ?3, strftime('%s', 'now'))
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                employee_no = excluded.employee_no,
                next_fact_number = excluded.next_fact_number,
                updated_at = excluded.updated_at",
            params![name, employee_no, profile.next_fact_number],
        )
        .map_err(|error| format!("保存个人资料失败：{error}"))?;

    Ok(ProfileRecord {
        name: name.to_string(),
        employee_no: employee_no.to_string(),
        next_fact_number: profile.next_fact_number,
    })
}

pub fn load_profile(app: &AppHandle) -> Result<ProfileRecord, String> {
    let connection = open_registry(app)?;
    load_profile_from(&connection)
}

pub fn save_profile(app: &AppHandle, profile: &ProfileRecord) -> Result<ProfileRecord, String> {
    let connection = open_registry(app)?;
    save_profile_to(&connection, profile)
}

fn load_project_checklist_from(
    connection: &Connection,
    project_id: &str,
) -> Result<HashMap<String, bool>, String> {
    let json = connection
        .query_row(
            "SELECT checklist_json FROM project_checklists WHERE project_id = ?1",
            [project_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("读取项目阶段任务失败：{error}"))?;
    match json {
        Some(value) => {
            serde_json::from_str(&value).map_err(|error| format!("项目阶段任务数据损坏：{error}"))
        }
        None => Ok(HashMap::new()),
    }
}

fn save_project_checklist_to(
    connection: &Connection,
    project_id: &str,
    checklist: &HashMap<String, bool>,
) -> Result<HashMap<String, bool>, String> {
    if project_id.trim().is_empty() || project_id.len() > 64 || checklist.len() > 100 {
        return Err("项目标识或阶段任务数量无效。".into());
    }
    if checklist.keys().any(|key| {
        key.is_empty()
            || key.len() > 64
            || !key.chars().all(|character| {
                character.is_ascii_lowercase()
                    || character.is_ascii_digit()
                    || character == '-'
                    || character == '_'
            })
    }) {
        return Err("阶段任务标识格式无效。".into());
    }

    let json =
        serde_json::to_string(checklist).map_err(|error| format!("序列化阶段任务失败：{error}"))?;
    let changed = connection
        .execute(
            "INSERT INTO project_checklists (project_id, checklist_json, updated_at)
             VALUES (?1, ?2, strftime('%s', 'now'))
             ON CONFLICT(project_id) DO UPDATE SET
                checklist_json = excluded.checklist_json,
                updated_at = excluded.updated_at",
            params![project_id, json],
        )
        .map_err(|error| format!("保存项目阶段任务失败：{error}"))?;
    if changed == 0 {
        return Err("项目阶段任务未能保存。".into());
    }
    Ok(checklist.clone())
}

pub fn load_project_checklist(
    app: &AppHandle,
    project_id: &str,
) -> Result<HashMap<String, bool>, String> {
    let connection = open_registry(app)?;
    load_project_checklist_from(&connection, project_id)
}

pub fn save_project_checklist(
    app: &AppHandle,
    project_id: &str,
    checklist: &HashMap<String, bool>,
) -> Result<HashMap<String, bool>, String> {
    let connection = open_registry(app)?;
    save_project_checklist_to(&connection, project_id, checklist)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(1);

    fn temporary_database() -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "apm-registry-test-{}-{}",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        directory.join("registry.sqlite")
    }

    #[test]
    fn registry_migrates_to_latest_schema_and_is_idempotent() {
        let path = temporary_database();
        let connection = open_registry_path(&path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, REGISTRY_SCHEMA_VERSION);
        drop(connection);

        let connection = open_registry_path(&path).unwrap();
        let table_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master
                 WHERE type = 'table'
                 AND name IN ('projects', 'user_profile', 'project_checklists', 'workspace_state')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 4);
        drop(connection);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn registry_v1_upgrade_preserves_registered_projects() {
        let path = temporary_database();
        let connection = Connection::open(&path).unwrap();
        connection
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
                INSERT INTO projects VALUES
                    ('legacy', 'C:/audit/legacy', '旧项目', NULL, 'MySQL', '[]',
                     'created', 'updated', 'opened');
                PRAGMA user_version = 1;",
            )
            .unwrap();
        drop(connection);

        let connection = open_registry_path(&path).unwrap();
        let name: String = connection
            .query_row(
                "SELECT name FROM projects WHERE project_id = 'legacy'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(name, "旧项目");
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, REGISTRY_SCHEMA_VERSION);

        drop(connection);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn registry_rejects_newer_schema_version() {
        let path = temporary_database();
        let connection = Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 999).unwrap();
        drop(connection);

        let error = open_registry_path(&path).unwrap_err();
        assert!(error.contains("高于当前应用支持版本"));

        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn auditor_profile_round_trips_and_rejects_invalid_values() {
        let path = temporary_database();
        let connection = open_registry_path(&path).unwrap();
        assert_eq!(
            load_profile_from(&connection).unwrap(),
            ProfileRecord::default()
        );

        let profile = ProfileRecord {
            name: "审计员".into(),
            employee_no: "A-100".into(),
            next_fact_number: 12,
        };
        assert_eq!(save_profile_to(&connection, &profile).unwrap(), profile);
        assert_eq!(load_profile_from(&connection).unwrap(), profile);

        let invalid = ProfileRecord {
            name: "姓名".repeat(51),
            employee_no: String::new(),
            next_fact_number: 1,
        };
        assert!(save_profile_to(&connection, &invalid).is_err());
        let invalid_number = ProfileRecord {
            next_fact_number: 0,
            ..profile
        };
        assert!(save_profile_to(&connection, &invalid_number).is_err());

        drop(connection);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn project_checklist_round_trips_and_enforces_project_reference() {
        let path = temporary_database();
        let connection = open_registry_path(&path).unwrap();
        connection
            .execute(
                "INSERT INTO projects
                 (project_id, project_path, name, dialect, created_at, updated_at, last_opened_at)
                 VALUES ('p-1', 'C:/audit/p-1', '项目一', 'MySQL', 'now', 'now', 'now')",
                [],
            )
            .unwrap();

        let checklist = HashMap::from([("init".to_string(), true), ("collect".to_string(), false)]);
        assert_eq!(
            save_project_checklist_to(&connection, "p-1", &checklist).unwrap(),
            checklist
        );
        assert_eq!(
            load_project_checklist_from(&connection, "p-1").unwrap(),
            checklist
        );
        assert!(save_project_checklist_to(&connection, "missing-project", &checklist).is_err());
        assert!(save_project_checklist_to(
            &connection,
            "p-1",
            &HashMap::from([("Invalid KEY".to_string(), true)])
        )
        .is_err());

        drop(connection);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
    #[test]
    fn concurrent_registry_migrations_are_serialized_safely() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let path = temporary_database();
        let barrier = Arc::new(Barrier::new(2));
        let mut workers = Vec::new();

        for _ in 0..2 {
            let worker_path = path.clone();
            let start = Arc::clone(&barrier);
            workers.push(thread::spawn(move || {
                start.wait();
                open_registry_path(&worker_path).map(drop)
            }));
        }

        for worker in workers {
            worker.join().unwrap().unwrap();
        }

        let connection = open_registry_path(&path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, REGISTRY_SCHEMA_VERSION);
        drop(connection);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
}

fn get_active_project_from(connection: &Connection) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT active_project_id FROM workspace_state WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map(|value| value.flatten())
        .map_err(|error| format!("读取当前项目选择失败：{error}"))
}

fn set_active_project_in(
    connection: &Connection,
    project_id: Option<&str>,
) -> Result<Option<String>, String> {
    if project_id.is_some_and(|id| id.trim().is_empty() || id.len() > 64) {
        return Err("当前项目标识无效。".into());
    }
    connection
        .execute(
            "INSERT INTO workspace_state (id, active_project_id, updated_at)
             VALUES (1, ?1, strftime('%s', 'now'))
             ON CONFLICT(id) DO UPDATE SET
                active_project_id = excluded.active_project_id,
                updated_at = excluded.updated_at",
            [project_id],
        )
        .map_err(|error| format!("保存当前项目选择失败：{error}"))?;
    Ok(project_id.map(str::to_string))
}

pub fn get_active_project(app: &AppHandle) -> Result<Option<String>, String> {
    let connection = open_registry(app)?;
    get_active_project_from(&connection)
}

pub fn set_active_project(
    app: &AppHandle,
    project_id: Option<&str>,
) -> Result<Option<String>, String> {
    let connection = open_registry(app)?;
    set_active_project_in(&connection, project_id)
}

#[cfg(test)]
mod active_project_tests {
    use super::*;

    #[test]
    fn active_project_selection_round_trips_and_checks_foreign_keys() {
        let path = std::env::temp_dir().join(format!(
            "apm-active-project-test-{}.sqlite",
            std::process::id()
        ));
        let connection = open_registry_path(&path).unwrap();
        connection
            .execute(
                "INSERT INTO projects
                 (project_id, project_path, name, dialect, created_at, updated_at, last_opened_at)
                 VALUES ('p-1', 'C:/audit/p-1', '项目一', 'MySQL', 'now', 'now', 'now')",
                [],
            )
            .unwrap();

        assert_eq!(get_active_project_from(&connection).unwrap(), None);
        assert_eq!(
            set_active_project_in(&connection, Some("p-1")).unwrap(),
            Some("p-1".into())
        );
        assert_eq!(
            get_active_project_from(&connection).unwrap(),
            Some("p-1".into())
        );
        assert!(set_active_project_in(&connection, Some("missing")).is_err());
        assert!(set_active_project_in(&connection, Some(" ")).is_err());
        assert_eq!(set_active_project_in(&connection, None).unwrap(), None);
        assert_eq!(get_active_project_from(&connection).unwrap(), None);

        drop(connection);
        fs::remove_file(&path).unwrap();
    }
}
