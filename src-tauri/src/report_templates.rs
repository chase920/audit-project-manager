//! 成果模板、草稿与人工复核链（U6）。
//!
//! 在 develop 线的项目数据库（schema v5）上按需追加四张成果表：模板、模板版本、
//! 草稿、草稿事件。草稿正文只引用真实项目数据的计数，结论/金额/意见均为
//! 「待人工确认」占位；草稿必须经编制人确认并提交、再由独立复核人
//! （复核人 ≠ 编制人 / 提交人）复核通过后方可导出。所有复核事件只追加。

use crate::font_compat;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// schema v6 增量：四张成果表 + 事件只追加触发器。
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
CREATE TRIGGER IF NOT EXISTS report_drafts_no_delete
BEFORE DELETE ON report_drafts BEGIN
    SELECT RAISE(ABORT, '已生成的成果草稿禁止删除');
END;
"#;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_suffix() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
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
#[serde(rename_all = "camelCase")]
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
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftEvent {
    pub id: String,
    pub draft_id: String,
    pub event_type: String,
    pub actor: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReceipt {
    pub draft_id: String,
    pub docx_path: String,
    pub xlsx_path: String,
    pub markdown_path: String,
    pub package_path: String,
    pub manifest_sha256: String,
    pub file_count: usize,
}

/// 打开项目数据库（复用 develop 线的项目校验与迁移入口）。
pub fn open_db(project: &Path) -> Result<Connection, String> {
    let project_path = project
        .to_str()
        .ok_or_else(|| "项目路径必须是有效 UTF-8".to_string())?;
    // open_project 校验项目根目录、拒绝符号链接并应用 v1→v5 迁移。
    crate::project_store::open_project(project_path)?;
    let root = project
        .canonicalize()
        .map_err(|e| format!("无法访问项目目录：{e}"))?;
    let db_path = root.join(".audit").join("project.db");
    let metadata =
        fs::symlink_metadata(&db_path).map_err(|e| format!("无法读取项目数据库：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("项目数据库必须是普通文件，不能是符号链接。".into());
    }
    let db = Connection::open(&db_path).map_err(|e| format!("无法打开项目数据库：{e}"))?;
    db.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("启用 SQLite 外键失败：{e}"))?;
    db.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| format!("设置 SQLite 等待时间失败：{e}"))?;
    Ok(db)
}

/// 幂等地将 schema v6 的成果表应用到项目库（旧项目自愈迁移）。
/// 采用独立的 user_version 不受影响的建表方式：不修改 v5 版本号，只做
/// `CREATE TABLE IF NOT EXISTS`，因此不会破坏既有迁移链的可重放性。
pub fn ensure_schema(project: &Path) -> Result<(), String> {
    let db = open_db(project)?;
    db.execute_batch(SCHEMA_V6)
        .map_err(|e| format!("应用成果模板 schema 失败：{e}"))?;
    Ok(())
}

