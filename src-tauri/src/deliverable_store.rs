use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const MAX_TEMPLATE_BYTES: usize = 256 * 1024;
const MAX_DRAFT_BYTES: usize = 1024 * 1024;

fn now() -> String {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().to_string()
}

fn id(prefix: &str) -> String {
    format!("{prefix}-{}-{}", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

fn project_db(project_path: &str) -> Result<Connection, String> {
    crate::project_store::open_project(project_path)?;
    let root = Path::new(project_path);
    let metadata = std::fs::symlink_metadata(root).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let database = root.canonicalize().map_err(|error| error.to_string())?.join(".audit").join("project.db");
    let metadata = std::fs::symlink_metadata(&database).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    let connection = Connection::open(database).map_err(|error| error.to_string())?;
    connection.pragma_update(None, "foreign_keys", "ON").map_err(|error| error.to_string())?;
    connection.busy_timeout(std::time::Duration::from_secs(5)).map_err(|error| error.to_string())?;
    Ok(connection)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableTemplateInput {
    pub name: String,
    pub output_format: String,
    pub fields_json: String,
    pub template_content: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableTemplateRecord {
    pub id: String,
    pub name: String,
    pub output_format: String,
    pub version_no: u32,
    pub fields_json: String,
    pub template_content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableSourceInput {
    pub source_type: String,
    pub source_id: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableDraftRecord {
    pub id: String,
    pub template_id: String,
    pub template_version_no: u32,
    pub title: String,
    pub status: String,
    pub content_markdown: String,
    pub created_at: String,
    pub updated_at: String,
    pub reviewed_at: Option<String>,
    pub confirmed_at: Option<String>,
    pub source_count: usize,
}

fn validate_template(input: &DeliverableTemplateInput) -> Result<(), String> {
    if input.name.trim().is_empty() || input.name.chars().count() > 120 {
        return Err("成果模板名称不能为空且不得超过 120 个字符。".into());
    }
    if !matches!(input.output_format.as_str(), "markdown" | "docx" | "xlsx") {
        return Err("成果模板格式仅支持 markdown、docx、xlsx。".into());
    }
    let fields: serde_json::Value = serde_json::from_str(&input.fields_json)
        .map_err(|error| format!("字段映射 JSON 无效：{error}"))?;
    if !fields.is_object() {
        return Err("字段映射必须是 JSON 对象。".into());
    }
    if input.template_content.len() > MAX_TEMPLATE_BYTES {
        return Err("模板正文不得超过 256 KiB。".into());
    }
    Ok(())
}

pub fn create_template(project_path: &str, input: &DeliverableTemplateInput) -> Result<DeliverableTemplateRecord, String> {
    validate_template(input)?;
    let connection = project_db(project_path)?;
    let timestamp = now();
    let template_id = id("deliverable-template");
    connection.execute(
        "INSERT INTO deliverable_templates (id, name, output_format, version_no, fields_json, template_content, created_at, updated_at)
         VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6, ?6)",
        params![template_id, input.name.trim(), input.output_format, input.fields_json, input.template_content, timestamp],
    ).map_err(|error| format!("创建成果模板失败：{error}"))?;
    Ok(DeliverableTemplateRecord {
        id: template_id, name: input.name.trim().to_string(), output_format: input.output_format.clone(),
        version_no: 1, fields_json: input.fields_json.clone(), template_content: input.template_content.clone(),
        created_at: timestamp.clone(), updated_at: timestamp,
    })
}

pub fn list_templates(project_path: &str) -> Result<Vec<DeliverableTemplateRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection.prepare(
        "SELECT id, name, output_format, version_no, fields_json, template_content, created_at, updated_at
         FROM deliverable_templates ORDER BY updated_at DESC, name"
    ).map_err(|error| error.to_string())?;
    statement.query_map([], |row| Ok(DeliverableTemplateRecord {
        id: row.get(0)?, name: row.get(1)?, output_format: row.get(2)?, version_no: row.get(3)?,
        fields_json: row.get(4)?, template_content: row.get(5)?, created_at: row.get(6)?, updated_at: row.get(7)?,
    })).map_err(|error| error.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|error| error.to_string())
}

fn source_snapshot(connection: &Connection, source_type: &str, source_id: &str) -> Result<(Option<String>, Option<u32>, String, String), String> {
    let snapshot = match source_type {
        "asset" => connection.query_row(
            "SELECT a.id, a.original_name, a.relative_path, a.size_bytes, a.sha256, a.category, a.metadata_json,
                    v.id, v.version_no, v.relative_path
             FROM assets a LEFT JOIN asset_versions v
               ON v.id = (SELECT id FROM asset_versions WHERE asset_id = a.id ORDER BY version_no DESC LIMIT 1)
             WHERE a.id = ?1",
            [source_id],
            |row| Ok(serde_json::json!({
                "id": row.get::<_, String>(0)?, "name": row.get::<_, String>(1)?,
                "path": row.get::<_, String>(2)?, "sizeBytes": row.get::<_, i64>(3)?,
                "sha256": row.get::<_, String>(4)?, "category": row.get::<_, String>(5)?,
                "metadata": row.get::<_, String>(6)?,
                "versionId": row.get::<_, Option<String>>(7)?,
                "versionNo": row.get::<_, Option<u32>>(8)?,
                "versionPath": row.get::<_, Option<String>>(9)?
            })),
        ).optional().map_err(|error| error.to_string())?
            .ok_or_else(|| "成果来源资料不存在。".to_string())?,
        "log" => connection.query_row(
            "SELECT id, log_date, title, category, tags_json, body_markdown FROM audit_logs WHERE id = ?1",
            [source_id],
            |row| Ok(serde_json::json!({
                "id": row.get::<_, String>(0)?, "date": row.get::<_, String>(1)?,
                "title": row.get::<_, String>(2)?, "category": row.get::<_, String>(3)?,
                "tags": row.get::<_, String>(4)?, "body": row.get::<_, String>(5)?
            })),
        ).optional().map_err(|error| error.to_string())?
            .ok_or_else(|| "成果来源检查日志不存在。".to_string())?,
        "sql" => connection.query_row(
            "SELECT s.id, s.title, s.current_version_id, v.version_no, v.content, v.content_sha256
             FROM sql_scripts s LEFT JOIN sql_script_versions v ON v.id = s.current_version_id
             WHERE s.id = ?1",
            [source_id],
            |row| Ok(serde_json::json!({
                "id": row.get::<_, String>(0)?, "title": row.get::<_, String>(1)?,
                "versionId": row.get::<_, Option<String>>(2)?, "versionNo": row.get::<_, Option<u32>>(3)?,
                "content": row.get::<_, Option<String>>(4)?, "contentSha256": row.get::<_, Option<String>>(5)?
            })),
        ).optional().map_err(|error| error.to_string())?
            .ok_or_else(|| "成果来源 SQL 脚本不存在。".to_string())?,
        "anomaly" => connection.query_row(
            "SELECT id, issue_number, title, category, status, description, resolution, review_note
             FROM anomalies WHERE id = ?1",
            [source_id],
            |row| Ok(serde_json::json!({
                "id": row.get::<_, String>(0)?, "issueNumber": row.get::<_, String>(1)?,
                "title": row.get::<_, String>(2)?, "category": row.get::<_, String>(3)?,
                "status": row.get::<_, String>(4)?, "description": row.get::<_, String>(5)?,
                "resolution": row.get::<_, String>(6)?, "reviewNote": row.get::<_, String>(7)?
            })),
        ).optional().map_err(|error| error.to_string())?
            .ok_or_else(|| "成果来源异常事项不存在。".to_string())?,
        _ => return Err("成果来源类型仅支持 asset、log、sql、anomaly。".into()),
    };
    let version_id = snapshot.get("versionId").and_then(serde_json::Value::as_str).map(str::to_string);
    let version_no = snapshot.get("versionNo").and_then(serde_json::Value::as_u64).map(|value| value as u32);
    let relative_path = snapshot.get("versionPath").or_else(|| snapshot.get("path")).and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
    let json = serde_json::to_string(&snapshot).map_err(|error| error.to_string())?;
    let sha = format!("{:x}", Sha256::digest(json.as_bytes()));
    Ok((version_id, version_no, relative_path, json + "|" + &sha))
}

pub fn create_draft(
    project_path: &str,
    template_id: &str,
    title: &str,
    content_markdown: &str,
    sources: &[DeliverableSourceInput],
) -> Result<DeliverableDraftRecord, String> {
    if title.trim().is_empty() || title.chars().count() > 160 {
        return Err("成果草稿标题不能为空且不得超过 160 个字符。".into());
    }
    if content_markdown.len() > MAX_DRAFT_BYTES {
        return Err("成果草稿正文不得超过 1 MiB。".into());
    }
    if sources.len() > 100 {
        return Err("单份成果草稿最多关联 100 个来源。".into());
    }
    let mut connection = project_db(project_path)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let template_version: u32 = transaction.query_row(
        "SELECT version_no FROM deliverable_templates WHERE id = ?1",
        [template_id], |row| row.get(0)
    ).optional().map_err(|error| error.to_string())?
        .ok_or_else(|| "成果模板不存在。".to_string())?;
    let draft_id = id("deliverable-draft");
    let timestamp = now();
    transaction.execute(
        "INSERT INTO deliverable_drafts (id, template_id, template_version_no, title, status, content_markdown, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'draft', ?5, ?6, ?6)",
        params![draft_id, template_id, template_version, title.trim(), content_markdown, timestamp],
    ).map_err(|error| error.to_string())?;
    let mut unique = std::collections::BTreeSet::new();
    for source in sources {
        if !unique.insert((source.source_type.as_str(), source.source_id.as_str())) {
            return Err("成果来源不能重复关联。".into());
        }
        let (version_id, version_no, relative_path, snapshot_with_hash) =
            source_snapshot(&transaction, &source.source_type, &source.source_id)?;
        let (snapshot_json, source_sha256) = snapshot_with_hash.rsplit_once('|')
            .ok_or_else(|| "生成成果来源快照失败。".to_string())?;
        transaction.execute(
            "INSERT INTO deliverable_sources
             (id, draft_id, source_type, source_id, source_version_id, source_version_no, source_relative_path, source_sha256, snapshot_json, captured_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id("deliverable-source"), draft_id, source.source_type, source.source_id,
                version_id, version_no, relative_path, source_sha256, snapshot_json, timestamp],
        ).map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(DeliverableDraftRecord {
        id: draft_id, template_id: template_id.to_string(), template_version_no: template_version,
        title: title.trim().to_string(), status: "draft".into(), content_markdown: content_markdown.to_string(),
        created_at: timestamp.clone(), updated_at: timestamp, reviewed_at: None, confirmed_at: None,
        source_count: sources.len(),
    })
}

pub fn get_draft(project_path: &str, draft_id: &str) -> Result<DeliverableDraftRecord, String> {
    let connection = project_db(project_path)?;
    connection.query_row(
        "SELECT d.id, d.template_id, d.template_version_no, d.title, d.status, d.content_markdown,
                d.created_at, d.updated_at, d.reviewed_at, d.confirmed_at,
                (SELECT COUNT(*) FROM deliverable_sources s WHERE s.draft_id = d.id)
         FROM deliverable_drafts d WHERE d.id = ?1",
        [draft_id],
        |row| Ok(DeliverableDraftRecord {
            id: row.get(0)?, template_id: row.get(1)?, template_version_no: row.get(2)?,
            title: row.get(3)?, status: row.get(4)?, content_markdown: row.get(5)?,
            created_at: row.get(6)?, updated_at: row.get(7)?, reviewed_at: row.get(8)?,
            confirmed_at: row.get(9)?, source_count: row.get::<_, i64>(10)?.max(0) as usize,
        }),
    ).map_err(|error| format!("读取成果草稿失败：{error}"))
}

pub fn update_draft(project_path: &str, draft_id: &str, title: &str, content_markdown: &str) -> Result<DeliverableDraftRecord, String> {
    if title.trim().is_empty() || title.chars().count() > 160 || content_markdown.len() > MAX_DRAFT_BYTES {
        return Err("成果草稿标题或正文超出限制。".into());
    }
    let connection = project_db(project_path)?;
    let changed = connection.execute(
        "UPDATE deliverable_drafts SET title = ?1, content_markdown = ?2, updated_at = ?3
         WHERE id = ?4 AND status = 'draft'",
        params![title.trim(), content_markdown, now(), draft_id],
    ).map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("草稿不存在，或已进入复核状态而不可直接修改。".into());
    }
    get_draft(project_path, draft_id)
}

pub fn transition_draft(project_path: &str, draft_id: &str, to_status: &str) -> Result<DeliverableDraftRecord, String> {
    let timestamp = now();
    let mut connection = project_db(project_path)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let current: String = transaction.query_row(
        "SELECT status FROM deliverable_drafts WHERE id = ?1", [draft_id], |row| row.get(0)
    ).optional().map_err(|error| error.to_string())?
        .ok_or_else(|| "成果草稿不存在。".to_string())?;
    let sql = match (current.as_str(), to_status) {
        ("draft", "reviewed") => "UPDATE deliverable_drafts SET status='reviewed', reviewed_at=?1, updated_at=?1 WHERE id=?2",
        ("reviewed", "confirmed") => "UPDATE deliverable_drafts SET status='confirmed', confirmed_at=?1, updated_at=?1 WHERE id=?2",
        _ => return Err(format!("不允许成果草稿状态从 {current} 变更为 {to_status}。")),
    };
    let changed = transaction.execute(sql, params![timestamp, draft_id]).map_err(|error| error.to_string())?;
    if changed != 1 { return Err("成果草稿状态已被其他操作更新，请刷新后重试。".into()); }
    transaction.commit().map_err(|error| error.to_string())?;
    get_draft(project_path, draft_id)
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

    fn project() -> PathBuf {
        let path = std::env::temp_dir().join(format!("apm-deliverable-{}-{}", std::process::id(), NEXT_TEST.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&path).unwrap();
        crate::project_store::initialize_project(path.to_str().unwrap(), "deliverable-test", "成果测试", None, "标准 SQL", &[]).unwrap();
        path
    }

    fn template() -> DeliverableTemplateInput {
        DeliverableTemplateInput { name: "审计报告草稿".into(), output_format: "docx".into(), fields_json: r#"{"title":{"required":true}}"#.into(), template_content: "# {{title}}\n\n{{body}}".into() }
    }

    #[test] fn creates_template_version_one() {
        let p=project(); let t=create_template(p.to_str().unwrap(), &template()).unwrap();
        assert_eq!(t.version_no,1); assert_eq!(list_templates(p.to_str().unwrap()).unwrap().len(),1); fs::remove_dir_all(p).unwrap();
    }
    #[test] fn rejects_blank_template_name() { let p=project(); let mut t=template(); t.name=" ".into(); assert!(create_template(p.to_str().unwrap(),&t).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_overlong_template_name() { let p=project(); let mut t=template(); t.name="x".repeat(121); assert!(create_template(p.to_str().unwrap(),&t).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_unsupported_output_format() { let p=project(); let mut t=template(); t.output_format="exe".into(); assert!(create_template(p.to_str().unwrap(),&t).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_invalid_fields_json() { let p=project(); let mut t=template(); t.fields_json="{".into(); assert!(create_template(p.to_str().unwrap(),&t).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_non_object_fields_json() { let p=project(); let mut t=template(); t.fields_json="[]".into(); assert!(create_template(p.to_str().unwrap(),&t).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_oversized_template() { let p=project(); let mut t=template(); t.template_content="x".repeat(MAX_TEMPLATE_BYTES+1); assert!(create_template(p.to_str().unwrap(),&t).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_blank_draft_title() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); assert!(create_draft(p.to_str().unwrap(),&t.id," ","body",&[]).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_missing_template() { let p=project(); assert!(create_draft(p.to_str().unwrap(),"missing","title","body",&[]).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn creates_draft_with_template_version_snapshot() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); assert_eq!(d.template_version_no,1); assert_eq!(d.status,"draft"); fs::remove_dir_all(p).unwrap(); }
    #[test] fn retrieves_draft_source_count() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); assert_eq!(get_draft(p.to_str().unwrap(),&d.id).unwrap().source_count,0); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_oversized_draft() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿",&"x".repeat(MAX_DRAFT_BYTES+1),&[]).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_more_than_one_hundred_sources() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let s=vec![DeliverableSourceInput{source_type:"asset".into(),source_id:"x".into()};101]; assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&s).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_duplicate_sources() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let s=vec![DeliverableSourceInput{source_type:"asset".into(),source_id:"x".into()};2]; assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&s).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_unknown_source_type() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let s=vec![DeliverableSourceInput{source_type:"unknown".into(),source_id:"x".into()}]; assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&s).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_missing_source_record() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let s=vec![DeliverableSourceInput{source_type:"asset".into(),source_id:"missing".into()}]; assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&s).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn edits_draft_while_in_draft_state() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); assert_eq!(update_draft(p.to_str().unwrap(),&d.id,"新标题","新正文").unwrap().title,"新标题"); fs::remove_dir_all(p).unwrap(); }
    #[test] fn cannot_edit_after_review() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); transition_draft(p.to_str().unwrap(),&d.id,"reviewed").unwrap(); assert!(update_draft(p.to_str().unwrap(),&d.id,"新标题","新正文").is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn moves_draft_to_reviewed() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); assert_eq!(transition_draft(p.to_str().unwrap(),&d.id,"reviewed").unwrap().status,"reviewed"); fs::remove_dir_all(p).unwrap(); }
    #[test] fn confirms_reviewed_draft() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); transition_draft(p.to_str().unwrap(),&d.id,"reviewed").unwrap(); assert_eq!(transition_draft(p.to_str().unwrap(),&d.id,"confirmed").unwrap().status,"confirmed"); fs::remove_dir_all(p).unwrap(); }
    #[test] fn cannot_skip_review() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); assert!(transition_draft(p.to_str().unwrap(),&d.id,"confirmed").is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn cannot_reopen_confirmed_draft() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); transition_draft(p.to_str().unwrap(),&d.id,"reviewed").unwrap(); transition_draft(p.to_str().unwrap(),&d.id,"confirmed").unwrap(); assert!(transition_draft(p.to_str().unwrap(),&d.id,"draft").is_err()); fs::remove_dir_all(p).unwrap(); }

    #[test] fn rejects_template_name_over_120_unicode_chars() { let p=project(); let mut t=template(); t.name="审".repeat(121); assert!(create_template(p.to_str().unwrap(),&t).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn accepts_markdown_template_format() { let p=project(); let mut t=template(); t.output_format="markdown".into(); assert_eq!(create_template(p.to_str().unwrap(),&t).unwrap().output_format,"markdown"); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_source_list_over_limit_before_lookup() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let s=vec![DeliverableSourceInput{source_type:"asset".into(),source_id:"missing".into()};101]; assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&s).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn captures_asset_source_hash_and_relative_path() {
        let p=project();
        let db=Connection::open(p.join(".audit").join("project.db")).unwrap();
        db.execute("INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at) VALUES ('asset-1','assets/bank.xlsx','bank.xlsx',10,?1,'未分类','{}','now')", [format!("{:064x}",1)]).unwrap();
        db.execute("INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at) VALUES ('asset-v2','asset-1',2,'assets/bank-v2.xlsx',12,?1,'更新','now')", [format!("{:064x}",2)]).unwrap();
        drop(db);
        let t=create_template(p.to_str().unwrap(),&template()).unwrap();
        let sources=vec![DeliverableSourceInput{source_type:"asset".into(),source_id:"asset-1".into()}];
        let d=create_draft(p.to_str().unwrap(),&t.id,"资金审计成果","正文",&sources).unwrap();
        let db=Connection::open(p.join(".audit").join("project.db")).unwrap();
        let (path,version_id,version_no,sha,json):(String,Option<String>,Option<u32>,String,String)=db.query_row("SELECT source_relative_path,source_version_id,source_version_no,source_sha256,snapshot_json FROM deliverable_sources WHERE draft_id=?1",[&d.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).unwrap();
        assert_eq!(path,"assets/bank-v2.xlsx"); assert_eq!(version_id.as_deref(),Some("asset-v2")); assert_eq!(version_no,Some(2)); assert_eq!(sha.len(),64); assert!(json.contains("bank.xlsx")); fs::remove_dir_all(p).unwrap();
    }
    #[test] fn source_failure_rolls_back_draft_row() {
        let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap();
        let s=vec![DeliverableSourceInput{source_type:"asset".into(),source_id:"missing".into()}];
        assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&s).is_err());
        let db=Connection::open(p.join(".audit").join("project.db")).unwrap();
        let count:i64=db.query_row("SELECT COUNT(*) FROM deliverable_drafts",[],|r|r.get(0)).unwrap();
        assert_eq!(count,0); fs::remove_dir_all(p).unwrap();
    }
    #[test] fn rejects_empty_source_id() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let s=vec![DeliverableSourceInput{source_type:"asset".into(),source_id:"".into()}]; assert!(create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&s).is_err()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn confirmed_draft_has_confirmation_timestamp() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); transition_draft(p.to_str().unwrap(),&d.id,"reviewed").unwrap(); let confirmed=transition_draft(p.to_str().unwrap(),&d.id,"confirmed").unwrap(); assert!(confirmed.reviewed_at.is_some()); assert!(confirmed.confirmed_at.is_some()); fs::remove_dir_all(p).unwrap(); }
    #[test] fn rejects_unknown_transition_state() { let p=project(); let t=create_template(p.to_str().unwrap(),&template()).unwrap(); let d=create_draft(p.to_str().unwrap(),&t.id,"草稿","正文",&[]).unwrap(); assert!(transition_draft(p.to_str().unwrap(),&d.id,"exported").is_err()); fs::remove_dir_all(p).unwrap(); }

}
