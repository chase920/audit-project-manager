use rusqlite::{params, Connection, OpenFlags};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize)]
pub struct EvidenceEntity {
    pub id: String,
    pub entity_type: String,
    pub entity_label: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
pub struct EvidenceLink {
    pub id: String,
    pub source_type: String,
    pub source_id: String,
    pub source_label: String,
    pub source_title: String,
    pub target_type: String,
    pub target_id: String,
    pub target_label: String,
    pub target_title: String,
    pub relation: String,
    pub created_at: String,
}

fn new_id() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("link-{nanos:x}")
}

fn valid_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 128
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn valid_type(value: &str) -> bool {
    matches!(value, "asset" | "daily_log" | "anomaly" | "sql_script" | "sql_run" | "deliverable" | "audit_task")
}

fn label(value: &str) -> &'static str {
    match value {
        "asset" => "项目资料",
        "daily_log" => "检查日志",
        "anomaly" => "异常疑点",
        "sql_script" => "SQL 脚本",
        "sql_run" => "SQL 运行记录",
        "deliverable" => "项目成果",
        "audit_task" => "审计任务",
        _ => "未知对象",
    }
}

fn open_db(project: &Path) -> Result<(PathBuf, Connection), String> {
    // Apply the deliverable v2 migration before recording the evidence-link v3 migration.
    let _ = crate::deliverables::list(project)?;
    if !project.is_absolute() { return Err("项目路径必须是绝对路径".into()); }
    let root = project.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let metadata_dir = root.join(".audit");
    let metadata = std::fs::symlink_metadata(&metadata_dir)
        .map_err(|e| format!("无法读取项目元数据目录：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目元数据目录不是安全的普通目录".into());
    }
    let path = metadata_dir.join("project.db");
    let db_metadata = std::fs::symlink_metadata(&path)
        .map_err(|e| format!("无法读取项目数据库属性：{e}"))?;
    if db_metadata.file_type().is_symlink() || !db_metadata.is_file() {
        return Err("项目数据库不是安全的普通文件".into());
    }
    let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(|e| format!("无法启用数据库约束：{e}"))?;
    let version:i64=db.query_row("SELECT COALESCE(MAX(version),0) FROM schema_migrations",[],|r|r.get(0))
        .map_err(|e|format!("读取项目数据库版本失败：{e}"))?;
    if version < 3 {
        let tx=db.unchecked_transaction().map_err(|e|format!("启动证据关联迁移失败：{e}"))?;
        tx.execute_batch(
            "UPDATE links SET id='link-'||lower(hex(randomblob(16)))
               WHERE id IS NULL OR trim(id)=''
                  OR rowid NOT IN (
                    SELECT MIN(rowid) FROM links
                    WHERE id IS NOT NULL AND trim(id)<>'' GROUP BY id
                  );
             CREATE UNIQUE INDEX IF NOT EXISTS idx_links_id ON links(id);
             CREATE INDEX IF NOT EXISTS idx_links_source_entity ON links(source_type,source_id);
             CREATE INDEX IF NOT EXISTS idx_links_target_entity ON links(target_type,target_id);
             INSERT OR IGNORE INTO schema_migrations(version) VALUES (3);"
        ).map_err(|e|format!("升级证据关联结构失败：{e}"))?;
        tx.commit().map_err(|e|format!("提交证据关联迁移失败：{e}"))?;
    }
    Ok((root, db))
}

fn entity_exists(db: &Connection, entity_type: &str, entity_id: &str) -> Result<bool, String> {
    let table = match entity_type {
        "asset" => "assets",
        "daily_log" => "daily_logs",
        "anomaly" => "anomalies",
        "sql_script" => "sql_scripts",
        "sql_run" => "sql_run_records",
        "deliverable" => "deliverables",
        "audit_task" => "audit_tasks",
        _ => return Err("不支持的证据对象类型".into()),
    };
    db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?1)"), params![entity_id], |r| r.get(0))
        .map_err(|e| format!("校验证据对象失败：{e}"))
}

