use rusqlite::{params, Connection, OpenFlags};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, serde::Serialize)]
pub struct DailyLog {
    pub id: String,
    pub log_date: String,
    pub title: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, serde::Serialize)]
pub struct LinkedAsset {
    pub id: String,
    pub name: String,
    pub relative_path: String,
    pub sha256: String,
}

fn open_project_db(project_path: &Path) -> Result<Connection, String> {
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
    let db_metadata = std::fs::symlink_metadata(&database)
        .map_err(|e| format!("无法读取项目数据库属性：{e}"))?;
    if db_metadata.file_type().is_symlink() || !db_metadata.is_file() {
        return Err("项目数据库不是安全的普通文件".into());
    }
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| format!("无法打开项目数据库：{e}"))?;
    connection.pragma_update(None, "foreign_keys", "ON").map_err(|e| format!("无法启用数据库约束：{e}"))?;
    Ok(connection)
}

fn is_valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes.iter().enumerate().all(|(i, byte)| {
        i == 4 || i == 7 || byte.is_ascii_digit()
    }) {
        return false;
    }
    let year = value[0..4].parse::<u32>().ok();
    let month = value[5..7].parse::<u32>().ok();
    let day = value[8..10].parse::<u32>().ok();
    let (Some(year), Some(month), Some(day)) = (year, month, day) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    day >= 1 && day <= days
}

fn new_id() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("log-{nanos:x}")
}

pub fn list_daily_logs(project_path: &Path) -> Result<Vec<DailyLog>, String> {
    let db = open_project_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT id, log_date, title, content, created_at, updated_at
         FROM daily_logs ORDER BY log_date DESC, created_at DESC"
    ).map_err(|e| format!("无法准备检查日志查询：{e}"))?;
    let rows = stmt.query_map([], |row| Ok(DailyLog {
        id: row.get(0)?, log_date: row.get(1)?, title: row.get(2)?,
        content: row.get(3)?, created_at: row.get(4)?, updated_at: row.get(5)?,
    })).map_err(|e| format!("无法读取检查日志：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取检查日志失败：{e}"))
}

pub fn save_daily_log(
    project_path: &Path, id: Option<&str>, log_date: &str, title: &str, content: &str,
) -> Result<DailyLog, String> {
    let date = log_date.trim();
    let title = title.trim();
    if !is_valid_date(date) {
        return Err("检查日期无效，请使用真实存在的日期（YYYY-MM-DD）".into());
    }
    if title.is_empty() { return Err("检查日志标题不能为空".into()); }
    let db = open_project_db(project_path)?;
    let log_id = id.filter(|v| !v.trim().is_empty()).map(str::to_string).unwrap_or_else(new_id);
    let exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM daily_logs WHERE id=?1)", params![log_id], |r| r.get(0))
        .map_err(|e| format!("检查日志查询失败：{e}"))?;
    if exists {
        db.execute(
            "UPDATE daily_logs SET log_date=?1, title=?2, content=?3, updated_at=CURRENT_TIMESTAMP WHERE id=?4",
            params![date, title, content, log_id],
        ).map_err(|e| format!("更新检查日志失败：{e}"))?;
    } else {
        db.execute(
            "INSERT INTO daily_logs(id, log_date, title, content) VALUES (?1, ?2, ?3, ?4)",
            params![log_id, date, title, content],
        ).map_err(|e| format!("保存检查日志失败：{e}"))?;
    }
    db.query_row(
        "SELECT id, log_date, title, content, created_at, updated_at FROM daily_logs WHERE id=?1",
        params![log_id],
        |row| Ok(DailyLog {
            id: row.get(0)?, log_date: row.get(1)?, title: row.get(2)?,
            content: row.get(3)?, created_at: row.get(4)?, updated_at: row.get(5)?,
        }),
    ).map_err(|e| format!("读取已保存的检查日志失败：{e}"))
}

pub fn link_asset_to_log(project_path: &Path, log_id: &str, asset_id: &str) -> Result<(), String> {
    let db = open_project_db(project_path)?;
    let log_exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM daily_logs WHERE id=?1)", params![log_id], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let asset_exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM assets WHERE id=?1)", params![asset_id], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if !log_exists { return Err("找不到指定的检查日志".into()); }
    if !asset_exists { return Err("找不到指定的项目资料".into()); }
    db.execute(
        "INSERT OR IGNORE INTO links(id, source_type, source_id, target_type, target_id, relation)
         VALUES (?1, 'daily_log', ?2, 'asset', ?3, 'evidence')",
        params![format!("link-{}", new_id()), log_id, asset_id],
    ).map_err(|e| format!("关联检查日志与资料失败：{e}"))?;
    Ok(())
}

pub fn list_log_assets(project_path: &Path, log_id: &str) -> Result<Vec<LinkedAsset>, String> {
    let db = open_project_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT a.id, a.name, a.relative_path, COALESCE(a.sha256, '')
         FROM links l JOIN assets a ON l.target_type='asset' AND a.id=l.target_id
         WHERE l.source_type='daily_log' AND l.source_id=?1 AND l.relation='evidence'
         UNION
         SELECT a.id, a.name, a.relative_path, COALESCE(a.sha256, '')
         FROM links l JOIN assets a ON l.source_type='asset' AND a.id=l.source_id
         WHERE l.target_type='daily_log' AND l.target_id=?1 AND l.relation='evidence'
         ORDER BY name"
    ).map_err(|e| format!("无法准备日志关联资料查询：{e}"))?;
    let rows = stmt.query_map(params![log_id], |row| Ok(LinkedAsset {
        id: row.get(0)?, name: row.get(1)?, relative_path: row.get(2)?, sha256: row.get(3)?,
    })).map_err(|e| format!("无法读取日志关联资料：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取日志关联资料失败：{e}"))
}

