use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use crate::project_insights;

fn open_db(project: &Path) -> Result<(PathBuf, Connection), String> {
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
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(|e| format!("无法启用数据库约束：{e}"))?;
    Ok((root, db))
}

fn validate_output(root: &Path, output: &Path, extension: &str) -> Result<(), String> {
    if !output.is_absolute() { return Err("导出路径必须是绝对路径".into()); }
    if output.extension().and_then(|v| v.to_str()).map(|v| v.eq_ignore_ascii_case(extension)) != Some(true) {
        return Err(format!("导出文件必须使用 .{extension} 扩展名"));
    }
    let parent = output.parent().ok_or("导出文件路径无效")?;
    let canonical_parent = parent.canonicalize().map_err(|e| format!("导出目录不存在：{e}"))?;
    let candidate = canonical_parent.join(output.file_name().ok_or("导出文件名无效")?);
    let audit_dir = root.join(".audit").canonicalize().map_err(|e| format!("项目元数据目录不存在：{e}"))?;
    if candidate.starts_with(&audit_dir) { return Err("不能将导出文件写入项目内部元数据目录".into()); }
    if std::fs::symlink_metadata(&candidate).map(|m|m.file_type().is_symlink()).unwrap_or(false) {
        return Err("导出目标不能是符号链接".into());
    }
    if candidate.exists() {
        let resolved = candidate.canonicalize().map_err(|e| format!("校验导出目标失败：{e}"))?;
        if resolved.starts_with(&audit_dir) || resolved == root.join(".audit").join("project.db") {
            return Err("不能通过符号链接覆盖项目内部元数据".into());
        }
    }
    if candidate == root.join(".audit").join("project.db") { return Err("不能覆盖项目数据库".into()); }
    Ok(())
}

fn write_export(output: &Path, content: &str) -> Result<(), String> {
    std::fs::write(output, content.as_bytes()).map_err(|e| format!("写入导出文件失败：{e}"))
}

