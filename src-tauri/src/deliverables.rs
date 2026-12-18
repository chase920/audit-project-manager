use rusqlite::{params,Connection,OpenFlags};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::path::{Path,PathBuf};
use std::time::{SystemTime,UNIX_EPOCH};

#[derive(Debug,Serialize)]
pub struct Deliverable{
 pub id:String,pub title:String,pub status:String,pub relative_path:String,pub description:String,
 pub version_number:i64,pub sha256:String,pub size_bytes:i64,pub updated_at:String,
}
#[derive(Debug,Serialize)]
pub struct DeliverableVersion{
 pub id:String,pub deliverable_id:String,pub version_number:i64,pub sha256:String,
 pub snapshot_path:String,pub size_bytes:i64,pub change_note:Option<String>,pub created_at:String,
}
fn id(prefix:&str)->String{let n=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();format!("{prefix}-{n:x}")}
fn safe_name(value:&str)->String{let s:String=value.chars().filter(|c|!c.is_control()&&!matches!(c,'/'|'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|')).collect();let s=s.trim().trim_matches('.');let v:String=s.chars().take(120).collect();if v.is_empty(){"成果文件".into()}else{v}}
fn hash(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn valid_id(value:&str)->bool{!value.is_empty()&&value.len()<=128&&value.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')}
fn rollback_destination(destination:&Path,backup:Option<&Path>)->Result<(),String>{
 if let Some(path)=backup{
  std::fs::copy(path,destination).map(|_|()).map_err(|e|format!("恢复原成果文件失败：{e}"))
 }else{
  match std::fs::remove_file(destination){
   Ok(())=>Ok(()),
   Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
   Err(e)=>Err(format!("清理失败的新成果文件失败：{e}")),
  }
 }
}
fn rollback_failure(destination:&Path,backup:Option<&Path>,cause:&str)->String{
 match rollback_destination(destination,backup){
  Ok(())=>{
   if let Some(path)=backup{let _=std::fs::remove_file(path);}
   cause.to_string()
  }
  Err(rollback_error)=>{
   let backup_note=backup.map(|p|format!("；原文件备份保留于 {}",p.display())).unwrap_or_default();
   format!("{cause}；{rollback_error}{backup_note}")
  }
 } 
}
fn open_db(project:&Path)->Result<(PathBuf,Connection),String>{
 if !project.is_absolute(){return Err("项目路径必须是绝对路径".into())}
 let root=project.canonicalize().map_err(|e|format!("无法访问项目目录：{e}"))?;
 let metadata_dir=root.join(".audit");
 let metadata=std::fs::symlink_metadata(&metadata_dir).map_err(|e|format!("无法读取项目元数据目录：{e}"))?;
 if metadata.file_type().is_symlink()||!metadata.is_dir(){return Err("项目元数据目录不是安全的普通目录".into())}
 let db_path=metadata_dir.join("project.db");
 let db_metadata=std::fs::symlink_metadata(&db_path).map_err(|e|format!("无法读取项目数据库属性：{e}"))?;
 if db_metadata.file_type().is_symlink()||!db_metadata.is_file(){return Err("项目数据库不是安全的普通文件".into())}
 let db=Connection::open_with_flags(&db_path,OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(|e|format!("无法打开项目数据库：{e}"))?;
 db.pragma_update(None,"foreign_keys","ON").map_err(|e|format!("无法启用数据库约束：{e}"))?;
 db.execute_batch("CREATE TABLE IF NOT EXISTS deliverable_versions (id TEXT PRIMARY KEY, deliverable_id TEXT NOT NULL REFERENCES deliverables(id) ON DELETE CASCADE, version_number INTEGER NOT NULL CHECK(version_number>0), sha256 TEXT NOT NULL, snapshot_path TEXT NOT NULL, size_bytes INTEGER NOT NULL CHECK(size_bytes>=0), change_note TEXT, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, UNIQUE(deliverable_id,version_number)); CREATE INDEX IF NOT EXISTS idx_deliverable_versions_item ON deliverable_versions(deliverable_id,version_number DESC); INSERT OR IGNORE INTO schema_migrations(version) VALUES (2);")
  .map_err(|e|format!("升级项目成果版本表失败：{e}"))?;
 Ok((root,db))
}
pub fn list(project:&Path)->Result<Vec<Deliverable>,String>{
 let (_root,db)=open_db(project)?;
 let mut stmt=db.prepare("SELECT d.id,d.title,d.status,COALESCE(d.relative_path,''),d.description,COALESCE(v.version_number,0),COALESCE(v.sha256,''),COALESCE(v.size_bytes,0),d.updated_at FROM deliverables d LEFT JOIN deliverable_versions v ON v.deliverable_id=d.id AND v.version_number=(SELECT MAX(x.version_number) FROM deliverable_versions x WHERE x.deliverable_id=d.id) ORDER BY d.updated_at DESC")
  .map_err(|e|format!("准备项目成果列表失败：{e}"))?;
 let rows=stmt.query_map([],|r|Ok(Deliverable{id:r.get(0)?,title:r.get(1)?,status:r.get(2)?,relative_path:r.get(3)?,description:r.get(4)?,version_number:r.get(5)?,sha256:r.get(6)?,size_bytes:r.get(7)?,updated_at:r.get(8)?}))
  .map_err(|e|format!("查询项目成果失败：{e}"))?;
 rows.collect::<Result<Vec<_>,_>>().map_err(|e|format!("读取项目成果失败：{e}"))
}
pub fn versions(project:&Path,deliverable_id:&str)->Result<Vec<DeliverableVersion>,String>{
 let (_root,db)=open_db(project)?;
 let mut stmt=db.prepare("SELECT id,deliverable_id,version_number,sha256,snapshot_path,size_bytes,change_note,created_at FROM deliverable_versions WHERE deliverable_id=?1 ORDER BY version_number DESC")
  .map_err(|e|format!("准备成果版本查询失败：{e}"))?;
 let rows=stmt.query_map(params![deliverable_id],|r|Ok(DeliverableVersion{id:r.get(0)?,deliverable_id:r.get(1)?,version_number:r.get(2)?,sha256:r.get(3)?,snapshot_path:r.get(4)?,size_bytes:r.get(5)?,change_note:r.get(6)?,created_at:r.get(7)?}))
  .map_err(|e|format!("查询成果版本失败：{e}"))?;
 rows.collect::<Result<Vec<_>,_>>().map_err(|e|format!("读取成果版本失败：{e}"))
}
pub fn save(project:&Path,id_value:Option<&str>,title:&str,status:&str,description:&str,source_path:&Path,change_note:Option<&str>)->Result<Deliverable,String>{
 let title=title.trim();
 if title.is_empty(){return Err("成果名称不能为空".into())}
 if !matches!(status,"draft"|"review"|"final"|"archived"){return Err("成果状态无效".into())}
 let source=source_path.canonicalize().map_err(|e|format!("无法读取成果文件：{e}"))?;
 if !source.is_file(){return Err("成果来源必须是普通文件".into())}
 let meta=std::fs::metadata(&source).map_err(|e|format!("读取成果文件信息失败：{e}"))?;
 if meta.len()>200*1024*1024{return Err("单个成果文件不能超过 200 MB".into())}
 let bytes=std::fs::read(&source).map_err(|e|format!("读取成果文件失败：{e}"))?;
 let digest=hash(&bytes);let size=bytes.len() as i64;
 let (root,db)=open_db(project)?;
 let item_id=id_value.filter(|v|!v.trim().is_empty()).map(str::to_string).unwrap_or_else(||id("del"));
 if !valid_id(&item_id){return Err("成果记录标识格式无效".into())}
 let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM deliverables WHERE id=?1)",params![item_id],|r|r.get(0))
  .map_err(|e|format!("查询成果记录失败：{e}"))?;
 let version:i64=db.query_row("SELECT COALESCE(MAX(version_number),0)+1 FROM deliverable_versions WHERE deliverable_id=?1",params![item_id],|r|r.get(0))
  .map_err(|e|format!("读取成果版本号失败：{e}"))?;
 let recorded_path:Option<String>=if exists{
  db.query_row("SELECT relative_path FROM deliverables WHERE id=?1",params![item_id],|r|r.get(0))
   .map_err(|e|format!("读取成果存储路径失败：{e}"))?
 }else{None};
 let relative=recorded_path.filter(|v|!v.trim().is_empty()).unwrap_or_else(||{
  let name=source.file_name().and_then(|v|v.to_str()).unwrap_or("成果文件");
  format!("05_项目成果/{}_{}",item_id,safe_name(name))
 });
 let relative_path=Path::new(&relative);
 if relative_path.components().any(|part|!matches!(part,std::path::Component::Normal(_))){return Err("成果存储路径不安全，已拒绝写入".into())}
 let destination=root.join(relative_path);
 let snapshot_relative=format!(".audit/versions/deliverables/{}/v{}",item_id,version);
 let snapshot=root.join(&snapshot_relative);
 std::fs::create_dir_all(destination.parent().ok_or("成果文件路径无效")?).map_err(|e|format!("创建成果目录失败：{e}"))?;
 let canonical_parent=destination.parent().unwrap().canonicalize().map_err(|e|format!("校验成果目录失败：{e}"))?;
 if !canonical_parent.starts_with(&root){return Err("成果目录超出项目根目录，已拒绝写入".into())}
 if destination.exists(){
  let canonical_file=destination.canonicalize().map_err(|e|format!("校验现有成果文件失败：{e}"))?;
  if !canonical_file.starts_with(&root)||!canonical_file.is_file(){return Err("现有成果文件路径不安全".into())}
 }
 std::fs::create_dir_all(snapshot.parent().ok_or("成果快照路径无效")?).map_err(|e|format!("创建成果版本目录失败：{e}"))?;
 let transaction_dir=root.join(".audit").join("transactions");
 std::fs::create_dir_all(&transaction_dir).map_err(|e|format!("创建成果事务目录失败：{e}"))?;
 let backup=if destination.is_file(){
  let path=transaction_dir.join(format!("{}-v{}.backup",item_id,version));
  std::fs::copy(&destination,&path).map_err(|e|format!("备份当前成果文件失败：{e}"))?;
  Some(path)
 }else{None};
 let temp=destination.with_file_name(format!(".{}.{}.tmp",item_id,version));
 if let Err(e)=std::fs::write(&temp,&bytes){
  if let Some(path)=backup.as_ref(){let _=std::fs::remove_file(path);}
  return Err(format!("写入成果临时文件失败：{e}"))
 }
 if let Err(e)=std::fs::write(&snapshot,&bytes){
  let _=std::fs::remove_file(&temp);let _=std::fs::remove_file(&snapshot);
  if let Some(path)=backup.as_ref(){let _=std::fs::remove_file(path);}
  return Err(format!("保存成果版本快照失败：{e}"))
 }
 if let Err(e)=std::fs::copy(&temp,&destination){let _=std::fs::remove_file(&temp);let _=std::fs::remove_file(&snapshot);let cause=format!("更新项目成果文件失败：{e}");return Err(rollback_failure(&destination,backup.as_deref(),&cause))}
 let _=std::fs::remove_file(&temp);
 let tx=match db.unchecked_transaction(){
  Ok(tx)=>tx,
  Err(e)=>{
   let _=std::fs::remove_file(&snapshot);
   let cause=format!("启动成果保存事务失败：{e}");
   return Err(rollback_failure(&destination,backup.as_deref(),&cause));
  }
 };
 let result=(||->Result<(),String>{
  if exists{tx.execute("UPDATE deliverables SET title=?1,status=?2,relative_path=?3,description=?4,updated_at=CURRENT_TIMESTAMP WHERE id=?5",params![title,status,relative,description,item_id]).map_err(|e|format!("更新成果信息失败：{e}"))?;}
  else{tx.execute("INSERT INTO deliverables(id,title,status,relative_path,description) VALUES (?1,?2,?3,?4,?5)",params![item_id,title,status,relative,description]).map_err(|e|format!("登记成果信息失败：{e}"))?;}
  tx.execute("INSERT INTO deliverable_versions(id,deliverable_id,version_number,sha256,snapshot_path,size_bytes,change_note) VALUES (?1,?2,?3,?4,?5,?6,?7)",params![id("delv"),item_id,version,digest,snapshot_relative,size,change_note]).map_err(|e|format!("登记成果版本失败：{e}"))?;
  tx.commit().map_err(|e|format!("提交成果保存事务失败：{e}"))?;Ok(())
 })();
 if let Err(e)=result{
  let _=std::fs::remove_file(&snapshot);
  return Err(rollback_failure(&destination,backup.as_deref(),&e))
 }
 if let Some(path)=backup.as_ref(){let _=std::fs::remove_file(path);}
 list(project)?.into_iter().find(|v|v.id==item_id).ok_or_else(||"成果已保存但读取记录失败".into())
}
pub fn restore(project:&Path,deliverable_id:&str,version_id:&str)->Result<Deliverable,String>{
 if !valid_id(deliverable_id)||!valid_id(version_id){return Err("成果或版本标识格式无效".into())}
 let (root,db)=open_db(project)?;
 let (title,status,description):(String,String,String)=db.query_row("SELECT title,status,description FROM deliverables WHERE id=?1",params![deliverable_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))
  .map_err(|e|format!("读取成果信息失败：{e}"))?;
 let (snapshot,expected_hash):(String,String)=db.query_row("SELECT snapshot_path,sha256 FROM deliverable_versions WHERE id=?1 AND deliverable_id=?2",params![version_id,deliverable_id],|r|Ok((r.get(0)?,r.get(1)?)))
  .map_err(|e|format!("找不到指定的成果历史版本：{e}"))?;
 let relative=Path::new(&snapshot);
 if relative.components().any(|part|!matches!(part,std::path::Component::Normal(_))){return Err("历史成果路径不安全，已拒绝恢复".into())}
 let expected_prefix=Path::new(".audit").join("versions").join("deliverables").join(deliverable_id);
 if !relative.starts_with(&expected_prefix){return Err("历史版本不在该成果的受控快照目录中".into())}
 let versions_root=root.join(".audit").join("versions").join("deliverables").join(deliverable_id).canonicalize()
  .map_err(|e|format!("历史成果目录不存在：{e}"))?;
 let snapshot_path=root.join(relative).canonicalize().map_err(|e|format!("历史版本快照不可用：{e}"))?;
 if !snapshot_path.is_file()||!snapshot_path.starts_with(&versions_root){return Err("历史版本快照路径校验失败".into())}
 let bytes=std::fs::read(&snapshot_path).map_err(|e|format!("读取历史版本快照失败：{e}"))?;
 if hash(&bytes)!=expected_hash{return Err("历史版本快照 SHA-256 校验失败，已拒绝恢复".into())}
 save(project,Some(deliverable_id),&title,&status,&description,&snapshot_path,Some("恢复历史版本，生成新版本记录"))
}

#[cfg(test)]
mod tests{
 use super::*;
 use crate::project_store;
 #[test]
 fn rollback_restores_previous_file_and_removes_new_destination(){
  let temp=tempfile::tempdir().unwrap();
  let destination=temp.path().join("deliverable.docx");
  let backup=temp.path().join("backup.bin");
  std::fs::write(&destination,b"partially replaced").unwrap();
  std::fs::write(&backup,b"original evidence").unwrap();
  rollback_destination(&destination,Some(&backup)).unwrap();
  assert_eq!(std::fs::read(&destination).unwrap(),b"original evidence");

  let new_file=temp.path().join("new-output.docx");
  std::fs::write(&new_file,b"partial").unwrap();
  rollback_destination(&new_file,None).unwrap();
  assert!(!new_file.exists());
 }
 #[test]
 fn versions_and_restore_are_immutable(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
  project_store::create_project(&root,"成果归档测试").unwrap();
  let first=temp.path().join("report-v1.docx");std::fs::write(&first,b"version one").unwrap();
  let a=save(&root,None,"审计报告","draft","初稿",&first,Some("初次归档")).unwrap();
  let second=temp.path().join("report-v2.docx");std::fs::write(&second,b"version two").unwrap();
  let b=save(&root,Some(&a.id),"审计报告","review","复核稿",&second,Some("复核修改")).unwrap();
  assert_eq!(b.version_number,2);
  assert_eq!(std::fs::read(root.join(&b.relative_path)).unwrap(),b"version two");
  let history=versions(&root,&a.id).unwrap();assert_eq!(history.len(),2);
  let restored=restore(&root,&a.id,&history[1].id).unwrap();
  assert_eq!(restored.version_number,3);
  assert_eq!(std::fs::read(root.join(&restored.relative_path)).unwrap(),b"version one");
  assert_eq!(versions(&root,&a.id).unwrap().len(),3);
 }
 #[test]
 fn upgrades_legacy_pathless_deliverable_on_first_save(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
  project_store::create_project(&root,"旧版成果兼容测试").unwrap();
  let db=Connection::open(root.join(".audit").join("project.db")).unwrap();
  db.execute("INSERT INTO deliverables(id,title,status,relative_path,description) VALUES ('legacy','历史报告','draft',NULL,'旧记录')",[]).unwrap();
  let source=temp.path().join("new-report.docx");std::fs::write(&source,b"new report").unwrap();
  let saved=save(&root,Some("legacy"),"历史报告","review","补充归档",&source,None).unwrap();
  assert!(!saved.relative_path.is_empty());
  assert_eq!(std::fs::read(root.join(&saved.relative_path)).unwrap(),b"new report");
  let stored: String=db.query_row("SELECT relative_path FROM deliverables WHERE id='legacy'",[],|r|r.get(0)).unwrap();
  assert_eq!(stored,saved.relative_path);
 }

 #[test]
 fn rejects_tampered_or_escaped_historical_snapshots(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
  project_store::create_project(&root,"成果快照安全测试").unwrap();
  let source=temp.path().join("report.docx");std::fs::write(&source,b"verified").unwrap();
  let saved=save(&root,None,"报告","draft","",&source,None).unwrap();
  let version=versions(&root,&saved.id).unwrap().remove(0);
  let db=Connection::open(root.join(".audit").join("project.db")).unwrap();
  db.execute("UPDATE deliverable_versions SET snapshot_path=?1 WHERE id=?2",params!["../../outside.bin",version.id]).unwrap();
  assert!(restore(&root,&saved.id,&version.id).unwrap_err().contains("路径不安全"));
 }

 #[test]
 fn rejects_modified_snapshot_hash(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
  project_store::create_project(&root,"成果哈希校验测试").unwrap();
  let source=temp.path().join("report.docx");std::fs::write(&source,b"verified").unwrap();
  let saved=save(&root,None,"报告","draft","",&source,None).unwrap();
  let version=versions(&root,&saved.id).unwrap().remove(0);
  std::fs::write(root.join(&version.snapshot_path),b"tampered").unwrap();
  assert!(restore(&root,&saved.id,&version.id).unwrap_err().contains("SHA-256"));
 }

 #[test]
 fn rejects_invalid_record_identifiers(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
  project_store::create_project(&root,"成果标识校验测试").unwrap();
  let source=temp.path().join("report.docx");std::fs::write(&source,b"report").unwrap();
  assert!(save(&root,Some("../escape"),"报告","draft","",&source,None).is_err());
  assert!(restore(&root,"../escape","version-1").is_err());
 }

 #[test]
 fn rejects_unsafe_existing_deliverable_paths(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
  project_store::create_project(&root,"成果路径安全测试").unwrap();
  let db=Connection::open(root.join(".audit").join("project.db")).unwrap();
  db.execute("INSERT INTO deliverables(id,title,status,relative_path,description) VALUES ('unsafe','旧报告','draft','../../outside.docx','')",[]).unwrap();
  let source=temp.path().join("replacement.docx");std::fs::write(&source,b"replacement").unwrap();
  let error=save(&root,Some("unsafe"),"旧报告","review","",&source,None).unwrap_err();
  assert!(error.contains("路径不安全"));
 }

 #[test]
 fn rejects_invalid_status_and_missing_file(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().join("project");
  project_store::create_project(&root,"成果校验测试").unwrap();
  assert!(save(&root,None,"报告","unknown","",std::path::Path::new("/no/such/file"),None).is_err());
 }
}
