use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize)]
pub struct AuditTask {
    pub id: String,
    pub code: String,
    pub title: String,
    pub category: String,
    pub owner: String,
    pub priority: String,
    pub status: String,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub description: String,
    pub conclusion: String,
    pub created_at: String,
    pub updated_at: String,
    pub evidence_count: i64,
}

#[derive(Debug, Serialize)]
pub struct TaskEvent {
    pub id: String,
    pub task_id: String,
    pub event_type: String,
    pub old_status: Option<String>,
    pub new_status: Option<String>,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct TaskEvidence {
    pub asset_id: String,
    pub name: String,
    pub relative_path: String,
    pub sha256: String,
    pub linked_at: String,
}

fn new_id(prefix: &str) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{prefix}-{nanos:x}")
}

fn valid_date(value: &str) -> bool {
    if value.len() != 10 { return false; }
    let b = value.as_bytes();
    if b[4] != b'-' || b[7] != b'-' || !b.iter().enumerate().all(|(i, v)| i == 4 || i == 7 || v.is_ascii_digit()) { return false; }
    let (Ok(y), Ok(m), Ok(d)) = (value[0..4].parse::<u32>(), value[5..7].parse::<u32>(), value[8..10].parse::<u32>()) else { return false; };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let max = match m { 1|3|5|7|8|10|12 => 31, 4|6|9|11 => 30, 2 if leap => 29, 2 => 28, _ => return false };
    d > 0 && d <= max
}

fn open_db(project: &Path) -> Result<(PathBuf, Connection), String> {
    if !project.is_absolute() { return Err("项目路径必须是绝对路径".into()); }
    let root = project.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let metadata_dir = root.join(".audit");
    let metadata = std::fs::symlink_metadata(&metadata_dir)
        .map_err(|e| format!("无法读取项目元数据目录：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目元数据目录不是安全的普通目录".into());
    }
    let db_path = metadata_dir.join("project.db");
    let db_metadata = std::fs::symlink_metadata(&db_path)
        .map_err(|e| format!("无法读取项目数据库属性：{e}"))?;
    if db_metadata.file_type().is_symlink() || !db_metadata.is_file() {
        return Err("项目数据库不是安全的普通文件".into());
    }
    // Validate the selected project before applying legacy migrations or schema v4.
    crate::evidence_links::ensure_legacy_schema(&root)?;
    let db = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(|e| format!("无法启用数据库约束：{e}"))?;
    let version: i64 = db.query_row("SELECT COALESCE(MAX(version),0) FROM schema_migrations", [], |r| r.get(0))
        .map_err(|e| format!("读取项目数据库版本失败：{e}"))?;
    if version > 5 { return Err(format!("暂不支持该审计任务数据库版本：{version}")); }
    if version < 4 {
        let tx = db.unchecked_transaction().map_err(|e| format!("启动审计任务迁移失败：{e}"))?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS audit_tasks (
                id TEXT PRIMARY KEY,
                code TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                category TEXT NOT NULL DEFAULT 'general',
                owner TEXT NOT NULL DEFAULT '',
                priority TEXT NOT NULL DEFAULT 'normal' CHECK(priority IN ('low','normal','high','urgent')),
                status TEXT NOT NULL DEFAULT 'planned' CHECK(status IN ('planned','in_progress','blocked','completed','cancelled')),
                planned_start TEXT,
                planned_end TEXT,
                description TEXT NOT NULL DEFAULT '',
                conclusion TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                CHECK(planned_start IS NULL OR length(planned_start)=10),
                CHECK(planned_end IS NULL OR length(planned_end)=10)
             );
             CREATE TABLE IF NOT EXISTS audit_task_events (
                id TEXT PRIMARY KEY,
                task_id TEXT NOT NULL REFERENCES audit_tasks(id) ON DELETE CASCADE,
                event_type TEXT NOT NULL,
                old_status TEXT,
                new_status TEXT,
                note TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
             );
             CREATE TABLE IF NOT EXISTS audit_task_evidence (
                task_id TEXT NOT NULL REFERENCES audit_tasks(id) ON DELETE CASCADE,
                asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
                linked_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                PRIMARY KEY(task_id,asset_id)
             );
             CREATE UNIQUE INDEX IF NOT EXISTS idx_audit_tasks_code_nocase ON audit_tasks(code COLLATE NOCASE);
             CREATE INDEX IF NOT EXISTS idx_audit_tasks_status_end ON audit_tasks(status,planned_end);
             CREATE INDEX IF NOT EXISTS idx_audit_task_events_task ON audit_task_events(task_id,created_at DESC);
             CREATE INDEX IF NOT EXISTS idx_audit_task_evidence_asset ON audit_task_evidence(asset_id);
             INSERT OR IGNORE INTO schema_migrations(version) VALUES (4);"
        ).map_err(|e| format!("升级审计任务结构失败：{e}"))?;
        tx.commit().map_err(|e| format!("提交审计任务迁移失败：{e}"))?;
    }
    if version < 5 {
        let tx = db.unchecked_transaction().map_err(|e| format!("启动任务历史保护迁移失败：{e}"))?;
        tx.execute_batch(
            "CREATE TRIGGER IF NOT EXISTS audit_task_events_no_update
             BEFORE UPDATE ON audit_task_events
             BEGIN
                SELECT RAISE(ABORT, '审计任务历史仅允许追加，不允许修改');
             END;
             CREATE TRIGGER IF NOT EXISTS audit_task_events_no_delete
             BEFORE DELETE ON audit_task_events
             BEGIN
                SELECT RAISE(ABORT, '审计任务历史仅允许追加，不允许删除');
             END;
             INSERT OR IGNORE INTO schema_migrations(version) VALUES (5);"
        ).map_err(|e| format!("启用任务历史只追加保护失败：{e}"))?;
        tx.commit().map_err(|e| format!("提交任务历史保护迁移失败：{e}"))?;
    }
    Ok((root, db))
}