fn markdown_inline(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\x60' => escaped.push_str("\\\x60"),
            '*' => escaped.push_str("\\*"),
            '_' => escaped.push_str("\\_"),
            '{' => escaped.push_str("\\{"),
            '}' => escaped.push_str("\\}"),
            '[' => escaped.push_str("\\["),
            ']' => escaped.push_str("\\]"),
            '(' => escaped.push_str("\\("),
            ')' => escaped.push_str("\\)"),
            '#' => escaped.push_str("\\#"),
            '+' => escaped.push_str("\\+"),
            '-' => escaped.push_str("\\-"),
            '.' => escaped.push_str("\\."),
            '!' => escaped.push_str("\\!"),
            '|' => escaped.push_str("\\|"),
            '<' => escaped.push_str("\\<"),
            '>' => escaped.push_str("\\>"),
            '\r' | '\n' => escaped.push(' '),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn csv_cell(value: &str) -> String {
    let formula_like = value.trim_start().chars().next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@'));
    let safe = if formula_like { format!("'{}", value) } else { value.to_string() };
    if safe.contains(',') || safe.contains('"') || safe.contains('\n') || safe.contains('\r') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else { safe }
}

pub fn export_summary(project: &Path, output: &Path) -> Result<String, String> {
    let (root, db) = open_db(project)?;
    validate_output(&root, output, "md")?;
    let project_name: String = db.query_row("SELECT name FROM projects ORDER BY created_at LIMIT 1", [], |r| r.get(0))
        .map_err(|e| format!("读取项目名称失败：{e}"))?;
    let stats = project_insights::stats(project)?;
    let integrity = project_insights::integrity(project)?;
    let recent = project_insights::recent_activity(project, 20)?;
    let mut status_stmt = db.prepare("SELECT status,COUNT(*) FROM anomalies GROUP BY status ORDER BY status")
        .map_err(|e| format!("准备疑点状态统计失败：{e}"))?;
    let status_rows = status_stmt.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)))
        .map_err(|e| format!("查询疑点状态统计失败：{e}"))?;
    let statuses = status_rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取疑点状态统计失败：{e}"))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let mut report = String::new();
    report.push_str(&format!("# 审计项目汇总报告\n\n- 项目名称：{}\n- 生成时间（Unix 时间戳）：{}\n\n", markdown_inline(&project_name), now));
    report.push_str("## 项目业务统计\n\n| 指标 | 数量 |\n|---|---:|\n");
    report.push_str(&format!("| 调阅资料 | {} |\n| 检查日志 | {} |\n| 待核实疑点 | {} |\n| 整改中疑点 | {} |\n| 已解决/关闭疑点 | {} |\n| SQL 脚本 | {} |\n| SQL 外部运行记录 | {} |\n| 项目成果 | {} |\n| 审计任务总数 | {} |\n| 进行中任务 | {} |\n| 受阻任务 | {} |\n| 已完成任务 | {} |\n| 已逾期任务 | {} |\n| 7日内到期任务 | {} |\n| 未分配负责人任务 | {} |\n| 尚未关联证据任务 | {} |",
        stats.asset_count,stats.daily_log_count,stats.open_anomaly_count,stats.in_progress_anomaly_count,stats.resolved_anomaly_count,stats.sql_script_count,stats.sql_run_count,stats.deliverable_count,stats.audit_task_count,stats.active_task_count,stats.blocked_task_count,stats.completed_task_count,stats.overdue_task_count,stats.due_soon_task_count,stats.unassigned_task_count,stats.tasks_without_evidence_count));
    report.push_str("\n## 疑点状态分布\n\n| 状态代码 | 数量 |\n|---|---:|\n");
    for (status,count) in statuses { report.push_str(&format!("| {} | {} |\n", markdown_inline(&status), count)); }
    report.push_str(&format!("\n## 项目完整性检查\n\n- SQLite 检查：{}\n- 缺失资料文件：{}\n- 缺失成果文件：{}\n- 缺失资料历史快照：{}\n- 缺失成果历史快照：{}\n- 缺失 SQL 运行结果附件：{}\n- 资料 SHA-256 不匹配：{}\n- 成果 SHA-256 不匹配：{}\n- 资料历史快照 SHA-256 不匹配：{}\n- 成果历史快照 SHA-256 不匹配：{}\n- SQL 脚本版本哈希不匹配：{}\n- SQL 运行结果附件哈希不匹配：{}\n- SQLite 外键违规：{}\n- 悬空证据关联：{}\n",
        markdown_inline(&integrity.database_status),integrity.missing_asset_count,integrity.missing_deliverable_count,integrity.missing_asset_snapshot_count,integrity.missing_deliverable_snapshot_count,integrity.missing_sql_artifact_count,integrity.asset_hash_mismatch_count,integrity.deliverable_hash_mismatch_count,integrity.asset_snapshot_hash_mismatch_count,integrity.deliverable_snapshot_hash_mismatch_count,integrity.sql_script_hash_mismatch_count,integrity.sql_artifact_hash_mismatch_count,integrity.foreign_key_violation_count,integrity.orphan_link_count));
    if integrity.issues.is_empty() { report.push_str("- 检查结论：未发现当前检查范围内的异常。\n"); }
    else { report.push_str("\n检查发现：\n"); for issue in integrity.issues { report.push_str(&format!("- {}\n", markdown_inline(&issue))); } }
    report.push_str("\n## 最近项目活动\n\n| 类型 | 事项 | 更新时间 |\n|---|---|---|\n");
    for item in recent { report.push_str(&format!("| {} | {} | {} |\n", markdown_inline(&item.entity_label), markdown_inline(&item.title), markdown_inline(&item.updated_at))); }
    report.push_str("\n---\n本报告由审计项目管理器在本机生成；不包含 SQL 执行能力，也不会连接外部数据库。完整性检查为只读检查，不会自动修复或修改项目证据。\n");
    write_export(output, &report)?;
    Ok(format!("已导出项目汇总报告（{} 字节）", report.len()))
}

