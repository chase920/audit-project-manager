//! 成果模板、草稿与人工复核链（U6）。
//!
//! 在现有项目库上追加 schema v6 四张表：模板、模板版本、草稿、草稿事件。
//! 草稿由真实项目数据生成，结论/金额/意见仅占位，必须经人工确认且由
//! 独立复核人（复核人 ≠ 编制人/提交人）复核后方可导出。所有事件只追加。

use crate::font_compat;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// schema v6 增量：四张表 + 事件只追加触发器。
const SCHEMA_V6: &str = r#"
CREATE TABLE IF NOT EXISTS report_templates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    body_markdown TEXT NOT NULL DEFAULT '',
    version INTEGER NOT NULL DEFAULT 1,
    builtin INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS report_template_versions (
    id TEXT PRIMARY KEY,
    template_id TEXT NOT NULL REFERENCES report_templates(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    snapshot_json TEXT NOT NULL,
    change_note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(template_id, version)
);
CREATE TABLE IF NOT EXISTS report_drafts (
    id TEXT PRIMARY KEY,
    template_id TEXT NOT NULL,
    template_version INTEGER NOT NULL,
    title TEXT NOT NULL,
    content_markdown TEXT NOT NULL DEFAULT '',
    sources_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'draft',
    prepared_by TEXT NOT NULL DEFAULT '',
    submitted_by TEXT NOT NULL DEFAULT '',
    reviewed_by TEXT NOT NULL DEFAULT '',
    review_note TEXT NOT NULL DEFAULT '',
    sha256 TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS report_draft_events (
    id TEXT PRIMARY KEY,
    draft_id TEXT NOT NULL REFERENCES report_drafts(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL,
    actor TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TRIGGER IF NOT EXISTS report_draft_events_no_update
BEFORE UPDATE ON report_draft_events BEGIN
    SELECT RAISE(ABORT, '复核事件只追加，禁止修改');
END;
CREATE TRIGGER IF NOT EXISTS report_draft_events_no_delete
BEFORE DELETE ON report_draft_events BEGIN
    SELECT RAISE(ABORT, '复核事件只追加，禁止删除');
END;
"#;

#[derive(Debug, Clone, serde::Serialize)]
pub struct ReportTemplate {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub body_markdown: String,
    pub version: i64,
    pub builtin: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ReportDraft {
    pub id: String,
    pub template_id: String,
    pub template_version: i64,
    pub title: String,
    pub content_markdown: String,
    pub sources_json: String,
    pub status: String,
    pub prepared_by: String,
    pub submitted_by: String,
    pub reviewed_by: String,
    pub review_note: String,
    pub sha256: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DraftEvent {
    pub id: String,
    pub draft_id: String,
    pub event_type: String,
    pub actor: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportReceipt {
    pub draft_id: String,
    pub docx_path: String,
    pub xlsx_path: String,
    pub markdown_path: String,
    pub package_path: String,
    pub manifest_sha256: String,
    pub file_count: usize,
}

fn unique_suffix() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{nanos:x}")
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn open_db(project: &Path) -> Result<(PathBuf, Connection), String> {
    if !project.is_absolute() {
        return Err("项目路径必须是绝对路径".into());
    }
    let root = project.canonicalize().map_err(|e| format!("无法访问项目目录：{e}"))?;
    let audit = root.join(".audit");
    if fs::symlink_metadata(&audit).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
        return Err("项目元数据目录不能是符号链接".into());
    }
    let db_path = audit.join("project.db");
    if fs::symlink_metadata(&db_path).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
        return Err("项目数据库不能是符号链接".into());
    }
    if !db_path.is_file() {
        return Err("项目数据库不存在".into());
    }
    let db = Connection::open(&db_path).map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(|e| e.to_string())?;
    Ok((root, db))
}

/// 幂等地将 schema v6 应用到项目库（旧项目自愈迁移）。
pub fn ensure_schema(project: &Path) -> Result<(), String> {
    let (_root, db) = open_db(project)?;
    db.execute_batch(SCHEMA_V6).map_err(|e| format!("应用成果模板 schema 失败：{e}"))?;
    db.execute(
        "INSERT OR IGNORE INTO schema_migrations(version) VALUES (6)", [],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

fn map_template(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReportTemplate> {
    let builtin: i64 = row.get(6)?;
    Ok(ReportTemplate {
        id: row.get(0)?, name: row.get(1)?, category: row.get(2)?,
        description: row.get(3)?, body_markdown: row.get(4)?, version: row.get(5)?,
        builtin: builtin != 0,
    })
}

fn map_draft(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReportDraft> {
    Ok(ReportDraft {
        id: row.get(0)?, template_id: row.get(1)?, template_version: row.get(2)?,
        title: row.get(3)?, content_markdown: row.get(4)?, sources_json: row.get(5)?,
        status: row.get(6)?, prepared_by: row.get(7)?, submitted_by: row.get(8)?,
        reviewed_by: row.get(9)?, review_note: row.get(10)?, sha256: row.get(11)?,
    })
}

/// 内置模板清单（首次读取时幂等创建）。
const BUILTIN_TEMPLATES: &[(&str, &str, &str, &str)] = &[
    ("tmpl-audit-conclusion", "审计结论报告", "结论类", "# 审计结论报告\n\n## 一、核查背景\n\n{{background}}\n\n## 二、核查方法\n\n{{method}}\n\n## 三、核查结论\n\n{{conclusion}}\n\n## 四、后续建议\n\n{{suggestion}}"),
    ("tmpl-fund-check", "资金核查报告", "资金类", "# 资金核查报告\n\n## 一、核查范围\n\n{{scope}}\n\n## 二、金额核对\n\n{{amount}}\n\n## 三、发现问题\n\n{{findings}}\n\n## 四、处理意见\n\n{{opinion}}"),
    ("tmpl-site-interview", "现场访谈纪要", "现场类", "# 现场访谈纪要\n\n## 一、访谈信息\n\n{{meta}}\n\n## 二、访谈内容\n\n{{content}}\n\n## 三、待跟进事项\n\n{{followup}}"),
];

/// 幂等确保内置模板存在（禁止覆盖用户同名自定义模板）。
pub fn ensure_builtin_templates(project: &Path) -> Result<usize, String> {
    ensure_schema(project)?;
    let (_root, db) = open_db(project)?;
    let mut created = 0usize;
    for (id, name, category, body) in BUILTIN_TEMPLATES {
        let exists: i64 = db.query_row(
            "SELECT COUNT(*) FROM report_templates WHERE id=?1", [id], |r| r.get(0),
        ).map_err(|e| e.to_string())?;
        if exists == 0 {
            db.execute(
                "INSERT INTO report_templates(id, name, category, description, body_markdown, version, builtin)
                 VALUES (?1, ?2, ?3, '', ?4, 1, 1)",
                params![id, name, category, body],
            ).map_err(|e| e.to_string())?;
            created += 1;
        }
    }
    Ok(created)
}

pub fn list_templates(project: &Path) -> Result<Vec<ReportTemplate>, String> {
    ensure_schema(project)?;
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT id, name, category, description, body_markdown, version, builtin, created_at
         FROM report_templates ORDER BY builtin DESC, name COLLATE NOCASE",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], map_template).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// 创建或更新模板。内置模板禁止修改正文；更新时版本号递增并留快照。
pub fn save_template(
    project: &Path,
    id: Option<&str>,
    name: &str,
    category: &str,
    description: &str,
    body_markdown: &str,
    change_note: &str,
) -> Result<ReportTemplate, String> {
    ensure_schema(project)?;
    let name = name.trim();
    if name.is_empty() {
        return Err("模板名称不能为空".into());
    }
    let (_root, mut db) = open_db(project)?;
    let tx = db.transaction().map_err(|e| e.to_string())?;

    let template_id = match id {
        Some(existing) => {
            if !valid_id(existing) {
                return Err("模板标识格式无效".into());
            }
            let builtin: i64 = tx.query_row(
                "SELECT builtin FROM report_templates WHERE id=?1", [existing],
                |r| r.get(0),
            ).map_err(|_| "模板不存在".to_string())?;
            if builtin != 0 {
                return Err("内置模板禁止修改".into());
            }
            existing.to_string()
        }
        None => format!("tmpl-{}", unique_suffix()),
    };

    let (version, created_at) = match tx.query_row(
        "SELECT version, created_at FROM report_templates WHERE id=?1", [&template_id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
    ) {
        Ok(existing) => existing,
        Err(_) => (0, String::new()),
    };
    let next_version = version + 1;
    if version == 0 {
        tx.execute(
            "INSERT INTO report_templates(id, name, category, description, body_markdown, version, builtin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![template_id, name, category, description, body_markdown, next_version],
        ).map_err(|e| e.to_string())?;
    } else {
        tx.execute(
            "UPDATE report_templates SET name=?2, category=?3, description=?4, body_markdown=?5,
             version=?6, updated_at=CURRENT_TIMESTAMP WHERE id=?1",
            params![template_id, name, category, description, body_markdown, next_version],
        ).map_err(|e| e.to_string())?;
    }
    let snapshot = serde_json::json!({
        "id": template_id, "name": name, "category": category,
        "description": description, "body_markdown": body_markdown,
        "version": next_version,
    }).to_string();
    tx.execute(
        "INSERT INTO report_template_versions(id, template_id, version, snapshot_json, change_note)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![format!("tv-{}-{}", template_id, next_version), template_id, next_version, snapshot, change_note],
    ).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;

    let _ = created_at;
    Ok(ReportTemplate {
        id: template_id, name: name.into(), category: category.into(),
        description: description.into(), body_markdown: body_markdown.into(),
        version: next_version, builtin: false,
    })
}

pub fn template_versions(project: &Path, template_id: &str) -> Result<Vec<String>, String> {
    ensure_schema(project)?;
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT snapshot_json FROM report_template_versions WHERE template_id=?1 ORDER BY version",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([template_id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn append_event(
    tx: &Connection, draft_id: &str, event_type: &str, actor: &str, note: &str,
) -> Result<(), String> {
    tx.execute(
        "INSERT INTO report_draft_events(id, draft_id, event_type, actor, note)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![format!("ev-{}", unique_suffix()), draft_id, event_type, actor, note],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

/// 从真实项目数据生成可编辑草稿。结论/金额/意见仅作待人工确认占位。
pub fn create_draft(
    project: &Path,
    template_id: &str,
    title: &str,
    prepared_by: &str,
) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let title = title.trim();
    if title.is_empty() {
        return Err("成果标题不能为空".into());
    }
    if prepared_by.trim().is_empty() {
        return Err("编制人不能为空".into());
    }
    let (_root, mut db) = open_db(project)?;
    let version: i64 = db.query_row(
        "SELECT version FROM report_templates WHERE id=?1", [template_id],
        |r| r.get(0),
    ).map_err(|_| "模板不存在".to_string())?;
    let body: String = db.query_row(
        "SELECT body_markdown FROM report_templates WHERE id=?1", [template_id],
        |r| r.get(0),
    ).map_err(|e| e.to_string())?;

    // 汇总真实数据来源计数（不复制正文，仅引用来源）。
    let asset_count: i64 = db.query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0)).unwrap_or(0);
    let log_count: i64 = db.query_row("SELECT COUNT(*) FROM daily_logs", [], |r| r.get(0)).unwrap_or(0);
    let anomaly_count: i64 = db.query_row("SELECT COUNT(*) FROM anomalies", [], |r| r.get(0)).unwrap_or(0);
    let sources = serde_json::json!({
        "assets": asset_count, "daily_logs": log_count, "anomalies": anomaly_count,
        "generated_at": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),
    }).to_string();

    let content = format!(
        "{}\n\n> 数据来源：资料 {} 份、日志 {} 条、异常 {} 条。\n>\n> 结论、金额与意见均为「待人工确认」占位，须经复核后方可导出。\n\n- 核查结论：待人工确认\n- 涉及金额：待人工确认\n- 处理意见：待人工确认\n",
        body, asset_count, log_count, anomaly_count
    );
    let digest = sha256_hex(content.as_bytes());
    let id = format!("draft-{}", unique_suffix());
    let tx = db.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO report_drafts(id, template_id, template_version, title, content_markdown,
         sources_json, status, prepared_by, sha256) VALUES (?1,?2,?3,?4,?5,?6,'draft',?7,?8)",
        params![id, template_id, version, title, content, sources, prepared_by, digest],
    ).map_err(|e| e.to_string())?;
    append_event(&tx, &id, "created", prepared_by, "从模板与真实数据生成草稿")?;
    tx.commit().map_err(|e| e.to_string())?;

    Ok(ReportDraft {
        id, template_id: template_id.into(), template_version: version,
        title: title.into(), content_markdown: content, sources_json: sources,
        status: "draft".into(), prepared_by: prepared_by.into(), submitted_by: String::new(),
        reviewed_by: String::new(), review_note: String::new(), sha256: digest,
    })
}

pub fn list_drafts(project: &Path) -> Result<Vec<ReportDraft>, String> {
    ensure_schema(project)?;
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT id, template_id, template_version, title, content_markdown, sources_json,
         status, prepared_by, submitted_by, reviewed_by, review_note, sha256
         FROM report_drafts ORDER BY created_at DESC",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], map_draft).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn load_draft(db: &Connection, draft_id: &str) -> Result<ReportDraft, String> {
    db.query_row(
        "SELECT id, template_id, template_version, title, content_markdown, sources_json,
         status, prepared_by, submitted_by, reviewed_by, review_note, sha256
         FROM report_drafts WHERE id=?1", [draft_id], map_draft,
    ).map_err(|e| format!("草稿不存在：{e}"))
}

/// 仅 draft 状态可编辑；提交后冻结正文。
pub fn update_draft(project: &Path, draft_id: &str, content: &str, editor: &str) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let (_root, mut db) = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "draft" {
        return Err("仅草稿状态可编辑，提交后正文已冻结".into());
    }
    if editor.trim().is_empty() {
        return Err("编辑人不能为空".into());
    }
    let digest = sha256_hex(content.as_bytes());
    let tx = db.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET content_markdown=?2, sha256=?3, updated_at=CURRENT_TIMESTAMP WHERE id=?1",
        params![draft_id, content, digest],
    ).map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, "edited", editor, "编辑草稿正文")?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

/// 人工确认并冻结草稿：编制人确认后方可提交复核。
pub fn confirm_draft(project: &Path, draft_id: &str, actor: &str) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let (_root, mut db) = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "draft" {
        return Err("仅草稿状态可确认".into());
    }
    if actor.trim().is_empty() {
        return Err("确认人不能为空".into());
    }
    if draft.content_markdown.contains("待人工确认") {
        return Err("仍存在「待人工确认」占位，请先补充结论/金额/意见".into());
    }
    let tx = db.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET status='confirmed', updated_at=CURRENT_TIMESTAMP WHERE id=?1",
        [draft_id],
    ).map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, "confirmed", actor, "编制人确认正文")?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

/// 提交复核：仅已确认草稿可提交，记录提交人。
pub fn submit_draft(project: &Path, draft_id: &str, submitter: &str) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let (_root, mut db) = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "confirmed" {
        return Err("仅已确认草稿可提交复核".into());
    }
    if submitter.trim().is_empty() {
        return Err("提交人不能为空".into());
    }
    let tx = db.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET status='submitted', submitted_by=?2, updated_at=CURRENT_TIMESTAMP WHERE id=?1",
        params![draft_id, submitter],
    ).map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, "submitted", submitter, "提交独立复核")?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

/// 独立复核：复核人不得与编制人或提交人相同；仅已提交草稿可复核。
pub fn review_draft(
    project: &Path, draft_id: &str, reviewer: &str, approve: bool, note: &str,
) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let (_root, mut db) = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "submitted" {
        return Err("仅已提交草稿可复核".into());
    }
    if reviewer.trim().is_empty() {
        return Err("复核人不能为空".into());
    }
    if reviewer == draft.prepared_by || reviewer == draft.submitted_by {
        return Err("复核人不得与编制人或提交人相同".into());
    }
    let status = if approve { "approved" } else { "rejected" };
    let tx = db.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET status=?2, reviewed_by=?3, review_note=?4, updated_at=CURRENT_TIMESTAMP WHERE id=?1",
        params![draft_id, status, reviewer, note],
    ).map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, if approve { "approved" } else { "rejected" }, reviewer, note)?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

