use rusqlite::Connection;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::FileOptions;

fn open_db(root: &Path) -> Result<Connection, String> {
    let metadata_dir = root.join(".audit");
    let metadata = fs::symlink_metadata(&metadata_dir)
        .map_err(|_| "该目录不是有效的审计项目".to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("拒绝通过符号链接或特殊文件访问项目元数据目录".into());
    }

    let path = metadata_dir.join("project.db");
    let database_metadata = fs::symlink_metadata(&path)
        .map_err(|_| "该目录不是有效的审计项目".to_string())?;
    if database_metadata.file_type().is_symlink() || !database_metadata.is_file() {
        return Err("拒绝通过符号链接或特殊文件访问项目数据库".into());
    }

    let db = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ).map_err(|e| format!("无法只读打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("无法启用数据库约束：{e}"))?;
    Ok(db)
}

fn safe_component(value: &str) -> Result<&str, String> {
    if value.is_empty() || value == "." || value == ".."
        || !value.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err("SQL 归档包含无效的对象标识".into());
    }
    Ok(value)
}

fn safe_filename(value: &str) -> Result<&str, String> {
    if value.is_empty() || matches!(value, "." | "..")
        || value.contains('/') || value.contains('\\') || value.contains(':')
    {
        return Err("SQL 结果附件文件名包含不安全字符".into());
    }
    Ok(value)
}

fn safe_relative(value: &str) -> Result<PathBuf, String> {
    let path = Path::new(value);
    if value.contains('\\') || value.contains(':') || path.as_os_str().is_empty() || path.is_absolute()
        || path.components().any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(format!("SQL 结果附件路径不安全：{value}"));
    }
    Ok(path.to_path_buf())
}

fn resolve_project_file(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let canonical_root = root.canonicalize()
        .map_err(|e| format!("无法解析审计项目目录：{e}"))?;
    let components: Vec<_> = relative.components().collect();
    if components.is_empty() {
        return Err("SQL 结果附件路径不能为空".into());
    }
    let mut current = canonical_root.clone();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(part) = component else {
            return Err("SQL 结果附件路径包含不安全的目录项".into());
        };
        current.push(part);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|e| format!("无法读取 SQL 结果附件路径 {}：{e}", current.display()))?;
        if metadata.file_type().is_symlink() {
            return Err(format!("SQL 结果附件路径包含符号链接：{}", current.display()));
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err("SQL 结果附件路径的中间项不是目录".into());
        }
        if index + 1 == components.len() && !metadata.is_file() {
            return Err("SQL 结果附件必须是普通文件".into());
        }
    }
    let canonical = current.canonicalize()
        .map_err(|e| format!("无法解析 SQL 结果附件路径：{e}"))?;
    if !canonical.starts_with(&canonical_root) {
        return Err("SQL 结果附件路径超出项目目录".into());
    }
    Ok(canonical)
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn output_target(project: &Path, output: &Path) -> Result<PathBuf, String> {
    if !project.is_absolute() || !output.is_absolute() {
        return Err("项目路径和归档路径必须是绝对路径".into());
    }
    if output.extension().and_then(|v| v.to_str()).map(|v| !v.eq_ignore_ascii_case("zip")).unwrap_or(true) {
        return Err("SQL 完整归档必须使用 .zip 扩展名".into());
    }
    let root = project.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let parent = output.parent().ok_or("归档文件缺少目标文件夹")?
        .canonicalize().map_err(|e| format!("无法访问归档目标文件夹：{e}"))?;
    if parent.starts_with(&root) {
        return Err("SQL 归档必须保存到项目目录之外".into());
    }
    let name = output.file_name().ok_or("归档文件名称无效")?;
    let target = parent.join(name);
    match fs::symlink_metadata(&target) {
        Ok(meta) if meta.file_type().is_symlink() => return Err("拒绝覆盖符号链接归档目标".into()),
        Ok(_) => return Err("归档目标已存在，请选择其他文件名".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("检查归档目标失败：{e}")),
    }
    Ok(target)
}