pub fn export_integrity_report(project: &Path, output: &Path) -> Result<String, String> {
    let (root, _db) = open_db(project)?;
    validate_output(&root, output, "md")?;
    let integrity = project_insights::integrity(project)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let passed = integrity.database_status == "ok" && integrity.issues.is_empty();
    let mut report = String::new();
    report.push_str("# 项目完整性检查报告\n\n");
    report.push_str(&format!("- 生成时间（Unix 时间戳）：{}\n- 检查时间标识：{}\n- 检查结论：{}\n\n",
        now, markdown_inline(&integrity.checked_at), if passed { "检查通过" } else { "发现需要关注的项目" }));
    report.push_str("## 检查指标\n\n| 指标 | 数量 |\n|---|---:|\n");
    report.push_str(&format!("| SQLite 数据库状态 | {} |\n| 缺失资料文件 | {} |\n| 缺失成果文件 | {} |\n| 缺失资料历史快照 | {} |\n| 缺失成果历史快照 | {} |\n| 缺失 SQL 运行结果附件 | {} |\n| 资料 SHA-256 不匹配 | {} |\n| 成果 SHA-256 不匹配 | {} |\n| 资料历史快照 SHA-256 不匹配 | {} |\n| 成果历史快照 SHA-256 不匹配 | {} |\n| SQL 脚本版本哈希不匹配 | {} |\n| SQL 运行结果附件哈希不匹配 | {} |\n| SQLite 外键违规 | {} |\n| 悬空证据关联 | {} |\n",
        markdown_inline(&integrity.database_status), integrity.missing_asset_count, integrity.missing_deliverable_count,
        integrity.missing_asset_snapshot_count, integrity.missing_deliverable_snapshot_count, integrity.missing_sql_artifact_count,
        integrity.asset_hash_mismatch_count, integrity.deliverable_hash_mismatch_count, integrity.asset_snapshot_hash_mismatch_count,
        integrity.deliverable_snapshot_hash_mismatch_count, integrity.sql_script_hash_mismatch_count,
        integrity.sql_artifact_hash_mismatch_count, integrity.foreign_key_violation_count, integrity.orphan_link_count));
    report.push_str("\n## 问题清单\n\n");
    if integrity.issues.is_empty() {
        report.push_str("未发现数据库、文件路径、资料/成果快照、SQL 附件、内容哈希、数据库外键或证据关联异常。\n");
    } else {
        for (index, issue) in integrity.issues.iter().enumerate() {
            report.push_str(&format!("{}. {}\n", index + 1, markdown_inline(issue)));
        }
    }
    report.push_str("\n---\n本报告由审计项目管理器在本机生成；完整性检查为只读检查，不会自动修复或修改项目证据。\n");
    write_export(output, &report)?;
    Ok(format!("已导出项目完整性检查报告（{} 字节）", report.len()))
}

