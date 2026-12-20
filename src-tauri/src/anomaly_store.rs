use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
const MAX_DESCRIPTION_BYTES: usize = 32 * 1024;

fn now() -> String {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().to_string()
}

fn id(prefix: &str) -> String {
    format!("{prefix}-{}-{}", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

fn project_db(project_path: &str) -> Result<Connection, String> {
    crate::project_store::open_project(project_path)?;
    let root = Path::new(project_path);
    let metadata = std::fs::symlink_metadata(root).map_err(|error| format!("无法读取项目目录：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let database = root.canonicalize().map_err(|error| error.to_string())?.join(".audit").join("project.db");
    let metadata = std::fs::symlink_metadata(&database).map_err(|error| format!("无法读取项目数据库：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    let connection = Connection::open(database).map_err(|error| format!("打开项目数据库失败：{error}"))?;
    connection.pragma_update(None, "foreign_keys", "ON").map_err(|error| error.to_string())?;
    connection.busy_timeout(std::time::Duration::from_secs(5)).map_err(|error| error.to_string())?;
    Ok(connection)
}

const STATUSES: &[&str] = &["待核实", "核实中", "待整改", "整改中", "待复核", "已关闭", "暂缓"];

fn validate_status(status: &str) -> Result<(), String> {
    if STATUSES.contains(&status) { Ok(()) } else { Err(format!("不支持的异常事项状态：{status}")) }
}

fn validate_input(issue_number: &str, title: &str, category: &str, description: &str, occurrence_date: &str, assigned_to: &str) -> Result<(), String> {
    if issue_number.trim().is_empty() || issue_number.chars().count() > 40 {
        return Err("异常事项编号不能为空且不得超过 40 个字符。".into());
    }
    if title.trim().is_empty() || title.chars().count() > 160 {
        return Err("异常事项标题不能为空且不得超过 160 个字符。".into());
    }
    if category.trim().is_empty() || category.chars().count() > 40 {
        return Err("异常事项分类不能为空且不得超过 40 个字符。".into());
    }
    if description.len() > MAX_DESCRIPTION_BYTES {
        return Err("异常事项描述不得超过 32 KiB。".into());
    }
    if occurrence_date.chars().count() > 40 || assigned_to.chars().count() > 120 {
        return Err("发生日期或责任人字段超出长度限制。".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyInput {
    pub issue_number: String,
    pub title: String,
    pub category: String,
    pub description: String,
    pub occurrence_date: String,
    pub assigned_to: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyUpdate {
    pub title: String,
    pub category: String,
    pub description: String,
    pub occurrence_date: String,
    pub assigned_to: String,
    pub resolution: String,
    pub review_note: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusTransitionInput {
    pub to_status: String,
    pub actor: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyRecord {
    pub id: String,
    pub issue_number: String,
    pub title: String,
    pub category: String,
    pub status: String,
    pub description: String,
    pub occurrence_date: String,
    pub assigned_to: String,
    pub resolution: String,
    pub review_note: String,
    pub created_at: String,
    pub updated_at: String,
    pub closed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyHistoryRecord {
    pub id: String,
    pub anomaly_id: String,
    pub from_status: String,
    pub to_status: String,
    pub actor: String,
    pub note: String,
    pub changed_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyEvidenceRecord {
    pub id: String,
    pub anomaly_id: String,
    pub target_type: String,
    pub target_id: String,
    pub relation_type: String,
    pub source_version: String,
    pub sha256: String,
    pub source_label: String,
    pub captured_at: String,
    pub created_at: String,
}

fn read_anomaly(connection: &Connection, anomaly_id: &str) -> Result<AnomalyRecord, String> {
    connection.query_row(
        "SELECT id, issue_number, title, category, status, description, occurrence_date, assigned_to,
                resolution, review_note, created_at, updated_at, closed_at
         FROM anomalies WHERE id = ?1",
        [anomaly_id],
        |row| Ok(AnomalyRecord {
            id: row.get(0)?, issue_number: row.get(1)?, title: row.get(2)?, category: row.get(3)?,
            status: row.get(4)?, description: row.get(5)?, occurrence_date: row.get(6)?,
            assigned_to: row.get(7)?, resolution: row.get(8)?, review_note: row.get(9)?,
            created_at: row.get(10)?, updated_at: row.get(11)?, closed_at: row.get(12)?,
        }),
    ).map_err(|error| format!("读取异常事项失败：{error}"))
}

pub fn create_anomaly(project_path: &str, input: &AnomalyInput) -> Result<AnomalyRecord, String> {
    validate_input(&input.issue_number, &input.title, &input.category, &input.description, &input.occurrence_date, &input.assigned_to)?;
    let mut connection = project_db(project_path)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动异常事项事务失败：{error}"))?;
    let anomaly_id = id("anomaly");
    let timestamp = now();
    transaction.execute(
        "INSERT INTO anomalies (id, issue_number, title, category, status, description, occurrence_date,
         assigned_to, resolution, review_note, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, '待核实', ?5, ?6, ?7, '', '', ?8, ?8)",
        params![anomaly_id, input.issue_number.trim(), input.title.trim(), input.category.trim(),
            input.description, input.occurrence_date.trim(), input.assigned_to.trim(), timestamp],
    ).map_err(|error| format!("创建异常事项失败（编号可能重复）：{error}"))?;
    transaction.execute(
        "INSERT INTO anomaly_status_history (id, anomaly_id, from_status, to_status, actor, note, changed_at)
         VALUES (?1, ?2, '', '待核实', ?3, '事项登记', ?4)",
        params![id("anomaly-history"), anomaly_id, input.assigned_to.trim(), timestamp],
    ).map_err(|error| format!("记录异常事项初始状态失败：{error}"))?;
    transaction.commit().map_err(|error| format!("提交异常事项失败：{error}"))?;
    let connection = project_db(project_path)?;
    read_anomaly(&connection, &anomaly_id)
}

pub fn get_anomaly(project_path: &str, anomaly_id: &str) -> Result<AnomalyRecord, String> {
    let connection = project_db(project_path)?;
    read_anomaly(&connection, anomaly_id)
}

pub fn list_anomalies(project_path: &str, query: &str, category: &str, status: &str) -> Result<Vec<AnomalyRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection.prepare(
        "SELECT id FROM anomalies
         WHERE (?1 = '' OR issue_number LIKE '%' || ?1 || '%' OR title LIKE '%' || ?1 || '%' OR description LIKE '%' || ?1 || '%' OR assigned_to LIKE '%' || ?1 || '%')
           AND (?2 = '' OR category = ?2) AND (?3 = '' OR status = ?3)
         ORDER BY updated_at DESC, issue_number"
    ).map_err(|error| error.to_string())?;
    let ids = statement.query_map(params![query.trim(), category.trim(), status.trim()], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|error| error.to_string())?;
    ids.iter().map(|anomaly_id| read_anomaly(&connection, anomaly_id)).collect()
}


#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyCountRecord {
    pub label: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyDashboardStats {
    pub total: u32,
    pub active: u32,
    pub closed: u32,
    pub paused: u32,
    pub by_status: Vec<AnomalyCountRecord>,
    pub by_category: Vec<AnomalyCountRecord>,
}

pub fn get_anomaly_dashboard_stats(project_path: &str) -> Result<AnomalyDashboardStats, String> {
    let connection = project_db(project_path)?;
    let total: u32 = connection.query_row("SELECT COUNT(*) FROM anomalies", [], |row| row.get(0))
        .map_err(|error| format!("统计异常事项总数失败：{error}"))?;
    let closed: u32 = connection.query_row("SELECT COUNT(*) FROM anomalies WHERE status = '已关闭'", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let paused: u32 = connection.query_row("SELECT COUNT(*) FROM anomalies WHERE status = '暂缓'", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let mut status_statement = connection.prepare(
        "SELECT status, COUNT(*) FROM anomalies GROUP BY status ORDER BY status",
    ).map_err(|error| error.to_string())?;
    let by_status = status_statement.query_map([], |row| Ok(AnomalyCountRecord {
        label: row.get(0)?,
        count: row.get::<_, i64>(1)?.max(0) as u32,
    })).map_err(|error| error.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| error.to_string())?;
    drop(status_statement);
    let mut category_statement = connection.prepare(
        "SELECT category, COUNT(*) FROM anomalies GROUP BY category ORDER BY COUNT(*) DESC, category",
    ).map_err(|error| error.to_string())?;
    let by_category = category_statement.query_map([], |row| Ok(AnomalyCountRecord {
        label: row.get(0)?,
        count: row.get::<_, i64>(1)?.max(0) as u32,
    })).map_err(|error| error.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| error.to_string())?;
    Ok(AnomalyDashboardStats {
        total,
        active: total.saturating_sub(closed).saturating_sub(paused),
        closed,
        paused,
        by_status,
        by_category,
    })
}

pub fn update_anomaly(project_path: &str, anomaly_id: &str, update: &AnomalyUpdate) -> Result<AnomalyRecord, String> {
    validate_input("valid-id", &update.title, &update.category, &update.description, &update.occurrence_date, &update.assigned_to)?;
    if update.resolution.len() > 16 * 1024 || update.review_note.len() > 16 * 1024 {
        return Err("整改情况或复核意见不得超过 16 KiB。".into());
    }
    let connection = project_db(project_path)?;
    let changed = connection.execute(
        "UPDATE anomalies SET title = ?2, category = ?3, description = ?4, occurrence_date = ?5,
         assigned_to = ?6, resolution = ?7, review_note = ?8, updated_at = ?9 WHERE id = ?1",
        params![anomaly_id, update.title.trim(), update.category.trim(), update.description,
            update.occurrence_date.trim(), update.assigned_to.trim(), update.resolution,
            update.review_note, now()],
    ).map_err(|error| format!("更新异常事项失败：{error}"))?;
    if changed == 0 { return Err("待更新的异常事项不存在。".into()); }
    read_anomaly(&connection, anomaly_id)
}

fn transition_allowed(from: &str, to: &str) -> bool {
    matches!((from, to),
        ("待核实", "核实中" | "暂缓")
        | ("核实中", "待整改" | "待复核" | "暂缓")
        | ("待整改", "整改中" | "暂缓")
        | ("整改中", "待复核" | "待整改" | "暂缓")
        | ("待复核", "已关闭" | "整改中")
        | ("已关闭", "核实中")
        | ("暂缓", "核实中" | "待整改")
    )
}

pub fn transition_anomaly_status(project_path: &str, anomaly_id: &str, input: &StatusTransitionInput) -> Result<AnomalyRecord, String> {
    validate_status(&input.to_status)?;
    if input.actor.chars().count() > 120 || input.note.chars().count() > 2000 {
        return Err("状态变更责任人或说明超出长度限制。".into());
    }
    let mut connection = project_db(project_path)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动状态变更事务失败：{error}"))?;
    let current: (String, String, String) = transaction.query_row(
        "SELECT status, resolution, review_note FROM anomalies WHERE id = ?1",
        [anomaly_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional().map_err(|error| error.to_string())?
      .ok_or_else(|| "待流转的异常事项不存在。".to_string())?;
    if !transition_allowed(&current.0, &input.to_status) {
        return Err(format!("不允许异常事项从“{}”流转到“{}”。", current.0, input.to_status));
    }
    if input.to_status == "已关闭" && (current.1.trim().is_empty() || current.2.trim().is_empty()) {
        return Err("关闭异常事项前必须填写整改情况和复核意见。".into());
    }
    let timestamp = now();
    transaction.execute(
        "UPDATE anomalies SET status = ?2, updated_at = ?3, closed_at = ?4 WHERE id = ?1",
        params![anomaly_id, input.to_status, timestamp, if input.to_status == "已关闭" { Some(timestamp.as_str()) } else { None }],
    ).map_err(|error| format!("更新异常事项状态失败：{error}"))?;
    transaction.execute(
        "INSERT INTO anomaly_status_history (id, anomaly_id, from_status, to_status, actor, note, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id("anomaly-history"), anomaly_id, current.0, input.to_status, input.actor.trim(), input.note.trim(), timestamp],
    ).map_err(|error| format!("记录状态变更历史失败：{error}"))?;
    transaction.commit().map_err(|error| format!("提交状态变更失败：{error}"))?;
    let connection = project_db(project_path)?;
    read_anomaly(&connection, anomaly_id)
}

fn evidence_target_exists(connection: &Connection, target_type: &str, target_id: &str) -> Result<bool, String> {
    let table = match target_type {
        "asset" => "assets",
        "log" => "audit_logs",
        "sql" => "sql_scripts",
        "sql_run" => "sql_run_records",
        _ => return Err("证据目标类型仅支持 asset、log、sql、sql_run。".into()),
    };
    connection.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = ?1)"), [target_id], |row| row.get(0))
        .map_err(|error| format!("校验证据目标失败：{error}"))
}

fn evidence_snapshot(
    connection: &Connection,
    target_type: &str,
    target_id: &str,
) -> Result<(String, String, String), String> {
    match target_type {
        "asset" => connection.query_row(
            "SELECT a.original_name,
                    COALESCE((SELECT v.sha256 FROM asset_versions v WHERE v.asset_id = a.id ORDER BY v.version_no DESC LIMIT 1), a.sha256),
                    COALESCE((SELECT CAST(v.version_no AS TEXT) FROM asset_versions v WHERE v.asset_id = a.id ORDER BY v.version_no DESC LIMIT 1), 'original')
             FROM assets a WHERE a.id = ?1 AND a.deleted_at IS NULL",
            [target_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).map_err(|error| format!("读取资料证据快照失败：{error}")),
        "log" => {
            let (title, body, version): (String, String, String) = connection.query_row(
                "SELECT title, body_markdown, updated_at FROM audit_logs WHERE id = ?1",
                [target_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            ).map_err(|error| format!("读取日志证据快照失败：{error}"))?;
            Ok((title, format!("{:x}", Sha256::digest(body.as_bytes())), version))
        }
        "sql" => connection.query_row(
            "SELECT s.title, v.content_sha256, CAST(v.version_no AS TEXT)
             FROM sql_scripts s JOIN sql_script_versions v ON v.id = s.current_version_id
             WHERE s.id = ?1",
            [target_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).map_err(|error| format!("读取 SQL 脚本证据快照失败：{error}")),
        "sql_run" => connection.query_row(
            "SELECT s.title, v.content_sha256, CAST(v.version_no AS TEXT)
             FROM sql_run_records r
             JOIN sql_scripts s ON s.id = r.script_id
             JOIN sql_script_versions v ON v.id = r.script_version_id
             WHERE r.id = ?1",
            [target_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).map_err(|error| format!("读取 SQL 运行证据快照失败：{error}")),
        _ => Err("证据目标类型无效。".into()),
    }
}

pub fn link_anomaly_evidence(project_path: &str, anomaly_id: &str, target_type: &str, target_id: &str, relation_type: &str) -> Result<AnomalyEvidenceRecord, String> {
    if !matches!(relation_type, "supports" | "contradicts" | "context" | "remediation") {
        return Err("证据关系类型无效。".into());
    }
    let mut connection = project_db(project_path)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let exists: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM anomalies WHERE id = ?1)", [anomaly_id], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if !exists { return Err("异常事项不存在。".into()); }
    if !evidence_target_exists(&transaction, target_type, target_id)? {
        return Err(format!("证据目标不存在：{target_type}:{target_id}"));
    }
    let link_id = id("evidence");
    let timestamp = now();
    transaction.execute(
        "INSERT INTO evidence_links (id, source_type, source_id, target_type, target_id, relation_type, created_at)
         VALUES (?1, 'anomaly', ?2, ?3, ?4, ?5, ?6)",
        params![link_id, anomaly_id, target_type, target_id, relation_type, timestamp],
    ).map_err(|error| format!("建立证据关联失败（可能已存在相同关系）：{error}"))?;
    let (source_label, sha256, source_version) =
        evidence_snapshot(&transaction, target_type, target_id)?;
    transaction.execute(
        "INSERT INTO anomaly_evidence_snapshots
         (id, evidence_link_id, source_version, sha256, source_label, captured_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id("evidence-snapshot"), link_id, source_version, sha256, source_label, timestamp],
    ).map_err(|error| format!("保存证据来源快照失败：{error}"))?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(AnomalyEvidenceRecord {
        id: link_id,
        anomaly_id: anomaly_id.to_string(),
        target_type: target_type.to_string(),
        target_id: target_id.to_string(),
        relation_type: relation_type.to_string(),
        source_version,
        sha256,
        source_label,
        captured_at: timestamp.clone(),
        created_at: timestamp,
    })
}

pub fn list_anomaly_evidence(
    project_path: &str,
    anomaly_id: &str,
) -> Result<Vec<AnomalyEvidenceRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection.prepare(
        "SELECT e.id, e.source_id, e.target_type, e.target_id, e.relation_type,
                s.source_version, s.sha256, s.source_label, s.captured_at, e.created_at
         FROM evidence_links e
         JOIN anomaly_evidence_snapshots s ON s.evidence_link_id = e.id
         WHERE e.source_type = 'anomaly' AND e.source_id = ?1
         ORDER BY e.created_at, e.target_type, e.target_id",
    ).map_err(|error| error.to_string())?;
    let records = statement.query_map([anomaly_id], |row| {
        Ok(AnomalyEvidenceRecord {
            id: row.get(0)?,
            anomaly_id: row.get(1)?,
            target_type: row.get(2)?,
            target_id: row.get(3)?,
            relation_type: row.get(4)?,
            source_version: row.get(5)?,
            sha256: row.get(6)?,
            source_label: row.get(7)?,
            captured_at: row.get(8)?,
            created_at: row.get(9)?,
        })
    }).map_err(|error| error.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| error.to_string())?;
    Ok(records)
}

pub fn list_anomaly_history(
    project_path: &str,
    anomaly_id: &str,
) -> Result<Vec<AnomalyHistoryRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection.prepare(
        "SELECT id, anomaly_id, from_status, to_status, actor, note, changed_at
         FROM anomaly_status_history WHERE anomaly_id = ?1 ORDER BY rowid",
    ).map_err(|error| error.to_string())?;
    let records = statement.query_map([anomaly_id], |row| {
        Ok(AnomalyHistoryRecord {
            id: row.get(0)?,
            anomaly_id: row.get(1)?,
            from_status: row.get(2)?,
            to_status: row.get(3)?,
            actor: row.get(4)?,
            note: row.get(5)?,
            changed_at: row.get(6)?,
        })
    }).map_err(|error| error.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| error.to_string())?;
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

    fn project() -> PathBuf {
        let path = std::env::temp_dir().join(format!("apm-anomaly-test-{}-{}", std::process::id(), NEXT_TEST.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&path).unwrap();
        crate::project_store::initialize_project(path.to_str().unwrap(), "anomaly-test", "异常测试项目", None, "标准 SQL", &[]).unwrap();
        path
    }

    fn input(number: &str) -> AnomalyInput {
        AnomalyInput { issue_number: number.into(), title: "银行余额差异".into(), category: "资金".into(), description: "账面余额与对账单不一致".into(), occurrence_date: "2026-12-20".into(), assigned_to: "审计员".into() }
    }

    fn update() -> AnomalyUpdate {
        AnomalyUpdate { title: "银行余额差异".into(), category: "资金".into(), description: "已核对差异".into(), occurrence_date: "2026-12-20".into(), assigned_to: "审计员".into(), resolution: "已取得补充凭证并完成调整".into(), review_note: "复核通过".into() }
    }

    fn transition(status: &str) -> StatusTransitionInput {
        StatusTransitionInput { to_status: status.into(), actor: "复核人".into(), note: "状态流转".into() }
    }

    #[test]
    fn creates_anomaly_with_initial_history() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-001")).unwrap();
        assert_eq!(item.status, "待核实");
        assert_eq!(list_anomaly_history(path.to_str().unwrap(), &item.id).unwrap().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn retrieves_anomaly_by_id() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-002")).unwrap();
        assert_eq!(get_anomaly(path.to_str().unwrap(), &item.id).unwrap(), item);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_duplicate_issue_number() {
        let path = project();
        create_anomaly(path.to_str().unwrap(), &input("YC-003")).unwrap();
        assert!(create_anomaly(path.to_str().unwrap(), &input("YC-003")).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn updates_anomaly_details() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-004")).unwrap();
        let saved = update_anomaly(path.to_str().unwrap(), &item.id, &update()).unwrap();
        assert_eq!(saved.resolution, "已取得补充凭证并完成调整");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_update_for_missing_anomaly() {
        let path = project();
        assert!(update_anomaly(path.to_str().unwrap(), "missing", &update()).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn filters_anomalies_by_status_category_and_text() {
        let path = project();
        let a = create_anomaly(path.to_str().unwrap(), &input("YC-005")).unwrap();
        create_anomaly(path.to_str().unwrap(), &input("YC-006")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &a.id, &transition("核实中")).unwrap();
        assert_eq!(list_anomalies(path.to_str().unwrap(), "", "", "核实中").unwrap().len(), 1);
        assert_eq!(list_anomalies(path.to_str().unwrap(), "", "资金", "").unwrap().len(), 2);
        assert_eq!(list_anomalies(path.to_str().unwrap(), "YC-006", "", "").unwrap().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn follows_allowed_status_path() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-007")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("核实中")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("待整改")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("整改中")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("待复核")).unwrap();
        let closed = transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("已关闭"));
        assert!(closed.is_err(), "closing requires resolution and review note");
        update_anomaly(path.to_str().unwrap(), &item.id, &update()).unwrap();
        assert_eq!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("已关闭")).unwrap().status, "已关闭");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_invalid_status_transition() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-008")).unwrap();
        assert!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("已关闭")).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn records_actor_and_note_for_every_transition() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-009")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("核实中")).unwrap();
        let history = list_anomaly_history(path.to_str().unwrap(), &item.id).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].actor, "复核人");
        assert_eq!(history[1].from_status, "待核实");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn allows_reopening_closed_anomaly() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-010")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("核实中")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("待整改")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("整改中")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("待复核")).unwrap();
        update_anomaly(path.to_str().unwrap(), &item.id, &update()).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("已关闭")).unwrap();
        assert_eq!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("核实中")).unwrap().status, "核实中");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn supports_pause_and_resume_path() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-011")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("暂缓")).unwrap();
        assert_eq!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("核实中")).unwrap().status, "核实中");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_unknown_status_value() {
        assert!(validate_status("未知状态").is_err());
    }

    #[test]
    fn validates_issue_number_required_and_length() {
        let path = project();
        let mut value = input(" ");
        assert!(create_anomaly(path.to_str().unwrap(), &value).is_err());
        value.issue_number = "N".repeat(41);
        assert!(create_anomaly(path.to_str().unwrap(), &value).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn validates_title_and_category_limits() {
        let path = project();
        let mut value = input("YC-012");
        value.title = "标".repeat(161);
        assert!(create_anomaly(path.to_str().unwrap(), &value).is_err());
        value = input("YC-013");
        value.category = "类".repeat(41);
        assert!(create_anomaly(path.to_str().unwrap(), &value).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn validates_description_size() {
        let path = project();
        let mut value = input("YC-014");
        value.description = "x".repeat(MAX_DESCRIPTION_BYTES + 1);
        assert!(create_anomaly(path.to_str().unwrap(), &value).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn validates_assignee_and_date_limits() {
        let path = project();
        let mut value = input("YC-015");
        value.assigned_to = "人".repeat(121);
        assert!(create_anomaly(path.to_str().unwrap(), &value).is_err());
        value = input("YC-016");
        value.occurrence_date = "d".repeat(41);
        assert!(create_anomaly(path.to_str().unwrap(), &value).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_closing_without_resolution_and_review() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-017")).unwrap();
        for status in ["核实中", "待整改", "整改中", "待复核"] {
            transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition(status)).unwrap();
        }
        assert!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("已关闭")).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn records_evidence_reference_to_existing_asset() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-018")).unwrap();
        let connection = project_db(path.to_str().unwrap()).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-evidence', 'assets/evidence.txt', 'evidence.txt', 1, ?1, 'now')",
            ["d".repeat(64)],
        ).unwrap();
        drop(connection);
        let evidence = link_anomaly_evidence(path.to_str().unwrap(), &item.id, "asset", "asset-evidence", "supports").unwrap();
        assert_eq!(evidence.target_id, "asset-evidence");
        assert_eq!(list_anomaly_evidence(path.to_str().unwrap(), &item.id).unwrap().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_evidence_link_to_missing_target() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-019")).unwrap();
        assert!(link_anomaly_evidence(path.to_str().unwrap(), &item.id, "asset", "missing", "supports").is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_unsupported_evidence_target_type() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-020")).unwrap();
        assert!(link_anomaly_evidence(path.to_str().unwrap(), &item.id, "file", "id", "supports").is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_unsupported_evidence_relation() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-021")).unwrap();
        assert!(link_anomaly_evidence(path.to_str().unwrap(), &item.id, "asset", "asset", "unknown").is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_evidence_for_missing_anomaly() {
        let path = project();
        assert!(link_anomaly_evidence(path.to_str().unwrap(), "missing", "asset", "asset", "supports").is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_duplicate_evidence_relation() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-022")).unwrap();
        let connection = project_db(path.to_str().unwrap()).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-dup', 'assets/dup.txt', 'dup.txt', 1, ?1, 'now')",
            ["e".repeat(64)],
        ).unwrap();
        drop(connection);
        link_anomaly_evidence(path.to_str().unwrap(), &item.id, "asset", "asset-dup", "supports").unwrap();
        assert!(link_anomaly_evidence(path.to_str().unwrap(), &item.id, "asset", "asset-dup", "supports").is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_invalid_transition_actor_and_note_lengths() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-023")).unwrap();
        let mut change = transition("核实中");
        change.actor = "人".repeat(121);
        assert!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &change).is_err());
        change = transition("核实中");
        change.note = "n".repeat(2001);
        assert!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &change).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn lists_anomaly_evidence_empty_for_new_item() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-024")).unwrap();
        assert!(list_anomaly_evidence(path.to_str().unwrap(), &item.id).unwrap().is_empty());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn updates_closed_at_on_close_and_clears_on_reopen() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-025")).unwrap();
        for status in ["核实中", "待整改", "整改中", "待复核"] {
            transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition(status)).unwrap();
        }
        update_anomaly(path.to_str().unwrap(), &item.id, &update()).unwrap();
        let closed = transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("已关闭")).unwrap();
        assert!(closed.closed_at.is_some());
        let reopened = transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("核实中")).unwrap();
        assert!(reopened.closed_at.is_none());
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn rejects_transition_skipping_required_verification_stage() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-026")).unwrap();
        assert!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("待整改")).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_transition_from_waiting_review_back_to_verification() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-027")).unwrap();
        for status in ["核实中", "待整改", "整改中", "待复核"] {
            transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition(status)).unwrap();
        }
        assert!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("核实中")).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn records_evidence_reference_to_existing_log() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-028")).unwrap();
        let log = crate::audit_log_store::create_audit_log(
            path.to_str().unwrap(),
            &crate::audit_log_store::AuditLogInput {
                log_date: "2026-12-20".into(), title: "现场核查".into(), category: "日常检查".into(),
                tags: vec![], body_markdown: "核查记录".into(),
            },
        ).unwrap();
        assert_eq!(link_anomaly_evidence(path.to_str().unwrap(), &item.id, "log", &log.id, "context").unwrap().target_type, "log");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn records_evidence_reference_to_existing_sql_script() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-029")).unwrap();
        let script = crate::sql_store::create_sql_script(path.to_str().unwrap(), "核查脚本", "MySQL", "", "SELECT 1;").unwrap();
        assert_eq!(link_anomaly_evidence(path.to_str().unwrap(), &item.id, "sql", &script.id, "supports").unwrap().target_type, "sql");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn records_evidence_reference_to_manual_sql_run() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-030")).unwrap();
        let script = crate::sql_store::create_sql_script(path.to_str().unwrap(), "核查脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version = crate::sql_store::list_sql_script_versions(path.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let run = crate::sql_store::record_manual_sql_run(
            path.to_str().unwrap(), &script.id, &version.id,
            &crate::sql_store::SqlManualRunInput {
                run_at: "2026-12-20".into(), executor: "审计员".into(), environment: "外部环境".into(),
                outcome: "manual-success".into(), summary: "已人工核对".into(), note: "".into(),
            },
        ).unwrap();
        assert_eq!(link_anomaly_evidence(path.to_str().unwrap(), &item.id, "sql_run", &run.id, "supports").unwrap().target_type, "sql_run");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_empty_resolution_and_review_before_close() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-031")).unwrap();
        for status in ["核实中", "待整改", "整改中", "待复核"] {
            transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition(status)).unwrap();
        }
        let mut fields = update();
        fields.review_note.clear();
        update_anomaly(path.to_str().unwrap(), &item.id, &fields).unwrap();
        assert!(transition_anomaly_status(path.to_str().unwrap(), &item.id, &transition("已关闭")).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn evidence_snapshot_keeps_original_hash_after_source_changes() {
        let path = project();
        let item = create_anomaly(path.to_str().unwrap(), &input("YC-032")).unwrap();
        let connection = project_db(path.to_str().unwrap()).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at)
             VALUES ('asset-snapshot', 'assets/snapshot.txt', 'snapshot.txt', 1, ?1, '未分类', '{}', 'now')",
            ["a".repeat(64)],
        ).unwrap();
        drop(connection);
        let linked = link_anomaly_evidence(path.to_str().unwrap(), &item.id, "asset", "asset-snapshot", "supports").unwrap();
        assert_eq!(linked.sha256, "a".repeat(64));
        assert_eq!(linked.source_version, "original");
        let connection = project_db(path.to_str().unwrap()).unwrap();
        connection.execute("UPDATE assets SET sha256 = ?1 WHERE id = 'asset-snapshot'", ["b".repeat(64)]).unwrap();
        drop(connection);
        let saved = list_anomaly_evidence(path.to_str().unwrap(), &item.id).unwrap();
        assert_eq!(saved[0].sha256, "a".repeat(64));
        assert_eq!(saved[0].source_label, "snapshot.txt");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn dashboard_stats_count_open_closed_paused_and_categories() {
        let path = project();
        let first = create_anomaly(path.to_str().unwrap(), &input("YC-040")).unwrap();
        let mut second_input = input("YC-041");
        second_input.category = "收入".into();
        let second = create_anomaly(path.to_str().unwrap(), &second_input).unwrap();
        let third = create_anomaly(path.to_str().unwrap(), &input("YC-042")).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &first.id, &transition("暂缓")).unwrap();
        for status in ["核实中", "待整改", "整改中", "待复核"] {
            transition_anomaly_status(path.to_str().unwrap(), &second.id, &transition(status)).unwrap();
        }
        update_anomaly(path.to_str().unwrap(), &second.id, &update()).unwrap();
        transition_anomaly_status(path.to_str().unwrap(), &second.id, &transition("已关闭")).unwrap();
        let stats = get_anomaly_dashboard_stats(path.to_str().unwrap()).unwrap();
        assert_eq!(stats.total, 3);
        assert_eq!(stats.active, 1);
        assert_eq!(stats.closed, 1);
        assert_eq!(stats.paused, 1);
        assert_eq!(stats.by_category.len(), 2);
        assert_eq!(stats.by_status.iter().map(|item| item.count).sum::<u32>(), 3);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn dashboard_stats_return_zero_counts_for_empty_project() {
        let path = project();
        let stats = get_anomaly_dashboard_stats(path.to_str().unwrap()).unwrap();
        assert_eq!(stats.total, 0);
        assert_eq!(stats.active, 0);
        assert!(stats.by_status.is_empty());
        fs::remove_dir_all(path).unwrap();
    }

}
