//! FR-4.3 疑点数据对象化与「疑点 → 异常」转化（schema v13）。
//!
//! 疑点由 SQL 人工运行记录派生，绑定来源脚本版本与 SHA-256；升级为异常时
//! 在单个 Immediate 事务内分配 APM 编号、建立双向 derive/reference 链接并
//! 追加 append-only 知识库变更日志。

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const SUSPICION_STATUSES: &[&str] = &["待核实", "已转异常", "已排除"];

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
    crate::knowledge_store::table_exists(connection, name)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspicionInput {
    pub title: String,
    pub description: String,
    pub source_run_id: String,
    pub raised_by: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteSuspicionInput {
    pub title: String,
    pub category: String,
    pub description: String,
    pub occurrence_date: String,
    pub assigned_to: String,
    pub actor: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SuspicionRecord {
    pub id: String,
    pub suspicion_no: String,
    pub title: String,
    pub description: String,
    pub source_run_id: String,
    pub source_script_id: String,
    pub source_version_id: String,
    pub source_version_no: i64,
    pub source_sha256: String,
    pub status: String,
    pub raised_by: String,
    pub anomaly_id: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SuspicionCreateResult {
    pub suspicion: SuspicionRecord,
    pub derive_link_id: String,
    pub back_link_id: String,
    pub change_seq: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PromoteSuspicionResult {
    pub suspicion_id: String,
    pub anomaly_id: String,
    pub issue_number: String,
    pub derive_link_id: String,
    pub back_link_id: String,
    pub change_seq: Option<i64>,
}

fn validate_text(value: &str, label: &str, max: usize) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return Err(format!("{label}须为 1 至 {max} 个字符。"));
    }
    Ok(trimmed.to_string())
}

fn next_number(
    connection: &Connection,
    table: &str,
    column: &str,
    prefix: &str,
) -> Result<String, String> {
    let sql = format!("SELECT {column} FROM {table}");
    let mut statement = connection
        .prepare(&sql)
        .map_err(|error| format!("读取编号失败：{error}"))?;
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
    Ok(format!("{prefix}{:03}", max_number + 1))
}

fn read_suspicion(connection: &Connection, suspicion_id: &str) -> Result<SuspicionRecord, String> {
    connection
        .query_row(
            "SELECT s.id, s.suspicion_no, s.title, s.description, s.source_run_id,
                    s.source_script_id, s.source_version_id, s.source_version_no,
                    s.source_sha256, s.status, s.raised_by, s.created_at, s.updated_at,
                    (SELECT l.target_id FROM evidence_links l
                      WHERE l.source_type = 'suspicion' AND l.source_id = s.id
                        AND l.target_type = 'anomaly' AND l.relation_type = 'derive'
                      ORDER BY l.created_at, l.id LIMIT 1)
             FROM suspicion_items s WHERE s.id = ?1",
            [suspicion_id],
            |row| {
                Ok(SuspicionRecord {
                    id: row.get(0)?,
                    suspicion_no: row.get(1)?,
                    title: row.get(2)?,
                    description: row.get(3)?,
                    source_run_id: row.get(4)?,
                    source_script_id: row.get(5)?,
                    source_version_id: row.get(6)?,
                    source_version_no: row.get(7)?,
                    source_sha256: row.get(8)?,
                    status: row.get(9)?,
                    raised_by: row.get(10)?,
                    created_at: row.get(11)?,
                    updated_at: row.get(12)?,
                    anomaly_id: row.get::<_, Option<String>>(13)?.unwrap_or_default(),
                })
            },
        )
        .optional()
        .map_err(|error| format!("读取疑点数据失败：{error}"))?
        .ok_or_else(|| "疑点数据不存在。".to_string())
}

pub fn create_suspicion_item(
    project_path: &str,
    input: &SuspicionInput,
) -> Result<SuspicionCreateResult, String> {
    let title = validate_text(&input.title, "疑点标题", 120)?;
    if input.description.chars().count() > 4000 {
        return Err("疑点描述不得超过 4000 个字符。".into());
    }
    if input.raised_by.chars().count() > 60 || input.reason.chars().count() > 500 {
        return Err("提出人不得超过 60 个字符，理由不得超过 500 个字符。".into());
    }
    let source_run_id = input.source_run_id.trim().to_string();
    if source_run_id.len() > 120 {
        return Err("来源运行记录 ID 过长。".into());
    }

    let mut connection = project_db(project_path)?;
    if !table_exists(&connection, "suspicion_items")? {
        return Err("当前项目数据库不支持疑点数据，请先升级至 schema v13。".into());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动疑点登记事务失败：{error}"))?;

    let source = if source_run_id.is_empty() {
        (String::new(), String::new(), 0i64, String::new())
    } else {
        transaction
            .query_row(
                "SELECT r.script_id, r.script_version_id, v.version_no, v.content_sha256
                 FROM sql_run_records r
                 JOIN sql_script_versions v ON v.id = r.script_version_id
                  AND v.script_id = r.script_id
                 WHERE r.id = ?1",
                [&source_run_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("读取 SQL 运行记录失败：{error}"))?
            .ok_or_else(|| "来源 SQL 人工运行记录不存在。".to_string())?
    };

    let duplicate: bool = if source_run_id.is_empty() {
        false
    } else {
        transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM suspicion_items
                  WHERE source_run_id = ?1 AND title = ?2)",
                params![source_run_id, title],
                |row| row.get(0),
            )
            .map_err(|error| format!("检查重复疑点失败：{error}"))?
    };
    if duplicate {
        return Err("该 SQL 运行记录已登记同名疑点，请勿重复登记。".into());
    }

    let suspicion_no = next_number(&transaction, "suspicion_items", "suspicion_no", "SUS-")?;
    let suspicion_id = id("suspicion");
    let timestamp = now();
    transaction
        .execute(
            "INSERT INTO suspicion_items
             (id, suspicion_no, title, description, source_run_id, source_script_id,
              source_version_id, source_version_no, source_sha256, status, raised_by,
              created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '待核实', ?10, ?11, ?11)",
            params![
                suspicion_id,
                suspicion_no,
                title,
                input.description.trim(),
                source_run_id,
                source.0,
                source.1,
                source.2,
                source.3,
                input.raised_by.trim(),
                timestamp
            ],
        )
        .map_err(|error| format!("登记疑点数据失败：{error}"))?;

    let (derive_link_id, back_link_id) = if source_run_id.is_empty() {
        (String::new(), String::new())
    } else {
        let derive_link_id = id("link");
        transaction
            .execute(
                "INSERT INTO evidence_links
                 (id, source_type, source_id, target_type, target_id, relation_type, created_at,
                  source_snapshot_json, source_sha256, source_version)
                 VALUES (?1, 'sql_run', ?2, 'suspicion', ?3, 'derive', ?4, '{}', ?5, ?6)",
                params![
                    derive_link_id,
                    source_run_id,
                    suspicion_id,
                    timestamp,
                    source.3,
                    source.2
                ],
            )
            .map_err(|error| format!("建立运行记录派生疑点链接失败：{error}"))?;
        let back_link_id = id("link");
        transaction
            .execute(
                "INSERT INTO evidence_links
                 (id, source_type, source_id, target_type, target_id, relation_type, created_at)
                 VALUES (?1, 'suspicion', ?2, 'sql_run', ?3, 'reference', ?4)",
                params![back_link_id, suspicion_id, source_run_id, timestamp],
            )
            .map_err(|error| format!("建立疑点反向互指链接失败：{error}"))?;
        (derive_link_id, back_link_id)
    };

    let change_seq = crate::knowledge_store::append_change(
        &transaction,
        "链接增删",
        "suspicion",
        &suspicion_id,
        &format!("登记疑点 {suspicion_no}「{title}」并绑定来源 SQL 运行记录与版本哈希"),
        &input.raised_by,
        &input.reason,
    )?;
    transaction
        .commit()
        .map_err(|error| format!("提交疑点登记失败：{error}"))?;
    let suspicion = read_suspicion(&connection, &suspicion_id)?;
    drop(connection);
    Ok(SuspicionCreateResult {
        suspicion,
        derive_link_id,
        back_link_id,
        change_seq,
    })
}

pub fn list_suspicion_items(
    project_path: &str,
    status_filter: &str,
) -> Result<Vec<SuspicionRecord>, String> {
    let connection = project_db(project_path)?;
    if !table_exists(&connection, "suspicion_items")? {
        return Ok(Vec::new());
    }
    let filter = status_filter.trim();
    if !filter.is_empty() && !SUSPICION_STATUSES.contains(&filter) {
        return Err(format!("不支持的疑点状态筛选：{filter}"));
    }
    let sql = "SELECT s.id, s.suspicion_no, s.title, s.description, s.source_run_id,
                      s.source_script_id, s.source_version_id, s.source_version_no,
                      s.source_sha256, s.status, s.raised_by, s.created_at, s.updated_at,
                      (SELECT l.target_id FROM evidence_links l
                        WHERE l.source_type = 'suspicion' AND l.source_id = s.id
                          AND l.target_type = 'anomaly' AND l.relation_type = 'derive'
                        ORDER BY l.created_at, l.id LIMIT 1)
               FROM suspicion_items s
               WHERE (?1 = '' OR s.status = ?1)
               ORDER BY s.created_at DESC, s.suspicion_no DESC";
    let mut statement = connection
        .prepare(sql)
        .map_err(|error| format!("准备疑点列表查询失败：{error}"))?;
    let rows = statement
        .query_map([filter], |row| {
            Ok(SuspicionRecord {
                id: row.get(0)?,
                suspicion_no: row.get(1)?,
                title: row.get(2)?,
                description: row.get(3)?,
                source_run_id: row.get(4)?,
                source_script_id: row.get(5)?,
                source_version_id: row.get(6)?,
                source_version_no: row.get(7)?,
                source_sha256: row.get(8)?,
                status: row.get(9)?,
                raised_by: row.get(10)?,
                created_at: row.get(11)?,
                updated_at: row.get(12)?,
                anomaly_id: row.get::<_, Option<String>>(13)?.unwrap_or_default(),
            })
        })
        .map_err(|error| format!("查询疑点列表失败：{error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取疑点列表失败：{error}"))?;
    drop(statement);
    drop(connection);
    Ok(rows)
}

pub fn promote_suspicion_to_anomaly(
    project_path: &str,
    suspicion_id: &str,
    input: &PromoteSuspicionInput,
) -> Result<PromoteSuspicionResult, String> {
    let title = validate_text(&input.title, "异常标题", 120)?;
    let category = validate_text(&input.category, "异常分类", 60)?;
    if input.description.chars().count() > 4000
        || input.occurrence_date.chars().count() > 80
        || input.assigned_to.chars().count() > 120
        || input.actor.chars().count() > 60
        || input.reason.chars().count() > 500
    {
        return Err("异常转化字段超出长度限制。".into());
    }

    let mut connection = project_db(project_path)?;
    if !table_exists(&connection, "suspicion_items")? {
        return Err("当前项目数据库不支持疑点数据，请先升级至 schema v13。".into());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动疑点转化事务失败：{error}"))?;
    let row: Option<(String, String, String)> = transaction
        .query_row(
            "SELECT suspicion_no, status, description FROM suspicion_items WHERE id = ?1",
            [suspicion_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|error| format!("读取疑点状态失败：{error}"))?;
    let (suspicion_no, status, suspicion_description) =
        row.ok_or_else(|| "待转化的疑点数据不存在。".to_string())?;
    if status != "待核实" {
        return Err(format!(
            "疑点 {suspicion_no} 当前状态为「{status}」，不可重复转化为异常。"
        ));
    }

    let issue_number = next_number(&transaction, "anomalies", "issue_number", "APM-")?;
    let anomaly_id = id("anomaly");
    let timestamp = now();
    let description = if input.description.trim().is_empty() {
        suspicion_description
    } else {
        input.description.trim().to_string()
    };
    transaction
        .execute(
            "INSERT INTO anomalies
             (id, issue_number, title, category, status, description, occurrence_date,
              assigned_to, resolution, review_note, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, '待核实', ?5, ?6, ?7, '', '', ?8, ?8)",
            params![
                anomaly_id,
                issue_number,
                title,
                category,
                description,
                input.occurrence_date.trim(),
                input.assigned_to.trim(),
                timestamp
            ],
        )
        .map_err(|error| format!("由疑点创建异常事项失败：{error}"))?;
    transaction
        .execute(
            "INSERT INTO anomaly_status_history
             (id, anomaly_id, from_status, to_status, actor, note, changed_at)
             VALUES (?1, ?2, '', '待核实', ?3, ?4, ?5)",
            params![
                id("anomaly-history"),
                anomaly_id,
                input.actor.trim(),
                format!("由疑点 {suspicion_no} 转化"),
                timestamp
            ],
        )
        .map_err(|error| format!("记录异常初始状态失败：{error}"))?;

    let derive_link_id = id("link");
    transaction
        .execute(
            "INSERT INTO evidence_links
             (id, source_type, source_id, target_type, target_id, relation_type, created_at)
             VALUES (?1, 'suspicion', ?2, 'anomaly', ?3, 'derive', ?4)",
            params![derive_link_id, suspicion_id, anomaly_id, timestamp],
        )
        .map_err(|error| format!("建立疑点派生异常链接失败：{error}"))?;
    let back_link_id = id("link");
    transaction
        .execute(
            "INSERT INTO evidence_links
             (id, source_type, source_id, target_type, target_id, relation_type, created_at)
             VALUES (?1, 'anomaly', ?2, 'suspicion', ?3, 'reference', ?4)",
            params![back_link_id, anomaly_id, suspicion_id, timestamp],
        )
        .map_err(|error| format!("建立异常反向互指链接失败：{error}"))?;
    transaction
        .execute(
            "UPDATE suspicion_items SET status = '已转异常', updated_at = ?2 WHERE id = ?1",
            params![suspicion_id, timestamp],
        )
        .map_err(|error| format!("更新疑点转化状态失败：{error}"))?;

    let change_seq = crate::knowledge_store::append_change(
        &transaction,
        "异常状态变更",
        "suspicion",
        suspicion_id,
        &format!("疑点 {suspicion_no} 升级为异常 {issue_number}「{title}」"),
        &input.actor,
        &input.reason,
    )?;
    transaction
        .commit()
        .map_err(|error| format!("提交疑点转化失败：{error}"))?;
    drop(connection);
    Ok(PromoteSuspicionResult {
        suspicion_id: suspicion_id.to_string(),
        anomaly_id,
        issue_number,
        derive_link_id,
        back_link_id,
        change_seq,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::remove_dir_all_retry;

    struct Fixture {
        root: std::path::PathBuf,
    }

    impl Fixture {
        fn new(tag: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "apm-suspicion-{tag}-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            crate::project_store::initialize_project(
                root.to_str().unwrap(),
                "proj-suspicion",
                "疑点测试项目",
                None,
                "标准 SQL",
                &[],
            )
            .unwrap();
            Self { root }
        }

        fn path(&self) -> &str {
            self.root.to_str().unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            remove_dir_all_retry(&self.root);
        }
    }

    fn seed_sql_run(fixture: &Fixture) -> (String, String, String) {
        let script = crate::sql_store::create_sql_script(
            fixture.path(),
            "应收差异核查",
            "标准 SQL",
            "核查",
            "SELECT * FROM receivables WHERE amount <> paid_amount;",
        )
        .unwrap();
        let version = crate::sql_store::create_sql_script_version(
            fixture.path(),
            &script.id,
            "补充过滤条件",
            "SELECT * FROM receivables WHERE amount <> paid_amount AND status = 'OPEN';",
        )
        .unwrap();
        let run = crate::sql_store::record_manual_sql_run(
            fixture.path(),
            &script.id,
            &version.id,
            &crate::sql_store::SqlManualRunInput {
                run_at: "2026-12-29 10:00:00".into(),
                executor: "审计员A".into(),
                environment: "本地人工登记".into(),
                outcome: "manual-success".into(),
                summary: "筛出 3 笔差异".into(),
                note: "待进一步核实".into(),
            },
        )
        .unwrap();
        (script.id, version.content_sha256, run.id)
    }

    #[test]
    fn create_suspicion_binds_sql_run_version_and_blocks_duplicates() {
        let fixture = Fixture::new("create");
        let (script_id, sha256, run_id) = seed_sql_run(&fixture);
        let input = SuspicionInput {
            title: "应收账款差异".into(),
            description: "3 笔收款与账面不一致".into(),
            source_run_id: run_id.clone(),
            raised_by: "审计员A".into(),
            reason: "人工运行发现差异".into(),
        };
        let created = create_suspicion_item(fixture.path(), &input).unwrap();
        assert_eq!(created.suspicion.suspicion_no, "SUS-001");
        assert_eq!(created.suspicion.source_script_id, script_id);
        assert_eq!(created.suspicion.source_version_no, 2);
        assert_eq!(created.suspicion.source_sha256, sha256);
        assert_eq!(created.suspicion.status, "待核实");
        assert!(!created.derive_link_id.is_empty());
        assert!(!created.back_link_id.is_empty());
        assert!(created.change_seq.is_some());
        assert!(create_suspicion_item(fixture.path(), &input).is_err());
    }

    #[test]
    fn promote_suspicion_creates_bidirectional_links_and_prevents_repeat() {
        let fixture = Fixture::new("promote");
        let (_, _, run_id) = seed_sql_run(&fixture);
        let suspicion = create_suspicion_item(
            fixture.path(),
            &SuspicionInput {
                title: "收入截止差异".into(),
                description: "年末最后一笔入账时点存疑".into(),
                source_run_id: run_id,
                raised_by: "审计员A".into(),
                reason: "人工核查".into(),
            },
        )
        .unwrap()
        .suspicion;
        let promoted = promote_suspicion_to_anomaly(
            fixture.path(),
            &suspicion.id,
            &PromoteSuspicionInput {
                title: "跨期收入确认".into(),
                category: "收入截止".into(),
                description: "".into(),
                occurrence_date: "2026-12-31".into(),
                assigned_to: "复核人B".into(),
                actor: "项目经理C".into(),
                reason: "已核实需立项".into(),
            },
        )
        .unwrap();
        assert_eq!(promoted.issue_number, "APM-001");
        assert!(promoted.change_seq.is_some());
        let anomaly =
            crate::anomaly_store::get_anomaly(fixture.path(), &promoted.anomaly_id).unwrap();
        assert_eq!(anomaly.title, "跨期收入确认");
        assert_eq!(anomaly.description, "年末最后一笔入账时点存疑");
        let evidence =
            crate::anomaly_store::list_anomaly_evidence(fixture.path(), &promoted.anomaly_id)
                .unwrap();
        assert!(evidence
            .iter()
            .any(|item| item.target_id == suspicion.id && item.relation_type == "reference"));
        let updated = list_suspicion_items(fixture.path(), "已转异常").unwrap();
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].anomaly_id, promoted.anomaly_id);
        assert!(promote_suspicion_to_anomaly(
            fixture.path(),
            &suspicion.id,
            &PromoteSuspicionInput {
                title: "重复转化".into(),
                category: "收入截止".into(),
                description: "".into(),
                occurrence_date: "".into(),
                assigned_to: "".into(),
                actor: "".into(),
                reason: "".into(),
            },
        )
        .is_err());
    }

    #[test]
    fn reject_unknown_sql_run() {
        let fixture = Fixture::new("unknown-run");
        assert!(create_suspicion_item(
            fixture.path(),
            &SuspicionInput {
                title: "孤立疑点".into(),
                description: "".into(),
                source_run_id: "sqlrun-not-exists".into(),
                raised_by: "".into(),
                reason: "".into(),
            },
        )
        .is_err());
    }
}