pub fn export_evidence_register(project: &Path, output: &Path) -> Result<String, String> {
    crate::audit_tasks::ensure_schema(project)?;
    let _ = crate::deliverables::list(project)?;
    let (root, db) = open_db(project)?;
    validate_output(&root, output, "csv")?;
    let mut stmt = db.prepare(
        "SELECT * FROM (
          SELECT '项目资料' AS evidence_type,a.id,a.name,a.relative_path,COALESCE(a.sha256,''),a.size_bytes,
                 COALESCE(l.relation,'未关联'),
                 CASE
                   WHEN l.source_type='asset' THEN CASE l.target_type
                     WHEN 'daily_log' THEN '检查日志' WHEN 'anomaly' THEN '异常疑点'
                     WHEN 'sql_script' THEN 'SQL脚本' WHEN 'sql_run' THEN 'SQL运行记录'
                     WHEN 'deliverable' THEN '项目成果' WHEN 'audit_task' THEN '审计任务'
                     WHEN 'asset' THEN '项目资料' ELSE l.target_type END
                   ELSE CASE l.source_type
                     WHEN 'daily_log' THEN '检查日志' WHEN 'anomaly' THEN '异常疑点'
                     WHEN 'sql_script' THEN 'SQL脚本' WHEN 'sql_run' THEN 'SQL运行记录'
                     WHEN 'deliverable' THEN '项目成果' WHEN 'audit_task' THEN '审计任务'
                     WHEN 'asset' THEN '项目资料' ELSE l.source_type END
                 END,
                 CASE WHEN l.source_type='asset' THEN l.target_id ELSE l.source_id END,
                 COALESCE(CASE
                   WHEN l.source_type='asset' AND l.source_id=a.id AND l.target_type='asset' THEN (SELECT name FROM assets WHERE id=l.target_id)
                   WHEN l.target_type='asset' AND l.target_id=a.id AND l.source_type='asset' THEN (SELECT name FROM assets WHERE id=l.source_id)
                   WHEN l.source_type='daily_log' THEN (SELECT title FROM daily_logs WHERE id=l.source_id)
                   WHEN l.target_type='daily_log' THEN (SELECT title FROM daily_logs WHERE id=l.target_id)
                   WHEN l.source_type='anomaly' THEN (SELECT title FROM anomalies WHERE id=l.source_id)
                   WHEN l.target_type='anomaly' THEN (SELECT title FROM anomalies WHERE id=l.target_id)
                   WHEN l.source_type='sql_script' THEN (SELECT title FROM sql_scripts WHERE id=l.source_id)
                   WHEN l.target_type='sql_script' THEN (SELECT title FROM sql_scripts WHERE id=l.target_id)
                   WHEN l.source_type='sql_run' THEN (SELECT s.title || ' · ' || COALESCE(r.outcome,'未记录') FROM sql_run_records r JOIN sql_scripts s ON s.id=r.script_id WHERE r.id=l.source_id)
                   WHEN l.target_type='sql_run' THEN (SELECT s.title || ' · ' || COALESCE(r.outcome,'未记录') FROM sql_run_records r JOIN sql_scripts s ON s.id=r.script_id WHERE r.id=l.target_id)
                   WHEN l.source_type='deliverable' THEN (SELECT title FROM deliverables WHERE id=l.source_id)
                   WHEN l.target_type='deliverable' THEN (SELECT title FROM deliverables WHERE id=l.target_id)
                   WHEN l.source_type='audit_task' THEN (SELECT code || ' · ' || title FROM audit_tasks WHERE id=l.source_id)
                   WHEN l.target_type='audit_task' THEN (SELECT code || ' · ' || title FROM audit_tasks WHERE id=l.target_id)
                   ELSE ''
                 END,'')
          FROM assets a LEFT JOIN links l
            ON (l.source_type='asset' AND l.source_id=a.id)
            OR (l.target_type='asset' AND l.target_id=a.id)
          UNION ALL
          SELECT '项目资料',a.id,a.name,a.relative_path,COALESCE(a.sha256,''),a.size_bytes,
                 '任务证据','audit_task',t.id,t.code || ' · ' || t.title
          FROM audit_task_evidence e JOIN assets a ON a.id=e.asset_id JOIN audit_tasks t ON t.id=e.task_id
          UNION ALL
          SELECT 'SQL运行结果附件',ar.id,ar.file_name,ar.relative_path,ar.sha256,ar.size_bytes,
                 '运行结果附件','sql_run',r.id,s.title || ' / ' || r.summary
          FROM sql_run_artifacts ar
          JOIN sql_run_records r ON r.id=ar.run_id
          JOIN sql_scripts s ON s.id=r.script_id
          UNION ALL
          SELECT '项目成果',d.id,d.title,COALESCE(d.relative_path,''),COALESCE(v.sha256,''),COALESCE(v.size_bytes,0),
                 '成果归档','deliverable_version',COALESCE(v.id,''),d.title || ' / V' || COALESCE(v.version_number,0)
          FROM deliverables d
          LEFT JOIN deliverable_versions v ON v.deliverable_id=d.id
            AND v.version_number=(SELECT MAX(x.version_number) FROM deliverable_versions x WHERE x.deliverable_id=d.id)
        ) ORDER BY evidence_type,name"
    ).map_err(|e| format!("准备证据清单失败：{e}"))?;
    let rows = stmt.query_map([], |r| Ok(vec![
        r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,
        r.get::<_,String>(4)?,r.get::<_,i64>(5)?.to_string(),r.get::<_,String>(6)?,
        r.get::<_,Option<String>>(7)?.unwrap_or_default(),r.get::<_,Option<String>>(8)?.unwrap_or_default(),
        r.get::<_,String>(9)?,
    ])).map_err(|e| format!("查询证据清单失败：{e}"))?;
    let records = rows.collect::<Result<Vec<_>,_>>().map_err(|e| format!("读取证据清单失败：{e}"))?;
    let mut csv = String::from("\u{FEFF}证据类型,记录ID,名称,项目相对路径,SHA-256,文件大小字节,关联类型,关联记录类型,关联记录ID,关联记录标题\r\n");
    for record in &records {
        csv.push_str(&record.iter().map(|v|csv_cell(v)).collect::<Vec<_>>().join(","));
        csv.push_str("\r\n");
    }
    write_export(output, &csv)?;
    Ok(format!("已导出证据清单，共 {} 条证据记录（{} 字节）", records.len(), csv.len()))
}

