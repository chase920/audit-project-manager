use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize)]
pub struct Anomaly {
    pub id: String,
    pub title: String,
    pub category: Option<String>,
    pub status: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct AnomalyEvidence {
    pub id: String,
    pub name: String,
    pub relative_path: String,
    pub sha256: String,
}

fn open_db(project_path: &Path) -> Result<Connection, String> {
    if !project_path.is_absolute() { return Err("项目路径必须是绝对路径".into()); }
    let root = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let path = root.join(".audit").join("project.db");
    if !path.is_file() { return Err("该目录不是有效的审计项目".into()); }
    let db = Connection::open(path).map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(|e| format!("无法启用数据库约束：{e}"))?;
    Ok(db)
}
fn new_id() -> String {
    let nanos=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("anom-{nanos:x}")
}
fn valid_status(value:&str)->bool { matches!(value,"open"|"in_progress"|"resolved"|"closed") }

pub fn list_anomalies(project_path:&Path, query:Option<&str>, status:Option<&str>)->Result<Vec<Anomaly>,String>{
    let db=open_db(project_path)?;
    let mut stmt=db.prepare(
        "SELECT id,title,category,status,description,created_at,updated_at FROM anomalies
         WHERE (?1 IS NULL OR title LIKE '%'||?1||'%' OR description LIKE '%'||?1||'%')
           AND (?2 IS NULL OR status=?2)
         ORDER BY CASE status WHEN 'open' THEN 0 WHEN 'in_progress' THEN 1 WHEN 'resolved' THEN 2 ELSE 3 END, updated_at DESC"
    ).map_err(|e|format!("准备疑点列表查询失败：{e}"))?;
    let rows=stmt.query_map(params![query.filter(|v|!v.trim().is_empty()),status.filter(|v|valid_status(v))],|r|Ok(Anomaly{
        id:r.get(0)?,title:r.get(1)?,category:r.get(2)?,status:r.get(3)?,description:r.get(4)?,created_at:r.get(5)?,updated_at:r.get(6)?,
    })).map_err(|e|format!("查询疑点列表失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e|format!("读取疑点列表失败：{e}"))
}

pub fn save_anomaly(project_path:&Path,id:Option<&str>,title:&str,category:Option<&str>,status:&str,description:&str)->Result<Anomaly,String>{
    let title=title.trim();
    if title.is_empty(){return Err("疑点标题不能为空".into())}
    if title.chars().count()>160{return Err("疑点标题不能超过160个字符".into())}
    if !valid_status(status){return Err("疑点状态无效".into())}
    let db=open_db(project_path)?;
    let anomaly_id=id.filter(|v|!v.trim().is_empty()).map(str::to_string).unwrap_or_else(new_id);
    let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM anomalies WHERE id=?1)",params![anomaly_id],|r|r.get(0))
        .map_err(|e|format!("校验疑点记录失败：{e}"))?;
    if exists{
        db.execute("UPDATE anomalies SET title=?1,category=?2,status=?3,description=?4,updated_at=CURRENT_TIMESTAMP WHERE id=?5",
            params![title,category.filter(|v|!v.trim().is_empty()),status,description,anomaly_id])
            .map_err(|e|format!("更新疑点记录失败：{e}"))?;
    }else{
        db.execute("INSERT INTO anomalies(id,title,category,status,description) VALUES (?1,?2,?3,?4,?5)",
            params![anomaly_id,title,category.filter(|v|!v.trim().is_empty()),status,description])
            .map_err(|e|format!("新增疑点记录失败：{e}"))?;
    }
    db.query_row("SELECT id,title,category,status,description,created_at,updated_at FROM anomalies WHERE id=?1",
        params![anomaly_id],|r|Ok(Anomaly{id:r.get(0)?,title:r.get(1)?,category:r.get(2)?,status:r.get(3)?,description:r.get(4)?,created_at:r.get(5)?,updated_at:r.get(6)?}))
        .map_err(|e|format!("读取已保存疑点失败：{e}"))
}

pub fn link_evidence(project_path:&Path,anomaly_id:&str,asset_id:&str)->Result<(),String>{
    let db=open_db(project_path)?;
    let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM anomalies WHERE id=?1)",params![anomaly_id],|r|r.get(0))
        .map_err(|e|e.to_string())?;
    let asset:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM assets WHERE id=?1)",params![asset_id],|r|r.get(0))
        .map_err(|e|e.to_string())?;
    if !exists{return Err("找不到指定的疑点记录".into())}
    if !asset{return Err("找不到指定的项目资料".into())}
    db.execute("INSERT OR IGNORE INTO links(id,source_type,source_id,target_type,target_id,relation) VALUES (?1,'anomaly',?2,'asset',?3,'evidence')",
        params![format!("link-{}",new_id()),anomaly_id,asset_id]).map_err(|e|format!("关联疑点与证据失败：{e}"))?;
    Ok(())
}
pub fn list_evidence(project_path:&Path,anomaly_id:&str)->Result<Vec<AnomalyEvidence>,String>{
    let db=open_db(project_path)?;
    let mut stmt=db.prepare("SELECT a.id,a.name,a.relative_path,COALESCE(a.sha256,'') FROM links l JOIN assets a ON a.id=l.target_id WHERE l.source_type='anomaly' AND l.source_id=?1 AND l.target_type='asset' AND l.relation='evidence' ORDER BY a.name")
        .map_err(|e|format!("准备疑点证据查询失败：{e}"))?;
    let rows=stmt.query_map(params![anomaly_id],|r|Ok(AnomalyEvidence{id:r.get(0)?,name:r.get(1)?,relative_path:r.get(2)?,sha256:r.get(3)?}))
        .map_err(|e|format!("查询疑点证据失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e|format!("读取疑点证据失败：{e}"))
}
pub fn unlink_evidence(project_path:&Path,anomaly_id:&str,asset_id:&str)->Result<(),String>{
    let db=open_db(project_path)?;
    db.execute("DELETE FROM links WHERE source_type='anomaly' AND source_id=?1 AND target_type='asset' AND target_id=?2 AND relation='evidence'",
        params![anomaly_id,asset_id]).map_err(|e|format!("解除疑点证据关联失败：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{asset_import,project_store};
    use std::fs;
    #[test]
    fn creates_tracks_and_links_anomaly_evidence(){
        let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
        project_store::create_project(&root,"疑点管理测试").unwrap();
        let a=save_anomaly(&root,None,"RWA 风险加权资产口径不一致",Some("数据质量"),"open","发现总账与监管报表口径存在差异").unwrap();
        let source=temp.path().join("evidence.csv");fs::write(&source,"account,value\nA01,10\n").unwrap();
        let asset=asset_import::import_asset(&root,&source,"specialized",None).unwrap();
        link_evidence(&root,&a.id,&asset.id).unwrap();
        assert_eq!(list_evidence(&root,&a.id).unwrap().len(),1);
        let updated=save_anomaly(&root,Some(&a.id),&a.title,a.category.as_deref(),"in_progress",&a.description).unwrap();
        assert_eq!(updated.status,"in_progress");
        assert_eq!(list_anomalies(&root,None,Some("in_progress")).unwrap().len(),1);
        unlink_evidence(&root,&a.id,&asset.id).unwrap();
        assert!(list_evidence(&root,&a.id).unwrap().is_empty());
    }
    #[test]
    fn rejects_empty_title_and_unknown_status(){
        let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
        project_store::create_project(&root,"疑点校验测试").unwrap();
        assert!(save_anomaly(&root,None," ",None,"open","").is_err());
        assert!(save_anomaly(&root,None,"测试",None,"doing","").is_err());
    }
}
