use rusqlite::{params, Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, serde::Serialize)]
pub struct SqlScript {
    pub id: String,
    pub title: String,
    pub category: Option<String>,
    pub dialect: Option<String>,
    pub purpose: String,
    pub tags_json: String,
    pub current_version_id: Option<String>,
    pub version_number: i64,
    pub sha256: String,
    pub updated_at: String,
}

#[derive(Debug, serde::Serialize)]
pub struct SqlScriptVersion {
    pub id: String,
    pub script_id: String,
    pub version_number: i64,
    pub content: String,
    pub sha256: String,
    pub change_note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, serde::Serialize)]
pub struct SqlRunRecord {
    pub id: String,
    pub script_id: String,
    pub script_version_id: String,
    pub executed_at: Option<String>,
    pub platform: Option<String>,
    pub context: String,
    pub outcome: Option<String>,
    pub elapsed_ms: Option<i64>,
    pub row_count: Option<i64>,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, serde::Serialize)]
pub struct SqlRunArtifact {
    pub id: String,
    pub run_id: String,
    pub file_name: String,
    pub relative_path: String,
    pub media_type: Option<String>,
    pub size_bytes: i64,
    pub sha256: String,
    pub imported_at: String,
}

fn open_db(project_path: &Path) -> Result<Connection, String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let metadata_dir = root.join(".audit");
    let metadata = std::fs::symlink_metadata(&metadata_dir)
        .map_err(|e| format!("无法读取项目元数据目录：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目元数据目录不是安全的普通目录".into());
    }

    let database = metadata_dir.join("project.db");
    let database_metadata = std::fs::symlink_metadata(&database)
        .map_err(|e| format!("无法读取项目数据库属性：{e}"))?;
    if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
        return Err("项目数据库不是安全的普通文件".into());
    }

    let db = Connection::open_with_flags(
        database,
        OpenFlags::SQLITE_OPEN_READ_WRITE,
    ).map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(|e| format!("无法启用数据库约束：{e}"))?;
    Ok(db)
}

fn new_id(prefix: &str) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{prefix}-{nanos:x}")
}

fn sha256(content: &[u8]) -> String {
    format!("{:x}", Sha256::digest(content))
}

pub fn save_script(
    project_path: &Path,
    id: Option<&str>,
    title: &str,
    category: Option<&str>,
    dialect: Option<&str>,
    purpose: &str,
    tags_json: &str,
    content: &str,
    change_note: Option<&str>,
) -> Result<SqlScript, String> {
    let title = title.trim();
    if title.is_empty() { return Err("SQL 脚本名称不能为空".into()); }
    if content.trim().is_empty() { return Err("SQL 脚本内容不能为空".into()); }
    if content.len() > 5 * 1024 * 1024 { return Err("SQL 脚本超过 5 MB 限制".into()); }
    let tags: serde_json::Value = serde_json::from_str(tags_json)
        .map_err(|_| "标签必须是合法的 JSON 数组".to_string())?;
    if !tags.is_array() { return Err("标签必须是 JSON 数组".into()); }

    let db = open_db(project_path)?;
    let script_id = id.filter(|v| !v.trim().is_empty()).map(str::to_string).unwrap_or_else(|| new_id("sql"));
    let existing: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sql_scripts WHERE id=?1)", params![script_id], |r| r.get(0),
    ).map_err(|e| format!("查询 SQL 脚本失败：{e}"))?;
    let version_number: i64 = if existing {
        db.query_row(
            "SELECT COALESCE(MAX(version_number), 0) + 1 FROM sql_script_versions WHERE script_id=?1",
            params![script_id], |r| r.get(0),
        ).map_err(|e| format!("读取 SQL 版本号失败：{e}"))?
    } else { 1 };
    let version_id = new_id("sqlv");
    let digest = sha256(content.as_bytes());
    let tx = db.unchecked_transaction().map_err(|e| format!("启动 SQL 保存事务失败：{e}"))?;
    if existing {
        tx.execute(
            "UPDATE sql_scripts SET title=?1, category=?2, dialect=?3, purpose=?4, tags_json=?5, current_version_id=?6, updated_at=CURRENT_TIMESTAMP WHERE id=?7",
            params![title, category, dialect, purpose, tags_json, version_id, script_id],
        ).map_err(|e| format!("更新 SQL 脚本信息失败：{e}"))?;
    } else {
        tx.execute(
            "INSERT INTO sql_scripts(id,title,category,dialect,purpose,tags_json,current_version_id) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![script_id, title, category, dialect, purpose, tags_json, version_id],
        ).map_err(|e| format!("创建 SQL 脚本失败：{e}"))?;
    }
    tx.execute(
        "INSERT INTO sql_script_versions(id,script_id,version_number,content,sha256,change_note) VALUES (?1,?2,?3,?4,?5,?6)",
        params![version_id, script_id, version_number, content, digest, change_note],
    ).map_err(|e| format!("保存 SQL 脚本版本失败：{e}"))?;
    tx.commit().map_err(|e| format!("提交 SQL 脚本事务失败：{e}"))?;
    get_script(project_path, &script_id)
}

