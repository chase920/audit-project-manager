use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const MAX_TEMPLATE_BYTES: usize = 512 * 1024;
const MAX_DRAFT_BYTES: usize = 2 * 1024 * 1024;

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn id(prefix: &str) -> String {
    format!(
        "{prefix}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn project_db(project_path: &str) -> Result<Connection, String> {
    crate::project_store::open_project(project_path)?;
    let root = Path::new(project_path);
    let metadata = std::fs::symlink_metadata(root).map_err(|e| format!("读取项目目录失败：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let database = root
        .canonicalize()
        .map_err(|e| e.to_string())?
        .join(".audit")
        .join("project.db");
    let metadata =
        std::fs::symlink_metadata(&database).map_err(|e| format!("读取项目数据库失败：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    let connection = Connection::open(database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| e.to_string())?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    Ok(connection)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableTemplate {
    pub id: String,
    pub name: String,
    pub output_format: String,
    pub version_no: u32,
    pub template_content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableTemplateInput {
    pub id: Option<String>,
    pub name: String,
    pub output_format: String,
    pub template_content: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableDraft {
    pub id: String,
    pub template_id: String,
    pub template_version: u32,
    pub title: String,
    pub status: String,
    pub body_markdown: String,
    pub created_at: String,
    pub updated_at: String,
    pub reviewed_at: Option<String>,
    pub confirmed_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableSourceInput {
    pub source_type: String,
    pub source_id: String,
    pub field_path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDraftInput {
    pub template_id: String,
    pub title: String,
    pub body_markdown: String,
    pub sources: Vec<DeliverableSourceInput>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableSource {
    pub id: String,
    pub draft_id: String,
    pub source_type: String,
    pub source_id: String,
    pub source_version: String,
    pub source_sha256: String,
    pub field_path: String,
    pub snapshot_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableStatusEvent {
    pub id: String,
    pub draft_id: String,
    pub from_status: String,
    pub to_status: String,
    pub actor: String,
    pub note: String,
    pub changed_at: String,
}

fn source_snapshot(
    connection: &Connection,
    kind: &str,
    source_id: &str,
) -> Result<(String, String), String> {
    let (snapshot, version) = match kind {
        "asset" => {
            let row: (String, String, String, i64, String) = connection.query_row(
                "SELECT original_name, relative_path, sha256, size_bytes, metadata_json FROM assets WHERE id=?1 AND deleted_at IS NULL",
                [source_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            ).map_err(|e| format!("资料来源不存在或不可用：{e}"))?;
            let v: i64 = connection
                .query_row(
                    "SELECT COALESCE(MAX(version_no),0) FROM asset_versions WHERE asset_id=?1",
                    [source_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            (
                json!({"name":row.0,"path":row.1,"sha256":row.2,"sizeBytes":row.3,"metadata":row.4}),
                format!("v{v}"),
            )
        }
        "log" => {
            let row: (String, String, String, String) = connection
                .query_row(
                    "SELECT title, category, body_markdown, updated_at FROM audit_logs WHERE id=?1",
                    [source_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .map_err(|e| format!("检查日志来源不存在：{e}"))?;
            (
                json!({"title":row.0,"category":row.1,"bodyMarkdown":row.2,"updatedAt":row.3}),
                row.3,
            )
        }
        "sql" => {
            let row: (String, String, String, String) = connection.query_row(
                "SELECT s.title, COALESCE(s.current_version_id,''), s.updated_at, COALESCE(v.content_sha256,'') FROM sql_scripts s LEFT JOIN sql_script_versions v ON v.id=s.current_version_id WHERE s.id=?1",
                [source_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))
            ).map_err(|e| format!("SQL 脚本来源不存在：{e}"))?;
            (
                json!({"title":row.0,"currentVersionId":row.1,"updatedAt":row.2,"contentSha256":row.3}),
                row.1,
            )
        }
        "anomaly" => {
            let row: (String, String, String, String, String) = connection.query_row(
                "SELECT issue_number, title, status, description, updated_at FROM anomalies WHERE id=?1",
                [source_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))
            ).map_err(|e| format!("异常事项来源不存在：{e}"))?;
            (
                json!({"issueNumber":row.0,"title":row.1,"status":row.2,"description":row.3,"updatedAt":row.4}),
                row.4,
            )
        }
        _ => return Err("成果来源类型仅支持 asset、log、sql、anomaly。".into()),
    };
    let bytes = serde_json::to_vec(&snapshot).map_err(|e| e.to_string())?;
    let digest = format!("{:x}", Sha256::digest(bytes));
    Ok((
        serde_json::to_string(&snapshot).map_err(|e| e.to_string())?,
        format!("{version}:{digest}"),
    ))
}

pub fn list_templates(project_path: &str) -> Result<Vec<DeliverableTemplate>, String> {
    let connection = project_db(project_path)?;
    let mut stmt = connection.prepare("SELECT id,name,output_format,version_no,template_content,created_at,updated_at FROM deliverable_templates ORDER BY name,id").map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(DeliverableTemplate {
                id: r.get(0)?,
                name: r.get(1)?,
                output_format: r.get(2)?,
                version_no: r.get(3)?,
                template_content: r.get(4)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn save_template(
    project_path: &str,
    input: &DeliverableTemplateInput,
) -> Result<DeliverableTemplate, String> {
    if input.name.trim().is_empty() || input.name.chars().count() > 120 {
        return Err("成果模板名称不能为空且不得超过 120 个字符。".into());
    }
    if !matches!(input.output_format.as_str(), "markdown" | "docx" | "xlsx") {
        return Err("成果模板格式仅支持 markdown、docx、xlsx。".into());
    }
    if input.template_content.len() > MAX_TEMPLATE_BYTES {
        return Err("成果模板内容超过 512 KiB。".into());
    }
    let mut connection = project_db(project_path)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let timestamp = now();
    let template_id = input
        .id
        .clone()
        .unwrap_or_else(|| id("deliverable-template"));
    if input.id.is_some() {
        let changed = tx.execute("UPDATE deliverable_templates SET name=?1,output_format=?2,version_no=version_no+1,template_content=?3,updated_at=?4 WHERE id=?5",
            params![input.name.trim(),input.output_format,input.template_content,timestamp,template_id]).map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("成果模板不存在。".into());
        }
    } else {
        tx.execute("INSERT INTO deliverable_templates (id,name,output_format,version_no,template_content,created_at,updated_at) VALUES (?1,?2,?3,1,?4,?5,?5)",
            params![template_id,input.name.trim(),input.output_format,input.template_content,timestamp]).map_err(|e| e.to_string())?;
    }
    let result = tx.query_row("SELECT id,name,output_format,version_no,template_content,created_at,updated_at FROM deliverable_templates WHERE id=?1",
        [&template_id], |r| Ok(DeliverableTemplate { id:r.get(0)?,name:r.get(1)?,output_format:r.get(2)?,version_no:r.get(3)?,template_content:r.get(4)?,created_at:r.get(5)?,updated_at:r.get(6)? })).map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO deliverable_template_versions (id,template_id,version_no,output_format,template_content,created_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![id("deliverable-template-version"), result.id, result.version_no, result.output_format, result.template_content, timestamp],
    ).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}

pub fn create_draft(
    project_path: &str,
    input: &CreateDraftInput,
) -> Result<DeliverableDraft, String> {
    if input.title.trim().is_empty() || input.title.chars().count() > 200 {
        return Err("成果草稿标题不能为空且不得超过 200 个字符。".into());
    }
    if input.body_markdown.len() > MAX_DRAFT_BYTES {
        return Err("成果草稿正文超过 2 MiB。".into());
    }
    if input.sources.len() > 500 {
        return Err("单份成果最多关联 500 个来源。".into());
    }
    let mut connection = project_db(project_path)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let (template_version, template_content): (u32, String) = tx
        .query_row(
            "SELECT version_no, template_content FROM deliverable_template_versions WHERE template_id=?1 ORDER BY version_no DESC LIMIT 1",
            [&input.template_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or("成果模板不存在。")?;
    let draft_body = if input.body_markdown.trim().is_empty() {
        template_content
    } else {
        input.body_markdown.clone()
    };
    let draft_id = id("deliverable-draft");
    let timestamp = now();
    tx.execute("INSERT INTO deliverable_drafts (id,template_id,template_version,title,status,body_markdown,created_at,updated_at) VALUES (?1,?2,?3,?4,'draft',?5,?6,?6)",
        params![draft_id,input.template_id,template_version,input.title.trim(),draft_body,timestamp]).map_err(|e| e.to_string())?;
    let mut seen = std::collections::BTreeSet::new();
    for source in &input.sources {
        if source.source_id.trim().is_empty()
            || source.field_path.trim().is_empty()
            || source.field_path.chars().count() > 256
        {
            return Err("来源 ID 或字段路径无效。".into());
        }
        if !seen.insert((
            source.source_type.clone(),
            source.source_id.clone(),
            source.field_path.clone(),
        )) {
            continue;
        }
        let (snapshot, version_hash) =
            source_snapshot(&tx, &source.source_type, &source.source_id)?;
        let (version, hash) = version_hash.split_once(':').unwrap_or(("", ""));
        tx.execute("INSERT INTO deliverable_sources (id,draft_id,source_type,source_id,source_version,source_sha256,field_path,snapshot_json,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![id("deliverable-source"),draft_id,source.source_type,source.source_id,version,hash,source.field_path,snapshot,timestamp]).map_err(|e| e.to_string())?;
    }
    let result = tx.query_row("SELECT id,template_id,template_version,title,status,body_markdown,created_at,updated_at,reviewed_at,confirmed_at FROM deliverable_drafts WHERE id=?1",
        [&draft_id], |r| Ok(DeliverableDraft { id:r.get(0)?,template_id:r.get(1)?,template_version:r.get(2)?,title:r.get(3)?,status:r.get(4)?,body_markdown:r.get(5)?,created_at:r.get(6)?,updated_at:r.get(7)?,reviewed_at:r.get(8)?,confirmed_at:r.get(9)? })).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}

pub fn update_draft(
    project_path: &str,
    draft_id: &str,
    title: &str,
    body: &str,
) -> Result<DeliverableDraft, String> {
    if title.trim().is_empty() || title.chars().count() > 200 || body.len() > MAX_DRAFT_BYTES {
        return Err("成果草稿标题或正文超出限制。".into());
    }
    let connection = project_db(project_path)?;
    let changed = connection.execute("UPDATE deliverable_drafts SET title=?1,body_markdown=?2,status='draft',reviewed_at=NULL,confirmed_at=NULL,updated_at=?3 WHERE id=?4",
        params![title.trim(),body,now(),draft_id]).map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("成果草稿不存在。".into());
    }
    get_draft(project_path, draft_id)
}

pub fn get_draft(project_path: &str, draft_id: &str) -> Result<DeliverableDraft, String> {
    let connection = project_db(project_path)?;
    connection.query_row("SELECT id,template_id,template_version,title,status,body_markdown,created_at,updated_at,reviewed_at,confirmed_at FROM deliverable_drafts WHERE id=?1",
        [draft_id], |r| Ok(DeliverableDraft { id:r.get(0)?,template_id:r.get(1)?,template_version:r.get(2)?,title:r.get(3)?,status:r.get(4)?,body_markdown:r.get(5)?,created_at:r.get(6)?,updated_at:r.get(7)?,reviewed_at:r.get(8)?,confirmed_at:r.get(9)? }))
        .map_err(|e| format!("读取成果草稿失败：{e}"))
}

pub fn list_drafts(project_path: &str) -> Result<Vec<DeliverableDraft>, String> {
    let connection = project_db(project_path)?;
    let mut stmt = connection.prepare("SELECT id,template_id,template_version,title,status,body_markdown,created_at,updated_at,reviewed_at,confirmed_at FROM deliverable_drafts ORDER BY updated_at DESC").map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(DeliverableDraft {
                id: r.get(0)?,
                template_id: r.get(1)?,
                template_version: r.get(2)?,
                title: r.get(3)?,
                status: r.get(4)?,
                body_markdown: r.get(5)?,
                created_at: r.get(6)?,
                updated_at: r.get(7)?,
                reviewed_at: r.get(8)?,
                confirmed_at: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn list_sources(project_path: &str, draft_id: &str) -> Result<Vec<DeliverableSource>, String> {
    let connection = project_db(project_path)?;
    let mut stmt = connection.prepare("SELECT id,draft_id,source_type,source_id,source_version,source_sha256,field_path,snapshot_json,created_at FROM deliverable_sources WHERE draft_id=?1 ORDER BY created_at,id").map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([draft_id], |r| {
            Ok(DeliverableSource {
                id: r.get(0)?,
                draft_id: r.get(1)?,
                source_type: r.get(2)?,
                source_id: r.get(3)?,
                source_version: r.get(4)?,
                source_sha256: r.get(5)?,
                field_path: r.get(6)?,
                snapshot_json: r.get(7)?,
                created_at: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn transition_draft(
    project_path: &str,
    draft_id: &str,
    to_status: &str,
    actor: &str,
    note: &str,
) -> Result<DeliverableDraft, String> {
    if actor.trim().is_empty() || actor.chars().count() > 120 || note.chars().count() > 2000 {
        return Err("复核操作人不能为空且字段不得超长。".into());
    }
    let mut connection = project_db(project_path)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let (from_status, source_count): (String, i64) = tx.query_row("SELECT status,(SELECT COUNT(*) FROM deliverable_sources WHERE draft_id=deliverable_drafts.id) FROM deliverable_drafts WHERE id=?1",
        [draft_id], |r| Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e| e.to_string())?.ok_or("成果草稿不存在。")?;
    let allowed = matches!(
        (from_status.as_str(), to_status),
        ("draft", "reviewed") | ("reviewed", "confirmed")
    );
    if !allowed {
        return Err("成果草稿状态只能按 draft → reviewed → confirmed 顺序流转。".into());
    }
    if to_status == "confirmed" && source_count == 0 {
        return Err("没有来源追溯的成果草稿不能确认为正式成果。".into());
    }
    if to_status == "confirmed" {
        crate::health_store::ensure_deliverable_contradictions_resolved(project_path, draft_id)?;
    }
    let timestamp = now();
    tx.execute("UPDATE deliverable_drafts SET status=?1,reviewed_at=CASE WHEN ?1='reviewed' THEN ?2 ELSE reviewed_at END,confirmed_at=CASE WHEN ?1='confirmed' THEN ?2 ELSE confirmed_at END,updated_at=?2 WHERE id=?3",
        params![to_status,timestamp,draft_id]).map_err(|e| e.to_string())?;
    tx.execute("INSERT INTO deliverable_status_history (id,draft_id,from_status,to_status,actor,note,changed_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![id("deliverable-event"),draft_id,from_status,to_status,actor.trim(),note,timestamp]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    get_draft(project_path, draft_id)
}

pub fn list_status_history(
    project_path: &str,
    draft_id: &str,
) -> Result<Vec<DeliverableStatusEvent>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection
        .prepare(
            "SELECT id, draft_id, from_status, to_status, actor, note, changed_at
             FROM deliverable_status_history WHERE draft_id = ?1 ORDER BY changed_at, id",
        )
        .map_err(|error| format!("准备成果复核历史查询失败：{error}"))?;
    let rows = statement
        .query_map([draft_id], |row| {
            Ok(DeliverableStatusEvent {
                id: row.get(0)?,
                draft_id: row.get(1)?,
                from_status: row.get(2)?,
                to_status: row.get(3)?,
                actor: row.get(4)?,
                note: row.get(5)?,
                changed_at: row.get(6)?,
            })
        })
        .map_err(|error| format!("查询成果复核历史失败：{error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取成果复核历史失败：{error}"))
}

pub fn export_draft_manifest(project_path: &str, draft_id: &str) -> Result<String, String> {
    let draft = get_draft(project_path, draft_id)?;
    let sources = list_sources(project_path, draft_id)?;
    let connection = project_db(project_path)?;
    let template = connection.query_row(
        "SELECT output_format, template_content FROM deliverable_template_versions WHERE template_id=?1 AND version_no=?2",
        params![&draft.template_id, draft.template_version],
        |row| Ok(json!({"id":draft.template_id.clone(),"versionNo":draft.template_version,"outputFormat":row.get::<_,String>(0)?,"templateContent":row.get::<_,String>(1)?})),
    ).map_err(|e| format!("读取成果模板历史版本失败：{e}"))?;
    let payload = json!({"draft":draft,"template":template,"sources":sources});
    let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let digest = format!("{:x}", Sha256::digest(bytes));
    serde_json::to_string_pretty(
        &json!({"schemaVersion":1,"payloadSha256":digest,"payload":payload}),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    fn project() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "apm-deliverable-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        crate::project_store::initialize_project(
            p.to_str().unwrap(),
            "deliverable-test",
            "成果测试",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        p
    }
    fn template(p: &Path) -> DeliverableTemplate {
        save_template(
            p.to_str().unwrap(),
            &DeliverableTemplateInput {
                id: None,
                name: "检查报告".into(),
                output_format: "markdown".into(),
                template_content:
                    "# {{标题}}\n\n## 事项概述\n\n## 核查过程\n\n## 证据与来源\n\n## 人工结论\n"
                        .into(),
            },
        )
        .unwrap()
    }
    fn insert_asset(path: &Path, asset_id: &str) {
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        db.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES (?1, 'assets/source.xlsx', '来源资料.xlsx', 10, ?2, 'now')",
            params![asset_id, "ab".repeat(32)],
        ).unwrap();
    }

    fn draft_with_asset(path: &Path, template_id: String) -> DeliverableDraft {
        insert_asset(path, "source-asset");
        create_draft(
            path.to_str().unwrap(),
            &CreateDraftInput {
                template_id,
                title: "可追溯报告".into(),
                body_markdown: "已核实事实".into(),
                sources: vec![DeliverableSourceInput {
                    source_type: "asset".into(),
                    source_id: "source-asset".into(),
                    field_path: "asset.name".into(),
                }],
            },
        )
        .unwrap()
    }

    #[test]
    fn creates_template_and_starts_at_version_one() {
        let p = project();
        let t = template(&p);
        assert_eq!(t.version_no, 1);
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn template_update_increments_version() {
        let p = project();
        let t = template(&p);
        let u = save_template(
            p.to_str().unwrap(),
            &DeliverableTemplateInput {
                id: Some(t.id.clone()),
                name: t.name.clone(),
                output_format: t.output_format.clone(),
                template_content: "updated".into(),
            },
        )
        .unwrap();
        assert_eq!(u.version_no, 2);
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_unknown_output_format() {
        let p = project();
        let bad = DeliverableTemplateInput {
            id: None,
            name: "bad".into(),
            output_format: "exe".into(),
            template_content: "x".into(),
        };
        assert!(save_template(p.to_str().unwrap(), &bad).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_empty_template_name() {
        let p = project();
        let bad = DeliverableTemplateInput {
            id: None,
            name: " ".into(),
            output_format: "markdown".into(),
            template_content: "x".into(),
        };
        assert!(save_template(p.to_str().unwrap(), &bad).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_oversized_template() {
        let p = project();
        let bad = DeliverableTemplateInput {
            id: None,
            name: "big".into(),
            output_format: "markdown".into(),
            template_content: "x".repeat(MAX_TEMPLATE_BYTES + 1),
        };
        assert!(save_template(p.to_str().unwrap(), &bad).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn creates_draft_with_template_version() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "草稿".into(),
                sources: vec![],
            },
        )
        .unwrap();
        assert_eq!(d.template_version, 1);
        assert_eq!(d.status, "draft");
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_draft_without_template() {
        let p = project();
        assert!(create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: "missing".into(),
                title: "报告".into(),
                body_markdown: "".into(),
                sources: vec![]
            }
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_empty_draft_title() {
        let p = project();
        let t = template(&p);
        assert!(create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: " ".into(),
                body_markdown: "".into(),
                sources: vec![]
            }
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_oversized_draft() {
        let p = project();
        let t = template(&p);
        assert!(create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "x".into(),
                body_markdown: "x".repeat(MAX_DRAFT_BYTES + 1),
                sources: vec![]
            }
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_missing_source_and_rolls_back_draft() {
        let p = project();
        let t = template(&p);
        let input = CreateDraftInput {
            template_id: t.id,
            title: "报告".into(),
            body_markdown: "".into(),
            sources: vec![DeliverableSourceInput {
                source_type: "asset".into(),
                source_id: "missing".into(),
                field_path: "asset.name".into(),
            }],
        };
        assert!(create_draft(p.to_str().unwrap(), &input).is_err());
        assert!(list_drafts(p.to_str().unwrap()).unwrap().is_empty());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn rejects_unknown_source_type() {
        let p = project();
        let t = template(&p);
        let input = CreateDraftInput {
            template_id: t.id,
            title: "报告".into(),
            body_markdown: "".into(),
            sources: vec![DeliverableSourceInput {
                source_type: "external".into(),
                source_id: "x".into(),
                field_path: "x".into(),
            }],
        };
        assert!(create_draft(p.to_str().unwrap(), &input).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn status_requires_review_before_confirmation() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "x".into(),
                sources: vec![],
            },
        )
        .unwrap();
        assert!(
            transition_draft(p.to_str().unwrap(), &d.id, "confirmed", "reviewer", "ok").is_err()
        );
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn editing_reviewed_draft_resets_review_state() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "x".into(),
                sources: vec![],
            },
        )
        .unwrap();
        transition_draft(p.to_str().unwrap(), &d.id, "reviewed", "reviewer", "check").unwrap();
        let changed = update_draft(p.to_str().unwrap(), &d.id, "修订报告", "new").unwrap();
        assert_eq!(changed.status, "draft");
        crate::test_support::remove_dir_all_retry(&p);
    }
    #[test]
    fn export_manifest_contains_hash_and_sources() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "x".into(),
                sources: vec![],
            },
        )
        .unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&export_draft_manifest(p.to_str().unwrap(), &d.id).unwrap())
                .unwrap();
        assert_eq!(json["payload"]["draft"]["id"], d.id);
        assert_eq!(json["payloadSha256"].as_str().unwrap().len(), 64);
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn lists_empty_templates_and_drafts() {
        let p = project();
        assert!(list_templates(p.to_str().unwrap()).unwrap().is_empty());
        assert!(list_drafts(p.to_str().unwrap()).unwrap().is_empty());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn lists_empty_sources_for_new_draft() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "空来源草稿".into(),
                body_markdown: "内容".into(),
                sources: vec![],
            },
        )
        .unwrap();
        assert!(list_sources(p.to_str().unwrap(), &d.id).unwrap().is_empty());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn get_missing_draft_returns_error() {
        let p = project();
        assert!(get_draft(p.to_str().unwrap(), "missing").is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn rejects_template_name_over_limit() {
        let p = project();
        let input = DeliverableTemplateInput {
            id: None,
            name: "x".repeat(121),
            output_format: "markdown".into(),
            template_content: String::new(),
        };
        assert!(save_template(p.to_str().unwrap(), &input).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn rejects_update_for_unknown_template_id() {
        let p = project();
        let input = DeliverableTemplateInput {
            id: Some("missing".into()),
            name: "template".into(),
            output_format: "markdown".into(),
            template_content: "x".into(),
        };
        assert!(save_template(p.to_str().unwrap(), &input).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn accepts_docx_template_format() {
        let p = project();
        let input = DeliverableTemplateInput {
            id: None,
            name: "DOCX".into(),
            output_format: "docx".into(),
            template_content: "body".into(),
        };
        assert_eq!(
            save_template(p.to_str().unwrap(), &input)
                .unwrap()
                .output_format,
            "docx"
        );
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn accepts_xlsx_template_format() {
        let p = project();
        let input = DeliverableTemplateInput {
            id: None,
            name: "XLSX".into(),
            output_format: "xlsx".into(),
            template_content: "sheet".into(),
        };
        assert_eq!(
            save_template(p.to_str().unwrap(), &input)
                .unwrap()
                .output_format,
            "xlsx"
        );
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn rejects_empty_source_field_path() {
        let p = project();
        let t = template(&p);
        insert_asset(&p, "source-asset");
        let input = CreateDraftInput {
            template_id: t.id,
            title: "报告".into(),
            body_markdown: "正文".into(),
            sources: vec![DeliverableSourceInput {
                source_type: "asset".into(),
                source_id: "source-asset".into(),
                field_path: " ".into(),
            }],
        };
        assert!(create_draft(p.to_str().unwrap(), &input).is_err());
        assert!(list_drafts(p.to_str().unwrap()).unwrap().is_empty());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn deduplicates_repeated_source_references() {
        let p = project();
        let t = template(&p);
        insert_asset(&p, "source-asset");
        let source = DeliverableSourceInput {
            source_type: "asset".into(),
            source_id: "source-asset".into(),
            field_path: "asset.name".into(),
        };
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "正文".into(),
                sources: vec![source.clone(), source],
            },
        )
        .unwrap();
        assert_eq!(list_sources(p.to_str().unwrap(), &d.id).unwrap().len(), 1);
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn stores_asset_source_version_and_sha256() {
        let p = project();
        let t = template(&p);
        let d = draft_with_asset(&p, t.id);
        let sources = list_sources(p.to_str().unwrap(), &d.id).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].source_version, "v0");
        assert_eq!(sources[0].source_sha256.len(), 64);
        assert!(sources[0].snapshot_json.contains("来源资料.xlsx"));
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn source_snapshot_is_immutable_after_source_changes() {
        let p = project();
        let t = template(&p);
        let d = draft_with_asset(&p, t.id);
        let before = list_sources(p.to_str().unwrap(), &d.id).unwrap().remove(0);
        let db = Connection::open(p.join(".audit/project.db")).unwrap();
        db.execute(
            "UPDATE assets SET original_name='更新后的资料.xlsx' WHERE id='source-asset'",
            [],
        )
        .unwrap();
        drop(db);
        let after = list_sources(p.to_str().unwrap(), &d.id).unwrap().remove(0);
        assert_eq!(before.source_sha256, after.source_sha256);
        assert!(after.snapshot_json.contains("来源资料.xlsx"));
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn confirmed_status_requires_at_least_one_source() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "正文".into(),
                sources: vec![],
            },
        )
        .unwrap();
        transition_draft(p.to_str().unwrap(), &d.id, "reviewed", "reviewer", "已检查").unwrap();
        assert!(
            transition_draft(p.to_str().unwrap(), &d.id, "confirmed", "reviewer", "确认").is_err()
        );
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn confirms_reviewed_draft_with_source() {
        let p = project();
        let t = template(&p);
        let d = draft_with_asset(&p, t.id);
        transition_draft(
            p.to_str().unwrap(),
            &d.id,
            "reviewed",
            "reviewer",
            "复核通过",
        )
        .unwrap();
        let confirmed =
            transition_draft(p.to_str().unwrap(), &d.id, "confirmed", "owner", "确认").unwrap();
        assert_eq!(confirmed.status, "confirmed");
        assert!(confirmed.confirmed_at.is_some());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn rejects_skipping_review_state() {
        let p = project();
        let t = template(&p);
        let d = draft_with_asset(&p, t.id);
        assert!(
            transition_draft(p.to_str().unwrap(), &d.id, "confirmed", "reviewer", "跳过").is_err()
        );
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn rejects_unknown_deliverable_status() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "正文".into(),
                sources: vec![],
            },
        )
        .unwrap();
        assert!(
            transition_draft(p.to_str().unwrap(), &d.id, "exported", "reviewer", "无效").is_err()
        );
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn requires_actor_for_review_transition() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "报告".into(),
                body_markdown: "正文".into(),
                sources: vec![],
            },
        )
        .unwrap();
        assert!(transition_draft(p.to_str().unwrap(), &d.id, "reviewed", " ", "复核").is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn export_manifest_includes_source_hashes() {
        let p = project();
        let t = template(&p);
        let d = draft_with_asset(&p, t.id);
        let payload: serde_json::Value =
            serde_json::from_str(&export_draft_manifest(p.to_str().unwrap(), &d.id).unwrap())
                .unwrap();
        assert_eq!(
            payload["payload"]["sources"][0]["sourceSha256"]
                .as_str()
                .unwrap()
                .len(),
            64
        );
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn editing_confirmed_draft_resets_status_and_timestamps() {
        let p = project();
        let t = template(&p);
        let d = draft_with_asset(&p, t.id);
        transition_draft(p.to_str().unwrap(), &d.id, "reviewed", "reviewer", "检查").unwrap();
        transition_draft(p.to_str().unwrap(), &d.id, "confirmed", "owner", "确认").unwrap();
        let edited = update_draft(p.to_str().unwrap(), &d.id, "修订后的报告", "修订正文").unwrap();
        assert_eq!(edited.status, "draft");
        assert!(edited.confirmed_at.is_none());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn enforces_source_count_limit() {
        let p = project();
        let t = template(&p);
        let sources = (0..501)
            .map(|i| DeliverableSourceInput {
                source_type: "asset".into(),
                source_id: format!("source-{i}"),
                field_path: "record".into(),
            })
            .collect();
        let input = CreateDraftInput {
            template_id: t.id,
            title: "过量来源".into(),
            body_markdown: String::new(),
            sources,
        };
        assert!(create_draft(p.to_str().unwrap(), &input).is_err());
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn status_history_records_actor_and_transition() {
        let p = project();
        let t = template(&p);
        let d = draft_with_asset(&p, t.id);
        transition_draft(
            p.to_str().unwrap(),
            &d.id,
            "reviewed",
            "auditor",
            "复核记录",
        )
        .unwrap();
        let db = Connection::open(p.join(".audit/project.db")).unwrap();
        let (actor, note): (String, String) = db
            .query_row(
                "SELECT actor,note FROM deliverable_status_history WHERE draft_id=?1",
                [&d.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(actor, "auditor");
        assert_eq!(note, "复核记录");
        drop(db);
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn empty_draft_body_is_initialized_from_template_content() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id,
                title: "模板草稿".into(),
                body_markdown: String::new(),
                sources: vec![],
            },
        )
        .unwrap();
        assert_eq!(
            d.body_markdown,
            "# {{标题}}\n\n## 事项概述\n\n## 核查过程\n\n## 证据与来源\n\n## 人工结论\n"
        );
        crate::test_support::remove_dir_all_retry(&p);
    }

    #[test]
    fn draft_export_pins_immutable_template_version() {
        let p = project();
        let t = template(&p);
        let d = create_draft(
            p.to_str().unwrap(),
            &CreateDraftInput {
                template_id: t.id.clone(),
                title: "旧模板草稿".into(),
                body_markdown: String::new(),
                sources: vec![],
            },
        )
        .unwrap();
        save_template(
            p.to_str().unwrap(),
            &DeliverableTemplateInput {
                id: Some(t.id),
                name: "检查报告".into(),
                output_format: "markdown".into(),
                template_content: "新模板版本".into(),
            },
        )
        .unwrap();
        let payload: serde_json::Value =
            serde_json::from_str(&export_draft_manifest(p.to_str().unwrap(), &d.id).unwrap())
                .unwrap();
        assert_eq!(payload["payload"]["template"]["versionNo"], 1);
        assert!(payload["payload"]["template"]["templateContent"]
            .as_str()
            .unwrap()
            .contains("事项概述"));
        crate::test_support::remove_dir_all_retry(&p);
    }
}
