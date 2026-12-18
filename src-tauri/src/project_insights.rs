use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct ProjectStats {
    pub asset_count: i64,
    pub daily_log_count: i64,
    pub open_anomaly_count: i64,
    pub in_progress_anomaly_count: i64,
    pub resolved_anomaly_count: i64,
    pub sql_script_count: i64,
    pub sql_run_count: i64,
    pub deliverable_count: i64,
    pub audit_task_count: i64,
    pub active_task_count: i64,
    pub blocked_task_count: i64,
    pub completed_task_count: i64,
    pub overdue_task_count: i64,
    pub due_soon_task_count: i64,
    pub unassigned_task_count: i64,
    pub tasks_without_evidence_count: i64,
}

#[derive(Debug, Serialize)]
pub struct ProjectSearchResult {
    pub id: String,
    pub entity_type: String,
    pub entity_label: String,
    pub title: String,
    pub snippet: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct ActivityItem {
    pub id: String,
    pub entity_type: String,
    pub entity_label: String,
    pub title: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct IntegrityReport {
    pub database_status: String,
    pub missing_asset_count: i64,
    pub missing_deliverable_count: i64,
    pub missing_asset_snapshot_count: i64,
    pub missing_deliverable_snapshot_count: i64,
    pub missing_sql_artifact_count: i64,
    pub asset_hash_mismatch_count: i64,
    pub deliverable_hash_mismatch_count: i64,
    pub asset_snapshot_hash_mismatch_count: i64,
    pub deliverable_snapshot_hash_mismatch_count: i64,
    pub sql_script_hash_mismatch_count: i64,
    pub sql_artifact_hash_mismatch_count: i64,
    pub foreign_key_violation_count: i64,
    pub orphan_link_count: i64,
    pub checked_at: String,
    pub issues: Vec<String>,
}

fn open_db(project: &Path) -> Result<(PathBuf, Connection), String> {
    crate::audit_tasks::ensure_schema(project)?;
    if !project.is_absolute() { return Err("项目路径必须是绝对路径".into()); }
    let root = project.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let db_path = root.join(".audit").join("project.db");
    if !db_path.is_file() { return Err("该目录不是有效的审计项目".into()); }
    let db = Connection::open(db_path).map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(|e| format!("无法启用数据库约束：{e}"))?;
    Ok((root, db))
}

pub fn stats(project: &Path) -> Result<ProjectStats, String> {
    let (_root, db) = open_db(project)?;
    let count = |sql: &str| -> Result<i64, String> {
        db.query_row(sql, [], |row| row.get(0)).map_err(|e| format!("读取项目统计失败：{e}"))
    };
    Ok(ProjectStats {
        asset_count: count("SELECT COUNT(*) FROM assets")?,
        daily_log_count: count("SELECT COUNT(*) FROM daily_logs")?,
        open_anomaly_count: count("SELECT COUNT(*) FROM anomalies WHERE status='open'")?,
        in_progress_anomaly_count: count("SELECT COUNT(*) FROM anomalies WHERE status='in_progress'")?,
        resolved_anomaly_count: count("SELECT COUNT(*) FROM anomalies WHERE status IN ('resolved','closed')")?,
        sql_script_count: count("SELECT COUNT(*) FROM sql_scripts")?,
        sql_run_count: count("SELECT COUNT(*) FROM sql_run_records")?,
        deliverable_count: count("SELECT COUNT(*) FROM deliverables")?,
        audit_task_count: count("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='audit_tasks'").and_then(|n| if n==0 { Ok(0) } else { count("SELECT COUNT(*) FROM audit_tasks") })?,
        active_task_count: count("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='audit_tasks'").and_then(|n| if n==0 { Ok(0) } else { count("SELECT COUNT(*) FROM audit_tasks WHERE status='in_progress'") })?,
        blocked_task_count: count("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='audit_tasks'").and_then(|n| if n==0 { Ok(0) } else { count("SELECT COUNT(*) FROM audit_tasks WHERE status='blocked'") })?,
        completed_task_count: count("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='audit_tasks'").and_then(|n| if n==0 { Ok(0) } else { count("SELECT COUNT(*) FROM audit_tasks WHERE status='completed'") })?,
        overdue_task_count: count("SELECT COUNT(*) FROM audit_tasks WHERE planned_end IS NOT NULL AND date(planned_end)<date('now','localtime') AND status NOT IN ('completed','cancelled')")?,
        due_soon_task_count: count("SELECT COUNT(*) FROM audit_tasks WHERE planned_end IS NOT NULL AND date(planned_end)>=date('now','localtime') AND date(planned_end)<=date('now','localtime','+7 day') AND status NOT IN ('completed','cancelled')")?,
        unassigned_task_count: count("SELECT COUNT(*) FROM audit_tasks WHERE length(trim(owner))=0")?,
        tasks_without_evidence_count: count("SELECT COUNT(*) FROM audit_tasks t WHERE NOT EXISTS (SELECT 1 FROM audit_task_evidence e WHERE e.task_id=t.id)")?,
    })
}

pub fn recent_activity(project: &Path, limit: i64) -> Result<Vec<ActivityItem>, String> {
    let (_root, db) = open_db(project)?;
    let bounded_limit = limit.clamp(1, 50);
    let mut stmt = db.prepare(
        "SELECT id, entity_type, entity_label, title, updated_at FROM (
            SELECT id, 'asset' AS entity_type, '项目资料' AS entity_label, name AS title, updated_at FROM assets
            UNION ALL
            SELECT id, 'daily_log', '检查日志', title, updated_at FROM daily_logs
            UNION ALL
            SELECT id, 'anomaly', '异常疑点', title, updated_at FROM anomalies
            UNION ALL
            SELECT id, 'sql_script', 'SQL 脚本', title, updated_at FROM sql_scripts
            UNION ALL
            SELECT r.id, 'sql_run', 'SQL 运行记录', s.title || ' · ' || COALESCE(r.outcome,'未记录'), COALESCE(r.executed_at,r.created_at)
            FROM sql_run_records r JOIN sql_scripts s ON s.id=r.script_id
            UNION ALL
            SELECT id, 'deliverable', '项目成果', title, updated_at FROM deliverables
            UNION ALL
            SELECT id, 'audit_task', '审计任务', code || ' · ' || title, updated_at FROM audit_tasks
        ) ORDER BY updated_at DESC LIMIT ?1"
    ).map_err(|e| format!("准备项目最近活动查询失败：{e}"))?;
    let rows = stmt.query_map(params![bounded_limit], |r| Ok(ActivityItem {
        id: r.get(0)?, entity_type: r.get(1)?, entity_label: r.get(2)?,
        title: r.get(3)?, updated_at: r.get(4)?,
    })).map_err(|e| format!("查询项目最近活动失败：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取项目最近活动失败：{e}"))
}

fn validate_date_bound<'a>(value: Option<&'a str>, label: &str) -> Result<Option<&'a str>, String> {
    let Some(value) = value.filter(|item| !item.trim().is_empty()) else { return Ok(None); };
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-'
        || !bytes.iter().enumerate().all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
    {
        return Err(format!("{label}必须使用 YYYY-MM-DD 日期格式"));
    }
    let year = value[0..4].parse::<i32>().map_err(|_| format!("{label}日期无效"))?;
    let month = value[5..7].parse::<u32>().map_err(|_| format!("{label}日期无效"))?;
    let day = value[8..10].parse::<u32>().map_err(|_| format!("{label}日期无效"))?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    if year == 0 || day == 0 || day > days {
        return Err(format!("{label}日期无效"));
    }
    Ok(Some(value))
}