fn entity_title(db: &Connection, entity_type: &str, entity_id: &str) -> Result<String, String> {
    let sql = match entity_type {
        "asset" => "SELECT name FROM assets WHERE id=?1",
        "daily_log" => "SELECT title FROM daily_logs WHERE id=?1",
        "anomaly" => "SELECT title FROM anomalies WHERE id=?1",
        "sql_script" => "SELECT title FROM sql_scripts WHERE id=?1",
        "sql_run" => "SELECT s.title || ' · ' || COALESCE(r.outcome,'未记录') FROM sql_run_records r JOIN sql_scripts s ON s.id=r.script_id WHERE r.id=?1",
        "deliverable" => "SELECT title FROM deliverables WHERE id=?1",
        "audit_task" => "SELECT code || ' · ' || title FROM audit_tasks WHERE id=?1",
        _ => return Err("不支持的证据对象类型".into()),
    };
    db.query_row(sql, params![entity_id], |r| r.get(0))
        .map_err(|e| format!("读取证据对象名称失败：{e}"))
}

pub fn ensure_legacy_schema(project: &Path) -> Result<(), String> { let (_root, db) = open_db(project)?; drop(db); Ok(()) }

pub fn list_entities(project: &Path) -> Result<Vec<EvidenceEntity>, String> {
    crate::audit_tasks::ensure_schema(project)?;
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT id,entity_type,entity_label,title FROM (
            SELECT id AS id,'asset' AS entity_type,'项目资料' AS entity_label,name AS title FROM assets
            UNION ALL SELECT id,'daily_log','检查日志',title FROM daily_logs
            UNION ALL SELECT id,'anomaly','异常疑点',title FROM anomalies
            UNION ALL SELECT id,'sql_script','SQL 脚本',title FROM sql_scripts
            UNION ALL SELECT r.id,'sql_run','SQL 运行记录',s.title || ' · ' || COALESCE(r.outcome,'未记录')
              FROM sql_run_records r JOIN sql_scripts s ON s.id=r.script_id
            UNION ALL SELECT id,'deliverable','项目成果',title FROM deliverables
            UNION ALL SELECT id,'audit_task','审计任务',code || ' · ' || title FROM audit_tasks
        ) ORDER BY entity_label,title LIMIT 3000"
    ).map_err(|e| format!("准备证据对象列表失败：{e}"))?;
    let rows = stmt.query_map([], |r| Ok(EvidenceEntity {
        id:r.get(0)?,entity_type:r.get(1)?,entity_label:r.get(2)?,title:r.get(3)?,
    })).map_err(|e| format!("查询证据对象失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取证据对象失败：{e}"))
}

pub fn list_links(project: &Path) -> Result<Vec<EvidenceLink>, String> {
    crate::audit_tasks::ensure_schema(project)?;
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT id,source_type,source_id,target_type,target_id,relation,created_at
         FROM links ORDER BY created_at DESC,id LIMIT 2000"
    ).map_err(|e| format!("准备证据关系列表失败：{e}"))?;
    let rows = stmt.query_map([], |r| Ok((
        r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,
        r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?,r.get::<_,String>(6)?
    ))).map_err(|e| format!("查询证据关系失败：{e}"))?;
    let raw = rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取证据关系失败：{e}"))?;
    let mut links = Vec::with_capacity(raw.len());
    for (id,source_type,source_id,target_type,target_id,relation,created_at) in raw {
        let source_title = entity_title(&db,&source_type,&source_id).unwrap_or_else(|_| format!("已不存在的记录：{source_id}"));
        let target_title = entity_title(&db,&target_type,&target_id).unwrap_or_else(|_| format!("已不存在的记录：{target_id}"));
        links.push(EvidenceLink {
            id,source_label:label(&source_type).into(),source_type,source_id,source_title,
            target_label:label(&target_type).into(),target_type,target_id,target_title,relation,created_at,
        });
    }
    Ok(links)
}