pub fn list_asset_logs(project_path: &Path, asset_id: &str) -> Result<Vec<DailyLog>, String> {
    let db = open_project_db(project_path)?;
    let mut stmt = db.prepare(
        "SELECT d.id, d.log_date, d.title, d.content, d.created_at, d.updated_at
         FROM links l JOIN daily_logs d ON l.target_type='daily_log' AND d.id=l.target_id
         WHERE l.source_type='asset' AND l.source_id=?1 AND l.relation='evidence'
         UNION
         SELECT d.id, d.log_date, d.title, d.content, d.created_at, d.updated_at
         FROM links l JOIN daily_logs d ON l.source_type='daily_log' AND d.id=l.source_id
         WHERE l.target_type='asset' AND l.target_id=?1 AND l.relation='evidence'
         ORDER BY log_date DESC"
    ).map_err(|e| format!("无法准备资料关联日志查询：{e}"))?;
    let rows = stmt.query_map(params![asset_id], |row| Ok(DailyLog {
        id: row.get(0)?, log_date: row.get(1)?, title: row.get(2)?,
        content: row.get(3)?, created_at: row.get(4)?, updated_at: row.get(5)?,
    })).map_err(|e| format!("无法读取资料关联日志：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| format!("读取资料关联日志失败：{e}"))
}

pub fn unlink_asset_from_log(project_path: &Path, log_id: &str, asset_id: &str) -> Result<(), String> {
    let db = open_project_db(project_path)?;
    db.execute(
        "DELETE FROM links WHERE relation='evidence' AND
         ((source_type='daily_log' AND source_id=?1 AND target_type='asset' AND target_id=?2)
          OR (source_type='asset' AND source_id=?2 AND target_type='daily_log' AND target_id=?1))",
        params![log_id, asset_id],
    ).map_err(|e| format!("解除日志资料关联失败：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asset_import, project_store};
    use std::fs;

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_project_database_and_metadata_directory() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside");
        project_store::create_project(&outside, "外部项目").unwrap();

        let database_link_root = temp.path().join("database-link");
        fs::create_dir_all(database_link_root.join(".audit")).unwrap();
        symlink(
            outside.join(".audit/project.db"),
            database_link_root.join(".audit/project.db"),
        ).unwrap();
        assert!(open_project_db(&database_link_root).unwrap_err().contains("安全的普通文件"));

        let metadata_link_root = temp.path().join("metadata-link");
        fs::create_dir_all(&metadata_link_root).unwrap();
        symlink(outside.join(".audit"), metadata_link_root.join(".audit")).unwrap();
        assert!(open_project_db(&metadata_link_root).unwrap_err().contains("安全的普通目录"));
    }

    #[test]
    fn saves_lists_and_updates_daily_logs() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "检查日志测试").unwrap();
        let first = save_daily_log(&root, None, "2026-12-16", "核查账户数据", "完成初步核对").unwrap();
        assert_eq!(list_daily_logs(&root).unwrap().len(), 1);
        let updated = save_daily_log(&root, Some(&first.id), "2026-12-16", "核查账户数据", "补充核对结论").unwrap();
        assert_eq!(updated.id, first.id);
        assert_eq!(updated.content, "补充核对结论");
        assert_eq!(list_daily_logs(&root).unwrap().len(), 1);
    }

    #[test]
    fn links_and_unlinks_evidence_in_both_directions() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let source = temp.path().join("evidence.txt");
        fs::write(&source, b"evidence").unwrap();
        project_store::create_project(&root, "日志资料关联测试").unwrap();
        let log = save_daily_log(&root, None, "2026-12-16", "核查日志", "").unwrap();
        let asset = asset_import::import_asset(&root, &source, "public", None).unwrap();
        link_asset_to_log(&root, &log.id, &asset.id).unwrap();
        assert_eq!(list_log_assets(&root, &log.id).unwrap().len(), 1);
        assert_eq!(list_asset_logs(&root, &asset.id).unwrap().len(), 1);
        unlink_asset_from_log(&root, &log.id, &asset.id).unwrap();
        assert!(list_log_assets(&root, &log.id).unwrap().is_empty());
    }

    #[test]
    fn validates_real_calendar_dates_and_leap_years() {
        assert!(is_valid_date("2024-02-29"));
        assert!(is_valid_date("2000-02-29"));
        assert!(is_valid_date("2026-12-16"));
        assert!(!is_valid_date("2025-02-29"));
        assert!(!is_valid_date("1900-02-29"));
        assert!(!is_valid_date("2026-04-31"));
        assert!(!is_valid_date("2026-13-01"));
        assert!(!is_valid_date("2026-00-10"));
        assert!(!is_valid_date("2026-2-01"));
        assert!(!is_valid_date("abcd-01-01"));
    }

    #[test]
    fn rejects_invalid_date_and_empty_title() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        project_store::create_project(&root, "日志校验测试").unwrap();
        assert!(save_daily_log(&root, None, "yesterday", "标题", "").is_err());
        assert!(save_daily_log(&root, None, "2026-12-16", " ", "").is_err());
    }
}