pub fn search(project: &Path, query: &str, entity_type: Option<&str>, date_from: Option<&str>, date_to: Option<&str>) -> Result<Vec<ProjectSearchResult>, String> {
    let term = query.trim();
    if term.chars().count() < 2 { return Err("请输入至少 2 个字符进行跨模块检索".into()); }
    if term.chars().count() > 100 { return Err("检索词不能超过 100 个字符".into()); }
    let entity_type = entity_type.filter(|v| !v.trim().is_empty());
    let date_from = validate_date_bound(date_from, "开始日期")?;
    let date_to = validate_date_bound(date_to, "结束日期")?;
    if date_from.zip(date_to).is_some_and(|(start, end)| start > end) {
        return Err("开始日期不能晚于结束日期".into());
    }
    if entity_type.is_some_and(|v| !matches!(v, "asset" | "daily_log" | "anomaly" | "sql_script" | "sql_run" | "deliverable" | "audit_task")) {
        return Err("检索类型无效".into());
    }
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT id, entity_type, entity_label, title, snippet, updated_at FROM (
            SELECT a.id AS id, 'asset' AS entity_type, '项目资料' AS entity_label,
                   a.name AS title, a.relative_path AS snippet, a.updated_at AS updated_at
            FROM assets a WHERE instr(lower(a.name || ' ' || a.relative_path), lower(?1)) > 0
            UNION ALL
            SELECT d.id, 'daily_log', '检查日志', d.title, substr(d.content,1,220), d.updated_at
            FROM daily_logs d WHERE instr(lower(d.title || ' ' || d.content), lower(?1)) > 0
            UNION ALL
            SELECT a.id, 'anomaly', '异常疑点', a.title, substr(a.description,1,220), a.updated_at
            FROM anomalies a WHERE instr(lower(a.title || ' ' || a.description || ' ' || COALESCE(a.category,'')), lower(?1)) > 0
            UNION ALL
            SELECT s.id, 'sql_script', 'SQL 脚本', s.title, substr(COALESCE(v.content,''),1,220), s.updated_at
            FROM sql_scripts s LEFT JOIN sql_script_versions v ON v.id=s.current_version_id
            WHERE instr(lower(s.title || ' ' || s.purpose || ' ' || COALESCE(v.content,'')), lower(?1)) > 0
            UNION ALL
            SELECT r.id, 'sql_run', 'SQL 运行记录', s.title, substr(r.summary || ' ' || COALESCE(r.context,'') || ' ' || COALESCE(r.outcome,''),1,220), COALESCE(r.executed_at,r.created_at)
            FROM sql_run_records r JOIN sql_scripts s ON s.id=r.script_id
            WHERE instr(lower(s.title || ' ' || r.summary || ' ' || r.context || ' ' || COALESCE(r.outcome,'')), lower(?1)) > 0
            UNION ALL
            SELECT d.id, 'deliverable', '项目成果', d.title, COALESCE(d.relative_path,''), d.updated_at
            FROM deliverables d WHERE instr(lower(d.title || ' ' || d.description || ' ' || COALESCE(d.relative_path,'')), lower(?1)) > 0
            UNION ALL
            SELECT t.id, 'audit_task', '审计任务', t.code || ' · ' || t.title, substr(t.description || ' ' || t.conclusion || ' ' || t.owner,1,220), t.updated_at
            FROM audit_tasks t WHERE instr(lower(t.code || ' ' || t.title || ' ' || t.description || ' ' || t.conclusion || ' ' || t.owner), lower(?1)) > 0
         ) WHERE (?2 IS NULL OR entity_type=?2)\n          AND (?3 IS NULL OR date(updated_at)>=date(?3))\n          AND (?4 IS NULL OR date(updated_at)<=date(?4))\n          ORDER BY updated_at DESC LIMIT 100"
    ).map_err(|e| format!("准备跨模块检索失败：{e}"))?;
    let rows = stmt.query_map(params![term, entity_type, date_from, date_to], |r| Ok(ProjectSearchResult {
        id: r.get(0)?, entity_type: r.get(1)?, entity_label: r.get(2)?,
        title: r.get(3)?, snippet: r.get(4)?, updated_at: r.get(5)?,
    })).map_err(|e| format!("执行跨模块检索失败：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取跨模块检索结果失败：{e}"))
}