pub fn create_link(
    project: &Path, source_type: &str, source_id: &str, target_type: &str, target_id: &str, relation: &str,
) -> Result<EvidenceLink, String> {
    crate::audit_tasks::ensure_schema(project)?;
    if !valid_type(source_type) || !valid_type(target_type) { return Err("证据对象类型无效".into()); }
    if !valid_id(source_id) || !valid_id(target_id) { return Err("证据对象标识格式无效".into()); }
    if source_type == target_type && source_id == target_id { return Err("不能将记录关联到自身".into()); }
    if !matches!(relation, "evidence" | "supports" | "derived_from" | "references" | "reviewed_by" | "related") {
        return Err("关联关系类型无效".into());
    }
    let (_root, db) = open_db(project)?;
    if !entity_exists(&db,source_type,source_id)? { return Err("找不到关联起点记录".into()); }
    if !entity_exists(&db,target_type,target_id)? { return Err("找不到关联目标记录".into()); }
    db.execute(
        "INSERT OR IGNORE INTO links(id,source_type,source_id,target_type,target_id,relation)
         VALUES (?1,?2,?3,?4,?5,?6)",
        params![new_id(),source_type,source_id,target_type,target_id,relation],
    ).map_err(|e| format!("创建证据关联失败：{e}"))?;
    let link_id:String=db.query_row(
        "SELECT id FROM links WHERE source_type=?1 AND source_id=?2 AND target_type=?3 AND target_id=?4 AND relation=?5",
        params![source_type,source_id,target_type,target_id,relation],|r|r.get(0)
    ).map_err(|e|format!("读取已创建证据关联失败：{e}"))?;
    let created_at:String=db.query_row("SELECT created_at FROM links WHERE id=?1",params![link_id],|r|r.get(0))
        .map_err(|e|format!("读取证据关联时间失败：{e}"))?;
    Ok(EvidenceLink{
        id:link_id,source_type:source_type.into(),source_id:source_id.into(),source_label:label(source_type).into(),
        source_title:entity_title(&db,source_type,source_id)?,target_type:target_type.into(),target_id:target_id.into(),
        target_label:label(target_type).into(),target_title:entity_title(&db,target_type,target_id)?,
        relation:relation.into(),created_at,
    })
}

