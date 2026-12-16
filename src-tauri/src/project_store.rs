use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const PROJECT_FOLDERS: &[&str] = &[
    "01_调阅资料/公共",
    "01_调阅资料/专门",
    "02_SQL脚本",
    "03_检查日志",
    "04_异常数据",
    "05_项目成果",
    "06_附件",
];

const INITIAL_SCHEMA: &str = r#"
CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE assets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    relative_path TEXT NOT NULL UNIQUE,
    media_type TEXT,
    category TEXT NOT NULL DEFAULT 'specialized'
        CHECK(category IN ('public', 'specialized', 'attachment')),
    size_bytes INTEGER NOT NULL DEFAULT 0 CHECK(size_bytes >= 0),
    sha256 TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE asset_versions (
    id TEXT PRIMARY KEY,
    asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
    version_number INTEGER NOT NULL CHECK(version_number > 0),
    sha256 TEXT NOT NULL,
    snapshot_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK(size_bytes >= 0),
    change_note TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(asset_id, version_number)
);
CREATE TABLE tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);
CREATE TABLE asset_tags (
    asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(asset_id, tag_id)
);
CREATE TABLE links (
    id TEXT PRIMARY KEY NOT NULL,
    source_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    relation TEXT NOT NULL DEFAULT 'related',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(source_type, source_id, target_type, target_id, relation)
);
CREATE TABLE daily_logs (
    id TEXT PRIMARY KEY,
    log_date TEXT NOT NULL,
    title TEXT NOT NULL,
    content TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE anomalies (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    category TEXT,
    status TEXT NOT NULL DEFAULT 'open',
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE deliverables (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft',
    relative_path TEXT,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE sql_scripts (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    category TEXT,
    dialect TEXT,
    purpose TEXT NOT NULL DEFAULT '',
    tags_json TEXT NOT NULL DEFAULT '[]',
    current_version_id TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE sql_script_versions (
    id TEXT PRIMARY KEY,
    script_id TEXT NOT NULL REFERENCES sql_scripts(id) ON DELETE CASCADE,
    version_number INTEGER NOT NULL CHECK(version_number > 0),
    content TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    change_note TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(script_id, version_number)
);
CREATE TABLE sql_run_records (
    id TEXT PRIMARY KEY,
    script_id TEXT NOT NULL REFERENCES sql_scripts(id),
    script_version_id TEXT NOT NULL REFERENCES sql_script_versions(id),
    executed_at TEXT,
    platform TEXT,
    context TEXT NOT NULL DEFAULT '',
    outcome TEXT,
    elapsed_ms INTEGER CHECK(elapsed_ms IS NULL OR elapsed_ms >= 0),
    row_count INTEGER CHECK(row_count IS NULL OR row_count >= 0),
    summary TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE sql_run_artifacts (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES sql_run_records(id) ON DELETE CASCADE,
    file_name TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    media_type TEXT,
    size_bytes INTEGER NOT NULL CHECK(size_bytes >= 0),
    sha256 TEXT NOT NULL,
    imported_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE sql_run_amendments (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES sql_run_records(id) ON DELETE CASCADE,
    amendment TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE search_documents (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(entity_type, entity_id)
);
CREATE VIRTUAL TABLE search_documents_fts USING fts5(
    title, body, content='search_documents', content_rowid='rowid',
    tokenize='trigram'
);
CREATE TRIGGER search_documents_ai AFTER INSERT ON search_documents BEGIN
    INSERT INTO search_documents_fts(rowid, title, body)
    VALUES (new.rowid, new.title, new.body);
END;
CREATE TRIGGER search_documents_ad AFTER DELETE ON search_documents BEGIN
    INSERT INTO search_documents_fts(search_documents_fts, rowid, title, body)
    VALUES ('delete', old.rowid, old.title, old.body);
END;
CREATE TRIGGER search_documents_au AFTER UPDATE ON search_documents BEGIN
    INSERT INTO search_documents_fts(search_documents_fts, rowid, title, body)
    VALUES ('delete', old.rowid, old.title, old.body);
    INSERT INTO search_documents_fts(rowid, title, body)
    VALUES (new.rowid, new.title, new.body);
END;
CREATE INDEX idx_asset_versions_asset ON asset_versions(asset_id, version_number DESC);
CREATE INDEX idx_sql_versions_script ON sql_script_versions(script_id, version_number DESC);
CREATE INDEX idx_sql_runs_script_date ON sql_run_records(script_id, executed_at DESC);
CREATE INDEX idx_sql_artifacts_run ON sql_run_artifacts(run_id);
CREATE INDEX idx_daily_logs_date ON daily_logs(log_date DESC);
CREATE INDEX idx_anomalies_status ON anomalies(status);
INSERT INTO schema_migrations(version) VALUES (1);
"#;

#[derive(Debug)]
pub struct CreatedProject {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub database_path: PathBuf,
}

pub fn create_project(path: &Path, name: &str) -> Result<CreatedProject, String> {
    if !path.is_absolute() {
        return Err("项目目录必须是绝对路径".into());
    }
    if path.exists() {
        if !path.is_dir() {
            return Err("所选项目路径不是文件夹".into());
        }
        let mut entries = fs::read_dir(path).map_err(|e| format!("无法读取项目目录：{e}"))?;
        if entries.next().is_some() {
            return Err("为避免覆盖现有文件，请选择一个空文件夹".into());
        }
    } else {
        fs::create_dir_all(path).map_err(|e| format!("无法创建项目目录：{e}"))?;
    }

    let audit_dir = path.join(".audit");
    if audit_dir.exists() {
        return Err("该目录已经包含审计项目数据".into());
    }

    fs::create_dir_all(audit_dir.join("index"))
        .and_then(|_| fs::create_dir_all(audit_dir.join("versions")))
        .map_err(|e| format!("无法初始化项目元数据目录：{e}"))?;
    for folder in PROJECT_FOLDERS {
        fs::create_dir_all(path.join(folder))
            .map_err(|e| format!("无法创建项目目录 {folder}：{e}"))?;
    }

    let database_path = audit_dir.join("project.db");
    let connection = Connection::open(&database_path)
        .map_err(|e| format!("无法创建项目数据库：{e}"))?;
    connection.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("无法启用数据库完整性约束：{e}"))?;
    connection.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| format!("无法启用数据库事务日志：{e}"))?;
    connection.execute_batch("BEGIN IMMEDIATE;")
        .map_err(|e| format!("无法启动数据库初始化事务：{e}"))?;
    if let Err(error) = connection.execute_batch(INITIAL_SCHEMA) {
        let _ = connection.execute_batch("ROLLBACK;");
        return Err(format!("数据库结构初始化失败：{error}"));
    }

    let id = format!("prj-{}", unique_suffix());
    if let Err(error) = connection.execute(
        "INSERT INTO projects(id, name) VALUES (?1, ?2)",
        params![id, name],
    ) {
        let _ = connection.execute_batch("ROLLBACK;");
        return Err(format!("无法写入项目基本信息：{error}"));
    }
    connection.execute_batch("COMMIT;")
        .map_err(|e| format!("无法提交项目数据库：{e}"))?;

    Ok(CreatedProject {
        id,
        name: name.to_string(),
        path: path.to_path_buf(),
        database_path,
    })
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_nanos();
    format!("{nanos:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_project_layout_and_database_schema() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("审计项目");
        let project = create_project(&root, "专项审计").unwrap();

        assert!(project.database_path.is_file());
        assert!(root.join("01_调阅资料/公共").is_dir());
        assert!(root.join("01_调阅资料/专门").is_dir());
        assert!(root.join("02_SQL脚本").is_dir());
        assert!(root.join("06_附件").is_dir());

        let db = Connection::open(&project.database_path).unwrap();
        let table_count: i64 = db.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('projects','sql_scripts','sql_script_versions','sql_run_records','sql_run_artifacts','sql_run_amendments')",
            [],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(table_count, 6);
        let name: String = db.query_row(
            "SELECT name FROM projects WHERE id = ?1",
            [&project.id],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(name, "专项审计");
    }

    #[test]
    fn full_text_index_tracks_insert_update_and_delete() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("search-project");
        let project = create_project(&root, "搜索测试").unwrap();
        let db = Connection::open(&project.database_path).unwrap();

        db.execute(
            "INSERT INTO search_documents(id, entity_type, entity_id, title, body) VALUES ('doc-1', 'asset', 'a1', '跨境业务资料', '风险敞口核查')",
            [],
        ).unwrap();
        let inserted: i64 = db.query_row(
            "SELECT COUNT(*) FROM search_documents_fts WHERE search_documents_fts MATCH '跨境业务'",
            [],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(inserted, 1);

        db.execute(
            "UPDATE search_documents SET title = '衍生品核查资料' WHERE id = 'doc-1'",
            [],
        ).unwrap();
        let updated: i64 = db.query_row(
            "SELECT COUNT(*) FROM search_documents_fts WHERE search_documents_fts MATCH '衍生品核查'",
            [],
            |row| row.get(0),
        ).unwrap();
        let stale: i64 = db.query_row(
            "SELECT COUNT(*) FROM search_documents_fts WHERE search_documents_fts MATCH '跨境业务'",
            [],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(updated, 1);
        assert_eq!(stale, 0);

        db.execute("DELETE FROM search_documents WHERE id = 'doc-1'", []).unwrap();
        let deleted: i64 = db.query_row(
            "SELECT COUNT(*) FROM search_documents_fts WHERE search_documents_fts MATCH '衍生品核查'",
            [],
            |row| row.get(0),
        ).unwrap();
        assert_eq!(deleted, 0);
    }

    #[test]
    fn refuses_non_empty_directory() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("existing");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("keep.txt"), "do not overwrite").unwrap();

        let error = create_project(&root, "项目").unwrap_err();
        assert!(error.contains("空文件夹"));
        assert_eq!(fs::read_to_string(root.join("keep.txt")).unwrap(), "do not overwrite");
    }

    #[test]
    fn refuses_relative_paths() {
        let error = create_project(Path::new("relative/project"), "项目").unwrap_err();
        assert!(error.contains("绝对路径"));
    }
}