fn count_missing_files(db: &Connection, root: &Path, table: &str) -> Result<i64, String> {
    if table == "deliverable_versions" {
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            params![table], |row| row.get(0)
        ).map_err(|e| format!("检查成果版本表是否存在失败：{e}"))?;
        if !exists { return Ok(0); }
    }
    let sql = match table {
        "assets" => "SELECT relative_path FROM assets",
        "deliverables" => "SELECT relative_path FROM deliverables WHERE relative_path IS NOT NULL",
        "asset_versions" => "SELECT snapshot_path FROM asset_versions",
        "deliverable_versions" => "SELECT snapshot_path FROM deliverable_versions",
        "sql_run_artifacts" => "SELECT relative_path FROM sql_run_artifacts",
        _ => return Err("不支持的文件目录".into()),
    };
    let mut stmt = db.prepare(sql).map_err(|e| format!("准备文件完整性检查失败：{e}"))?;
    let paths = stmt.query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("读取文件路径失败：{e}"))?;
    let mut missing = 0;
    for item in paths {
        let relative = item.map_err(|e| format!("读取文件路径失败：{e}"))?;
        let candidate = root.join(&relative);
        let valid = candidate.canonicalize().ok()
            .map(|resolved| resolved.starts_with(root) && resolved.is_file())
            .unwrap_or(false);
        if !valid { missing += 1; }
    }
    Ok(missing)
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| format!("读取证据文件失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)
            .map_err(|e| format!("计算证据文件 SHA-256 失败：{e}"))?;
        if read == 0 { break; }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn count_hash_mismatches(db: &Connection, root: &Path, table: &str) -> Result<i64, String> {
    if table == "deliverable_versions" || table == "deliverables" {
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            params!["deliverable_versions"], |row| row.get(0)
        ).map_err(|e| format!("检查历史版本表是否存在失败：{e}"))?;
        if !exists { return Ok(0); }
    }
    let sql = match table {
        "assets" => "SELECT relative_path,COALESCE(sha256,'') FROM assets",
        "deliverables" => "SELECT d.relative_path,COALESCE(v.sha256,'')
            FROM deliverables d
            LEFT JOIN deliverable_versions v ON v.deliverable_id=d.id
                AND v.version_number=(SELECT MAX(x.version_number) FROM deliverable_versions x WHERE x.deliverable_id=d.id)
            WHERE d.relative_path IS NOT NULL",
        "asset_versions" => "SELECT snapshot_path,sha256 FROM asset_versions",
        "deliverable_versions" => "SELECT snapshot_path,sha256 FROM deliverable_versions",
        "sql_run_artifacts" => "SELECT relative_path,sha256 FROM sql_run_artifacts",
        _ => return Err("不支持的哈希校验对象类型".into()),
    };
    let mut stmt = db.prepare(sql).map_err(|e| format!("准备文件哈希校验失败：{e}"))?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(|e| format!("查询文件哈希记录失败：{e}"))?;
    let mut mismatches = 0_i64;
    for row in rows {
        let (relative, expected) = row.map_err(|e| format!("读取文件哈希记录失败：{e}"))?;
        if expected.is_empty() { continue; }
        let candidate = root.join(&relative);
        let resolved = match candidate.canonicalize() {
            Ok(path) if path.starts_with(root) && path.is_file() => path,
            _ => continue,
        };
        if hash_file(&resolved)? != expected { mismatches += 1; }
    }
    Ok(mismatches)
}