pub fn list_scripts(project_path: &Path, query: Option<&str>) -> Result<Vec<SqlScript>, String> {
    let db = open_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT s.id,s.title,s.category,s.dialect,s.purpose,s.tags_json,s.current_version_id,
                COALESCE(v.version_number,0),COALESCE(v.sha256,''),s.updated_at
         FROM sql_scripts s LEFT JOIN sql_script_versions v ON v.id=s.current_version_id
         WHERE (?1 IS NULL OR s.title LIKE '%'||?1||'%' OR s.purpose LIKE '%'||?1||'%')
         ORDER BY s.updated_at DESC"
    ).map_err(|e| format!("准备 SQL 脚本列表失败：{e}"))?;
    let rows = stmt.query_map(params![query.filter(|q| !q.trim().is_empty())], |r| Ok(SqlScript {
        id:r.get(0)?, title:r.get(1)?, category:r.get(2)?, dialect:r.get(3)?,
        purpose:r.get(4)?, tags_json:r.get(5)?, current_version_id:r.get(6)?,
        version_number:r.get(7)?, sha256:r.get(8)?, updated_at:r.get(9)?,
    })).map_err(|e| format!("查询 SQL 脚本失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取 SQL 脚本列表失败：{e}"))
}

pub fn get_script(project_path: &Path, script_id: &str) -> Result<SqlScript, String> {
    list_scripts(project_path, None)?.into_iter().find(|s| s.id == script_id)
        .ok_or_else(|| "找不到指定的 SQL 脚本".into())
}

pub fn list_versions(project_path: &Path, script_id: &str) -> Result<Vec<SqlScriptVersion>, String> {
    let db = open_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT id,script_id,version_number,content,sha256,change_note,created_at
         FROM sql_script_versions WHERE script_id=?1 ORDER BY version_number DESC"
    ).map_err(|e| format!("准备 SQL 版本查询失败：{e}"))?;
    let rows = stmt.query_map(params![script_id], |r| Ok(SqlScriptVersion {
        id:r.get(0)?, script_id:r.get(1)?, version_number:r.get(2)?, content:r.get(3)?,
        sha256:r.get(4)?, change_note:r.get(5)?, created_at:r.get(6)?,
    })).map_err(|e| format!("查询 SQL 版本失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取 SQL 版本失败：{e}"))
}

pub fn record_external_run(
    project_path: &Path, script_id: &str, version_id: &str, executed_at: Option<&str>,
    platform: Option<&str>, context: &str, outcome: Option<&str>,
    elapsed_ms: Option<i64>, row_count: Option<i64>, summary: &str,
) -> Result<SqlRunRecord, String> {
    if elapsed_ms.is_some_and(|v| v < 0) || row_count.is_some_and(|v| v < 0) {
        return Err("耗时和结果行数不能为负数".into());
    }
    let db = open_db(project_path)?;
    let version_belongs: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sql_script_versions WHERE id=?1 AND script_id=?2)",
        params![version_id, script_id], |r| r.get(0),
    ).map_err(|e| format!("校验 SQL 版本失败：{e}"))?;
    if !version_belongs { return Err("所选 SQL 版本不存在或不属于该脚本".into()); }
    let id = new_id("sqlrun");
    db.execute(
        "INSERT INTO sql_run_records(id,script_id,script_version_id,executed_at,platform,context,outcome,elapsed_ms,row_count,summary)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![id,script_id,version_id,executed_at,platform,context,outcome,elapsed_ms,row_count,summary],
    ).map_err(|e| format!("保存外部运行记录失败：{e}"))?;
    get_run(project_path, &id)
}