pub fn export_archive(project_path: &Path, output_path: &Path) -> Result<String, String> {
    if !project_path.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project_path.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let target = output_target(&root, output_path)?;
    let db = open_db(&root)?;

    let scripts = {
        let mut stmt = db.prepare(
            "SELECT id,title,category,dialect,purpose,tags_json FROM sql_scripts ORDER BY title COLLATE NOCASE"
        ).map_err(|e| format!("读取 SQL 脚本目录失败：{e}"))?;
        let rows = stmt.query_map([], |r| Ok(json!({
            "id": r.get::<_,String>(0)?, "title": r.get::<_,String>(1)?,
            "category": r.get::<_,Option<String>>(2)?, "dialect": r.get::<_,Option<String>>(3)?,
            "purpose": r.get::<_,String>(4)?, "tags_json": r.get::<_,String>(5)?
        }))).map_err(|e| format!("查询 SQL 脚本目录失败：{e}"))?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取 SQL 脚本目录失败：{e}"))?
    };
    if scripts.is_empty() {
        return Err("当前项目没有可归档的 SQL 脚本".into());
    }

    let versions = {
        let mut stmt = db.prepare(
            "SELECT id,script_id,version_number,content,sha256,change_note,created_at
             FROM sql_script_versions ORDER BY script_id,version_number"
        ).map_err(|e| format!("读取 SQL 历史版本失败：{e}"))?;
        let rows = stmt.query_map([], |r| Ok((
            r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,i64>(2)?,
            r.get::<_,String>(3)?, r.get::<_,String>(4)?, r.get::<_,Option<String>>(5)?,
            r.get::<_,String>(6)?
        ))).map_err(|e| format!("查询 SQL 历史版本失败：{e}"))?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取 SQL 历史版本失败：{e}"))?
    };
    let runs = {
        let mut stmt = db.prepare(
            "SELECT id,script_id,script_version_id,executed_at,platform,context,outcome,elapsed_ms,row_count,summary,created_at
             FROM sql_run_records ORDER BY created_at,id"
        ).map_err(|e| format!("读取外部运行记录失败：{e}"))?;
        let rows = stmt.query_map([], |r| Ok(json!({
            "id":r.get::<_,String>(0)?, "script_id":r.get::<_,String>(1)?,
            "script_version_id":r.get::<_,String>(2)?, "executed_at":r.get::<_,Option<String>>(3)?,
            "platform":r.get::<_,Option<String>>(4)?, "context":r.get::<_,String>(5)?,
            "outcome":r.get::<_,Option<String>>(6)?, "elapsed_ms":r.get::<_,Option<i64>>(7)?,
            "row_count":r.get::<_,Option<i64>>(8)?, "summary":r.get::<_,String>(9)?,
            "created_at":r.get::<_,String>(10)?
        }))).map_err(|e| format!("查询外部运行记录失败：{e}"))?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取外部运行记录失败：{e}"))?
    };
    let amendments = {
        let mut stmt = db.prepare(
            "SELECT id,run_id,amendment,reason,created_at FROM sql_run_amendments ORDER BY created_at,id"
        ).map_err(|e| format!("读取运行记录更正历史失败：{e}"))?;
        let rows = stmt.query_map([], |r| Ok(json!({
            "id":r.get::<_,String>(0)?, "run_id":r.get::<_,String>(1)?,
            "amendment":r.get::<_,String>(2)?, "reason":r.get::<_,String>(3)?,
            "created_at":r.get::<_,String>(4)?
        }))).map_err(|e| format!("查询运行记录更正历史失败：{e}"))?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取运行记录更正历史失败：{e}"))?
    };
    let artifacts = {
        let mut stmt = db.prepare(
            "SELECT id,run_id,file_name,relative_path,media_type,size_bytes,sha256,imported_at
             FROM sql_run_artifacts ORDER BY run_id,imported_at,id"
        ).map_err(|e| format!("读取 SQL 结果附件目录失败：{e}"))?;
        let rows = stmt.query_map([], |r| Ok((
            r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?,
            r.get::<_,String>(3)?, r.get::<_,Option<String>>(4)?, r.get::<_,i64>(5)?,
            r.get::<_,String>(6)?, r.get::<_,String>(7)?
        ))).map_err(|e| format!("查询 SQL 结果附件目录失败：{e}"))?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取 SQL 结果附件目录失败：{e}"))?
    };

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let file_name = target.file_name().and_then(|v| v.to_str()).ok_or("归档文件名称无效")?;
    let temporary = target.with_file_name(format!(".{file_name}.{nonce:x}.tmp"));
    let file = OpenOptions::new().write(true).create_new(true).open(&temporary)
        .map_err(|e| format!("无法创建 SQL 归档临时文件：{e}"))?;
    let mut archive = zip::ZipWriter::new(file);
    let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let result = (|| {
        let manifest = json!({
            "format_version": 1,
            "description": "SQL 文本、版本历史和外部运行记录归档；本应用不执行 SQL。",
            "scripts": scripts, "runs": runs, "amendments": amendments,
            "versions": versions.iter().map(|v| json!({
                "id":v.0,"script_id":v.1,"version_number":v.2,
                "sha256":v.4,"change_note":v.5,"created_at":v.6
            })).collect::<Vec<_>>(),
            "artifacts": artifacts.iter().map(|a| json!({
                "id":a.0,"run_id":a.1,"file_name":a.2,"relative_path":a.3,
                "media_type":a.4,"size_bytes":a.5,"sha256":a.6,"imported_at":a.7
            })).collect::<Vec<_>>()
        });
        archive.start_file("manifest.json", options).map_err(|e| format!("创建 SQL 归档清单失败：{e}"))?;
        archive.write_all(&serde_json::to_vec_pretty(&manifest).map_err(|e| format!("生成 SQL 归档清单失败：{e}"))?)
            .map_err(|e| format!("写入 SQL 归档清单失败：{e}"))?;

        for (_version_id, script_id, number, content, expected_hash, _note, _created) in &versions {
            safe_component(script_id)?;
            if digest(content.as_bytes()) != *expected_hash {
                return Err(format!("SQL 脚本版本内容与 SHA-256 不一致：{script_id} V{number}"));
            }
            archive.start_file(format!("scripts/{script_id}/versions/{number}.sql"), options)
                .map_err(|e| format!("创建 SQL 版本文件失败：{e}"))?;
            archive.write_all(content.as_bytes()).map_err(|e| format!("写入 SQL 版本文件失败：{e}"))?;
        }
        for artifact in &artifacts {
            safe_component(&artifact.1)?;
            let relative = safe_relative(&artifact.3)?;
            let canonical = resolve_project_file(&root, &relative)?;
            let bytes = fs::read(&canonical).map_err(|e| format!("读取 SQL 结果附件失败：{e}"))?;
            if bytes.len() as i64 != artifact.5 || digest(&bytes) != artifact.6 {
                return Err(format!("SQL 结果附件完整性校验失败：{}", artifact.3));
            }
            let file = Path::new(&artifact.2).file_name().and_then(|v| v.to_str()).ok_or("结果附件文件名无效")?;
            safe_filename(file)?;
            safe_component(&artifact.0)?;
            archive.start_file(format!("attachments/{}/{}_{file}", artifact.1, artifact.0), options)
                .map_err(|e| format!("创建 SQL 结果附件归档项失败：{e}"))?;
            archive.write_all(&bytes).map_err(|e| format!("写入 SQL 结果附件失败：{e}"))?;
        }
        let completed = archive.finish().map_err(|e| format!("完成 SQL ZIP 归档失败：{e}"))?;
        completed.sync_all().map_err(|e| format!("刷新 SQL ZIP 归档失败：{e}"))?;
        drop(completed);
        // Publish atomically without replacing a destination created concurrently.
        fs::hard_link(&temporary, &target)
            .map_err(|e| format!("提交 SQL ZIP 归档失败（目标可能已存在）：{e}"))?;
        fs::remove_file(&temporary)
            .map_err(|e| format!("SQL ZIP 归档已提交，但清理临时文件失败：{e}"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    Ok(format!("已归档 {} 个脚本、{} 个历史版本、{} 条外部运行记录和 {} 个结果附件",
        scripts.len(), versions.len(), runs.len(), artifacts.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{project_store, sql_scripts};
    use std::io::Read;

    macro_rules! rejection_cases {
        ($helper:ident; $($name:ident => $value:expr),+ $(,)?) => {
            $(
                #[test]
                fn $name() {
                    assert!($helper($value).is_err(), "expected rejection for {:?}", $value);
                }
            )+
        };
    }

    // Object identifiers are deliberately ASCII-only and path-independent.
    rejection_cases!(safe_component;
        rejects_empty_object_id => "",
        rejects_dot_object_id => ".",
        rejects_parent_object_id => "..",
        rejects_slash_in_object_id => "script/version",
        rejects_backslash_in_object_id => r"script\version",
        rejects_colon_in_object_id => "script:version",
        rejects_space_in_object_id => "script version",
        rejects_dot_extension_in_object_id => "script.sql",
        rejects_chinese_object_id => "脚本",
        rejects_newline_in_object_id => "script\nversion",
        rejects_tab_in_object_id => "script\tversion",
        rejects_percent_in_object_id => "script%version",
        rejects_question_mark_in_object_id => "script?version",
        rejects_at_sign_in_object_id => "script@version",
        rejects_hash_in_object_id => "script#version",
        rejects_dollar_in_object_id => "script$version",
        rejects_plus_in_object_id => "script+version",
        rejects_emoji_in_object_id => "script📄",
        rejects_nul_in_object_id => "script\0version",
        rejects_semicolon_in_object_id => "script;version",
    );

    // Attachment names must remain a single safe ZIP path component.
    rejection_cases!(safe_filename;
        rejects_empty_attachment_name => "",
        rejects_dot_attachment_name => ".",
        rejects_parent_attachment_name => "..",
        rejects_slash_in_attachment_name => "folder/result.csv",
        rejects_backslash_in_attachment_name => r"folder\result.csv",
        rejects_colon_in_attachment_name => "result:stream.csv",
        rejects_absolute_attachment_name => "/tmp/result.csv",
        rejects_nested_attachment_name => "a/b/c.csv",
        rejects_windows_drive_attachment_name => r"C:\temp\result.csv",
        rejects_unc_attachment_name => r"\\server\share\result.csv",
        rejects_relative_windows_attachment_name => r"..\outside.csv",
        rejects_unix_parent_attachment_name => "../outside.csv",
        rejects_mixed_separator_attachment_name => r"folder\sub/result.csv",
        rejects_drive_relative_attachment_name => "C:result.csv",
        rejects_uri_like_attachment_name => "file://result.csv",
    );

    // Relative artifact paths may contain normal components only.
    rejection_cases!(safe_relative;
        rejects_empty_artifact_path => "",
        rejects_root_artifact_path => "/",
        rejects_absolute_unix_artifact_path => "/etc/passwd",
        rejects_parent_artifact_path => "..",
        rejects_parent_prefix_artifact_path => "../escape.csv",
        rejects_nested_parent_artifact_path => "a/../escape.csv",
        rejects_double_parent_artifact_path => "a/../../escape.csv",
        rejects_windows_drive_artifact_path => "C:/escape.csv",
        rejects_windows_drive_relative_artifact_path => "C:escape.csv",
        rejects_windows_backslash_artifact_path => r"a\b\escape.csv",
        rejects_windows_rooted_artifact_path => r"\Windows\system.ini",
        rejects_unc_artifact_path => r"\\server\share\file.csv",
        rejects_colon_in_artifact_path => "a:stream/file.csv",
        rejects_parent_suffix_artifact_path => "a/..",
        rejects_parent_middle_artifact_path => "a/../b/c.csv",
    );

    #[test]
    fn accepts_simple_ascii_object_id() {
        assert_eq!(safe_component("script-01_v2").unwrap(), "script-01_v2");
    }

    #[test]
    fn accepts_ascii_object_id_with_digits() {
        assert_eq!(safe_component("A123").unwrap(), "A123");
    }

    #[test]
    fn accepts_single_component_attachment_filename() {
        assert_eq!(safe_filename("result-2026_12.csv").unwrap(), "result-2026_12.csv");
    }

    #[test]
    fn accepts_unicode_attachment_filename_without_path_separators() {
        assert_eq!(safe_filename("核查结果📄.csv").unwrap(), "核查结果📄.csv");
    }

    #[test]
    fn accepts_nested_normal_artifact_path() {
        assert_eq!(safe_relative("attachments/run-01/result.csv").unwrap(), PathBuf::from("attachments/run-01/result.csv"));
    }

    #[test]
    fn archive_preserves_script_versions_external_runs_amendments_and_artifacts() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "SQL 完整归档测试").unwrap();
        let first = sql_scripts::save_script(&root, None, "余额核对", None, Some("Oracle"), "初版", "[]", "SELECT 1;", None).unwrap();
        let second = sql_scripts::save_script(&root, Some(&first.id), "余额核对", None, Some("Oracle"), "增加条件", "[]", "SELECT 2;", Some("第二版")).unwrap();
        let run = sql_scripts::record_external_run(
            &root, &second.id, second.current_version_id.as_deref().unwrap(),
            Some("2026-12-17T08:00:00Z"), Some("外部客户端"), "人工登记",
            Some("success"), Some(25), Some(1), "返回一条记录",
        ).unwrap();
        sql_scripts::amend_run(&root, &run.id, "补充核对口径", "复核后补录").unwrap();
        let source = temp.path().join("result.csv");
        fs::write(&source, "id\n1\n").unwrap();
        let artifact = sql_scripts::add_run_artifact(&root, &run.id, &source).unwrap();

        let output = temp.path().join("sql-archive.zip");
        export_archive(&root, &output).unwrap();
        let file = fs::File::open(output).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        assert!(zip.by_name("manifest.json").is_ok());
        assert!(zip.by_name(format!("scripts/{}/versions/1.sql", first.id).as_str()).is_ok());
        assert!(zip.by_name(format!("scripts/{}/versions/2.sql", first.id).as_str()).is_ok());
        let attachment_name = format!("attachments/{}/{}_result.csv", run.id, artifact.id);
        let mut contents = String::new();
        {
            let mut attachment = zip.by_name(&attachment_name).unwrap();
            attachment.read_to_string(&mut contents).unwrap();
        }
        assert_eq!(contents, "id\n1\n");
        let mut manifest = String::new();
        zip.by_name("manifest.json").unwrap().read_to_string(&mut manifest).unwrap();
        assert!(manifest.contains("补充核对口径"));
        assert!(manifest.contains("script_version_id"));
        assert!(manifest.contains("change_note"));
        assert!(manifest.contains("sha256"));
        assert!(manifest.contains("format_version"));
    }

    #[test]
    fn refuses_to_write_archive_inside_project_or_over_an_existing_file() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "归档路径保护").unwrap();
        sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();
        assert!(export_archive(&root, &root.join("inside.zip")).unwrap_err().contains("项目目录之外"));
        let existing = temp.path().join("existing.zip");
        fs::write(&existing, "keep").unwrap();
        assert!(export_archive(&root, &existing).unwrap_err().contains("已存在"));
        assert_eq!(fs::read_to_string(existing).unwrap(), "keep");
    }

    #[cfg(unix)]
    #[test]
    fn rejects_result_attachment_when_any_parent_component_is_a_symlink() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "SQL 附件父路径符号链接保护").unwrap();
        let script = sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();
        let run = sql_scripts::record_external_run(
            &root, &script.id, script.current_version_id.as_deref().unwrap(),
            None, None, "", None, None, None, ""
        ).unwrap();
        let source = temp.path().join("result.csv");
        fs::write(&source, "id\n1\n").unwrap();
        let artifact = sql_scripts::add_run_artifact(&root, &run.id, &source).unwrap();

        let relative = Path::new(&artifact.relative_path);
        let parent = root.join(relative.parent().unwrap());
        let outside = temp.path().join("outside-attachments");
        fs::create_dir_all(&outside).unwrap();
        let real_parent = parent.with_file_name("SQL运行结果-real");
        fs::rename(&parent, &real_parent).unwrap();
        symlink(&outside, &parent).unwrap();

        let output = temp.path().join("symlink-parent.zip");
        let error = export_archive(&root, &output).unwrap_err();
        assert!(error.contains("符号链接"));
        assert!(!output.exists());
    }

    #[test]
    fn rejects_a_tampered_result_attachment_and_leaves_no_archive() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "附件完整性保护").unwrap();
        let script = sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();
        let run = sql_scripts::record_external_run(&root, &script.id, script.current_version_id.as_deref().unwrap(),
            None, None, "", None, None, None, "").unwrap();
        let source = temp.path().join("result.csv");
        fs::write(&source, "original").unwrap();
        let artifact = sql_scripts::add_run_artifact(&root, &run.id, &source).unwrap();
        fs::write(root.join(&artifact.relative_path), "tampered").unwrap();
        let output = temp.path().join("tampered.zip");
        assert!(export_archive(&root, &output).unwrap_err().contains("完整性校验失败"));
        assert!(!output.exists());
    } 
    #[test]
    fn rejects_windows_separators_and_drive_prefixes_in_attachment_paths() {
        assert!(safe_relative(r"attachments\\..\\escape.csv").is_err());
        assert!(safe_relative("C:/outside.csv").is_err());
        assert!(safe_relative("attachments/run/result.csv").is_ok());
    }

    #[test]
    fn archives_same_named_result_files_without_zip_entry_collisions() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "重复附件名归档").unwrap();
        let script = sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();
        let run = sql_scripts::record_external_run(&root, &script.id, script.current_version_id.as_deref().unwrap(),
            None, None, "", None, None, None, "").unwrap();
        let first_dir = temp.path().join("first");
        let second_dir = temp.path().join("second");
        fs::create_dir_all(&first_dir).unwrap();
        fs::create_dir_all(&second_dir).unwrap();
        let first = first_dir.join("result.csv");
        let second = second_dir.join("result.csv");
        fs::write(&first, "first").unwrap();
        fs::write(&second, "second").unwrap();
        let first_artifact = sql_scripts::add_run_artifact(&root, &run.id, &first).unwrap();
        let second_artifact = sql_scripts::add_run_artifact(&root, &run.id, &second).unwrap();

        let output = temp.path().join("same-names.zip");
        export_archive(&root, &output).unwrap();
        let mut zip = zip::ZipArchive::new(fs::File::open(output).unwrap()).unwrap();
        let first_name = format!("attachments/{}/{}_result.csv", run.id, first_artifact.id);
        let second_name = format!("attachments/{}/{}_result.csv", run.id, second_artifact.id);
        assert_eq!(zip.by_name(&first_name).unwrap().size(), 5);
        assert_eq!(zip.by_name(&second_name).unwrap().size(), 6);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_to_overwrite_a_symlinked_archive_target() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "归档符号链接目标保护").unwrap();
        sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();
        let original = temp.path().join("original.txt");
        fs::write(&original, "keep this file").unwrap();
        let target = temp.path().join("linked.zip");
        symlink(&original, &target).unwrap();

        let error = export_archive(&root, &target).unwrap_err();
        assert!(error.contains("符号链接"));
        assert_eq!(fs::read_to_string(original).unwrap(), "keep this file");
    }

    #[test]
    fn refuses_to_archive_a_sql_version_whose_content_hash_was_changed() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "SQL 版本哈希保护").unwrap();
        let script = sql_scripts::save_script(
            &root, None, "哈希校验脚本", None, None, "", "[]", "SELECT 1;", None,
        ).unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute(
            "UPDATE sql_script_versions SET content='SELECT 2;' WHERE id=?1",
            [&script.current_version_id.unwrap()],
        ).unwrap();

        let output = temp.path().join("tampered-version.zip");
        let error = export_archive(&root, &output).unwrap_err();
        assert!(error.contains("SHA-256 不一致"));
        assert!(!output.exists());
    }


    #[cfg(unix)]
    #[test]
    fn refuses_to_read_project_database_through_a_symlink() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "SQL 数据库符号链接保护").unwrap();
        sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();

        let database = root.join(".audit/project.db");
        let real_database = root.join(".audit/project.db-real");
        fs::rename(&database, &real_database).unwrap();
        symlink(&real_database, &database).unwrap();

        let output = temp.path().join("database-symlink.zip");
        let error = export_archive(&root, &output).unwrap_err();
        assert!(error.contains("符号链接"));
        assert!(!output.exists());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_to_read_project_database_through_a_symlinked_metadata_directory() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "SQL 元数据目录符号链接保护").unwrap();
        sql_scripts::save_script(&root, None, "脚本", None, None, "", "[]", "SELECT 1;", None).unwrap();

        let metadata = root.join(".audit");
        let real_metadata = root.join(".audit-real");
        fs::rename(&metadata, &real_metadata).unwrap();
        symlink(&real_metadata, &metadata).unwrap();

        let output = temp.path().join("metadata-symlink.zip");
        let error = export_archive(&root, &output).unwrap_err();
        assert!(error.contains("符号链接"));
        assert!(!output.exists());
    }

}