fn count_sql_script_hash_mismatches(db: &Connection) -> Result<i64, String> {
    let mut stmt = db.prepare("SELECT content,sha256 FROM sql_script_versions")
        .map_err(|e| format!("准备 SQL 脚本哈希校验失败：{e}"))?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(|e| format!("查询 SQL 脚本版本失败：{e}"))?;
    let mut mismatches = 0_i64;
    for row in rows {
        let (content, expected) = row.map_err(|e| format!("读取 SQL 脚本版本失败：{e}"))?;
        let actual = format!("{:x}", Sha256::digest(content.as_bytes()));
        if actual != expected { mismatches += 1; }
    }
    Ok(mismatches)
}

fn count_foreign_key_violations(db: &Connection) -> Result<i64, String> {
    let mut stmt = db.prepare("PRAGMA foreign_key_check")
        .map_err(|e| format!("准备数据库外键完整性检查失败：{e}"))?;
    let mut rows = stmt.query([])
        .map_err(|e| format!("执行数据库外键完整性检查失败：{e}"))?;
    let mut violations = 0_i64;
    while rows.next().map_err(|e| format!("读取数据库外键检查结果失败：{e}"))?.is_some() {
        violations += 1;
    }
    Ok(violations)
}

pub fn integrity(project: &Path) -> Result<IntegrityReport, String> {
    let (root, db) = open_db(project)?;
    let database_status: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| format!("数据库完整性检查失败：{e}"))?;
    let missing_asset_count = count_missing_files(&db, &root, "assets")?;
    let missing_deliverable_count = count_missing_files(&db, &root, "deliverables")?;
    let missing_asset_snapshot_count = count_missing_files(&db, &root, "asset_versions")?;
    let missing_deliverable_snapshot_count = count_missing_files(&db, &root, "deliverable_versions")?;
    let missing_sql_artifact_count = count_missing_files(&db, &root, "sql_run_artifacts")?;
    let asset_hash_mismatch_count = count_hash_mismatches(&db, &root, "assets")?;
    let deliverable_hash_mismatch_count = count_hash_mismatches(&db, &root, "deliverables")?;
    let asset_snapshot_hash_mismatch_count = count_hash_mismatches(&db, &root, "asset_versions")?;
    let deliverable_snapshot_hash_mismatch_count = count_hash_mismatches(&db, &root, "deliverable_versions")?;
    let sql_script_hash_mismatch_count = count_sql_script_hash_mismatches(&db)?;
    let sql_artifact_hash_mismatch_count = count_hash_mismatches(&db, &root, "sql_run_artifacts")?;
    let foreign_key_violation_count = count_foreign_key_violations(&db)?;
    let orphan_link_count: i64 = db.query_row(
        "SELECT COUNT(*) FROM links l
         WHERE (l.source_type='asset' AND NOT EXISTS(SELECT 1 FROM assets a WHERE a.id=l.source_id))
            OR (l.target_type='asset' AND NOT EXISTS(SELECT 1 FROM assets a WHERE a.id=l.target_id))
            OR (l.source_type='daily_log' AND NOT EXISTS(SELECT 1 FROM daily_logs d WHERE d.id=l.source_id))
            OR (l.target_type='daily_log' AND NOT EXISTS(SELECT 1 FROM daily_logs d WHERE d.id=l.target_id))
            OR (l.source_type='anomaly' AND NOT EXISTS(SELECT 1 FROM anomalies a WHERE a.id=l.source_id))
            OR (l.target_type='anomaly' AND NOT EXISTS(SELECT 1 FROM anomalies a WHERE a.id=l.target_id))
            OR (l.source_type='sql_script' AND NOT EXISTS(SELECT 1 FROM sql_scripts s WHERE s.id=l.source_id))
            OR (l.target_type='sql_script' AND NOT EXISTS(SELECT 1 FROM sql_scripts s WHERE s.id=l.target_id))
            OR (l.source_type='sql_run' AND NOT EXISTS(SELECT 1 FROM sql_run_records r WHERE r.id=l.source_id))
            OR (l.target_type='sql_run' AND NOT EXISTS(SELECT 1 FROM sql_run_records r WHERE r.id=l.target_id))
            OR (l.source_type='deliverable' AND NOT EXISTS(SELECT 1 FROM deliverables d WHERE d.id=l.source_id))
            OR (l.target_type='deliverable' AND NOT EXISTS(SELECT 1 FROM deliverables d WHERE d.id=l.target_id))
            OR (l.source_type='audit_task' AND NOT EXISTS(SELECT 1 FROM audit_tasks t WHERE t.id=l.source_id))
            OR (l.target_type='audit_task' AND NOT EXISTS(SELECT 1 FROM audit_tasks t WHERE t.id=l.target_id))",
        [], |r| r.get(0)
    ).map_err(|e| format!("检查证据关联失败：{e}"))?;
    let mut issues = Vec::new();
    if database_status != "ok" { issues.push(format!("SQLite 数据库检查结果：{database_status}")); }
    if missing_asset_count > 0 { issues.push(format!("有 {missing_asset_count} 个项目资料文件缺失或路径异常")); }
    if missing_deliverable_count > 0 { issues.push(format!("有 {missing_deliverable_count} 个项目成果文件缺失或路径异常")); }
    if missing_asset_snapshot_count > 0 { issues.push(format!("有 {missing_asset_snapshot_count} 个资料历史快照缺失或路径异常")); }
    if missing_deliverable_snapshot_count > 0 { issues.push(format!("有 {missing_deliverable_snapshot_count} 个成果历史快照缺失或路径异常")); }
    if missing_sql_artifact_count > 0 { issues.push(format!("有 {missing_sql_artifact_count} 个 SQL 运行结果附件缺失或路径异常")); }
    if asset_hash_mismatch_count > 0 { issues.push(format!("有 {asset_hash_mismatch_count} 个项目资料文件的 SHA-256 与归档记录不一致")); }
    if deliverable_hash_mismatch_count > 0 { issues.push(format!("有 {deliverable_hash_mismatch_count} 个项目成果文件的 SHA-256 与最新版本记录不一致")); }
    if asset_snapshot_hash_mismatch_count > 0 { issues.push(format!("有 {asset_snapshot_hash_mismatch_count} 个资料历史快照的 SHA-256 校验失败")); }
    if deliverable_snapshot_hash_mismatch_count > 0 { issues.push(format!("有 {deliverable_snapshot_hash_mismatch_count} 个成果历史快照的 SHA-256 校验失败")); }
    if sql_script_hash_mismatch_count > 0 { issues.push(format!("有 {sql_script_hash_mismatch_count} 个 SQL 脚本版本的内容哈希不一致")); }
    if sql_artifact_hash_mismatch_count > 0 { issues.push(format!("有 {sql_artifact_hash_mismatch_count} 个 SQL 运行结果附件的 SHA-256 校验失败")); }
    if foreign_key_violation_count > 0 { issues.push(format!("SQLite 检测到 {foreign_key_violation_count} 条外键约束违规")); }
    if orphan_link_count > 0 { issues.push(format!("有 {orphan_link_count} 条证据关联指向不存在的记录")); }
    Ok(IntegrityReport {
        database_status, missing_asset_count, missing_deliverable_count,
        missing_asset_snapshot_count, missing_deliverable_snapshot_count, missing_sql_artifact_count,
        asset_hash_mismatch_count, deliverable_hash_mismatch_count,
        asset_snapshot_hash_mismatch_count, deliverable_snapshot_hash_mismatch_count,
        sql_script_hash_mismatch_count, sql_artifact_hash_mismatch_count,
        foreign_key_violation_count, orphan_link_count,
        checked_at: chrono_free_timestamp(), issues,
    })
}