fn validate_fields(title: &str, priority: &str, start: Option<&str>, end: Option<&str>) -> Result<(), String> {
    if title.trim().is_empty() { return Err("审计任务名称不能为空".into()); }
    if title.chars().count() > 160 { return Err("审计任务名称不能超过160个字符".into()); }
    if !matches!(priority, "low"|"normal"|"high"|"urgent") { return Err("任务优先级无效".into()); }
    if let Some(v) = start.filter(|v| !v.trim().is_empty()) { if !valid_date(v) { return Err("计划开始日期无效".into()); } }
    if let Some(v) = end.filter(|v| !v.trim().is_empty()) { if !valid_date(v) { return Err("计划完成日期无效".into()); } }
    if let (Some(a),Some(b)) = (start.filter(|v| !v.trim().is_empty()),end.filter(|v| !v.trim().is_empty())) {
        if a > b { return Err("计划完成日期不能早于计划开始日期".into()); }
    }
    Ok(())
}

pub fn ensure_schema(project: &Path) -> Result<(), String> { let _ = open_db(project)?; Ok(()) }

pub fn list_tasks(project: &Path, status: Option<&str>, query: Option<&str>) -> Result<Vec<AuditTask>, String> {
    if let Some(value) = status { if !matches!(value,"planned"|"in_progress"|"blocked"|"completed"|"cancelled") { return Err("任务状态筛选条件无效".into()); } }
    if query.map(|v|v.chars().count()>120).unwrap_or(false) { return Err("任务搜索内容不能超过120个字符".into()); }
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT t.id,t.code,t.title,t.category,t.owner,t.priority,t.status,t.planned_start,t.planned_end,
                t.description,t.conclusion,t.created_at,t.updated_at,
                (SELECT COUNT(*) FROM audit_task_evidence e WHERE e.task_id=t.id)
         FROM audit_tasks t
         WHERE (?1 IS NULL OR t.status=?1)
           AND (?2 IS NULL OR t.title LIKE '%'||?2||'%' OR t.code LIKE '%'||?2||'%' OR t.owner LIKE '%'||?2||'%' OR t.description LIKE '%'||?2||'%')
         ORDER BY CASE t.status WHEN 'blocked' THEN 0 WHEN 'in_progress' THEN 1 WHEN 'planned' THEN 2 ELSE 3 END,
                  CASE t.priority WHEN 'urgent' THEN 0 WHEN 'high' THEN 1 WHEN 'normal' THEN 2 ELSE 3 END,
                  t.planned_end IS NULL,t.planned_end,t.updated_at DESC LIMIT 1000"
    ).map_err(|e| format!("准备审计任务查询失败：{e}"))?;
    let rows = stmt.query_map(params![status.filter(|v| matches!(*v,"planned"|"in_progress"|"blocked"|"completed"|"cancelled")),query.filter(|v| !v.trim().is_empty())], |r| Ok(AuditTask {
        id:r.get(0)?,code:r.get(1)?,title:r.get(2)?,category:r.get(3)?,owner:r.get(4)?,priority:r.get(5)?,status:r.get(6)?,
        planned_start:r.get(7)?,planned_end:r.get(8)?,description:r.get(9)?,conclusion:r.get(10)?,
        created_at:r.get(11)?,updated_at:r.get(12)?,evidence_count:r.get(13)?,
    })).map_err(|e| format!("查询审计任务失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取审计任务失败：{e}"))
}