pub fn draft_events(project: &Path, draft_id: &str) -> Result<Vec<DraftEvent>, String> {
    ensure_schema(project)?;
    let (_root, db) = open_db(project)?;
    let mut stmt = db.prepare(
        "SELECT id, draft_id, event_type, actor, note, created_at
         FROM report_draft_events WHERE draft_id=?1 ORDER BY created_at, id",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([draft_id], |r| Ok(DraftEvent {
        id: r.get(0)?, draft_id: r.get(1)?, event_type: r.get(2)?,
        actor: r.get(3)?, note: r.get(4)?, created_at: r.get(5)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// 字体兼容性探测报告（供 UI 展示回退提示）。
pub fn font_compatibility_report() -> Vec<font_compat::FontResolution> {
    let installed = font_compat::installed_fonts();
    let requested: Vec<String> = font_compat::FONT_ALIASES
        .iter().map(|(alias, _)| alias.to_string()).collect();
    font_compat::resolve_fonts(&requested, &installed)
}

// 导出相关实现在 report_export.rs 中（同 crate 模块）。

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;

    fn new_project(parent: &Path, name: &str) -> PathBuf {
        let root = parent.join(name);
        project_store::create_project(&root, name).unwrap();
        root
    }

    fn clean(content: &str, _by: &str, _submitter: &str, _reviewer: &str) -> String {
        content.replace("待人工确认", "已完成人工确认")
            .replace("{{conclusion}}", "核查结论明确")
    }

    #[test]
    fn v01_ensure_schema_is_idempotent() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "schema-v6");
        ensure_schema(&root).unwrap();
        ensure_schema(&root).unwrap();
        let (_r, db) = open_db(&root).unwrap();
        let count: i64 = db.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name LIKE 'report_%'",
            [], |r| r.get(0),
        ).unwrap();
        assert_eq!(count, 4);
    }

    #[test]
    fn v02_schema_migration_recorded() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "schema-record");
        ensure_schema(&root).unwrap();
        let (_r, db) = open_db(&root).unwrap();
        let v: i64 = db.query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version=6", [], |r| r.get(0),
        ).unwrap();
        assert_eq!(v, 1);
    }

    #[test]
    fn v03_builtin_templates_created_once() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "builtin-templates");
        assert_eq!(ensure_builtin_templates(&root).unwrap(), 3);
        assert_eq!(ensure_builtin_templates(&root).unwrap(), 0);
        assert_eq!(list_templates(&root).unwrap().len(), 3);
    }

    #[test]
    fn v04_builtin_template_rejects_modification() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "builtin-immutable");
        ensure_builtin_templates(&root).unwrap();
        let err = save_template(&root, Some("tmpl-audit-conclusion"), "改名", "", "", "body", " note").unwrap_err();
        assert!(err.contains("内置"));
    }

    #[test]
    fn v05_custom_template_version_increments() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "template-version");
        let t1 = save_template(&root, None, "自定义", "类", "描述", "V1", "初版").unwrap();
        let t2 = save_template(&root, Some(&t1.id), "自定义", "类", "描述", "V2", "修订").unwrap();
        assert_eq!(t1.version, 1);
        assert_eq!(t2.version, 2);
        assert_eq!(template_versions(&root, &t1.id).unwrap().len(), 2);
    }

    #[test]
    fn v06_template_name_required() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "template-name");
        assert!(save_template(&root, None, "  ", "", "", "", "").is_err());
    }

    #[test]
    fn v07_invalid_template_id_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "template-id");
        assert!(save_template(&root, Some("bad id"), "名", "", "", "", "").is_err());
    }

    #[test]
    fn v08_draft_generation_uses_real_data() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "draft-real-data");
        ensure_builtin_templates(&root).unwrap();
        let src = temp.path().join("evidence.txt");
        fs::write(&src, "证据").unwrap();
        crate::asset_import::import_asset(&root, &src, "public", None).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "结论报告", "编制甲").unwrap();
        assert!(draft.sources_json.contains("\"assets\":1"));
        assert_eq!(draft.status, "draft");
        assert_eq!(draft.prepared_by, "编制甲");
    }

    #[test]
    fn v09_draft_requires_prepared_by() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "draft-author");
        ensure_builtin_templates(&root).unwrap();
        assert!(create_draft(&root, "tmpl-audit-conclusion", "标题", "  ").is_err());
    }

    #[test]
    fn v10_draft_has_placeholder_until_confirmed() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "draft-placeholder");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        assert!(draft.content_markdown.contains("待人工确认"));
        assert!(confirm_draft(&root, &draft.id, "编制甲").is_err());
    }

    #[test]
    fn v11_confirm_after_filling_placeholders() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "draft-confirm");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        let confirmed = confirm_draft(&root, &draft.id, "编制甲").unwrap();
        assert_eq!(confirmed.status, "confirmed");
    }

    #[test]
    fn v12_frozen_draft_rejects_edit() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "draft-frozen");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        assert!(update_draft(&root, &draft.id, "篡改正文", "编制甲").is_err());
    }

    #[test]
    fn v13_submit_requires_confirmed() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "draft-submit-state");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        assert!(submit_draft(&root, &draft.id, "编制甲").is_err());
    }

    #[test]
    fn v14_submit_records_submitter() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "draft-submit");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        let submitted = submit_draft(&root, &draft.id, "编制甲").unwrap();
        assert_eq!(submitted.status, "submitted");
        assert_eq!(submitted.submitted_by, "编制甲");
    }

    #[test]
    fn v15_reviewer_cannot_equal_preparer() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "review-self");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "编制甲").unwrap();
        assert!(review_draft(&root, &draft.id, "编制甲", true, "").is_err());
    }

    #[test]
    fn v16_reviewer_cannot_equal_submitter() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "review-submitter");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "提交丙").unwrap();
        assert!(review_draft(&root, &draft.id, "提交丙", true, "").is_err());
    }

    #[test]
    fn v17_independent_reviewer_approves() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "review-approve");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "编制甲").unwrap();
        let approved = review_draft(&root, &draft.id, "复核乙", true, "复核通过").unwrap();
        assert_eq!(approved.status, "approved");
        assert_eq!(approved.reviewed_by, "复核乙");
    }

    #[test]
    fn v18_reject_and_resubmit_flow() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "review-reject");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "编制甲").unwrap();
        let rejected = review_draft(&root, &draft.id, "复核乙", false, "需补充证据").unwrap();
        assert_eq!(rejected.status, "rejected");
    }

    #[test]
    fn v19_events_are_append_only() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "events-append");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        assert_eq!(draft_events(&root, &draft.id).unwrap().len(), 1);
        let content = clean(&draft.content_markdown, "编制甲", "编制甲", "复核乙");
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        assert_eq!(draft_events(&root, &draft.id).unwrap().len(), 2);
    }

    #[test]
    fn v20_event_table_rejects_update() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "events-immutable");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let (_r, db) = open_db(&root).unwrap();
        assert!(db.execute("UPDATE report_draft_events SET note='篡改'", []).is_err());
        assert!(db.execute("DELETE FROM report_draft_events", []).is_err());
        let _ = draft;
    }
}