pub fn export_audit_task_register(project: &Path, output: &Path) -> Result<String, String> {
    crate::audit_tasks::ensure_schema(project)?;
    let (root, db) = open_db(project)?;
    validate_output(&root, output, "csv")?;
    let mut stmt = db.prepare(
        "SELECT t.code,t.title,t.category,t.owner,t.priority,t.status,
                COALESCE(t.planned_start,''),COALESCE(t.planned_end,''),
                t.description,t.conclusion,
                CAST((SELECT COUNT(*) FROM audit_task_evidence e WHERE e.task_id=t.id) AS TEXT),
                t.created_at,t.updated_at
         FROM audit_tasks t
         ORDER BY CASE t.status WHEN 'blocked' THEN 0 WHEN 'in_progress' THEN 1 WHEN 'planned' THEN 2 ELSE 3 END,
                  t.planned_end IS NULL,t.planned_end,t.code COLLATE NOCASE"
    ).map_err(|e| format!("准备审计任务清单导出失败：{e}"))?;
    let rows = stmt.query_map([], |row| Ok(vec![
        row.get::<_,String>(0)?, row.get::<_,String>(1)?, row.get::<_,String>(2)?,
        row.get::<_,String>(3)?, row.get::<_,String>(4)?, row.get::<_,String>(5)?,
        row.get::<_,String>(6)?, row.get::<_,String>(7)?, row.get::<_,String>(8)?,
        row.get::<_,String>(9)?, row.get::<_,String>(10)?, row.get::<_,String>(11)?,
        row.get::<_,String>(12)?,
    ])).map_err(|e| format!("查询审计任务清单失败：{e}"))?;
    let records = rows.collect::<Result<Vec<_>,_>>()
        .map_err(|e| format!("读取审计任务清单失败：{e}"))?;
    let mut csv = String::from("\u{FEFF}任务编号,任务名称,任务类别,责任人,优先级,状态,计划开始日期,计划完成日期,工作内容,检查结论,关联证据数量,创建时间,更新时间\r\n");
    for record in &records {
        csv.push_str(&record.iter().map(|value| csv_cell(value)).collect::<Vec<_>>().join(","));
        csv.push_str("\r\n");
    }
    write_export(output, &csv)?;
    Ok(format!("已导出审计任务清单，共 {} 项任务（{} 字节）", records.len(), csv.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asset_import,daily_logs,deliverables,evidence_links,project_store,sql_scripts};
    use std::fs;

    #[test]
    fn exports_markdown_summary_with_integrity_and_activity() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"报告导出测试").unwrap();
        daily_logs::save_daily_log(&root,None,"2026-12-16","RWA核查","已完成核验").unwrap();
        let output=temp.path().join("summary.md");
        let message=export_summary(&root,&output).unwrap();
        let report=fs::read_to_string(output).unwrap();
        assert!(message.contains("已导出"));
        assert!(report.contains("报告导出测试"));
        assert!(report.contains("RWA核查"));
        assert!(report.contains("项目完整性检查"));
    }

    #[test]
    fn exports_evidence_register_with_unlinked_and_linked_assets() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"证据清单导出测试").unwrap();
        let file=temp.path().join("证据,一.csv");
        fs::write(&file,"value\n1").unwrap();
        let asset=asset_import::import_asset(&root,&file,"public",None).unwrap();
        let log=daily_logs::save_daily_log(&root,None,"2026-12-16","证据核查","").unwrap();
        daily_logs::link_asset_to_log(&root,&log.id,&asset.id).unwrap();
        let script=sql_scripts::save_script(&root,None,"余额核对",None,None,"","[]","SELECT 1;",None).unwrap();
        let run=sql_scripts::record_external_run(&root,&script.id,script.current_version_id.as_deref().unwrap(),None,None,"外部执行",Some("success"),None,None,"成功").unwrap();
        let result_file=temp.path().join("run-result.csv");fs::write(&result_file,"count\\n1").unwrap();
        sql_scripts::add_run_artifact(&root,&run.id,&result_file).unwrap();
        let deliverable_file=temp.path().join("final-report.docx");fs::write(&deliverable_file,b"final").unwrap();
        let deliverable=deliverables::save(&root,None,"正式报告","final","",&deliverable_file,None).unwrap();
        evidence_links::create_link(&root,"asset",&asset.id,"sql_run",&run.id,"evidence").unwrap();
        evidence_links::create_link(&root,"asset",&asset.id,"deliverable",&deliverable.id,"references").unwrap();
        let output=temp.path().join("evidence.csv");
        let message=export_evidence_register(&root,&output).unwrap();
        let csv=fs::read_to_string(output).unwrap();
        assert!(message.contains("5 条"));
        assert!(csv.contains("\"证据,一.csv\""));
        assert!(csv.contains("检查日志"));
        assert!(csv.contains("SQL运行结果附件"));
        assert!(csv.contains("项目成果"));
        assert!(csv.contains("余额核对"));
        assert!(csv.contains("正式报告"));
        assert!(csv.contains(&asset.sha256));
    }


    #[test]
    fn evidence_register_includes_task_asset_relationships() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("task-evidence-export");
        project_store::create_project(&root,"任务证据清单导出").unwrap();
        let source=temp.path().join("底稿.txt");fs::write(&source,"审计证据").unwrap();
        let asset=asset_import::import_asset(&root,&source,"specialized",None).unwrap();
        let task=crate::audit_tasks::save_task(&root,None,"AUD-EV-01","核对资产数据","数据质量","负责人","high",None,None,"","").unwrap();
        crate::audit_tasks::link_evidence(&root,&task.id,&asset.id).unwrap();
        let output=temp.path().join("register.csv");
        export_evidence_register(&root,&output).unwrap();
        let csv=fs::read_to_string(output).unwrap();
        assert!(csv.contains("任务证据"));
        assert!(csv.contains("AUD-EV-01"));
        assert!(csv.contains("核对资产数据"));
    }

    #[test]
    fn markdown_export_escapes_untrusted_inline_content() {
        assert_eq!(markdown_inline("a|b\nc"), "a\\|b c");
        assert!(markdown_inline("*bold*").contains("\\*bold\\*"));
        assert!(markdown_inline("\x60code\x60").contains("\\\x60code\\\x60"));
    }

    #[test]
    fn csv_export_neutralizes_spreadsheet_formulas() {
        assert_eq!(csv_cell("=HYPERLINK(\"https://example.invalid\")"), "\"'=HYPERLINK(\"\"https://example.invalid\"\")\"");
        assert_eq!(csv_cell("  +1+1"), "'  +1+1");
        assert_eq!(csv_cell("normal,value"), "\"normal,value\"");
    }

    #[test]
    fn exports_audit_task_register_and_neutralizes_formulas() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"审计任务清单导出测试").unwrap();
        let task=crate::audit_tasks::save_task(
            &root,None,"AUD-CSV-01","=HYPERLINK(\\\"https://example.invalid\\\")",
            "数据质量","@负责人","high",None,Some("2099-12-31"),
            "核对源系统与报表","已形成检查结论"
        ).unwrap();
        let evidence_source=temp.path().join("task-evidence.txt");
        fs::write(&evidence_source,"审计任务证据").unwrap();
        let asset=asset_import::import_asset(&root,&evidence_source,"specialized",None).unwrap();
        crate::audit_tasks::link_evidence(&root,&task.id,&asset.id).unwrap();
        let output=temp.path().join("audit-tasks.csv");
        let message=export_audit_task_register(&root,&output).unwrap();
        let csv=fs::read_to_string(output).unwrap();
        assert!(message.contains("1 项任务"));
        assert!(csv.contains("任务编号,任务名称,任务类别"));
        assert!(csv.contains("'=HYPERLINK"));
        assert!(csv.contains("'@负责人"));
        assert!(csv.contains("已形成检查结论"));
        assert!(csv.lines().nth(1).unwrap().contains(",1,"));
    }

    #[test]
    fn exports_integrity_report_markdown_for_clean_project() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"完整性报告测试").unwrap();
        let output=temp.path().join("integrity.md");
        let message=export_integrity_report(&root,&output).unwrap();
        let md=fs::read_to_string(output).unwrap();
        assert!(message.contains("完整性检查报告"));
        assert!(md.starts_with("# 项目完整性检查报告"));
        assert!(md.contains("检查结论：检查通过"));
        assert!(md.contains("| SQLite 数据库状态 | ok |"));
        assert!(md.contains("未发现数据库、文件路径"));
    }

    #[test]
    fn integrity_report_rejects_unsafe_destinations_and_extension() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"完整性报告路径测试").unwrap();
        assert!(export_integrity_report(&root,Path::new("relative.md")).is_err());
        assert!(export_integrity_report(&root,&root.join(".audit").join("integrity.md")).is_err());
        assert!(export_integrity_report(&root,&temp.path().join("integrity.txt")).is_err());
    }

    #[test]
    fn rejects_unsafe_export_destinations() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("project");
        project_store::create_project(&root,"导出路径安全测试").unwrap();
        assert!(export_summary(&root,Path::new("relative.md")).is_err());
        assert!(export_evidence_register(&root,&root.join(".audit").join("evidence.csv")).is_err());
        assert!(export_summary(&root,&temp.path().join("summary.csv")).is_err());
    }
}