fn get_run(project_path: &Path, run_id: &str) -> Result<SqlRunRecord, String> {
    let db = open_db(project_path)?;
    db.query_row(
        "SELECT id,script_id,script_version_id,executed_at,platform,context,outcome,elapsed_ms,row_count,summary,created_at
         FROM sql_run_records WHERE id=?1", params![run_id], |r| Ok(SqlRunRecord {
            id:r.get(0)?,script_id:r.get(1)?,script_version_id:r.get(2)?,executed_at:r.get(3)?,
            platform:r.get(4)?,context:r.get(5)?,outcome:r.get(6)?,elapsed_ms:r.get(7)?,
            row_count:r.get(8)?,summary:r.get(9)?,created_at:r.get(10)?,
        })
    ).map_err(|e| format!("读取运行记录失败：{e}"))
}

pub fn list_runs(project_path: &Path, script_id: &str) -> Result<Vec<SqlRunRecord>, String> {
    let db = open_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT id,script_id,script_version_id,executed_at,platform,context,outcome,elapsed_ms,row_count,summary,created_at
         FROM sql_run_records WHERE script_id=?1 ORDER BY COALESCE(executed_at,created_at) DESC"
    ).map_err(|e| format!("准备运行记录查询失败：{e}"))?;
    let rows = stmt.query_map(params![script_id], |r| Ok(SqlRunRecord {
        id:r.get(0)?,script_id:r.get(1)?,script_version_id:r.get(2)?,executed_at:r.get(3)?,
        platform:r.get(4)?,context:r.get(5)?,outcome:r.get(6)?,elapsed_ms:r.get(7)?,
        row_count:r.get(8)?,summary:r.get(9)?,created_at:r.get(10)?,
    })).map_err(|e| format!("查询运行记录失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取运行记录失败：{e}"))
}

pub fn add_run_artifact(project_path: &Path, run_id: &str, source_path: &Path) -> Result<SqlRunArtifact, String> {
    let root = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let db = open_db(&root)?;
    let run_exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM sql_run_records WHERE id=?1)", params![run_id], |r| r.get(0))
        .map_err(|e| format!("校验运行记录失败：{e}"))?;
    if !run_exists { return Err("找不到指定的 SQL 运行记录".into()); }
    let source = source_path.canonicalize().map_err(|e| format!("无法读取结果文件：{e}"))?;
    if !source.is_file() { return Err("运行结果必须是文件".into()); }
    let metadata = std::fs::metadata(&source).map_err(|e| format!("读取结果文件信息失败：{e}"))?;
    if metadata.len() > 100 * 1024 * 1024 { return Err("单个结果附件不能超过 100 MB".into()); }
    let bytes = std::fs::read(&source).map_err(|e| format!("读取结果文件失败：{e}"))?;
    let name = source.file_name().and_then(|v| v.to_str()).unwrap_or("result.bin");
    let safe_name: String = name.chars().filter(|c| !matches!(c, '/'|'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|')).collect();
    let safe_name = if safe_name.trim().is_empty() { "result.bin" } else { &safe_name };
    let id = new_id("sqlatt");
    let relative = PathBuf::from("06_附件").join("SQL运行结果").join(run_id).join(format!("{id}_{safe_name}"));
    let destination = root.join(&relative);
    if let Some(parent) = destination.parent() { std::fs::create_dir_all(parent).map_err(|e| format!("创建附件目录失败：{e}"))?; }
    std::fs::write(&destination, &bytes).map_err(|e| format!("保存结果附件失败：{e}"))?;
    let digest = sha256(&bytes);
    let relative_string = relative.to_string_lossy().replace('\\', "/");
    let media_type = match source.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "csv" => Some("text/csv"), "tsv" => Some("text/tab-separated-values"),
        "txt" | "log" => Some("text/plain"), "json" => Some("application/json"),
        "xlsx" => Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        "pdf" => Some("application/pdf"), _ => None,
    };
    if let Err(e) = db.execute(
        "INSERT INTO sql_run_artifacts(id,run_id,file_name,relative_path,media_type,size_bytes,sha256)
         VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![id,run_id,safe_name,relative_string,media_type,bytes.len() as i64,digest],
    ) {
        let _ = std::fs::remove_file(&destination);
        return Err(format!("登记结果附件失败：{e}"));
    }
    list_run_artifacts(&root, run_id)?.into_iter().find(|a| a.id == id)
        .ok_or_else(|| "结果附件已保存但读取记录失败".into())
}