pub fn save_task(project: &Path, id: Option<&str>, code: &str, title: &str, category: &str, owner: &str,
    priority: &str, start: Option<&str>, end: Option<&str>, description: &str, conclusion: &str) -> Result<AuditTask,String> {
    validate_fields(title,priority,start,end)?;
    let code = code.trim();
    if code.is_empty() || code.len() > 40 { return Err("任务编号不能为空且不能超过40个字符".into()); }
    if owner.chars().count()>100 || category.chars().count()>80 { return Err("负责人或任务类别长度超出限制".into()); }
    if description.chars().count()>20000 || conclusion.chars().count()>20000 { return Err("工作内容或检查结论不能超过20000个字符".into()); }
    if !code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' ) { return Err("任务编号仅允许字母、数字、短横线和下划线".into()); }
    let (_root, db) = open_db(project)?;
    if id.is_some_and(|v| !v.is_empty() && (v.len()>128 || !v.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'))) { return Err("任务标识格式无效".into()); }
    let requested_id = id.filter(|v| !v.trim().is_empty());
    let task_id = requested_id.map(str::to_string).unwrap_or_else(||new_id("task"));
    let old_status: Option<String> = db.query_row("SELECT status FROM audit_tasks WHERE id=?1",params![task_id],|r|r.get(0)).optional()
        .map_err(|e| format!("读取任务状态失败：{e}"))?;
    if requested_id.is_some() && old_status.is_none() {
        return Err("要编辑的审计任务不存在，未创建新任务".into());
    }
    if old_status.as_deref()==Some("completed") && conclusion.trim().is_empty() { return Err("已完成任务必须保留检查结论".into()); }
    let tx = db.unchecked_transaction().map_err(|e| format!("启动任务保存事务失败：{e}"))?;
    if old_status.is_some() {
        tx.execute("UPDATE audit_tasks SET code=?1,title=?2,category=?3,owner=?4,priority=?5,planned_start=?6,planned_end=?7,description=?8,conclusion=?9,updated_at=CURRENT_TIMESTAMP WHERE id=?10",
            params![code,title.trim(),category.trim(),owner.trim(),priority,start.filter(|v|!v.trim().is_empty()),end.filter(|v|!v.trim().is_empty()),description,conclusion,task_id])
            .map_err(|e| format!("更新审计任务失败：{e}"))?;
        tx.execute("INSERT INTO audit_task_events(id,task_id,event_type,note) VALUES (?1,?2,'updated','更新任务信息')",
            params![new_id("event"),task_id]).map_err(|e| format!("记录任务变更失败：{e}"))?;
    } else {
        tx.execute("INSERT INTO audit_tasks(id,code,title,category,owner,priority,planned_start,planned_end,description,conclusion) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![task_id,code,title.trim(),category.trim(),owner.trim(),priority,start.filter(|v|!v.trim().is_empty()),end.filter(|v|!v.trim().is_empty()),description,conclusion])
            .map_err(|e| format!("新增审计任务失败：{e}"))?;
        tx.execute("INSERT INTO audit_task_events(id,task_id,event_type,note) VALUES (?1,?2,'created','创建审计任务')",
            params![new_id("event"),task_id]).map_err(|e| format!("记录任务创建失败：{e}"))?;
    }
    tx.commit().map_err(|e| format!("提交审计任务失败：{e}"))?;
    list_tasks(project,None,None)?.into_iter().find(|t|t.id==task_id).ok_or_else(||"读取已保存的审计任务失败".into())
}

pub fn change_status(project: &Path, id: &str, status: &str, note: &str) -> Result<(),String> {
    if !matches!(status,"planned"|"in_progress"|"blocked"|"completed"|"cancelled") { return Err("任务状态无效".into()); }
    if id.is_empty() || id.len()>128 || !id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_') { return Err("任务标识格式无效".into()); }
    if note.trim().is_empty() { return Err("状态变更说明不能为空".into()); }
    if note.chars().count()>2000 { return Err("状态变更说明不能超过2000个字符".into()); }
    let (_root,db)=open_db(project)?;
    let old: String=db.query_row("SELECT status FROM audit_tasks WHERE id=?1",params![id],|r|r.get(0))
        .map_err(|_|"找不到指定的审计任务".to_string())?;
    if old==status { return Ok(()); }
    if status=="completed" {
        let has_conclusion: bool=db.query_row("SELECT length(trim(conclusion))>0 FROM audit_tasks WHERE id=?1",params![id],|r|r.get(0))
            .map_err(|e|format!("检查任务结论失败：{e}"))?;
        if !has_conclusion { return Err("完成任务前必须填写检查结论".into()); }
    }
    let tx=db.unchecked_transaction().map_err(|e|format!("启动状态变更事务失败：{e}"))?;
    tx.execute("UPDATE audit_tasks SET status=?1,updated_at=CURRENT_TIMESTAMP WHERE id=?2",params![status,id])
        .map_err(|e|format!("更新任务状态失败：{e}"))?;
    tx.execute("INSERT INTO audit_task_events(id,task_id,event_type,old_status,new_status,note) VALUES (?1,?2,'status_changed',?3,?4,?5)",
        params![new_id("event"),id,old,status,note]).map_err(|e|format!("记录状态变更失败：{e}"))?;
    tx.commit().map_err(|e|format!("提交任务状态变更失败：{e}"))
}

pub fn list_events(project: &Path, id: &str) -> Result<Vec<TaskEvent>,String> {
    let (_root,db)=open_db(project)?;
    let mut stmt=db.prepare("SELECT id,task_id,event_type,old_status,new_status,note,created_at FROM audit_task_events WHERE task_id=?1 ORDER BY created_at DESC,id DESC")
        .map_err(|e|format!("准备任务历史查询失败：{e}"))?;
    let rows=stmt.query_map(params![id],|r|Ok(TaskEvent{id:r.get(0)?,task_id:r.get(1)?,event_type:r.get(2)?,old_status:r.get(3)?,new_status:r.get(4)?,note:r.get(5)?,created_at:r.get(6)?}))
        .map_err(|e|format!("查询任务历史失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e|format!("读取任务历史失败：{e}"))
}

pub fn link_evidence(project: &Path, task_id: &str, asset_id: &str) -> Result<(),String> {
    let (_root,db)=open_db(project)?;
    let tx=db.unchecked_transaction().map_err(|e|format!("启动任务证据关联事务失败：{e}"))?;
    let changed=tx.execute("INSERT OR IGNORE INTO audit_task_evidence(task_id,asset_id) VALUES (?1,?2)",params![task_id,asset_id])
        .map_err(|e|format!("关联任务证据失败：{e}"))?;
    if changed>0 {
        tx.execute("INSERT INTO audit_task_events(id,task_id,event_type,note) VALUES (?1,?2,'evidence_linked',?3)",
            params![new_id("event"),task_id,format!("关联证据文件：{asset_id}")])
            .map_err(|e|format!("记录证据关联历史失败：{e}"))?;
    }
    tx.commit().map_err(|e|format!("提交任务证据关联失败：{e}"))
}

pub fn unlink_evidence(project: &Path, task_id: &str, asset_id: &str) -> Result<(),String> {
    let (_root,db)=open_db(project)?;
    let tx=db.unchecked_transaction().map_err(|e|format!("启动解除证据关联事务失败：{e}"))?;
    let changed=tx.execute("DELETE FROM audit_task_evidence WHERE task_id=?1 AND asset_id=?2",params![task_id,asset_id])
        .map_err(|e|format!("解除任务证据关联失败：{e}"))?;
    if changed==0 { return Err("找不到指定的任务证据关联".into()); }
    tx.execute("INSERT INTO audit_task_events(id,task_id,event_type,note) VALUES (?1,?2,'evidence_unlinked',?3)",
        params![new_id("event"),task_id,format!("解除证据文件关联：{asset_id}")])
        .map_err(|e|format!("记录证据解除历史失败：{e}"))?;
    tx.commit().map_err(|e|format!("提交证据解除关联失败：{e}"))
}

pub fn list_evidence(project: &Path, task_id: &str) -> Result<Vec<TaskEvidence>,String> {
    let (_root,db)=open_db(project)?;
    let mut stmt=db.prepare("SELECT a.id,a.name,a.relative_path,COALESCE(a.sha256,''),e.linked_at FROM audit_task_evidence e JOIN assets a ON a.id=e.asset_id WHERE e.task_id=?1 ORDER BY a.name")
        .map_err(|e|format!("准备任务证据查询失败：{e}"))?;
    let rows=stmt.query_map(params![task_id],|r|Ok(TaskEvidence{asset_id:r.get(0)?,name:r.get(1)?,relative_path:r.get(2)?,sha256:r.get(3)?,linked_at:r.get(4)?}))
        .map_err(|e|format!("查询任务证据失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e|format!("读取任务证据失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asset_import,project_store};
    use std::fs;

    #[test]
    fn editing_unknown_task_id_does_not_create_a_new_task() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("missing-task");
        project_store::create_project(&root,"任务编辑保护测试").unwrap();
        let error=save_task(&root,Some("task-does-not-exist"),"AUD-999","不存在的任务","核查","负责人","normal",None,None,"","").unwrap_err();
        assert!(error.contains("不存在"));
        assert!(list_tasks(&root,None,None).unwrap().is_empty());
    }

    #[test]
    fn status_change_requires_a_reason_and_limits_reason_length() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("status-note");
        project_store::create_project(&root,"状态说明校验测试").unwrap();
        let task=save_task(&root,None,"AUD-010","状态说明任务","核查","负责人","normal",None,None,"","").unwrap();
        assert!(change_status(&root,&task.id,"in_progress","  ").unwrap_err().contains("不能为空"));
        assert!(change_status(&root,&task.id,"in_progress",&"说".repeat(2001)).unwrap_err().contains("2000"));
        change_status(&root,&task.id,"in_progress","已开始核查").unwrap();
        assert_eq!(list_events(&root,&task.id).unwrap().len(),2);
    }

    #[test]
    fn upgrades_v4_task_history_to_append_only_v5() {
        let temp=tempfile::tempdir().unwrap();let root=temp.path().join("v4-history");
        project_store::create_project(&root,"v4升级测试").unwrap();
        let task=save_task(&root,None,"AUD-V4-01","旧版任务","核查","负责人","normal",None,None,"","").unwrap();
        let db=Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch("DROP TRIGGER IF EXISTS audit_task_events_no_update; DROP TRIGGER IF EXISTS audit_task_events_no_delete; DELETE FROM schema_migrations WHERE version=5;").unwrap();
        let version:i64=db.query_row("SELECT MAX(version) FROM schema_migrations",[],|r|r.get(0)).unwrap();
        assert_eq!(version,4);
        drop(db);
        ensure_schema(&root).unwrap();
        let db=Connection::open(root.join(".audit/project.db")).unwrap();
        let update=db.execute("UPDATE audit_task_events SET note='not allowed' WHERE task_id=?1",params![task.id]);
        assert!(update.is_err());
        let version:i64=db.query_row("SELECT MAX(version) FROM schema_migrations",[],|r|r.get(0)).unwrap();
        assert_eq!(version,5);
    }

    #[test]
    fn task_event_history_rejects_updates_and_deletes() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("append-only-history");
        project_store::create_project(&root,"历史只追加测试").unwrap();
        let task=save_task(&root,None,"AUD-HIST-01","历史保护任务","核查","负责人","normal",None,None,"","").unwrap();
        let db=Connection::open(root.join(".audit/project.db")).unwrap();
        let update=db.execute("UPDATE audit_task_events SET note='被篡改' WHERE task_id=?1",params![task.id]);
        assert!(update.is_err());
        let delete=db.execute("DELETE FROM audit_task_events WHERE task_id=?1",params![task.id]);
        assert!(delete.is_err());
        let count:i64=db.query_row("SELECT COUNT(*) FROM audit_task_events WHERE task_id=?1",params![task.id],|r|r.get(0)).unwrap();
        let version:i64=db.query_row("SELECT MAX(version) FROM schema_migrations",[],|r|r.get(0)).unwrap();
        assert_eq!(count,1);
        assert_eq!(version,5);
    }

    #[test]
    fn creates_updates_and_tracks_task_history() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("project");
        project_store::create_project(&root,"任务闭环测试").unwrap();
        let task=save_task(&root,None,"AUD-001","核查跨境业务数据","数据质量","张三","high",Some("2026-12-01"),Some("2026-12-31"),"核对源系统与报表","").unwrap();
        assert_eq!(task.status,"planned");
        change_status(&root,&task.id,"in_progress","开始核查").unwrap();
        let updated=save_task(&root,Some(&task.id),"AUD-001","核查跨境业务数据","数据质量","张三","high",Some("2026-12-01"),Some("2026-12-31"),"核对源系统与报表","发现差异，已形成底稿").unwrap();
        change_status(&root,&task.id,"completed","复核完成").unwrap();
        assert_eq!(list_events(&root,&task.id).unwrap().len(),4);
        assert_eq!(updated.conclusion,"发现差异，已形成底稿");
        assert_eq!(list_tasks(&root,Some("completed"),None).unwrap().len(),1);
    }

    #[test]
    fn completion_requires_a_written_conclusion() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("project");
        project_store::create_project(&root,"结论必填测试").unwrap();
        let task=save_task(&root,None,"AUD-002","核对交易流水","数据核查","李四","normal",None,None,"","").unwrap();
        assert!(change_status(&root,&task.id,"completed","复核完成").unwrap_err().contains("检查结论"));
        let completed=save_task(&root,Some(&task.id),"AUD-002","核对交易流水","数据核查","李四","normal",None,None,"","已完成检查").unwrap();
        change_status(&root,&completed.id,"completed","复核完成").unwrap();
        assert!(save_task(&root,Some(&completed.id),"AUD-002","核对交易流水","数据核查","李四","normal",None,None,"","").unwrap_err().contains("必须保留检查结论"));
    }

    #[test]
    fn validates_date_order_priority_and_unique_task_codes() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("project");
        project_store::create_project(&root,"字段校验测试").unwrap();
        assert!(save_task(&root,None,"AUD-003","任务","分类","王五","urgent",Some("2026-12-31"),Some("2026-12-01"),"","").is_err());
        save_task(&root,None,"AUD-003","任务一","分类","王五","urgent",None,None,"","").unwrap();
        assert!(save_task(&root,None,"AUD-003","任务二","分类","王五","urgent",None,None,"","").is_err());
    }

    #[test]
    fn links_and_unlinks_real_project_evidence() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("project");
        project_store::create_project(&root,"任务证据测试").unwrap();
        let source=temp.path().join("evidence.txt"); fs::write(&source,"审计证据").unwrap();
        let asset=asset_import::import_asset(&root,&source,"specialized",None).unwrap();
        let task=save_task(&root,None,"AUD-004","核对证据","核查","赵六","normal",None,None,"","").unwrap();
        link_evidence(&root,&task.id,&asset.id).unwrap();
        assert_eq!(list_evidence(&root,&task.id).unwrap().len(),1);
        assert_eq!(list_events(&root,&task.id).unwrap().len(),2);
        unlink_evidence(&root,&task.id,&asset.id).unwrap();
        assert!(list_evidence(&root,&task.id).unwrap().is_empty());
        assert_eq!(list_events(&root,&task.id).unwrap().len(),3);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_database_before_running_schema_migrations() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside");
        project_store::create_project(&outside, "外部项目").unwrap();
        let linked = temp.path().join("linked");
        fs::create_dir_all(linked.join(".audit")).unwrap();
        symlink(outside.join(".audit/project.db"), linked.join(".audit/project.db")).unwrap();

        let error = open_db(&linked).unwrap_err();
        assert!(error.contains("安全的普通文件"));
    }

    #[test]
    fn upgrades_existing_v3_project_and_keeps_previous_data() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("legacy-v3");
        project_store::create_project(&root,"旧项目升级测试").unwrap();
        crate::evidence_links::ensure_legacy_schema(&root).unwrap();
        let before: i64=Connection::open(root.join(".audit/project.db")).unwrap()
            .query_row("SELECT MAX(version) FROM schema_migrations",[],|r|r.get(0)).unwrap();
        assert_eq!(before,3);
        let task=save_task(&root,None,"AUD-007","升级后新任务","数据质量","测试负责人","normal",None,None,"","").unwrap();
        assert_eq!(task.status,"planned");
        let opened=crate::project_open::open_project(&root).unwrap();
        assert_eq!(opened.name,"旧项目升级测试");
        let version:i64=Connection::open(root.join(".audit/project.db")).unwrap()
            .query_row("SELECT MAX(version) FROM schema_migrations",[],|r|r.get(0)).unwrap();
        assert_eq!(version,5);
    }

    #[test]
    fn task_codes_are_case_insensitively_unique_and_filters_are_validated() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("unique-codes");
        project_store::create_project(&root,"编号唯一性测试").unwrap();
        save_task(&root,None,"AUD-008","任务一","分类","负责人","normal",None,None,"","").unwrap();
        assert!(save_task(&root,None,"aud-008","任务二","分类","负责人","normal",None,None,"","").is_err());
        assert!(list_tasks(&root,Some("unknown"),None).is_err());
    }

    #[test]
    fn rejects_invalid_status_dates_and_task_identifiers() {
        let temp=tempfile::tempdir().unwrap(); let root=temp.path().join("project");
        project_store::create_project(&root,"任务输入边界测试").unwrap();
        assert!(save_task(&root,None,"bad code","任务","分类","负责人","normal",None,None,"","").is_err());
        assert!(save_task(&root,None,"AUD-005","任务","分类","负责人","immediate",None,None,"","").is_err());
        let task=save_task(&root,None,"AUD-006","任务","分类","负责人","normal",None,None,"","").unwrap();
        assert!(change_status(&root,&task.id,"unknown","").is_err());
    }
}