pub fn delete_link(project: &Path, link_id: &str) -> Result<(), String> {
    crate::audit_tasks::ensure_schema(project)?;
    if !valid_id(link_id) { return Err("证据关联标识格式无效".into()); }
    let (_root, db) = open_db(project)?;
    let changed = db.execute("DELETE FROM links WHERE id=?1",params![link_id])
        .map_err(|e| format!("解除证据关联失败：{e}"))?;
    if changed == 0 { return Err("找不到指定的证据关联".into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{anomalies,asset_import,audit_tasks,daily_logs,deliverables,project_store,sql_scripts};
    use std::fs;

    #[test]
    fn audit_tasks_participate_in_unified_evidence_relationships() {
        let temp=tempfile::tempdir().unwrap();let root=temp.path().join("task-links");
        project_store::create_project(&root,"任务统一关系测试").unwrap();
        let task=audit_tasks::save_task(&root,None,"AUD-LINK-01","核查异常数据","数据质量","负责人","normal",None,None,"","").unwrap();
        let entities=list_entities(&root).unwrap();
        assert!(entities.iter().any(|e|e.entity_type=="audit_task"&&e.id==task.id));
        let asset_path=temp.path().join("proof.txt");std::fs::write(&asset_path,"证据").unwrap();
        let asset=asset_import::import_asset(&root,&asset_path,"specialized",None).unwrap();
        let link=create_link(&root,"audit_task",&task.id,"asset",&asset.id,"evidence").unwrap();
        assert_eq!(link.source_label,"审计任务");
        assert_eq!(link.target_label,"项目资料");
        assert!(list_links(&root).unwrap().iter().any(|item|item.id==link.id));
    }

    #[test]
    fn links_seven_entity_types_and_resolves_titles() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"证据关系管理测试").unwrap();
        let asset_file=temp.path().join("evidence.csv");fs::write(&asset_file,"id,value\n1,2").unwrap();
        let asset=asset_import::import_asset(&root,&asset_file,"public",None).unwrap();
        let log=daily_logs::save_daily_log(&root,None,"2026-12-16","现场核查日志","").unwrap();
        let anomaly=anomalies::save_anomaly(&root,None,"RWA 口径差异",Some("数据质量"),"open","").unwrap();
        let script=sql_scripts::save_script(&root,None,"RWA 核查 SQL",None,None,"","[]","SELECT 1;",None).unwrap();
        let run=sql_scripts::record_external_run(&root,&script.id,script.current_version_id.as_deref().unwrap(),None,None,"外部执行",Some("success"),None,None,"返回结果").unwrap();
        let report_file=temp.path().join("report.docx");fs::write(&report_file,b"report").unwrap();
        let deliverable=deliverables::save(&root,None,"审计报告","draft","",&report_file,None).unwrap();
        let entities=list_entities(&root).unwrap();
        for entity_type in ["asset","daily_log","anomaly","sql_script","sql_run","deliverable"] {
            assert!(entities.iter().any(|v|v.entity_type==entity_type), "missing entity type: {entity_type}");
        }
        assert!(entities.iter().any(|v|v.entity_type=="sql_run"&&v.id==run.id));
        let link=create_link(&root,"asset",&asset.id,"sql_run",&run.id,"evidence").unwrap();
        assert_eq!(link.source_title,asset.name);
        assert!(link.target_title.contains("RWA 核查 SQL"));
        let duplicate=create_link(&root,"asset",&asset.id,"sql_run",&run.id,"evidence").unwrap();
        assert_eq!(duplicate.id,link.id);
        create_link(&root,"anomaly",&anomaly.id,"asset",&asset.id,"supports").unwrap();
        create_link(&root,"daily_log",&log.id,"deliverable",&deliverable.id,"references").unwrap();
        daily_logs::link_asset_to_log(&root,&log.id,&asset.id).unwrap();
        anomalies::link_evidence(&root,&anomaly.id,&asset.id).unwrap();
        let all_links=list_links(&root).unwrap();
        assert_eq!(all_links.len(),5);
        assert!(all_links.iter().all(|item|!item.id.is_empty()));
        delete_link(&root,&link.id).unwrap();
        assert_eq!(list_links(&root).unwrap().len(),4);
    }

    #[test]
    fn rejects_invalid_types_ids_relations_and_self_links() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"证据关系输入校验测试").unwrap();
        assert!(create_link(&root,"unknown","x","asset","x","evidence").is_err());
        assert!(create_link(&root,"asset","../escape","asset","x","evidence").is_err());
        assert!(create_link(&root,"asset","x","asset","x","unknown").is_err());
        assert!(create_link(&root,"asset","same","asset","same","related").is_err());
    }

    #[test]
    fn migrates_legacy_null_link_ids_and_rejects_unknown_records() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"旧版关联迁移测试").unwrap();
        let file=temp.path().join("evidence.txt");fs::write(&file,b"evidence").unwrap();
        let asset=asset_import::import_asset(&root,&file,"public",None).unwrap();
        let log=daily_logs::save_daily_log(&root,None,"2026-12-16","旧日志","").unwrap();
        let db=Connection::open(root.join(".audit").join("project.db")).unwrap();
        db.execute_batch("DROP TABLE links; CREATE TABLE links (id TEXT PRIMARY KEY,source_type TEXT NOT NULL,source_id TEXT NOT NULL,target_type TEXT NOT NULL,target_id TEXT NOT NULL,relation TEXT NOT NULL DEFAULT 'related',created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,UNIQUE(source_type,source_id,target_type,target_id,relation));").unwrap();
        db.execute("INSERT INTO links(id,source_type,source_id,target_type,target_id,relation) VALUES (NULL,'daily_log',?1,'asset',?2,'evidence')",params![log.id,asset.id]).unwrap();
        let links=list_links(&root).unwrap();
        assert_eq!(links.len(),1);
        assert!(!links[0].id.is_empty());
        let count:i64=db.query_row("SELECT COUNT(*) FROM links WHERE id IS NULL",[],|r|r.get(0)).unwrap();
        assert_eq!(count,0);
        assert!(create_link(&root,"asset",&asset.id,"daily_log","missing","evidence").is_err());
    }
}