pub fn list_run_artifacts(project_path: &Path, run_id: &str) -> Result<Vec<SqlRunArtifact>, String> {
    let db = open_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT id,run_id,file_name,relative_path,media_type,size_bytes,sha256,imported_at
         FROM sql_run_artifacts WHERE run_id=?1 ORDER BY imported_at DESC"
    ).map_err(|e| format!("准备结果附件查询失败：{e}"))?;
    let rows = stmt.query_map(params![run_id], |r| Ok(SqlRunArtifact {
        id:r.get(0)?,run_id:r.get(1)?,file_name:r.get(2)?,relative_path:r.get(3)?,
        media_type:r.get(4)?,size_bytes:r.get(5)?,sha256:r.get(6)?,imported_at:r.get(7)?,
    })).map_err(|e| format!("查询结果附件失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取结果附件失败：{e}"))
}

pub fn amend_run(project_path: &Path, run_id: &str, amendment: &str, reason: &str) -> Result<(), String> {
    if amendment.trim().is_empty() || reason.trim().is_empty() {
        return Err("更正内容和更正原因均不能为空".into());
    }
    let db = open_db(project_path)?;
    db.execute("INSERT INTO sql_run_amendments(id,run_id,amendment,reason) VALUES (?1,?2,?3,?4)",
        params![new_id("amend"),run_id,amendment.trim(),reason.trim()])
        .map_err(|e| format!("保存运行结果更正记录失败：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;
    use std::fs;

    fn project(root: &Path) {
        project_store::create_project(root, "SQL脚本管理测试").unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_project_database_and_metadata_directory() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside");
        project(&outside);

        let database_link_root = temp.path().join("database-link");
        fs::create_dir_all(database_link_root.join(".audit")).unwrap();
        symlink(
            outside.join(".audit/project.db"),
            database_link_root.join(".audit/project.db"),
        ).unwrap();
        assert!(open_db(&database_link_root).unwrap_err().contains("安全的普通文件"));

        let metadata_link_root = temp.path().join("metadata-link");
        fs::create_dir_all(&metadata_link_root).unwrap();
        symlink(
            outside.join(".audit"),
            metadata_link_root.join(".audit"),
        ).unwrap();
        assert!(open_db(&metadata_link_root).unwrap_err().contains("安全的普通目录"));
    }

    #[test]
    fn saves_immutable_versions_and_lists_them_newest_first() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project"); project(&root);
        let first = save_script(&root,None,"跨境敞口核查",Some("数据核查"),Some("Oracle"),"核对跨境敞口","[]","SELECT 1;",Some("初版")).unwrap();
        let second = save_script(&root,Some(&first.id),"跨境敞口核查",Some("数据核查"),Some("Oracle"),"核对跨境敞口","[\"跨境\"]","SELECT 2;",Some("增加过滤条件")).unwrap();
        assert_eq!(second.version_number,2);
        assert_ne!(first.sha256,second.sha256);
        let versions=list_versions(&root,&first.id).unwrap();
        assert_eq!(versions.len(),2);
        assert_eq!(versions[0].version_number,2);
        assert_eq!(versions[1].content,"SELECT 1;");
    }

    #[test]
    fn records_external_execution_and_attaches_result_without_executing_sql() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("project"); project(&root);
        let script=save_script(&root,None,"余额核对",None,None,"","[]","SELECT account FROM balances;",None).unwrap();
        let run=record_external_run(&root,&script.id,script.current_version_id.as_deref().unwrap(),Some("2026-12-16T10:00:00Z"),Some("外部审计平台"),"人工导入外部执行结果",Some("success"),Some(1200),Some(3),"返回3行").unwrap();
        let result=temp.path().join("result.csv"); fs::write(&result,"account\nA001\n").unwrap();
        let artifact=add_run_artifact(&root,&run.id,&result).unwrap();
        assert_eq!(artifact.sha256,sha256(b"account\nA001\n"));
        assert_eq!(list_runs(&root,&script.id).unwrap().len(),1);
        assert_eq!(list_run_artifacts(&root,&run.id).unwrap().len(),1);
    }

    #[test]
    fn rejects_empty_script_and_wrong_script_version() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("project"); project(&root);
        assert!(save_script(&root,None,"空脚本",None,None,"","[]","  ",None).is_err());
        let a=save_script(&root,None,"A",None,None,"","[]","SELECT 1;",None).unwrap();
        let b=save_script(&root,None,"B",None,None,"","[]","SELECT 2;",None).unwrap();
        assert!(record_external_run(&root,&a.id,b.current_version_id.as_deref().unwrap(),None,None,"",None,None,None,"").is_err());
    }
}
