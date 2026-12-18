use rusqlite::{params, Connection};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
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
    let metadata_dir = root.join(".audit");
    let metadata = fs::symlink_metadata(&metadata_dir)
        .map_err(|_| "该目录不是有效的审计项目".to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("拒绝通过符号链接或特殊文件访问项目元数据目录".into());
    }
    let path = metadata_dir.join("project.db");
    let database = fs::symlink_metadata(&path)
        .map_err(|_| "该目录不是有效的审计项目".to_string())?;
    if database.file_type().is_symlink() || !database.is_file() {
        return Err("拒绝通过符号链接或特殊文件访问项目数据库".into());
    }
    let db = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).map_err(|e| format!("无法只读打开项目数据库：{e}"))?;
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
    value.chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect::<String>()
        .replace("*/", "* /")
}

fn validate_export_target(project_path: &Path, output_path: &Path) -> Result<(PathBuf, PathBuf), String> {
    if !project_path.is_absolute() || !output_path.is_absolute() {
        return Err("项目路径和导出文件路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let parent = output_path.parent().ok_or("导出文件缺少目标文件夹")?;
    let canonical_parent = parent.canonicalize().map_err(|e| format!("无法访问导出目标文件夹：{e}"))?;
    if !canonical_parent.is_dir() {
        return Err("导出目标文件夹不存在".into());
    }
    if canonical_parent.starts_with(&root) {
        return Err("SQL 汇总文件必须导出到项目目录之外，避免覆盖项目资料".into());
    }
    let file_name = output_path.file_name().ok_or("导出文件名称无效")?;
    let target = canonical_parent.join(file_name);
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err("拒绝覆盖符号链接形式的导出目标".into());
        }
        Ok(_) => return Err("导出目标文件已存在，请选择其他文件名".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("检查导出目标失败：{error}")),
    }
    Ok((root, target))
}