fn chrono_free_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asset_import, daily_logs, project_store};
    use std::fs;

    #[test]
    fn stats_and_search_cover_all_business_areas() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "项目洞察测试").unwrap();
        let asset_file = temp.path().join("rwa-evidence.csv");
        fs::write(&asset_file, "RWA evidence").unwrap();
        let asset = asset_import::import_asset(&root, &asset_file, "specialized", None).unwrap();
        daily_logs::save_daily_log(&root, None, "2026-12-16", "RWA 核查", "核对资本计量数据").unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        db.execute("INSERT INTO anomalies(id,title,category,status,description) VALUES ('a-1','RWA 口径差异','数据质量','open','资本计量数据差异')", []).unwrap();
        db.execute("INSERT INTO sql_scripts(id,title,purpose) VALUES ('s-1','RWA 取数脚本','核对风险加权资产')", []).unwrap();
        db.execute("INSERT INTO sql_script_versions(id,script_id,version_number,content,sha256) VALUES ('sv-1','s-1',1,'SELECT RWA FROM exposure','test-hash')", []).unwrap();
        db.execute("UPDATE sql_scripts SET current_version_id='sv-1' WHERE id='s-1'", []).unwrap();
        db.execute("INSERT INTO sql_run_records(id,script_id,script_version_id,outcome,summary) VALUES ('run-1','s-1','sv-1','success','RWA 外部执行成功')", []).unwrap();
        db.execute("INSERT INTO deliverables(id,title,status,relative_path,description) VALUES ('d-1','RWA 专项报告','draft','05_项目成果/rwa.docx','资本计量专项报告')", []).unwrap();
        let stats = stats(&root).unwrap();
        assert_eq!(stats.asset_count, 1);
        assert_eq!(stats.daily_log_count, 1);
        assert_eq!(stats.open_anomaly_count, 1);
        assert_eq!(stats.sql_script_count, 1);
        assert_eq!(stats.sql_run_count, 1);
        assert_eq!(stats.deliverable_count, 1);
        let results = search(&root, "RWA", None, None, None).unwrap();
        for kind in ["asset", "daily_log", "anomaly", "sql_script", "sql_run", "deliverable"] {
            assert!(results.iter().any(|r| r.entity_type == kind), "missing search category: {kind}");
        }
        assert!(results.iter().any(|r| r.entity_type == "asset" && r.id == asset.id));
        let run_results = search(&root, "RWA", Some("sql_run"), None, None).unwrap();
        assert_eq!(run_results.len(), 1);
        assert_eq!(run_results[0].id, "run-1");
        let activity = recent_activity(&root, 50).unwrap();
        assert!(activity.iter().any(|item| item.entity_type == "anomaly"));
        assert!(activity.iter().any(|item| item.entity_type == "sql_run"));
        assert_eq!(recent_activity(&root, 0).unwrap().len(), 1);
    }

    #[test]
    fn search_handles_legacy_deliverables_without_file_paths() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "旧版成果检索测试").unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        db.execute(
            "INSERT INTO deliverables(id,title,status,relative_path,description) VALUES ('legacy-1','历史审计报告','draft',NULL,'尚未归档文件')",
            [],
        ).unwrap();
        let results = search(&root, "历史审计报告", None, None, None).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].snippet, "");
        // Integrity inspection must remain read-only and tolerate a v1 project without v2 tables.
        let report = integrity(&root).unwrap();
        assert_eq!(report.deliverable_snapshot_hash_mismatch_count, 0);
        let version_table_exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='deliverable_versions')",
            [], |row| row.get(0)
        ).unwrap();
        assert!(version_table_exists);
    }

    #[test]
    fn integrity_report_detects_missing_evidence_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "完整性检查测试").unwrap();
        let file = temp.path().join("evidence.txt");
        fs::write(&file, b"evidence").unwrap();
        asset_import::import_asset(&root, &file, "public", None).unwrap();
        let report = integrity(&root).unwrap();
        assert_eq!(report.database_status, "ok");
        assert_eq!(report.missing_asset_count, 0);
        assert!(report.issues.is_empty());
    }

    #[test]
    fn detects_missing_asset_and_orphaned_evidence_links() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "异常文件检查测试").unwrap();
        let source = temp.path().join("source.txt");
        fs::write(&source, b"evidence").unwrap();
        let asset = asset_import::import_asset(&root, &source, "public", None).unwrap();
        fs::remove_file(root.join(&asset.relative_path)).unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        db.execute(
            "INSERT INTO links(id,source_type,source_id,target_type,target_id,relation) VALUES ('orphan-link','anomaly','missing-anomaly','asset',?1,'evidence')",
            params![asset.id],
        ).unwrap();
        let report = integrity(&root).unwrap();
        assert_eq!(report.missing_asset_count, 1);
        assert_eq!(report.orphan_link_count, 1);
        assert_eq!(report.issues.len(), 2);
    }

    #[test]
    fn integrity_detects_orphaned_sql_and_deliverable_relationships() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "跨模块关系完整性测试").unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        db.execute("INSERT INTO links(id,source_type,source_id,target_type,target_id,relation) VALUES ('l-1','sql_script','missing-script','asset','missing-asset','evidence')", []).unwrap();
        db.execute("INSERT INTO links(id,source_type,source_id,target_type,target_id,relation) VALUES ('l-2','sql_run','missing-run','deliverable','missing-deliverable','references')", []).unwrap();
        let report = integrity(&root).unwrap();
        assert_eq!(report.orphan_link_count, 2);
        assert!(report.issues.iter().any(|issue| issue.contains("2 条证据关联")));
    }

    #[test]
    fn integrity_detects_modified_asset_and_deliverable_contents() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "证据哈希完整性测试").unwrap();

        let asset_source = temp.path().join("evidence.csv");
        fs::write(&asset_source, b"original asset").unwrap();
        let asset = asset_import::import_asset(&root, &asset_source, "public", None).unwrap();
        fs::write(root.join(&asset.relative_path), b"tampered asset").unwrap();

        let deliverable_source = temp.path().join("report.docx");
        fs::write(&deliverable_source, b"original report").unwrap();
        let deliverable = crate::deliverables::save(
            &root, None, "审计报告", "draft", "", &deliverable_source, None
        ).unwrap();
        fs::write(root.join(&deliverable.relative_path), b"tampered report").unwrap();

        let report = integrity(&root).unwrap();
        assert_eq!(report.asset_hash_mismatch_count, 1);
        assert_eq!(report.deliverable_hash_mismatch_count, 1);
        assert!(report.issues.iter().any(|issue| issue.contains("项目资料文件的 SHA-256")));
        assert!(report.issues.iter().any(|issue| issue.contains("项目成果文件的 SHA-256")));
    }

    #[test]
    fn integrity_detects_tampered_snapshots_scripts_and_sql_run_artifacts() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "全量证据哈希测试").unwrap();

        let asset_source = temp.path().join("asset.csv");
        fs::write(&asset_source, b"asset source").unwrap();
        let asset = asset_import::import_asset(&root, &asset_source, "public", None).unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        let asset_snapshot: String = db.query_row(
            "SELECT snapshot_path FROM asset_versions WHERE asset_id=?1",
            params![asset.id], |row| row.get(0)
        ).unwrap();
        fs::write(root.join(asset_snapshot), b"tampered asset snapshot").unwrap();

        let deliverable_source = temp.path().join("report.docx");
        fs::write(&deliverable_source, b"report source").unwrap();
        let deliverable = crate::deliverables::save(
            &root, None, "成果报告", "draft", "", &deliverable_source, None
        ).unwrap();
        let deliverable_snapshot = crate::deliverables::versions(&root, &deliverable.id)
            .unwrap().remove(0).snapshot_path;
        fs::write(root.join(deliverable_snapshot), b"tampered deliverable snapshot").unwrap();

        let script = crate::sql_scripts::save_script(
            &root, None, "核对脚本", None, None, "测试", "[]", "SELECT 1", None
        ).unwrap();
        let version_id = script.current_version_id.unwrap();
        let run = crate::sql_scripts::record_external_run(
            &root, &script.id, &version_id, None, None, "外部系统", Some("success"),
            None, None, "测试运行"
        ).unwrap();
        let artifact_source = temp.path().join("result.csv");
        fs::write(&artifact_source, b"result").unwrap();
        let artifact = crate::sql_scripts::add_run_artifact(&root, &run.id, &artifact_source).unwrap();
        fs::write(root.join(&artifact.relative_path), b"tampered artifact").unwrap();
        db.execute(
            "UPDATE sql_script_versions SET content='SELECT 2' WHERE id=?1",
            params![version_id]
        ).unwrap();

        let report = integrity(&root).unwrap();
        assert_eq!(report.asset_snapshot_hash_mismatch_count, 1);
        assert_eq!(report.deliverable_snapshot_hash_mismatch_count, 1);
        assert_eq!(report.sql_script_hash_mismatch_count, 1);
        assert_eq!(report.sql_artifact_hash_mismatch_count, 1);
    }

    #[test]
    fn integrity_detects_foreign_key_violations_in_legacy_or_corrupt_rows() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "外键完整性测试").unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        // Disable FK enforcement on this connection to deliberately simulate legacy corruption.
        db.pragma_update(None, "foreign_keys", "OFF").unwrap();
        db.execute(
            "INSERT INTO sql_run_records(id,script_id,script_version_id,context,summary)
             VALUES ('orphan-run','missing-script','missing-version','test','orphan')",
            []
        ).unwrap();

        let report = integrity(&root).unwrap();
        assert_eq!(report.foreign_key_violation_count, 2);
        assert!(report.issues.iter().any(|issue| issue.contains("外键约束违规")));
    }

    #[test]
    fn integrity_detects_missing_snapshots_and_sql_result_attachments() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "缺失证据文件测试").unwrap();

        let asset_source = temp.path().join("asset.csv");
        fs::write(&asset_source, b"asset").unwrap();
        let asset = asset_import::import_asset(&root, &asset_source, "public", None).unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        let asset_snapshot: String = db.query_row(
            "SELECT snapshot_path FROM asset_versions WHERE asset_id=?1",
            params![asset.id], |row| row.get(0)
        ).unwrap();
        fs::remove_file(root.join(asset_snapshot)).unwrap();

        let deliverable_source = temp.path().join("report.docx");
        fs::write(&deliverable_source, b"report").unwrap();
        let deliverable = crate::deliverables::save(
            &root, None, "报告", "draft", "", &deliverable_source, None
        ).unwrap();
        let deliverable_snapshot = crate::deliverables::versions(&root, &deliverable.id)
            .unwrap().remove(0).snapshot_path;
        fs::remove_file(root.join(deliverable_snapshot)).unwrap();

        let script = crate::sql_scripts::save_script(
            &root, None, "测试脚本", None, None, "", "[]", "SELECT 1", None
        ).unwrap();
        let version_id = script.current_version_id.unwrap();
        let run = crate::sql_scripts::record_external_run(
            &root, &script.id, &version_id, None, None, "", Some("success"), None, None, ""
        ).unwrap();
        let artifact_source = temp.path().join("result.csv");
        fs::write(&artifact_source, b"result").unwrap();
        let artifact = crate::sql_scripts::add_run_artifact(&root, &run.id, &artifact_source).unwrap();
        fs::remove_file(root.join(&artifact.relative_path)).unwrap();

        let report = integrity(&root).unwrap();
        assert_eq!(report.missing_asset_snapshot_count, 1);
        assert_eq!(report.missing_deliverable_snapshot_count, 1);
        assert_eq!(report.missing_sql_artifact_count, 1);
    }

    #[test]
    fn dashboard_search_and_activity_include_audit_tasks() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("task-dashboard");
        project_store::create_project(&root,"任务驾驶舱测试").unwrap();
        let task=crate::audit_tasks::save_task(&root,None,"AUD-DASH-01","核查衍生品估值","数据质量","审计员","high",None,None,"检查估值来源","发现口径差异").unwrap();
        crate::audit_tasks::change_status(&root,&task.id,"in_progress","开始执行").unwrap();
        let stats=stats(&root).unwrap();
        assert_eq!(stats.audit_task_count,1);
        assert_eq!(stats.active_task_count,1);
        let found=search(&root,"衍生品",Some("audit_task"),None,None).unwrap();
        assert_eq!(found.len(),1);
        assert_eq!(found[0].id,task.id);
        let activity=recent_activity(&root,10).unwrap();
        assert!(activity.iter().any(|item|item.entity_type=="audit_task"&&item.id==task.id));
    }

    #[test]
    fn task_deadline_metrics_exclude_completed_and_cancelled_items() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "任务期限统计测试").unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        let due_soon: String = db.query_row(
            "SELECT date('now','localtime','+3 day')", [], |row| row.get(0)
        ).unwrap();
        drop(db);

        let overdue = crate::audit_tasks::save_task(
            &root, None, "AUD-DUE-01", "逾期任务", "核查", "负责人", "high",
            Some("2000-01-01"), Some("2000-01-02"), "", "已形成阶段结论"
        ).unwrap();
        let upcoming = crate::audit_tasks::save_task(
            &root, None, "AUD-DUE-02", "即将到期任务", "核查", "负责人", "normal",
            None, Some(&due_soon), "", ""
        ).unwrap();
        let completed = crate::audit_tasks::save_task(
            &root, None, "AUD-DUE-03", "已完成历史任务", "核查", "负责人", "normal",
            None, Some("2000-01-02"), "", "已完成"
        ).unwrap();
        crate::audit_tasks::change_status(&root, &completed.id, "completed", "完成").unwrap();
        let unassigned = crate::audit_tasks::save_task(
            &root, None, "AUD-DUE-04", "未分配任务", "核查", "", "low",
            None, None, "", ""
        ).unwrap();
        let evidence_source = temp.path().join("task-evidence.txt");
        fs::write(&evidence_source, "任务证据").unwrap();
        let asset = asset_import::import_asset(&root, &evidence_source, "specialized", None).unwrap();
        crate::audit_tasks::link_evidence(&root, &unassigned.id, &asset.id).unwrap();

        let stats = stats(&root).unwrap();
        assert_eq!(stats.audit_task_count, 4);
        assert_eq!(stats.overdue_task_count, 1);
        assert_eq!(stats.due_soon_task_count, 1);
        assert_eq!(stats.unassigned_task_count, 1);
        assert_eq!(stats.tasks_without_evidence_count, 3);
        assert!(overdue.id != upcoming.id);
    }

    #[test]
    fn integrity_detects_orphaned_audit_task_relationships() {
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path().join("task-orphan");
        project_store::create_project(&root,"任务悬空关系检查").unwrap();
        crate::audit_tasks::ensure_schema(&root).unwrap();
        let db=Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute("INSERT INTO links(id,source_type,source_id,target_type,target_id,relation) VALUES ('task-orphan-link','audit_task','missing-task','asset','missing-asset','evidence')",[]).unwrap();
        let report=integrity(&root).unwrap();
        assert_eq!(report.orphan_link_count,1);
    }

    #[test]
    fn search_applies_validated_inclusive_date_range_to_all_entity_types() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "日期范围检索测试").unwrap();
        let old = daily_logs::save_daily_log(&root, None, "2026-12-10", "日期范围核查旧记录", "关键词命中").unwrap();
        let start = daily_logs::save_daily_log(&root, None, "2026-12-15", "日期范围核查开始边界", "关键词命中").unwrap();
        let recent = daily_logs::save_daily_log(&root, None, "2026-12-18", "日期范围核查新记录", "关键词命中").unwrap();
        let end = daily_logs::save_daily_log(&root, None, "2026-12-20", "日期范围核查结束边界", "关键词命中").unwrap();
        let db = Connection::open(root.join(".audit").join("project.db")).unwrap();
        db.execute("UPDATE daily_logs SET updated_at='2026-12-10 08:00:00' WHERE id=?1", params![old.id]).unwrap();
        db.execute("UPDATE daily_logs SET updated_at='2026-12-15 08:00:00' WHERE id=?1", params![start.id]).unwrap();
        db.execute("UPDATE daily_logs SET updated_at='2026-12-18 08:00:00' WHERE id=?1", params![recent.id]).unwrap();
        db.execute("UPDATE daily_logs SET updated_at='2026-12-20 08:00:00' WHERE id=?1", params![end.id]).unwrap();

        let results = search(&root, "日期范围核查", Some("daily_log"), Some("2026-12-15"), Some("2026-12-20")).unwrap();
        assert_eq!(results.len(), 3);
        assert!(results.iter().any(|item| item.id == start.id));
        assert!(results.iter().any(|item| item.id == recent.id));
        assert!(results.iter().any(|item| item.id == end.id));
        let unbounded = search(&root, "日期范围核查", Some("daily_log"), None, None).unwrap();
        assert_eq!(unbounded.len(), 2);
    }

    #[test]
    fn search_rejects_invalid_or_reversed_date_bounds() {
        assert!(search(Path::new("/not/a/project"), "valid", None, Some("2026-02-30"), None).is_err());
        assert!(search(Path::new("/not/a/project"), "valid", None, Some("2026/12/01"), None).is_err());
        assert!(search(Path::new("/not/a/project"), "valid", None, Some("2026-12-20"), Some("2026-12-10")).is_err());
    }

    #[test]
    fn rejects_short_and_oversized_search_terms() {
        assert!(search(Path::new("/not/a/project"), "x", None, None, None).is_err());
        assert!(search(Path::new("/not/a/project"), &"x".repeat(101), None, None, None).is_err());
        assert!(search(Path::new("/not/a/project"), "valid", Some("unknown"), None, None).is_err());
    }
}
