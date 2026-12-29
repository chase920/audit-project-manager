use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const SUMMARY_DOCUMENT_TYPES: &[&str] = &["合同", "报表", "事实确认书", "其他"];
pub const SUMMARY_STATUSES: &[&str] = &["待人工确认", "已确认", "已驳回"];

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn id(prefix: &str) -> String {
    format!(
        "{}-{}-{}",
        prefix,
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn project_db(project_path: &str) -> Result<Connection, String> {
    crate::project_store::open_project(project_path)?;
    let root = Path::new(project_path);
    let metadata =
        std::fs::symlink_metadata(root).map_err(|error| format!("无法读取项目目录：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let database = root
        .canonicalize()
        .map_err(|error| error.to_string())?
        .join(".audit")
        .join("project.db");
    let metadata = std::fs::symlink_metadata(&database)
        .map_err(|error| format!("无法读取项目数据库：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    let connection =
        Connection::open(database).map_err(|error| format!("打开项目数据库失败：{error}"))?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| format!("启用 SQLite 外键失败：{error}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| format!("设置数据库等待时间失败：{error}"))?;
    Ok(connection)
}

fn table_exists(connection: &Connection, name: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [name],
            |row| row.get(0),
        )
        .map_err(|error| format!("检查数据表失败：{error}"))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryField {
    pub label: String,
    pub value: String,
    pub page_ref: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialSummaryInput {
    pub asset_id: String,
    pub title: String,
    pub document_type: String,
    pub key_fields: Vec<SummaryField>,
    pub entities: Vec<String>,
    pub period: String,
    pub amount: String,
    pub page_refs: Vec<String>,
    pub body_markdown: String,
    pub actor: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryConfirmInput {
    pub decision: String,
    pub actor: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialSummary {
    pub id: String,
    pub asset_id: String,
    pub title: String,
    pub source_sha256: String,
    pub source_path: String,
    pub document_type: String,
    pub key_fields: Vec<SummaryField>,
    pub entities: Vec<String>,
    pub period: String,
    pub amount: String,
    pub page_refs: Vec<String>,
    pub body_markdown: String,
    pub status: String,
    pub confirmed_by: String,
    pub confirmed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryCreateResult {
    pub summary: MaterialSummary,
    pub derive_link_id: String,
    pub back_link_id: String,
    pub change_seq: Option<i64>,
}

struct SummaryRow {
    id: String,
    asset_id: String,
    title: String,
    source_sha256: String,
    source_path: String,
    document_type: String,
    key_fields_json: String,
    entities_json: String,
    period: String,
    amount: String,
    page_refs_json: String,
    body_markdown: String,
    status: String,
    confirmed_by: String,
    confirmed_at: Option<String>,
    created_at: String,
    updated_at: String,
}

fn read_summary(connection: &Connection, summary_id: &str) -> Result<MaterialSummary, String> {
    let raw: SummaryRow = connection
        .query_row(
            "SELECT id, asset_id, title, source_sha256, source_path, document_type,
                    key_fields_json, entities_json, period, amount, page_refs_json,
                    body_markdown, status, confirmed_by, confirmed_at, created_at, updated_at
             FROM material_summaries WHERE id = ?1",
            [summary_id],
            |row| {
                Ok(SummaryRow {
                    id: row.get(0)?,
                    asset_id: row.get(1)?,
                    title: row.get(2)?,
                    source_sha256: row.get(3)?,
                    source_path: row.get(4)?,
                    document_type: row.get(5)?,
                    key_fields_json: row.get(6)?,
                    entities_json: row.get(7)?,
                    period: row.get(8)?,
                    amount: row.get(9)?,
                    page_refs_json: row.get(10)?,
                    body_markdown: row.get(11)?,
                    status: row.get(12)?,
                    confirmed_by: row.get(13)?,
                    confirmed_at: row.get(14)?,
                    created_at: row.get(15)?,
                    updated_at: row.get(16)?,
                })
            },
        )
        .optional()
        .map_err(|error| format!("读取资料摘要页失败：{error}"))?
        .ok_or_else(|| "资料摘要页不存在。".to_string())?;
    let key_fields: Vec<SummaryField> = serde_json::from_str(&raw.key_fields_json)
        .map_err(|error| format!("解析关键字段失败：{error}"))?;
    let entities: Vec<String> = serde_json::from_str(&raw.entities_json)
        .map_err(|error| format!("解析涉及主体失败：{error}"))?;
    let page_refs: Vec<String> = serde_json::from_str(&raw.page_refs_json)
        .map_err(|error| format!("解析页码定位失败：{error}"))?;
    Ok(MaterialSummary {
        id: raw.id,
        asset_id: raw.asset_id,
        title: raw.title,
        source_sha256: raw.source_sha256,
        source_path: raw.source_path,
        document_type: raw.document_type,
        key_fields,
        entities,
        period: raw.period,
        amount: raw.amount,
        page_refs,
        body_markdown: raw.body_markdown,
        status: raw.status,
        confirmed_by: raw.confirmed_by,
        confirmed_at: raw.confirmed_at,
        created_at: raw.created_at,
        updated_at: raw.updated_at,
    })
}

fn validate_string_list(
    values: &[String],
    name: &str,
    max_items: usize,
    max_chars: usize,
) -> Result<Vec<String>, String> {
    if values.len() > max_items {
        return Err(format!("{name}不得超过 {max_items} 项。"));
    }
    let mut cleaned = Vec::with_capacity(values.len());
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed.chars().count() > max_chars {
            return Err(format!("{name}每项须为 1 至 {max_chars} 个字符。"));
        }
        cleaned.push(trimmed.to_string());
    }
    Ok(cleaned)
}

pub fn create_material_summary(
    project_path: &str,
    input: &MaterialSummaryInput,
) -> Result<SummaryCreateResult, String> {
    if !SUMMARY_DOCUMENT_TYPES.contains(&input.document_type.as_str()) {
        return Err(format!("不支持的资料摘要类型：{}", input.document_type));
    }
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err("摘要页标题须为 1 至 120 个字符。".into());
    }
    if input.period.chars().count() > 100 || input.amount.chars().count() > 100 {
        return Err("涉及期间或金额不得超过 100 个字符。".into());
    }
    if input.body_markdown.chars().count() > 8000 {
        return Err("事实摘要正文不得超过 8000 个字符。".into());
    }
    if input.actor.chars().count() > 60 || input.reason.chars().count() > 500 {
        return Err("操作人不得超过 60 个字符，理由不得超过 500 个字符。".into());
    }
    if input.key_fields.len() > 40 {
        return Err("关键字段不得超过 40 项。".into());
    }
    let mut key_fields = Vec::with_capacity(input.key_fields.len());
    for field in &input.key_fields {
        let label = field.label.trim();
        let value = field.value.trim();
        let page_ref = field.page_ref.trim();
        if label.is_empty()
            || label.chars().count() > 60
            || value.is_empty()
            || value.chars().count() > 200
            || page_ref.chars().count() > 80
        {
            return Err(
                "关键字段名称须为 1 至 60 字符、值须为 1 至 200 字符、页码定位不得超过 80 字符。"
                    .into(),
            );
        }
        key_fields.push(SummaryField {
            label: label.to_string(),
            value: value.to_string(),
            page_ref: page_ref.to_string(),
        });
    }
    let entities = validate_string_list(&input.entities, "涉及主体", 30, 120)?;
    let page_refs = validate_string_list(&input.page_refs, "原文页码定位", 60, 80)?;
    let key_fields_json = serde_json::to_string(&key_fields)
        .map_err(|error| format!("序列化关键字段失败：{error}"))?;
    let entities_json =
        serde_json::to_string(&entities).map_err(|error| format!("序列化涉及主体失败：{error}"))?;
    let page_refs_json = serde_json::to_string(&page_refs)
        .map_err(|error| format!("序列化页码定位失败：{error}"))?;

    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动资料摘要事务失败：{error}"))?;
    if !table_exists(&transaction, "material_summaries")? {
        return Err("当前项目数据库不支持资料摘要页，请先升级至 schema v12。".into());
    }
    let source: Option<(String, String, String)> = transaction
        .query_row(
            "SELECT original_name, relative_path, sha256 FROM assets WHERE id = ?1 AND deleted_at IS NULL",
            [&input.asset_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|error| format!("读取来源资料失败：{error}"))?;
    let (original_name, source_path, source_sha256) =
        source.ok_or_else(|| "待摘要的来源资料不存在或已删除。".to_string())?;
    let duplicate: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM material_summaries WHERE asset_id = ?1 AND title = ?2)",
            params![input.asset_id, title],
            |row| row.get(0),
        )
        .map_err(|error| format!("检查重复摘要页失败：{error}"))?;
    if duplicate {
        return Err("该资料已存在同名摘要页，请勿重复创建。".into());
    }

    let timestamp = now();
    let summary_id = id("summary");
    transaction
        .execute(
            "INSERT INTO material_summaries
             (id, asset_id, title, source_sha256, source_path, document_type,
              key_fields_json, entities_json, period, amount, page_refs_json, body_markdown,
              status, confirmed_by, confirmed_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     '待人工确认', '', NULL, ?13, ?13)",
            params![
                summary_id,
                input.asset_id,
                title,
                source_sha256,
                source_path,
                input.document_type,
                key_fields_json,
                entities_json,
                input.period.trim(),
                input.amount.trim(),
                page_refs_json,
                input.body_markdown.trim(),
                timestamp
            ],
        )
        .map_err(|error| format!("保存资料摘要页失败：{error}"))?;

    let derive_link_id = id("link");
    transaction
        .execute(
            "INSERT INTO evidence_links
             (id, source_type, source_id, target_type, target_id, relation_type, created_at)
             VALUES (?1, 'asset', ?2, 'summary', ?3, 'derive', ?4)",
            params![derive_link_id, input.asset_id, summary_id, timestamp],
        )
        .map_err(|error| format!("建立资料到摘要页派生链接失败：{error}"))?;
    let back_link_id = id("link");
    transaction
        .execute(
            "INSERT INTO evidence_links
             (id, source_type, source_id, target_type, target_id, relation_type, created_at)
             VALUES (?1, 'summary', ?2, 'asset', ?3, 'reference', ?4)",
            params![back_link_id, summary_id, input.asset_id, timestamp],
        )
        .map_err(|error| format!("建立摘要页到原件反向互指链接失败：{error}"))?;

    let change_seq = crate::knowledge_store::append_change(
        &transaction,
        "链接增删",
        "asset",
        &input.asset_id,
        &format!(
            "为资料「{}」建立事实摘要页「{}」及原件双向互链",
            original_name.chars().take(60).collect::<String>(),
            title.chars().take(80).collect::<String>()
        ),
        input.actor.trim(),
        input.reason.trim(),
    )?;
    transaction
        .commit()
        .map_err(|error| format!("提交资料摘要页失败：{error}"))?;

    let summary = read_summary(&connection, &summary_id)?;
    Ok(SummaryCreateResult {
        summary,
        derive_link_id,
        back_link_id,
        change_seq,
    })
}

pub fn list_material_summaries(
    project_path: &str,
    asset_id: &str,
) -> Result<Vec<MaterialSummary>, String> {
    let connection = project_db(project_path)?;
    if !table_exists(&connection, "material_summaries")? {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare(
            "SELECT id FROM material_summaries
             WHERE (?1 = '' OR asset_id = ?1)
             ORDER BY created_at DESC, id DESC",
        )
        .map_err(|error| format!("查询资料摘要页失败：{error}"))?;
    let ids = statement
        .query_map([asset_id], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    ids.iter()
        .map(|summary_id| read_summary(&connection, summary_id))
        .collect()
}

pub fn confirm_material_summary(
    project_path: &str,
    summary_id: &str,
    input: &SummaryConfirmInput,
) -> Result<MaterialSummary, String> {
    if !SUMMARY_STATUSES.contains(&input.decision.as_str()) || input.decision == "待人工确认" {
        return Err("人工确认结论仅支持「已确认」或「已驳回」。".into());
    }
    if input.actor.trim().is_empty() || input.actor.chars().count() > 60 {
        return Err("确认人须为 1 至 60 个字符。".into());
    }
    if input.reason.chars().count() > 500 {
        return Err("确认理由不得超过 500 个字符。".into());
    }
    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动摘要页确认事务失败：{error}"))?;
    let current: (String, String) = transaction
        .query_row(
            "SELECT title, status FROM material_summaries WHERE id = ?1",
            [summary_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("读取资料摘要页状态失败：{error}"))?
        .ok_or_else(|| "资料摘要页不存在。".to_string())?;
    if current.1 != "待人工确认" {
        return Err(format!("资料摘要页当前为「{}」，不可重复确认。", current.1));
    }
    let timestamp = now();
    transaction
        .execute(
            "UPDATE material_summaries
             SET status = ?2, confirmed_by = ?3, confirmed_at = ?4, updated_at = ?4
             WHERE id = ?1",
            params![summary_id, input.decision, input.actor.trim(), timestamp],
        )
        .map_err(|error| format!("更新资料摘要页确认状态失败：{error}"))?;
    crate::knowledge_store::append_change(
        &transaction,
        "分类变更",
        "material_summary",
        summary_id,
        &format!(
            "资料摘要页「{}」经人工{}（{}）",
            current.0.chars().take(80).collect::<String>(),
            input.decision,
            input.actor.trim()
        ),
        input.actor.trim(),
        input.reason.trim(),
    )?;
    transaction
        .commit()
        .map_err(|error| format!("提交资料摘要页确认失败：{error}"))?;
    read_summary(&connection, summary_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store::initialize_project;

    fn fixture(name: &str) -> (std::path::PathBuf, String) {
        let root = std::env::temp_dir().join(format!(
            "apm-summary-{}-{}-{}",
            name,
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create fixture root");
        let path = root.to_string_lossy().to_string();
        initialize_project(
            &path,
            "test-summary",
            "测试项目",
            Some("2026"),
            "oracle",
            &[],
        )
        .expect("initialize project");
        std::fs::write(root.join("contract.txt"), "合同正文").expect("write source");
        let imported = crate::asset_store::import_asset(
            &path,
            &root.join("contract.txt").to_string_lossy(),
            "公共资料",
        )
        .expect("import asset");
        (root, imported.asset_id.expect("asset id"))
    }

    fn sample_input(asset_id: &str) -> MaterialSummaryInput {
        MaterialSummaryInput {
            asset_id: asset_id.to_string(),
            title: "合同事实摘要".into(),
            document_type: "合同".into(),
            key_fields: vec![SummaryField {
                label: "合同金额".into(),
                value: "100万元".into(),
                page_ref: "第2页".into(),
            }],
            entities: vec!["甲方公司".into(), "乙方公司".into()],
            period: "2026年度".into(),
            amount: "100万元".into(),
            page_refs: vec!["第1页".into(), "第2页".into()],
            body_markdown: "仅记录合同的事实字段与原文页码定位。".into(),
            actor: "审计员甲".into(),
            reason: "人工结构化录入".into(),
        }
    }

    #[test]
    fn create_summary_links_to_source_and_requires_manual_confirmation() {
        let (root, asset_id) = fixture("create");
        let path = root.to_string_lossy().to_string();
        let result =
            create_material_summary(&path, &sample_input(&asset_id)).expect("create summary");
        assert_eq!(result.summary.status, "待人工确认");
        assert_eq!(result.summary.source_sha256.len(), 64);
        assert_eq!(result.summary.key_fields.len(), 1);
        assert_eq!(result.summary.entities.len(), 2);
        assert_eq!(result.summary.page_refs.len(), 2);
        assert!(result.change_seq.is_some());

        let connection = Connection::open(root.join(".audit/project.db")).expect("open db");
        let derive: String = connection
            .query_row(
                "SELECT relation_type FROM evidence_links WHERE id = ?1",
                [&result.derive_link_id],
                |row| row.get(0),
            )
            .expect("derive link");
        assert_eq!(derive, "derive");
        let back: String = connection
            .query_row(
                "SELECT relation_type FROM evidence_links WHERE id = ?1",
                [&result.back_link_id],
                |row| row.get(0),
            )
            .expect("back link");
        assert_eq!(back, "reference");
        drop(connection);

        let confirmed = confirm_material_summary(
            &path,
            &result.summary.id,
            &SummaryConfirmInput {
                decision: "已确认".into(),
                actor: "复核人乙".into(),
                reason: "已核对原件页码".into(),
            },
        )
        .expect("confirm");
        assert_eq!(confirmed.status, "已确认");
        assert_eq!(confirmed.confirmed_by, "复核人乙");
        assert!(confirmed.confirmed_at.is_some());
        assert!(confirm_material_summary(
            &path,
            &result.summary.id,
            &SummaryConfirmInput {
                decision: "已驳回".into(),
                actor: "复核人乙".into(),
                reason: "重复确认".into(),
            },
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn reject_duplicate_summary_and_invalid_input() {
        let (root, asset_id) = fixture("duplicate");
        let path = root.to_string_lossy().to_string();
        create_material_summary(&path, &sample_input(&asset_id)).expect("create summary");
        assert!(create_material_summary(&path, &sample_input(&asset_id)).is_err());
        let mut bad = sample_input(&asset_id);
        bad.title = "另一个标题".into();
        bad.document_type = "推测结论".into();
        assert!(create_material_summary(&path, &bad).is_err());
        let missing = sample_input("asset-missing");
        assert!(create_material_summary(&path, &missing).is_err());
        crate::test_support::remove_dir_all_retry(&root);
    }
}