fn write_bundle_atomically(target: &Path, content: &[u8]) -> Result<(), String> {
    let parent = target.parent().ok_or("导出目标缺少父目录")?;
    let file_name = target.file_name().and_then(|value| value.to_str()).ok_or("导出文件名称无效")?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temporary = parent.join(format!(".{file_name}.{nonce:x}.tmp"));
    let result = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary)
            .map_err(|e| format!("无法创建 SQL 汇总临时文件：{e}"))?;
        file.write_all(content).map_err(|e| format!("写入 SQL 汇总临时文件失败：{e}"))?;
        file.sync_all().map_err(|e| format!("刷新 SQL 汇总临时文件失败：{e}"))?;
        drop(file);
        // A hard-link publication is atomic and fails if the destination
        // already exists; unlike rename on Unix, it cannot replace a raced-in file.
        fs::hard_link(&temporary, target)
            .map_err(|e| format!("提交 SQL 汇总文件失败（目标可能已存在）：{e}"))?;
        fs::remove_file(&temporary)
            .map_err(|e| format!("SQL 汇总文件已提交，但清理临时文件失败：{e}"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub fn export_bundle(project_path: &Path, output_path: &Path) -> Result<String, String> {
    if output_path.extension().and_then(|v| v.to_str()).map(|v| !v.eq_ignore_ascii_case("sql")).unwrap_or(true) {
        return Err("SQL 汇总文件必须使用 .sql 扩展名".into());
    }
    let (_root, output) = validate_export_target(project_path, output_path)?;
    let db = open_db(project_path)?;
    let scripts = {
        let mut stmt = db.prepare(
            "SELECT id,title,COALESCE(category,''),COALESCE(dialect,''),purpose
             FROM sql_scripts ORDER BY COALESCE(category,''),title COLLATE NOCASE"
        ).map_err(|e| format!("准备 SQL 汇总导出失败：{e}"))?;
        let rows = stmt.query_map([], |r| Ok((
            r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
            r.get::<_, String>(3)?, r.get::<_, String>(4)?,
        ))).map_err(|e| format!("读取 SQL 汇总内容失败：{e}"))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取 SQL 脚本失败：{e}"))?
    };
    if scripts.is_empty() {
        return Err("当前项目没有可导出的 SQL 脚本".into());
    }

    let mut bundle = String::from(
        "-- 审计项目管理器 · SQL 脚本汇总\n\
         -- 包含脚本的全部已保存版本及外部运行记录元数据。\n\
         -- 本文件仅汇总保存的脚本文本，不会自动执行任何 SQL。\n\
         -- 结果附件保留在项目中；此 .sql 文件仅记录附件索引和 SHA-256。\n"
    );
    let mut exported_scripts = 0usize;
    let mut exported_versions = 0usize;
    let mut exported_runs = 0usize;
    let mut exported_artifacts = 0usize;

    for (script_id, title, category, dialect, purpose) in &scripts {
        let versions = {
            let mut stmt = db.prepare(
                "SELECT id,version_number,content,sha256,COALESCE(change_note,''),created_at
                 FROM sql_script_versions WHERE script_id=?1 ORDER BY version_number ASC"
            ).map_err(|e| format!("准备 SQL 历史版本导出失败：{e}"))?;
            let rows = stmt.query_map(params![script_id], |r| Ok((
                r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?,
                r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?,
            ))).map_err(|e| format!("读取 SQL 历史版本失败：{e}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取 SQL 历史版本失败：{e}"))?
        };
        if versions.is_empty() {
            continue;
        }
        exported_scripts += 1;
        bundle.push_str(&format!(
            "\n-- ============================================================\n-- 脚本：{}\n-- 分类：{}\n-- 数据库方言：{}\n-- 用途：{}\n-- 脚本ID：{}\n-- ============================================================\n",
            comment_line(title), comment_line(category), comment_line(dialect),
            comment_line(purpose), comment_line(script_id)
        ));

        for (version_id, version_number, content, digest, change_note, created_at) in &versions {
            exported_versions += 1;
            bundle.push_str(&format!(
                "\n-- -------------------- 脚本版本 V{} --------------------\n-- 版本ID：{}\n-- SHA-256：{}\n-- 创建时间：{}\n-- 变更说明：{}\n",
                version_number, comment_line(version_id), comment_line(digest),
                comment_line(created_at), comment_line(change_note)
            ));
            bundle.push_str(content);
            if !content.ends_with('\n') {
                bundle.push('\n');
            }
            bundle.push('\n');

            let runs = {
                let mut stmt = db.prepare(
                    "SELECT id,executed_at,platform,context,outcome,elapsed_ms,row_count,summary,created_at
                     FROM sql_run_records WHERE script_id=?1 AND script_version_id=?2
                     ORDER BY COALESCE(executed_at,created_at),id"
                ).map_err(|e| format!("准备 SQL 外部运行记录导出失败：{e}"))?;
                let rows = stmt.query_map(params![script_id, version_id], |r| Ok((
                    r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, Option<i64>>(5)?,
                    r.get::<_, Option<i64>>(6)?, r.get::<_, String>(7)?, r.get::<_, String>(8)?,
                ))).map_err(|e| format!("查询 SQL 外部运行记录失败：{e}"))?;
                rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取 SQL 外部运行记录失败：{e}"))?
            };

            for (run_id, executed_at, platform, context, outcome, elapsed_ms, row_count, summary, created_at) in runs {
                exported_runs += 1;
                bundle.push_str(&format!(
                    "-- 外部运行记录：{}\n-- 运行时间：{}\n-- 平台：{}\n-- 环境/上下文：{}\n-- 结果：{}\n-- 耗时毫秒：{}\n-- 结果行数：{}\n-- 摘要：{}\n-- 记录创建时间：{}\n",
                    comment_line(&run_id), comment_line(executed_at.as_deref().unwrap_or("未记录")),
                    comment_line(platform.as_deref().unwrap_or("未记录")), comment_line(&context),
                    comment_line(outcome.as_deref().unwrap_or("未记录")),
                    elapsed_ms.map(|v| v.to_string()).unwrap_or_else(|| "未记录".into()),
                    row_count.map(|v| v.to_string()).unwrap_or_else(|| "未记录".into()),
                    comment_line(&summary), comment_line(&created_at)
                ));

                let artifacts = {
                    let mut stmt = db.prepare(
                        "SELECT file_name,relative_path,size_bytes,sha256,COALESCE(media_type,'')
                         FROM sql_run_artifacts WHERE run_id=?1 ORDER BY imported_at,id"
                    ).map_err(|e| format!("准备 SQL 结果附件索引导出失败：{e}"))?;
                    let rows = stmt.query_map(params![run_id], |r| Ok((
                        r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?, r.get::<_, String>(4)?,
                    ))).map_err(|e| format!("查询 SQL 结果附件索引失败：{e}"))?;
                    rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取 SQL 结果附件索引失败：{e}"))?
                };
                for (file_name, relative_path, size_bytes, artifact_hash, media_type) in artifacts {
                    exported_artifacts += 1;
                    bundle.push_str(&format!(
                        "-- 结果附件：{} | 路径：{} | 字节数：{} | SHA-256：{} | MIME：{}\n",
                        comment_line(&file_name), comment_line(&relative_path), size_bytes,
                        comment_line(&artifact_hash), comment_line(&media_type)
                    ));
                }

                let amendments = {
                    let mut stmt = db.prepare(
                        "SELECT amendment,reason,created_at FROM sql_run_amendments
                         WHERE run_id=?1 ORDER BY created_at,id"
                    ).map_err(|e| format!("准备 SQL 运行更正记录导出失败：{e}"))?;
                    let rows = stmt.query_map(params![run_id], |r| Ok((
                        r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
                    ))).map_err(|e| format!("查询 SQL 运行更正记录失败：{e}"))?;
                    rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取 SQL 运行更正记录失败：{e}"))?
                };
                for (amendment, reason, amended_at) in amendments {
                    bundle.push_str(&format!(
                        "-- 运行记录更正：{} | 原因：{} | 时间：{}\n",
                        comment_line(&amendment), comment_line(&reason), comment_line(&amended_at)
                    ));
                }
            }
            bundle.push('\n');
        }
    }

    if exported_scripts == 0 || exported_versions == 0 {
        return Err("没有可写入的 SQL 脚本版本内容".into());
    }
    write_bundle_atomically(&output, bundle.as_bytes())?;
    Ok(format!(
        "已汇总导出 {exported_scripts} 个 SQL 脚本、{exported_versions} 个版本、{exported_runs} 条外部运行记录及 {exported_artifacts} 个附件索引（{} 字节）",
        bundle.len()
    ))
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
        assert!(content.contains("全部已保存版本"));
    }
    #[test]
    fn exports_all_script_versions_external_runs_amendments_and_attachment_hashes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "SQL 全历史导出").unwrap();
        let first = sql_scripts::save_script(
            &root, None, "历史脚本", Some("核查"), Some("SQLite"), "版本追溯", "[]",
            "SELECT 1;", Some("初版")
        ).unwrap();
        let first_version = first.current_version_id.unwrap();
        let second = sql_scripts::save_script(
            &root, Some(&first.id), "历史脚本", Some("核查"), Some("SQLite"), "版本追溯", "[]",
            "SELECT 2;", Some("增加条件")
        ).unwrap();
        let second_version = second.current_version_id.unwrap();
        let run = sql_scripts::record_external_run(
            &root, &first.id, &first_version, Some("2026-12-17 09:00:00"),
            Some("SQL Developer"), "测试环境", Some("success"), Some(120), Some(3), "已核对三条记录"
        ).unwrap();
        sql_scripts::amend_run(&root, &run.id, "补充口径说明", "原摘要不够明确").unwrap();
        let attachment_source = temp.path().join("result.csv");
        std::fs::write(&attachment_source, "id,value\n1,100\n").unwrap();
        sql_scripts::add_run_artifact(&root, &run.id, &attachment_source).unwrap();

        let output = temp.path().join("all-history.sql");
        let summary = export_bundle(&root, &output).unwrap();
        let content = std::fs::read_to_string(output).unwrap();

        assert!(summary.contains("1 个 SQL 脚本"));
        assert!(summary.contains("2 个版本"));
        assert!(summary.contains("1 条外部运行记录"));
        assert!(summary.contains("1 个附件索引"));
        assert!(content.contains(&first_version));
        assert!(content.contains(&second_version));
        assert!(content.contains("SELECT 1;"));
        assert!(content.contains("SELECT 2;"));
        assert!(content.contains(&run.id));
        assert!(content.contains("补充口径说明"));
        assert!(content.contains("result.csv"));
        assert!(content.contains("SHA-256"));
        assert!(content.contains("SQL Developer"));
    }

    #[test]
    fn exported_comment_metadata_cannot_break_out_of_sql_comments() {
        assert_eq!(comment_line("标题\nDROP TABLE projects;"), "标题 DROP TABLE projects;");
        assert_eq!(comment_line("注释 */ SELECT 1;"), "注释 * / SELECT 1;");
    }

    #[test]
    fn refuses_to_export_into_the_active_project_tree() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "项目内导出保护").unwrap();
        sql_scripts::save_script(&root,None,"测试脚本",None,None,"","[]","SELECT 1;",None).unwrap();
        let target = root.join("导出.sql");
        let error = export_bundle(&root, &target).unwrap_err();
        assert!(error.contains("项目目录之外"));
        assert!(!target.exists());
    }

    #[test]
    fn refuses_to_overwrite_an_existing_export_file() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "覆盖保护").unwrap();
        sql_scripts::save_script(&root,None,"测试脚本",None,None,"","[]","SELECT 1;",None).unwrap();
        let target = temp.path().join("existing.sql");
        std::fs::write(&target, "用户原有内容").unwrap();
        let error = export_bundle(&root, &target).unwrap_err();
        assert!(error.contains("已存在"));
        assert_eq!(std::fs::read_to_string(target).unwrap(), "用户原有内容");
    }

    #[test]
    fn rejects_non_sql_extension_before_creating_any_file() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "扩展名校验").unwrap();
        sql_scripts::save_script(&root,None,"测试脚本",None,None,"","[]","SELECT 1;",None).unwrap();
        let target = temp.path().join("export.txt");
        assert!(export_bundle(&root, &target).unwrap_err().contains(".sql"));
        assert!(!target.exists());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinked_project_metadata_and_database() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "SQL 导出链接防护").unwrap();
        sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();

        let metadata = root.join(".audit");
        let moved_metadata = root.join(".audit-real");
        std::fs::rename(&metadata, &moved_metadata).unwrap();
        symlink(&moved_metadata, &metadata).unwrap();
        let error = export_bundle(&root, &temp.path().join("metadata-link.sql")).unwrap_err();
        assert!(error.contains("元数据目录"));

        std::fs::remove_file(&metadata).unwrap();
        std::fs::rename(&moved_metadata, &metadata).unwrap();
        let database = metadata.join("project.db");
        let moved_database = metadata.join("project-real.db");
        std::fs::rename(&database, &moved_database).unwrap();
        symlink(&moved_database, &database).unwrap();
        let error = export_bundle(&root, &temp.path().join("database-link.sql")).unwrap_err();
        assert!(error.contains("项目数据库"));
    }

}
