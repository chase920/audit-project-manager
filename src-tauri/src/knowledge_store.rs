use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const PROMOTE_TARGETS: &[&str] = &["异常", "问题卡片", "稳定知识页"];
pub const COMPILED_STATUSES: &[&str] = &["待核实", "已确认", "已归档"];
pub const CHANGE_EVENT_TYPES: &[&str] = &[
    "资料导入",
    "资料删除",
    "分类变更",
    "版本跳跃",
    "链接增删",
    "矛盾状态变更",
    "日志提升",
    "异常状态变更",
];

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

pub(crate) fn table_exists(connection: &Connection, name: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [name],
            |row| row.get(0),
        )
        .map_err(|error| format!("检查数据表失败：{error}"))
}

/// 追加一条 append-only 知识库变更记录；旧库尚无 v11 表时安全跳过。
pub fn append_change(
    connection: &Connection,
    event_type: &str,
    entity_type: &str,
    entity_id: &str,
    summary: &str,
    actor: &str,
    reason: &str,
) -> Result<Option<i64>, String> {
    if !CHANGE_EVENT_TYPES.contains(&event_type) {
        return Err(format!("不支持的知识库变更事件类型：{event_type}"));
    }
    if !table_exists(connection, "knowledge_change_log")? {
        return Ok(None);
    }
    if summary.trim().is_empty() || summary.chars().count() > 300 {
        return Err("变更摘要须为 1 至 300 个字符。".into());
    }
    if actor.chars().count() > 60 || reason.chars().count() > 500 {
        return Err("操作人不得超过 60 个字符，理由不得超过 500 个字符。".into());
    }
    connection
        .execute(
            "INSERT INTO knowledge_change_log
             (event_type, entity_type, entity_id, summary, actor, reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                event_type,
                entity_type,
                entity_id,
                summary.trim(),
                actor.trim(),
                reason.trim(),
                now()
            ],
        )
        .map_err(|error| format!("追加知识库变更日志失败：{error}"))?;
    Ok(Some(connection.last_insert_rowid()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteLogInput {
    pub log_id: String,
    pub target: String,
    pub title: String,
    pub summary: String,
    pub actor: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PromoteResult {
    pub target_type: String,
    pub target_id: String,
    pub target_label: String,
    pub derive_link_id: String,
    pub back_link_id: String,
    pub change_seq: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompiledPage {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub body_markdown: String,
    pub source_log_id: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompiledPageUpdate {
    pub title: String,
    pub summary: String,
    pub body_markdown: String,
    pub status: String,
    pub actor: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeChange {
    pub seq: i64,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    pub actor: String,
    pub reason: String,
    pub created_at: String,
}

fn read_compiled_page(connection: &Connection, page_id: &str) -> Result<CompiledPage, String> {
    connection
        .query_row(
            "SELECT id, kind, title, summary, body_markdown, source_log_id, status, created_at, updated_at
             FROM compiled_pages WHERE id = ?1",
            [page_id],
            |row| {
                Ok(CompiledPage {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    title: row.get(2)?,
                    summary: row.get(3)?,
                    body_markdown: row.get(4)?,
                    source_log_id: row.get(5)?,
                    status: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            },
        )
        .map_err(|error| format!("读取编译页失败：{error}"))
}

fn next_issue_number(connection: &Connection) -> Result<String, String> {
    let mut statement = connection
        .prepare("SELECT issue_number FROM anomalies")
        .map_err(|error| format!("读取异常编号失败：{error}"))?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let mut max_number = 0u64;
    for value in rows {
        let suffix = value.rsplit('-').next().unwrap_or("");
        if let Ok(number) = suffix.parse::<u64>() {
            max_number = max_number.max(number);
        }
    }
    Ok(format!("APM-{:03}", max_number + 1))
}

fn validate_text(value: &str, name: &str, max_chars: usize) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max_chars {
        return Err(format!("{name}须为 1 至 {max_chars} 个字符。"));
    }
    Ok(trimmed.to_string())
}

pub fn promote_log_entry(
    project_path: &str,
    input: &PromoteLogInput,
) -> Result<PromoteResult, String> {
    if !PROMOTE_TARGETS.contains(&input.target.as_str()) {
        return Err(format!("不支持的提升目标：{}", input.target));
    }
    let title = validate_text(&input.title, "提升标题", 120)?;
    let summary = input.summary.trim();
    if summary.chars().count() > 4000 {
        return Err("提升摘要不得超过 4000 个字符。".into());
    }
    let actor = input.actor.trim();
    if actor.chars().count() > 60 {
        return Err("操作人不得超过 60 个字符。".into());
    }
    if input.reason.chars().count() > 500 {
        return Err("提升理由不得超过 500 个字符。".into());
    }

    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动日志提升事务失败：{error}"))?;
    let log_row: Option<(String, String)> = transaction
        .query_row(
            "SELECT log_date, body_markdown FROM audit_logs WHERE id = ?1",
            [&input.log_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("读取检查日志失败：{error}"))?;
    let (log_date, body_markdown) =
        log_row.ok_or_else(|| "待提升的检查日志不存在。".to_string())?;
    let duplicate: bool = match input.target.as_str() {
        "异常" => transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM evidence_links l JOIN anomalies a ON a.id = l.target_id
                  WHERE l.source_type = 'log' AND l.source_id = ?1
                    AND l.relation_type = 'derive' AND l.target_type = 'anomaly'
                    AND a.title = ?2
             )",
            params![input.log_id, title],
            |row| row.get(0),
        ),
        kind => transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM evidence_links l JOIN compiled_pages p ON p.id = l.target_id
                  WHERE l.source_type = 'log' AND l.source_id = ?1
                    AND l.relation_type = 'derive' AND l.target_type = 'compiled'
                    AND p.kind = ?2 AND p.title = ?3
             )",
            params![input.log_id, kind, title],
            |row| row.get(0),
        ),
    }
    .map_err(|error| format!("检查重复提升失败：{error}"))?;
    if duplicate {
        return Err("该日志已提升为同名对象，请勿重复提升。".into());
    }
    let timestamp = now();
    let description = if summary.is_empty() {
        body_markdown.chars().take(2000).collect::<String>()
    } else {
        summary.to_string()
    };

    let (target_type, target_id, target_label) = match input.target.as_str() {
        "异常" => {
            let issue_number = next_issue_number(&transaction)?;
            let anomaly_id = id("anomaly");
            transaction
                .execute(
                    "INSERT INTO anomalies (id, issue_number, title, category, status, description,
                 occurrence_date, assigned_to, resolution, review_note, created_at, updated_at)
                 VALUES (?1, ?2, ?3, '日志提升', '待核实', ?4, ?5, ?6, '', '', ?7, ?7)",
                    params![
                        anomaly_id,
                        issue_number,
                        title,
                        description,
                        log_date,
                        actor,
                        timestamp
                    ],
                )
                .map_err(|error| format!("提升为异常条目失败：{error}"))?;
            transaction
                .execute(
                    "INSERT INTO anomaly_status_history
                 (id, anomaly_id, from_status, to_status, actor, note, changed_at)
                 VALUES (?1, ?2, '', '待核实', ?3, ?4, ?5)",
                    params![
                        id("anomaly-history"),
                        anomaly_id,
                        actor,
                        "由检查日志提升",
                        timestamp
                    ],
                )
                .map_err(|error| format!("记录提升异常初始状态失败：{error}"))?;
            (
                "anomaly".to_string(),
                anomaly_id,
                format!("{issue_number} {title}"),
            )
        }
        kind => {
            let page_id = id("compiled");
            transaction.execute(
                "INSERT INTO compiled_pages
                 (id, kind, title, summary, body_markdown, source_log_id, status, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, '待核实', ?7, ?7)",
                params![page_id, kind, title, summary, body_markdown, input.log_id, timestamp],
            ).map_err(|error| format!("提升为编译页失败：{error}"))?;
            ("compiled".to_string(), page_id, title)
        }
    };

    let derive_link_id = id("link");
    transaction
        .execute(
            "INSERT INTO evidence_links
         (id, source_type, source_id, target_type, target_id, relation_type, created_at)
         VALUES (?1, 'log', ?2, ?3, ?4, 'derive', ?5)",
            params![
                derive_link_id,
                input.log_id,
                target_type,
                target_id,
                timestamp
            ],
        )
        .map_err(|error| format!("建立提升派生链接失败：{error}"))?;
    let back_link_id = id("link");
    transaction
        .execute(
            "INSERT INTO evidence_links
         (id, source_type, source_id, target_type, target_id, relation_type, created_at)
         VALUES (?1, ?2, ?3, 'log', ?4, 'reference', ?5)",
            params![
                back_link_id,
                target_type,
                target_id,
                input.log_id,
                timestamp
            ],
        )
        .map_err(|error| format!("建立日志反向互指链接失败：{error}"))?;

    let change_summary = format!(
        "日志「{}」提升为{}「{}」",
        input.log_id, input.target, target_label
    );
    let change_seq = append_change(
        &transaction,
        "日志提升",
        "log",
        &input.log_id,
        &change_summary,
        actor,
        &input.reason,
    )?;
    transaction
        .commit()
        .map_err(|error| format!("提交日志提升失败：{error}"))?;

    Ok(PromoteResult {
        target_type,
        target_id,
        target_label,
        derive_link_id,
        back_link_id,
        change_seq,
    })
}

pub fn list_compiled_pages(project_path: &str, kind: &str) -> Result<Vec<CompiledPage>, String> {
    let connection = project_db(project_path)?;
    if !table_exists(&connection, "compiled_pages")? {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare(
            "SELECT id FROM compiled_pages
             WHERE (?1 = '' OR kind = ?1)
             ORDER BY updated_at DESC, id",
        )
        .map_err(|error| format!("准备编译页查询失败：{error}"))?;
    let ids = statement
        .query_map([kind.trim()], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    ids.iter()
        .map(|page_id| read_compiled_page(&connection, page_id))
        .collect()
}

pub fn get_compiled_page(project_path: &str, page_id: &str) -> Result<CompiledPage, String> {
    let connection = project_db(project_path)?;
    read_compiled_page(&connection, page_id)
}

pub fn update_compiled_page(
    project_path: &str,
    page_id: &str,
    input: &CompiledPageUpdate,
) -> Result<CompiledPage, String> {
    let title = validate_text(&input.title, "编译页标题", 120)?;
    if input.summary.chars().count() > 1000 || input.body_markdown.len() > 256 * 1024 {
        return Err("编译页摘要不得超过 1000 字符，正文不得超过 256 KiB。".into());
    }
    if !COMPILED_STATUSES.contains(&input.status.as_str()) {
        return Err("不支持的编译页状态。".into());
    }
    if input.actor.chars().count() > 60 || input.reason.chars().count() > 500 {
        return Err("操作人不得超过 60 个字符，理由不得超过 500 个字符。".into());
    }
    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动编译页更新事务失败：{error}"))?;
    let exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM compiled_pages WHERE id = ?1)",
            [page_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if !exists {
        return Err("待更新的编译页不存在。".into());
    }
    transaction
        .execute(
            "UPDATE compiled_pages
            SET title = ?2, summary = ?3, body_markdown = ?4, status = ?5, updated_at = ?6
          WHERE id = ?1",
            params![
                page_id,
                title,
                input.summary.trim(),
                input.body_markdown,
                input.status,
                now()
            ],
        )
        .map_err(|error| format!("更新编译页失败：{error}"))?;
    append_change(
        &transaction,
        "分类变更",
        "compiled",
        page_id,
        &format!("编译页「{title}」更新为{}", input.status),
        &input.actor,
        &input.reason,
    )?;
    transaction
        .commit()
        .map_err(|error| format!("提交编译页更新失败：{error}"))?;
    read_compiled_page(&connection, page_id)
}

pub fn list_knowledge_changes(
    project_path: &str,
    event_type: &str,
    limit: i64,
) -> Result<Vec<KnowledgeChange>, String> {
    if !event_type.is_empty() && !CHANGE_EVENT_TYPES.contains(&event_type) {
        return Err(format!("不支持的变更事件类型：{event_type}"));
    }
    let limit = limit.clamp(1, 1000);
    let connection = project_db(project_path)?;
    if !table_exists(&connection, "knowledge_change_log")? {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare(
            "SELECT seq, event_type, entity_type, entity_id, summary, actor, reason, created_at
             FROM knowledge_change_log
             WHERE (?1 = '' OR event_type = ?1)
             ORDER BY seq DESC LIMIT ?2",
        )
        .map_err(|error| format!("准备知识变更日志查询失败：{error}"))?;
    let records = statement
        .query_map(params![event_type.trim(), limit], |row| {
            Ok(KnowledgeChange {
                seq: row.get(0)?,
                event_type: row.get(1)?,
                entity_type: row.get(2)?,
                entity_id: row.get(3)?,
                summary: row.get(4)?,
                actor: row.get(5)?,
                reason: row.get(6)?,
                created_at: row.get(7)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(records)
}

pub fn export_knowledge_change_log_markdown(project_path: &str) -> Result<String, String> {
    let changes = list_knowledge_changes(project_path, "", 1000)?;
    let mut lines = vec![
        "# 知识库变更日志".to_string(),
        String::new(),
        "> 对应 `00_知识库/log.md`；append-only 时间线，与业务检查日志分离但可互链。".to_string(),
        String::new(),
    ];
    for item in changes.iter().rev() {
        lines.push(format!(
            "## #{} {} · {}",
            item.seq, item.event_type, item.created_at
        ));
        lines.push(String::new());
        lines.push(format!(
            "- 对象：{} / `{}`",
            item.entity_type, item.entity_id
        ));
        lines.push(format!("- 摘要：{}", item.summary));
        if !item.actor.trim().is_empty() {
            lines.push(format!("- 操作人：{}", item.actor));
        }
        if !item.reason.trim().is_empty() {
            lines.push(format!("- 理由：{}", item.reason));
        }
        lines.push(String::new());
    }
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

    fn project() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "apm-knowledge-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        crate::project_store::initialize_project(
            path.to_str().unwrap(),
            "knowledge-test",
            "知识编译测试项目",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        path
    }

    fn sample_log(path: &Path) -> String {
        crate::audit_log_store::create_audit_log(
            path.to_str().unwrap(),
            &crate::audit_log_store::AuditLogInput {
                log_date: "2026-12-26".into(),
                title: "银行存款核对".into(),
                category: "资金检查".into(),
                tags: vec!["银行".into()],
                body_markdown: "## 检查发现\n余额与对账单存在差异。".into(),
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn promote_log_to_compiled_page_creates_bidirectional_links_and_change() {
        let path = project();
        let log_id = sample_log(&path);
        let result = promote_log_entry(
            path.to_str().unwrap(),
            &PromoteLogInput {
                log_id: log_id.clone(),
                target: "稳定知识页".into(),
                title: "银行账户核对口径".into(),
                summary: "按月核对余额".into(),
                actor: "杨骁".into(),
                reason: "高频复用".into(),
            },
        )
        .unwrap();
        assert_eq!(result.target_type, "compiled");
        assert!(result.change_seq.is_some());
        let page = get_compiled_page(path.to_str().unwrap(), &result.target_id).unwrap();
        assert_eq!(page.kind, "稳定知识页");
        assert_eq!(page.source_log_id, log_id);
        let links =
            crate::audit_log_store::list_log_links(path.to_str().unwrap(), &log_id).unwrap();
        assert!(links
            .iter()
            .any(|link| link.relation_type == "derive" && link.target_id == result.target_id));
        let connection = project_db(path.to_str().unwrap()).unwrap();
        let back: String = connection
            .query_row(
                "SELECT target_id FROM evidence_links WHERE id = ?1",
                [&result.back_link_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(back, log_id);
        drop(connection);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn promote_log_to_anomaly_allocates_issue_number_and_derive_link() {
        let path = project();
        let log_id = sample_log(&path);
        let first = promote_log_entry(
            path.to_str().unwrap(),
            &PromoteLogInput {
                log_id: log_id.clone(),
                target: "异常".into(),
                title: "余额差异".into(),
                summary: "差异 1200 元".into(),
                actor: "杨骁".into(),
                reason: "需核实".into(),
            },
        )
        .unwrap();
        assert_eq!(first.target_type, "anomaly");
        let anomaly =
            crate::anomaly_store::get_anomaly(path.to_str().unwrap(), &first.target_id).unwrap();
        assert_eq!(anomaly.issue_number, "APM-001");
        assert_eq!(anomaly.description, "差异 1200 元");
        assert_eq!(
            crate::audit_log_store::list_log_links(path.to_str().unwrap(), &log_id)
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn knowledge_change_log_is_append_only() {
        let path = project();
        let log_id = sample_log(&path);
        let result = promote_log_entry(
            path.to_str().unwrap(),
            &PromoteLogInput {
                log_id,
                target: "问题卡片".into(),
                title: "差异核实问题".into(),
                summary: "待确认来源".into(),
                actor: "杨骁".into(),
                reason: "交接".into(),
            },
        )
        .unwrap();
        let seq = result.change_seq.unwrap();
        let connection = project_db(path.to_str().unwrap()).unwrap();
        assert!(connection
            .execute(
                "UPDATE knowledge_change_log SET summary = '篡改' WHERE seq = ?1",
                [seq]
            )
            .is_err());
        assert!(connection
            .execute("DELETE FROM knowledge_change_log WHERE seq = ?1", [seq])
            .is_err());
        let changes = list_knowledge_changes(path.to_str().unwrap(), "日志提升", 20).unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].actor, "杨骁");
        assert_eq!(changes[0].reason, "交接");
        let markdown = export_knowledge_change_log_markdown(path.to_str().unwrap()).unwrap();
        assert!(markdown.contains("# 知识库变更日志"));
        assert!(markdown.contains("差异核实问题"));
        drop(connection);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn reject_invalid_promote_target_and_duplicate_links() {
        let path = project();
        let log_id = sample_log(&path);
        assert!(promote_log_entry(
            path.to_str().unwrap(),
            &PromoteLogInput {
                log_id: log_id.clone(),
                target: "未知".into(),
                title: "标题".into(),
                summary: "".into(),
                actor: "".into(),
                reason: "".into(),
            },
        )
        .is_err());
        let input = PromoteLogInput {
            log_id,
            target: "问题卡片".into(),
            title: "同一问题".into(),
            summary: "".into(),
            actor: "".into(),
            reason: "".into(),
        };
        assert!(promote_log_entry(path.to_str().unwrap(), &input).is_ok());
        assert!(promote_log_entry(path.to_str().unwrap(), &input).is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn update_compiled_page_status_and_summary() {
        let path = project();
        let log_id = sample_log(&path);
        let promoted = promote_log_entry(
            path.to_str().unwrap(),
            &PromoteLogInput {
                log_id,
                target: "稳定知识页".into(),
                title: "口径".into(),
                summary: "初稿".into(),
                actor: "杨骁".into(),
                reason: "".into(),
            },
        )
        .unwrap();
        let updated = update_compiled_page(
            path.to_str().unwrap(),
            &promoted.target_id,
            &CompiledPageUpdate {
                title: "口径（修订）".into(),
                summary: "定稿".into(),
                body_markdown: "正文".into(),
                status: "已确认".into(),
                actor: "复核人".into(),
                reason: "复核通过".into(),
            },
        )
        .unwrap();
        assert_eq!(updated.status, "已确认");
        assert_eq!(updated.summary, "定稿");
        assert_eq!(
            list_compiled_pages(path.to_str().unwrap(), "稳定知识页")
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }
}