fn map_template(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReportTemplate> {
    let builtin: i64 = row.get(6)?;
    Ok(ReportTemplate {
        id: row.get(0)?,
        name: row.get(1)?,
        category: row.get(2)?,
        description: row.get(3)?,
        body_markdown: row.get(4)?,
        version: row.get(5)?,
        builtin: builtin != 0,
    })
}

fn map_draft(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReportDraft> {
    Ok(ReportDraft {
        id: row.get(0)?,
        template_id: row.get(1)?,
        template_version: row.get(2)?,
        title: row.get(3)?,
        content_markdown: row.get(4)?,
        sources_json: row.get(5)?,
        status: row.get(6)?,
        prepared_by: row.get(7)?,
        submitted_by: row.get(8)?,
        reviewed_by: row.get(9)?,
        review_note: row.get(10)?,
        sha256: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

const DRAFT_SELECT: &str =
    "SELECT id, template_id, template_version, title, content_markdown, sources_json,
     status, prepared_by, submitted_by, reviewed_by, review_note, sha256, created_at, updated_at
     FROM report_drafts";

/// 内置模板清单（首次读取时幂等创建）。
const BUILTIN_TEMPLATES: &[(&str, &str, &str, &str)] = &[
    (
        "tmpl-audit-conclusion",
        "审计结论报告",
        "结论类",
        "# 审计结论报告\n\n## 一、核查背景\n\n{{background}}\n\n## 二、核查方法\n\n{{method}}\n\n## 三、核查结论\n\n{{conclusion}}\n\n## 四、后续建议\n\n{{suggestion}}",
    ),
    (
        "tmpl-fund-check",
        "资金核查报告",
        "资金类",
        "# 资金核查报告\n\n## 一、核查范围\n\n{{scope}}\n\n## 二、金额核对\n\n{{amount}}\n\n## 三、发现问题\n\n{{findings}}\n\n## 四、处理意见\n\n{{opinion}}",
    ),
    (
        "tmpl-site-interview",
        "现场访谈纪要",
        "现场类",
        "# 现场访谈纪要\n\n## 一、访谈信息\n\n{{meta}}\n\n## 二、访谈内容\n\n{{content}}\n\n## 三、待跟进事项\n\n{{followup}}",
    ),
];

/// 幂等确保内置模板存在（不覆盖已有模板）。
pub fn ensure_builtin_templates(project: &Path) -> Result<usize, String> {
    ensure_schema(project)?;
    let db = open_db(project)?;
    let mut created = 0usize;
    let timestamp = now();
    for (id, name, category, body) in BUILTIN_TEMPLATES {
        let exists: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM report_templates WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists == 0 {
            db.execute(
                "INSERT INTO report_templates(id, name, category, description, body_markdown, version, builtin, created_at, updated_at)
                 VALUES (?1, ?2, ?3, '', ?4, 1, 1, ?5, ?5)",
                params![id, name, category, body, timestamp],
            )
            .map_err(|e| e.to_string())?;
            created += 1;
        }
    }
    Ok(created)
}

pub fn list_templates(project: &Path) -> Result<Vec<ReportTemplate>, String> {
    ensure_schema(project)?;
    let db = open_db(project)?;
    let mut stmt = db
        .prepare(
            "SELECT id, name, category, description, body_markdown, version, builtin, created_at
             FROM report_templates ORDER BY builtin DESC, name COLLATE NOCASE",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], map_template)
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// 创建或更新模板。内置模板禁止修改；更新时版本号递增并留快照。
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
    if name.chars().count() > 80 {
        return Err("模板名称不得超过 80 个字符".into());
    }
    let mut db = open_db(project)?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;

    let template_id = match id {
        Some(existing) => {
            if !valid_id(existing) {
                return Err("模板标识格式无效".into());
            }
            let builtin: i64 = tx
                .query_row(
                    "SELECT builtin FROM report_templates WHERE id=?1",
                    [existing],
                    |r| r.get(0),
                )
                .map_err(|_| "模板不存在".to_string())?;
            if builtin != 0 {
                return Err("内置模板禁止修改".into());
            }
            existing.to_string()
        }
        None => format!("tmpl-{}", unique_suffix()),
    };

    let existing_version: Option<i64> = tx
        .query_row(
            "SELECT version FROM report_templates WHERE id=?1",
            [&template_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let next_version = existing_version.unwrap_or(0) + 1;
    let timestamp = now();
    if existing_version.is_none() {
        tx.execute(
            "INSERT INTO report_templates(id, name, category, description, body_markdown, version, builtin, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?7)",
            params![template_id, name, category, description, body_markdown, next_version, timestamp],
        )
        .map_err(|e| e.to_string())?;
    } else {
        tx.execute(
            "UPDATE report_templates SET name=?2, category=?3, description=?4, body_markdown=?5,
             version=?6, updated_at=?7 WHERE id=?1",
            params![
                template_id,
                name,
                category,
                description,
                body_markdown,
                next_version,
                timestamp
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    let snapshot = serde_json::json!({
        "id": template_id, "name": name, "category": category,
        "description": description, "body_markdown": body_markdown,
        "version": next_version,
    })
    .to_string();
    tx.execute(
        "INSERT INTO report_template_versions(id, template_id, version, snapshot_json, change_note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            format!("tv-{template_id}-{next_version}"),
            template_id,
            next_version,
            snapshot,
            change_note,
            timestamp
        ],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;

    Ok(ReportTemplate {
        id: template_id,
        name: name.into(),
        category: category.into(),
        description: description.into(),
        body_markdown: body_markdown.into(),
        version: next_version,
        builtin: false,
    })
}

pub fn template_versions(project: &Path, template_id: &str) -> Result<Vec<String>, String> {
    ensure_schema(project)?;
    let db = open_db(project)?;
    let mut stmt = db
        .prepare(
            "SELECT snapshot_json FROM report_template_versions WHERE template_id=?1 ORDER BY version",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([template_id], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

fn append_event(
    connection: &Connection,
    draft_id: &str,
    event_type: &str,
    actor: &str,
    note: &str,
) -> Result<(), String> {
    connection
        .execute(
            "INSERT INTO report_draft_events(id, draft_id, event_type, actor, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                format!("ev-{}", unique_suffix()),
                draft_id,
                event_type,
                actor,
                note,
                now()
            ],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn table_count(db: &Connection, table: &str) -> i64 {
    // 表名来自固定常量，不拼接外部输入。
    db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap_or(0)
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
    if title.chars().count() > 120 {
        return Err("成果标题不得超过 120 个字符".into());
    }
    let prepared_by = prepared_by.trim();
    if prepared_by.is_empty() {
        return Err("编制人不能为空".into());
    }
    let mut db = open_db(project)?;
    let (version, body): (i64, String) = db
        .query_row(
            "SELECT version, body_markdown FROM report_templates WHERE id=?1",
            [template_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "模板不存在".to_string())?;

    let asset_count = table_count(&db, "assets");
    let log_count = table_count(&db, "audit_logs");
    let anomaly_count = table_count(&db, "anomalies");
    let sources = serde_json::json!({
        "assets": asset_count,
        "audit_logs": log_count,
        "anomalies": anomaly_count,
        "generated_at": now(),
    })
    .to_string();
    let content = format!(
        "{body}\n\n> 数据来源：资料 {asset_count} 份、日志 {log_count} 条、异常 {anomaly_count} 条。\n>\n> 结论、金额与意见均为「待人工确认」占位，须经复核后方可导出。\n\n- 核查结论：待人工确认\n- 涉及金额：待人工确认\n- 处理意见：待人工确认\n"
    );
    let digest = sha256_hex(content.as_bytes());
    let id = format!("draft-{}", unique_suffix());
    let timestamp = now();
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO report_drafts(id, template_id, template_version, title, content_markdown,
         sources_json, status, prepared_by, sha256, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'draft', ?7, ?8, ?9, ?9)",
        params![
            id,
            template_id,
            version,
            title,
            content,
            sources,
            prepared_by,
            digest,
            timestamp
        ],
    )
    .map_err(|e| e.to_string())?;
    append_event(&tx, &id, "created", prepared_by, "从模板与真实数据生成草稿")?;
    tx.commit().map_err(|e| e.to_string())?;

    Ok(ReportDraft {
        id,
        template_id: template_id.into(),
        template_version: version,
        title: title.into(),
        content_markdown: content,
        sources_json: sources,
        status: "draft".into(),
        prepared_by: prepared_by.into(),
        submitted_by: String::new(),
        reviewed_by: String::new(),
        review_note: String::new(),
        sha256: digest,
        created_at: timestamp.clone(),
        updated_at: timestamp,
    })
}

pub fn list_drafts(project: &Path) -> Result<Vec<ReportDraft>, String> {
    ensure_schema(project)?;
    let db = open_db(project)?;
    let mut stmt = db
        .prepare(&format!(
            "{DRAFT_SELECT} ORDER BY created_at DESC, rowid DESC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], map_draft).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

fn load_draft(db: &Connection, draft_id: &str) -> Result<ReportDraft, String> {
    db.query_row(
        &format!("{DRAFT_SELECT} WHERE id=?1"),
        [draft_id],
        map_draft,
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "草稿不存在".to_string())
}

/// 仅 draft 状态可编辑；提交后正文冻结。
pub fn update_draft(
    project: &Path,
    draft_id: &str,
    content: &str,
    editor: &str,
) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let editor = editor.trim();
    if editor.is_empty() {
        return Err("编辑人不能为空".into());
    }
    let mut db = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "draft" {
        return Err("仅草稿状态可编辑，提交后正文已冻结".into());
    }
    let digest = sha256_hex(content.as_bytes());
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET content_markdown=?2, sha256=?3, updated_at=?4 WHERE id=?1",
        params![draft_id, content, digest, now()],
    )
    .map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, "edited", editor, "编辑草稿正文")?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

/// 人工确认并冻结草稿：正文不得残留「待人工确认」占位，确认人必须是编制人本人。
pub fn confirm_draft(project: &Path, draft_id: &str, actor: &str) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let actor = actor.trim();
    if actor.is_empty() {
        return Err("确认人不能为空".into());
    }
    let mut db = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "draft" {
        return Err("仅草稿状态可确认".into());
    }
    if actor != draft.prepared_by {
        return Err("确认人必须是草稿的编制人".into());
    }
    if draft.content_markdown.contains("待人工确认") {
        return Err("仍存在「待人工确认」占位，请先补充结论/金额/意见".into());
    }
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET status='confirmed', updated_at=?2 WHERE id=?1",
        params![draft_id, now()],
    )
    .map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, "confirmed", actor, "编制人确认正文")?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

/// 提交复核：仅已确认草稿可提交，记录提交人。
pub fn submit_draft(
    project: &Path,
    draft_id: &str,
    submitter: &str,
) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let submitter = submitter.trim();
    if submitter.is_empty() {
        return Err("提交人不能为空".into());
    }
    let mut db = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "confirmed" {
        return Err("仅已确认草稿可提交复核".into());
    }
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET status='submitted', submitted_by=?2, updated_at=?3 WHERE id=?1",
        params![draft_id, submitter, now()],
    )
    .map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, "submitted", submitter, "提交独立复核")?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

/// 独立复核：复核人不得与编制人或提交人相同；仅已提交草稿可复核。
pub fn review_draft(
    project: &Path,
    draft_id: &str,
    reviewer: &str,
    approve: bool,
    note: &str,
) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let reviewer = reviewer.trim();
    if reviewer.is_empty() {
        return Err("复核人不能为空".into());
    }
    let mut db = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "submitted" {
        return Err("仅已提交草稿可复核".into());
    }
    if reviewer == draft.prepared_by || reviewer == draft.submitted_by {
        return Err("复核人不得与编制人或提交人相同".into());
    }
    if approve {
        crate::health_store::ensure_deliverable_contradictions_resolved(
            &project.to_string_lossy(),
            draft_id,
        )?;
    }
    let status = if approve { "approved" } else { "rejected" };
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET status=?2, reviewed_by=?3, review_note=?4, updated_at=?5 WHERE id=?1",
        params![draft_id, status, reviewer, note, now()],
    )
    .map_err(|e| e.to_string())?;
    append_event(
        &tx,
        draft_id,
        if approve { "approved" } else { "rejected" },
        reviewer,
        note,
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

/// 驳回后回到可编辑的草稿状态：复核结论为 rejected 时由编制人修订，
/// 重新确认/提交后再次复核；事件日志保留全部历史。
pub fn reopen_draft(project: &Path, draft_id: &str, actor: &str) -> Result<ReportDraft, String> {
    ensure_schema(project)?;
    let actor = actor.trim();
    if actor.is_empty() {
        return Err("操作人不能为空".into());
    }
    let mut db = open_db(project)?;
    let draft = load_draft(&db, draft_id)?;
    if draft.status != "rejected" {
        return Err("仅复核驳回的草稿可重新修订".into());
    }
    if actor != draft.prepared_by {
        return Err("仅编制人可重新修订草稿".into());
    }
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE report_drafts SET status='draft', submitted_by='', reviewed_by='', review_note='', updated_at=?2 WHERE id=?1",
        params![draft_id, now()],
    )
    .map_err(|e| e.to_string())?;
    append_event(&tx, draft_id, "reopened", actor, "复核驳回报编制人修订")?;
    tx.commit().map_err(|e| e.to_string())?;
    load_draft(&db, draft_id)
}

pub fn draft_events(project: &Path, draft_id: &str) -> Result<Vec<DraftEvent>, String> {
    ensure_schema(project)?;
    let db = open_db(project)?;
    let mut stmt = db
        .prepare(
            "SELECT id, draft_id, event_type, actor, note, created_at
             FROM report_draft_events WHERE draft_id=?1 ORDER BY created_at, id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([draft_id], |r| {
            Ok(DraftEvent {
                id: r.get(0)?,
                draft_id: r.get(1)?,
                event_type: r.get(2)?,
                actor: r.get(3)?,
                note: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// 字体兼容性探测报告（供 UI 展示回退提示）。
pub fn font_compatibility_report() -> Vec<font_compat::FontResolution> {
    let installed = font_compat::installed_fonts();
    let requested: Vec<String> = font_compat::FONT_ALIASES
        .iter()
        .map(|(alias, _)| alias.to_string())
        .collect();
    font_compat::resolve_fonts(&requested, &installed)
}

/// 导出层读取已通过复核的草稿。
pub(crate) fn approved_draft(db: &Connection, draft_id: &str) -> Result<ReportDraft, String> {
    let draft = load_draft(db, draft_id)?;
    if draft.status != "approved" {
        return Err("仅已通过独立复核的草稿可导出".into());
    }
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicU64;

    static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

    fn new_project(name: &str) -> (PathBuf, PathBuf) {
        let temp = std::env::temp_dir().join(format!(
            "apm-u6-template-{}-{}-{name}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        let root = temp.join("project");
        fs::create_dir_all(&root).unwrap();
        crate::project_store::initialize_project(
            &root.to_string_lossy(),
            "u6-templates",
            "成果模板测试",
            Some("2026 年度"),
            "标准 SQL",
            &[],
        )
        .unwrap();
        (temp, root)
    }

    fn clean(content: &str) -> String {
        content.replace("待人工确认", "已完成人工确认")
    }

    fn approved(root: &Path) -> ReportDraft {
        ensure_builtin_templates(root).unwrap();
        let draft = create_draft(root, "tmpl-audit-conclusion", "结论报告", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(root, &draft.id, "编制甲").unwrap();
        submit_draft(root, &draft.id, "编制甲").unwrap();
        review_draft(root, &draft.id, "复核乙", true, "复核通过").unwrap()
    }

    #[test]
    fn v01_ensure_schema_is_idempotent() {
        let (_temp, root) = new_project("schema-idem");
        ensure_schema(&root).unwrap();
        ensure_schema(&root).unwrap();
        let db = open_db(&root).unwrap();
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name LIKE 'report_%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 4);
    }

    #[test]
    fn v02_schema_keeps_project_migration_version() {
        let (_temp, root) = new_project("schema-version");
        ensure_schema(&root).unwrap();
        let db = open_db(&root).unwrap();
        let version: i64 = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(
            version,
            crate::project_store::current_schema_version(),
            "成果模板表并入统一迁移链后，user_version 与项目 schema 保持一致"
        );
        // 重新打开项目仍可走完整的 v1→v5 迁移路径。
        let (_temp2, root2) = new_project("schema-version-reopen");
        ensure_schema(&root2).unwrap();
        ensure_schema(&root2).unwrap();
        assert_eq!(
            crate::project_store::open_project(&root2.to_string_lossy())
                .unwrap()
                .name,
            "成果模板测试"
        );
    }

    #[test]
    fn v03_builtin_templates_created_once() {
        let (_temp, root) = new_project("builtin-once");
        assert_eq!(ensure_builtin_templates(&root).unwrap(), 3);
        assert_eq!(ensure_builtin_templates(&root).unwrap(), 0);
        assert_eq!(list_templates(&root).unwrap().len(), 3);
    }

    #[test]
    fn v04_builtin_template_rejects_modification() {
        let (_temp, root) = new_project("builtin-immutable");
        ensure_builtin_templates(&root).unwrap();
        let err = save_template(
            &root,
            Some("tmpl-audit-conclusion"),
            "改名",
            "",
            "",
            "body",
            "note",
        )
        .unwrap_err();
        assert!(err.contains("内置"));
    }

    #[test]
    fn v05_custom_template_version_increments() {
        let (_temp, root) = new_project("template-version");
        let t1 = save_template(&root, None, "自定义", "类", "描述", "V1", "初版").unwrap();
        let t2 = save_template(&root, Some(&t1.id), "自定义", "类", "描述", "V2", "修订").unwrap();
        assert_eq!(t1.version, 1);
        assert_eq!(t2.version, 2);
        assert_eq!(template_versions(&root, &t1.id).unwrap().len(), 2);
    }

    #[test]
    fn v06_template_name_required() {
        let (_temp, root) = new_project("template-name");
        assert!(save_template(&root, None, "  ", "", "", "", "").is_err());
        assert!(save_template(&root, None, &"长".repeat(81), "", "", "", "").is_err());
    }

    #[test]
    fn v07_invalid_template_id_rejected() {
        let (_temp, root) = new_project("template-id");
        assert!(save_template(&root, Some("bad id"), "名", "", "", "", "").is_err());
    }

    #[test]
    fn v08_draft_generation_uses_real_data() {
        let (temp, root) = new_project("draft-real-data");
        ensure_builtin_templates(&root).unwrap();
        let src = temp.join("evidence.txt");
        fs::write(&src, "证据").unwrap();
        crate::asset_store::import_asset(&root.to_string_lossy(), &src.to_string_lossy(), "公共")
            .unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "结论报告", "编制甲").unwrap();
        assert!(draft.sources_json.contains("\"assets\":1"));
        assert!(draft.sources_json.contains("\"audit_logs\":0"));
        assert_eq!(draft.status, "draft");
        assert_eq!(draft.prepared_by, "编制甲");
        assert!(draft.content_markdown.contains("待人工确认"));
    }

    #[test]
    fn v09_draft_requires_prepared_by() {
        let (_temp, root) = new_project("draft-author");
        ensure_builtin_templates(&root).unwrap();
        assert!(create_draft(&root, "tmpl-audit-conclusion", "标题", "  ").is_err());
        assert!(create_draft(&root, "tmpl-audit-conclusion", "  ", "编制甲").is_err());
        assert!(create_draft(&root, "tmpl-missing", "标题", "编制甲").is_err());
    }

    #[test]
    fn v10_draft_has_placeholder_until_confirmed() {
        let (_temp, root) = new_project("draft-placeholder");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        assert!(draft.content_markdown.contains("待人工确认"));
        assert!(confirm_draft(&root, &draft.id, "编制甲").is_err());
    }

    #[test]
    fn v11_confirm_after_filling_placeholders() {
        let (_temp, root) = new_project("draft-confirm");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        let confirmed = confirm_draft(&root, &draft.id, "编制甲").unwrap();
        assert_eq!(confirmed.status, "confirmed");
    }

    #[test]
    fn v12_frozen_draft_rejects_edit() {
        let (_temp, root) = new_project("draft-frozen");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        assert!(update_draft(&root, &draft.id, "篡改正文", "编制甲").is_err());
    }

    #[test]
    fn v13_submit_requires_confirmed() {
        let (_temp, root) = new_project("draft-submit-state");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        assert!(submit_draft(&root, &draft.id, "编制甲").is_err());
    }

    #[test]
    fn v14_submit_records_submitter() {
        let (_temp, root) = new_project("draft-submit");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        let submitted = submit_draft(&root, &draft.id, "编制甲").unwrap();
        assert_eq!(submitted.status, "submitted");
        assert_eq!(submitted.submitted_by, "编制甲");
    }

    #[test]
    fn v15_reviewer_cannot_equal_preparer() {
        let (_temp, root) = new_project("review-self");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "编制甲").unwrap();
        assert!(review_draft(&root, &draft.id, "编制甲", true, "").is_err());
    }

    #[test]
    fn v16_reviewer_cannot_equal_submitter() {
        let (_temp, root) = new_project("review-submitter");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "提交丙").unwrap();
        assert!(review_draft(&root, &draft.id, "提交丙", true, "").is_err());
    }

    #[test]
    fn v17_independent_reviewer_approves() {
        let (_temp, root) = new_project("review-approve");
        let approved = approved(&root);
        assert_eq!(approved.status, "approved");
        assert_eq!(approved.reviewed_by, "复核乙");
        assert_eq!(approved.review_note, "复核通过");
    }

    #[test]
    fn v18_reject_then_reopen_and_resubmit_flow() {
        let (_temp, root) = new_project("review-reject");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "编制甲").unwrap();
        let rejected = review_draft(&root, &draft.id, "复核乙", false, "需补充证据").unwrap();
        assert_eq!(rejected.status, "rejected");
        assert!(update_draft(&root, &draft.id, "修订", "编制甲").is_err());
        assert!(reopen_draft(&root, &draft.id, "复核乙").is_err());
        let reopened = reopen_draft(&root, &draft.id, "编制甲").unwrap();
        assert_eq!(reopened.status, "draft");
        let revised = format!("{content}\n\n补充：证据清单已更新。\n");
        update_draft(&root, &draft.id, &revised, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "编制甲").unwrap();
        let approved = review_draft(&root, &draft.id, "复核乙", true, "通过").unwrap();
        assert_eq!(approved.status, "approved");
        let kinds: Vec<String> = draft_events(&root, &draft.id)
            .unwrap()
            .into_iter()
            .map(|e| e.event_type)
            .collect();
        assert_eq!(
            kinds,
            [
                "created",
                "edited",
                "confirmed",
                "submitted",
                "rejected",
                "reopened",
                "edited",
                "confirmed",
                "submitted",
                "approved"
            ]
        );
    }

    #[test]
    fn v19_events_are_append_only() {
        let (_temp, root) = new_project("events-append");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        assert_eq!(draft_events(&root, &draft.id).unwrap().len(), 1);
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        assert_eq!(draft_events(&root, &draft.id).unwrap().len(), 2);
    }

    #[test]
    fn v20_event_table_rejects_update_and_delete() {
        let (_temp, root) = new_project("events-immutable");
        ensure_builtin_templates(&root).unwrap();
        let _draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let db = open_db(&root).unwrap();
        assert!(db
            .execute("UPDATE report_draft_events SET note='篡改'", [])
            .is_err());
        assert!(db.execute("DELETE FROM report_draft_events", []).is_err());
        assert!(db.execute("DELETE FROM report_drafts", []).is_err());
    }

    #[test]
    fn v21_confirm_requires_preparer_and_draft_state() {
        let (_temp, root) = new_project("confirm-actor");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        assert!(confirm_draft(&root, &draft.id, "他人").is_err());
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        assert!(confirm_draft(&root, &draft.id, "编制甲").is_err());
        assert!(update_draft(&root, &draft.id, "再改", "编制甲").is_err());
    }

    #[test]
    fn v22_draft_sha256_tracks_content_and_draft_survives_reopen() {
        let (_temp, root) = new_project("draft-digest");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        assert_eq!(draft.sha256.len(), 64);
        assert_eq!(draft.sha256, sha256_hex(draft.content_markdown.as_bytes()));
        let edited = update_draft(&root, &draft.id, "新的正文", "编制甲").unwrap();
        assert_eq!(edited.sha256, sha256_hex("新的正文".as_bytes()));
        assert_ne!(edited.sha256, draft.sha256);
        // 重新打开项目后草稿与事件仍在（不依赖 UI 会话状态）。
        let reread = list_drafts(&root).unwrap();
        assert_eq!(reread.len(), 1);
        assert_eq!(reread[0].content_markdown, "新的正文");
    }

    #[test]
    fn v23_export_gate_only_approved_drafts() {
        let (_temp, root) = new_project("export-gate");
        ensure_builtin_templates(&root).unwrap();
        let draft = create_draft(&root, "tmpl-audit-conclusion", "标题", "编制甲").unwrap();
        let db = open_db(&root).unwrap();
        assert!(approved_draft(&db, &draft.id).is_err());
        let content = clean(&draft.content_markdown);
        update_draft(&root, &draft.id, &content, "编制甲").unwrap();
        confirm_draft(&root, &draft.id, "编制甲").unwrap();
        submit_draft(&root, &draft.id, "编制甲").unwrap();
        assert!(approved_draft(&db, &draft.id).is_err());
        review_draft(&root, &draft.id, "复核乙", true, "通过").unwrap();
        assert_eq!(approved_draft(&db, &draft.id).unwrap().id, draft.id);
    }

    #[test]
    fn v24_open_db_rejects_relative_path_and_missing_db() {
        let (temp, _root) = new_project("db-guards");
        assert!(open_db(Path::new("relative/path")).is_err());
        let missing = temp.join("not-a-project");
        fs::create_dir_all(&missing).unwrap();
        assert!(open_db(&missing).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn v25_open_db_rejects_symlinked_project_root() {
        let (temp, root) = new_project("db-symlink");
        let link = temp.join("linked-project");
        std::os::unix::fs::symlink(&root, &link).unwrap();
        assert!(open_db(&link).is_err());
    }
}
