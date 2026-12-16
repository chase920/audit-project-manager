use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize)]
pub struct SqlRunAmendment {
    pub id: String,
    pub run_id: String,
    pub amendment: String,
    pub reason: String,
    pub created_at: String,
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

pub fn list_amendments(project_path: &Path, run_id: &str) -> Result<Vec<SqlRunAmendment>, String> {
    let db = open_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT id,run_id,amendment,reason,created_at FROM sql_run_amendments WHERE run_id=?1 ORDER BY created_at DESC"
    ).map_err(|e| format!("准备运行结果更正记录查询失败：{e}"))?;
    let rows = stmt.query_map(params![run_id], |r| Ok(SqlRunAmendment {
        id:r.get(0)?, run_id:r.get(1)?, amendment:r.get(2)?, reason:r.get(3)?, created_at:r.get(4)?,
    })).map_err(|e| format!("查询运行结果更正记录失败：{e}"))?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取运行结果更正记录失败：{e}"))
}

fn comment_line(value: &str) -> String {
    value.replace('\r', " ").replace('\n', " ").replace("*/", "* /")
}

pub fn export_bundle(project_path: &Path, output_path: &Path) -> Result<String, String> {
    if !output_path.is_absolute() { return Err("导出文件路径必须是绝对路径".into()); }
    if output_path.extension().and_then(|v| v.to_str()).map(|v| !v.eq_ignore_ascii_case("sql")).unwrap_or(true) {
        return Err("SQL 汇总文件必须使用 .sql 扩展名".into());
    }
    let db = open_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT s.id,s.title,COALESCE(s.category,''),COALESCE(s.dialect,''),s.purpose,s.current_version_id,
                COALESCE(v.version_number,0),COALESCE(v.content,'')
         FROM sql_scripts s LEFT JOIN sql_script_versions v ON v.id=s.current_version_id
         ORDER BY COALESCE(s.category,''),s.title COLLATE NOCASE"
    ).map_err(|e| format!("准备 SQL 汇总导出失败：{e}"))?;
    let rows = stmt.query_map([], |r| Ok((
        r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?,
        r.get::<_,String>(3)?, r.get::<_,String>(4)?, r.get::<_,Option<String>>(5)?,
        r.get::<_,i64>(6)?, r.get::<_,String>(7)?,
    ))).map_err(|e| format!("读取 SQL 汇总内容失败：{e}"))?;
    let scripts = rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取 SQL 脚本失败：{e}"))?;
    if scripts.is_empty() { return Err("当前项目没有可导出的 SQL 脚本".into()); }
    let mut bundle = String::from("-- 审计项目管理器 · SQL 脚本汇总\n-- 本文件仅汇总保存的脚本文本，不会自动执行任何 SQL。\n");
    for (index,(id,title,category,dialect,purpose,version_id,version,content)) in scripts.iter().enumerate() {
        if version_id.is_none() { continue; }
        bundle.push_str(&format!(
            "\n-- ============================================================\n-- 序号：{}\n-- 脚本：{}\n-- 分类：{}\n-- 数据库方言：{}\n-- 用途：{}\n-- 版本：V{}\n-- 脚本ID：{}\n-- ============================================================\n",
            index+1, comment_line(title), comment_line(category), comment_line(dialect),
            comment_line(purpose), version, comment_line(id)
        ));
        bundle.push_str(content);
        if !content.ends_with('\n') { bundle.push('\n'); }
        bundle.push_str("\n");
    }
    let output = output_path;
    if let Some(parent) = output.parent() {
        if !parent.is_dir() { return Err("导出目标文件夹不存在".into()); }
    }
    std::fs::write(output, bundle.as_bytes()).map_err(|e| format!("写入 SQL 汇总文件失败：{e}"))?;
    Ok(format!("已汇总导出 {} 个 SQL 脚本（{} 字节）", scripts.len(), bundle.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{project_store, sql_scripts};

    #[test]
    fn exports_current_versions_in_a_single_non_executing_bundle() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "导出测试").unwrap();
        sql_scripts::save_script(&root,None,"跨境敞口",Some("数据核查"),Some("Oracle"),"核对跨境业务","[]","SELECT 1;",Some("初版")).unwrap();
        sql_scripts::save_script(&root,None,"余额核对",None,None,"","[]","SELECT 2;",Some("初版")).unwrap();
        let output = temp.path().join("汇总.sql");
        let message = export_bundle(&root,&output).unwrap();
        let content = std::fs::read_to_string(output).unwrap();
        assert!(message.contains("2 个 SQL 脚本"));
        assert!(content.contains("跨境敞口"));
        assert!(content.contains("SELECT 1;"));
        assert!(content.contains("SELECT 2;"));
        assert!(content.contains("不会自动执行"));
    }
}
