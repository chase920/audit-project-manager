use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub const SEMANTIC_RELATION_TYPES: &[&str] = &[
    "reference",
    "embed",
    "derive",
    "evidence",
    "contradicts",
    "supports",
    "supersedes",
];

pub const CONTRADICTION_RESOLVED_STATUSES: &[&str] = &["已解释", "已定性", "已关闭"];
pub const CONTRADICTION_STATUSES: &[&str] = &["待核实", "已解释", "已定性", "已关闭"];
pub const CONFLICT_TYPES: &[&str] = &["金额", "口径", "时点", "主体"];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContradictionParty {
    pub entity_type: String,
    pub entity_id: String,
    pub label: String,
    pub version_no: i64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContradictionCard {
    pub id: String,
    pub link_id: String,
    pub conflict_type: String,
    pub status: String,
    pub conclusion: String,
    pub owner: String,
    pub resolved_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub source: ContradictionParty,
    pub target: ContradictionParty,
    pub affected_deliverable_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContradictionCardInput {
    pub link_id: String,
    pub conflict_type: String,
    pub status: String,
    pub conclusion: String,
    pub owner: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableContradictionGate {
    pub deliverable_id: String,
    pub can_issue: bool,
    pub unresolved_count: usize,
    pub cards: Vec<ContradictionCard>,
}

type ContradictionCardRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    String,
    String,
    String,
    String,
);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HealthIssue {
    pub kind: String,
    pub link_id: String,
    pub source_type: String,
    pub source_id: String,
    pub target_type: String,
    pub target_id: String,
    pub target_version_no: i64,
    pub target_sha256: String,
    pub current_version_no: i64,
    pub current_sha256: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectHealth {
    pub evidence_completeness: f64,
    pub version_drift_count: usize,
    pub broken_orphan_count: usize,
    pub unresolved_contradiction_count: usize,
    pub broken_link_count: usize,
    pub orphan_asset_count: usize,
    pub bound_link_count: usize,
    pub total_link_count: usize,
    pub deliverable_total: usize,
    pub deliverable_complete: usize,
    pub drift_links: Vec<HealthIssue>,
    pub broken_links: Vec<HealthIssue>,
    pub orphan_assets: Vec<HealthIssue>,
    pub unresolved_contradictions: Vec<HealthIssue>,
}

#[derive(Debug, Clone)]
struct LinkSnapshot {
    link_id: String,
    source_type: String,
    source_id: String,
    target_type: String,
    target_id: String,
    relation_type: String,
    status: String,
    target_version_no: i64,
    target_sha256: String,
}

#[derive(Debug, Clone)]
struct VersionSnapshot {
    version_no: i64,
    sha256: String,
}

fn open_database(project_path: &str) -> Result<Connection, String> {
    crate::project_store::open_project(project_path)?;
    let database = Path::new(project_path)
        .canonicalize()
        .map_err(|e| format!("无法解析项目目录：{e}"))?
        .join(".audit")
        .join("project.db");
    let connection = Connection::open(database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    Ok(connection)
}

fn normalize_entity_type(entity_type: &str) -> &str {
    match entity_type {
        "material" => "asset",
        "entry" => "log",
        "page" | "compiled" => "compiled",
        "material_summary" => "summary",
        other => other,
    }
}

fn exists(connection: &Connection, entity_type: &str, id: &str) -> Result<bool, String> {
    let sql = match normalize_entity_type(entity_type) {
        "asset" => "SELECT 1 FROM assets WHERE id = ?1 AND deleted_at IS NULL",
        "script" => "SELECT 1 FROM sql_scripts WHERE id = ?1",
        "log" => "SELECT 1 FROM audit_logs WHERE id = ?1",
        "anomaly" => "SELECT 1 FROM anomalies WHERE id = ?1",
        "deliverable" => "SELECT 1 FROM deliverable_drafts WHERE id = ?1",
        "compiled" => {
            if !table_exists(connection, "compiled_pages")? {
                return Ok(false);
            }
            "SELECT 1 FROM compiled_pages WHERE id = ?1"
        }
        "summary" => {
            if !table_exists(connection, "material_summaries")? {
                return Ok(false);
            }
            "SELECT 1 FROM material_summaries WHERE id = ?1"
        }
        "suspicion" => {
            if !table_exists(connection, "suspicion_items")? {
                return Ok(false);
            }
            "SELECT 1 FROM suspicion_items WHERE id = ?1"
        }
        "sql_run" => "SELECT 1 FROM sql_run_records WHERE id = ?1",
        _ => return Ok(false),
    };
    connection
        .query_row(sql, params![id], |_| Ok(true))
        .optional()
        .map(|value| value.is_some())
        .map_err(|e| format!("检查目标对象存在性失败：{e}"))
}

fn current_version(
    connection: &Connection,
    entity_type: &str,
    id: &str,
) -> Result<Option<VersionSnapshot>, String> {
    let sql = match normalize_entity_type(entity_type) {
        "asset" => "SELECT version_no, sha256 FROM asset_versions WHERE asset_id = ?1 ORDER BY version_no DESC LIMIT 1",
        "script" => "SELECT version_no, content_sha256 FROM sql_script_versions WHERE script_id = ?1 ORDER BY version_no DESC LIMIT 1",
        _ => return Ok(None),
    };
    connection
        .query_row(sql, params![id], |row| {
            Ok(VersionSnapshot {
                version_no: row.get(0)?,
                sha256: row.get(1)?,
            })
        })
        .optional()
        .map_err(|e| format!("读取目标当前版本失败：{e}"))
}

fn has_traceable_origin(
    connection: &Connection,
    entity_type: &str,
    id: &str,
) -> Result<bool, String> {
    let normalized = normalize_entity_type(entity_type);
    if matches!(normalized, "asset" | "script" | "log" | "anomaly") {
        return Ok(true);
    }
    connection
        .query_row(
            "SELECT 1 FROM evidence_links
             WHERE source_type = ?1 AND source_id = ?2
               AND target_type IN ('asset', 'script', 'log', 'anomaly')
             LIMIT 1",
            params![normalized, id],
            |_| Ok(true),
        )
        .optional()
        .map(|value| value.is_some())
        .map_err(|e| format!("检查可追溯来源失败：{e}"))
}

fn load_links(connection: &Connection) -> Result<Vec<LinkSnapshot>, String> {
    let mut links = Vec::new();
    let mut statement = connection
        .prepare(
            "SELECT id, source_type, source_id, target_type, target_id, relation_type, status,
                    target_version_no, target_sha256
             FROM evidence_links
             ORDER BY id",
        )
        .map_err(|e| format!("读取证据链接失败：{e}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(LinkSnapshot {
                link_id: row.get(0)?,
                source_type: row.get(1)?,
                source_id: row.get(2)?,
                target_type: row.get(3)?,
                target_id: row.get(4)?,
                relation_type: row.get(5)?,
                status: row.get(6)?,
                target_version_no: row.get(7)?,
                target_sha256: row.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        links.push(row.map_err(|e| format!("解析证据链接失败：{e}"))?);
    }

    // deliverable_sources 是 v8 起成果条目的权威来源快照，纳入统一健康度口径。
    let mut statement = connection
        .prepare(
            "SELECT id, draft_id, source_type, source_id, source_version, source_sha256
             FROM deliverable_sources
             ORDER BY id",
        )
        .map_err(|e| format!("读取成果来源失败：{e}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (row_id, draft_id, target_type, target_id, version_text, sha256) =
            row.map_err(|e| format!("解析成果来源失败：{e}"))?;
        links.push(LinkSnapshot {
            link_id: row_id,
            source_type: "deliverable".into(),
            source_id: draft_id,
            target_type,
            target_id,
            relation_type: "evidence".into(),
            status: "已定性".into(),
            target_version_no: version_text.parse::<i64>().unwrap_or(0),
            target_sha256: sha256,
        });
    }
    Ok(links)
}

fn is_bound(link: &LinkSnapshot) -> bool {
    link.target_version_no > 0 && link.target_sha256.len() == 64
}

fn version_matches(
    connection: &Connection,
    link: &LinkSnapshot,
    versions: &mut HashMap<(String, String), Option<VersionSnapshot>>,
) -> Result<bool, String> {
    if !is_bound(link) {
        return Ok(false);
    }
    let key = (
        normalize_entity_type(&link.target_type).to_string(),
        link.target_id.clone(),
    );
    if !versions.contains_key(&key) {
        versions.insert(
            key.clone(),
            current_version(connection, &link.target_type, &link.target_id)?,
        );
    }
    let Some(current) = versions.get(&key).and_then(|value| value.as_ref()) else {
        return Ok(false);
    };
    Ok(current.sha256 == link.target_sha256
        && (link.target_version_no == 0 || current.version_no == link.target_version_no))
}

fn make_issue(
    kind: &str,
    link: &LinkSnapshot,
    current: Option<&VersionSnapshot>,
    detail: String,
) -> HealthIssue {
    HealthIssue {
        kind: kind.into(),
        link_id: link.link_id.clone(),
        source_type: link.source_type.clone(),
        source_id: link.source_id.clone(),
        target_type: link.target_type.clone(),
        target_id: link.target_id.clone(),
        target_version_no: link.target_version_no,
        target_sha256: link.target_sha256.clone(),
        current_version_no: current.map(|v| v.version_no).unwrap_or(0),
        current_sha256: current.map(|v| v.sha256.clone()).unwrap_or_default(),
        detail,
    }
}

fn now_string() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn party_label(connection: &Connection, entity_type: &str, id: &str) -> Result<String, String> {
    let sql = match normalize_entity_type(entity_type) {
        "asset" => "SELECT original_name FROM assets WHERE id = ?1",
        "script" => "SELECT title FROM sql_scripts WHERE id = ?1",
        "log" => "SELECT title FROM audit_logs WHERE id = ?1",
        "anomaly" => "SELECT title FROM anomalies WHERE id = ?1",
        "deliverable" => "SELECT title FROM deliverable_drafts WHERE id = ?1",
        _ => return Ok(id.to_string()),
    };
    Ok(connection
        .query_row(sql, params![id], |row| row.get::<_, String>(0))
        .optional()
        .map_err(|e| format!("读取对象名称失败：{e}"))?
        .unwrap_or_else(|| id.to_string()))
}

fn build_party(
    connection: &Connection,
    entity_type: &str,
    id: &str,
) -> Result<ContradictionParty, String> {
    let version = current_version(connection, entity_type, id)?;
    Ok(ContradictionParty {
        entity_type: entity_type.to_string(),
        entity_id: id.to_string(),
        label: party_label(connection, entity_type, id)?,
        version_no: version.as_ref().map(|v| v.version_no).unwrap_or(0),
        sha256: version
            .as_ref()
            .map(|v| v.sha256.clone())
            .unwrap_or_default(),
    })
}

fn table_exists(connection: &Connection, name: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![name],
            |_| Ok(true),
        )
        .optional()
        .map(|value| value.is_some())
        .map_err(|e| format!("检查数据表失败：{e}"))
}

fn load_card_statuses(connection: &Connection) -> Result<HashMap<String, String>, String> {
    if !table_exists(connection, "contradiction_cards")? {
        return Ok(HashMap::new());
    }
    let mut statement = connection
        .prepare("SELECT link_id, status FROM contradiction_cards")
        .map_err(|e| format!("读取矛盾登记卡状态失败：{e}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut map = HashMap::new();
    for row in rows {
        let (link_id, status) = row.map_err(|e| format!("解析矛盾登记卡状态失败：{e}"))?;
        map.insert(link_id, status);
    }
    Ok(map)
}

fn is_unresolved_contradiction(
    link: &LinkSnapshot,
    card_statuses: &HashMap<String, String>,
) -> bool {
    if link.relation_type != "contradicts" {
        return false;
    }
    let status = card_statuses
        .get(&link.link_id)
        .map(String::as_str)
        .unwrap_or(link.status.as_str());
    !CONTRADICTION_RESOLVED_STATUSES.contains(&status)
}

pub fn get_project_health(project_path: &str) -> Result<ProjectHealth, String> {
    let connection = open_database(project_path)?;
    let links = load_links(&connection)?;
    let card_statuses = load_card_statuses(&connection)?;
    let mut versions: HashMap<(String, String), Option<VersionSnapshot>> = HashMap::new();
    let mut existence: HashMap<(String, String), bool> = HashMap::new();
    let mut origin: HashMap<(String, String), bool> = HashMap::new();

    let mut broken_links = Vec::new();
    let mut drift_links = Vec::new();
    let mut unresolved_contradictions = Vec::new();
    let mut bound_link_count = 0usize;
    let mut touched_assets: std::collections::HashSet<String> = std::collections::HashSet::new();

    for link in &links {
        if normalize_entity_type(&link.source_type) == "asset" {
            touched_assets.insert(link.source_id.clone());
        }
        if normalize_entity_type(&link.target_type) == "asset" {
            touched_assets.insert(link.target_id.clone());
        }
        let target_key = (
            normalize_entity_type(&link.target_type).to_string(),
            link.target_id.clone(),
        );
        if !existence.contains_key(&target_key) {
            existence.insert(
                target_key.clone(),
                exists(&connection, &link.target_type, &link.target_id)?,
            );
        }
        let target_exists = existence[&target_key];

        if !target_exists {
            broken_links.push(make_issue(
                "broken",
                link,
                None,
                "链接目标不存在或已删除".into(),
            ));
            continue;
        }

        if is_bound(link) {
            bound_link_count += 1;
        }
        if is_bound(link) && !version_matches(&connection, link, &mut versions)? {
            let key = (
                normalize_entity_type(&link.target_type).to_string(),
                link.target_id.clone(),
            );
            let current = versions.get(&key).and_then(|value| value.as_ref());
            drift_links.push(make_issue(
                "drift",
                link,
                current,
                "下游引用与目标最新版本哈希不一致".into(),
            ));
        }

        if is_unresolved_contradiction(link, &card_statuses) {
            let status = card_statuses
                .get(&link.link_id)
                .map(String::as_str)
                .unwrap_or(link.status.as_str());
            unresolved_contradictions.push(make_issue(
                "contradiction",
                link,
                None,
                format!("矛盾边尚未闭环（{status}）"),
            ));
        }
    }

    let mut orphan_assets = Vec::new();
    let mut asset_statement = connection
        .prepare("SELECT id, original_name FROM assets WHERE deleted_at IS NULL ORDER BY id")
        .map_err(|e| format!("读取资料清单失败：{e}"))?;
    let asset_rows = asset_statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    for row in asset_rows {
        let (id, name) = row.map_err(|e| format!("解析资料失败：{e}"))?;
        if !touched_assets.contains(&id) {
            orphan_assets.push(HealthIssue {
                kind: "orphan".into(),
                link_id: String::new(),
                source_type: "asset".into(),
                source_id: id.clone(),
                target_type: "asset".into(),
                target_id: id,
                target_version_no: 0,
                target_sha256: String::new(),
                current_version_no: 0,
                current_sha256: String::new(),
                detail: format!("资料「{name}」既无入链也无出链"),
            });
        }
    }

    let mut draft_statement = connection
        .prepare("SELECT id FROM deliverable_drafts ORDER BY id")
        .map_err(|e| format!("读取成果条目失败：{e}"))?;
    let draft_rows = draft_statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let draft_ids: Vec<String> = draft_rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("解析成果条目失败：{e}"))?;

    let mut deliverable_complete = 0usize;
    for draft_id in &draft_ids {
        let evidence: Vec<&LinkSnapshot> = links
            .iter()
            .filter(|link| {
                link.relation_type == "evidence"
                    && link.source_type == "deliverable"
                    && &link.source_id == draft_id
            })
            .collect();
        if evidence.is_empty() {
            continue;
        }
        let unresolved_here = links.iter().any(|link| {
            is_unresolved_contradiction(link, &card_statuses)
                && ((link.source_type == "deliverable" && &link.source_id == draft_id)
                    || (link.target_type == "deliverable" && &link.target_id == draft_id))
        });
        if unresolved_here {
            continue;
        }
        let mut all_effective = true;
        for link in evidence {
            let target_key = (
                normalize_entity_type(&link.target_type).to_string(),
                link.target_id.clone(),
            );
            let target_exists = *existence.entry(target_key.clone()).or_insert_with(|| {
                exists(&connection, &link.target_type, &link.target_id).unwrap_or(false)
            });
            if !target_exists || !version_matches(&connection, link, &mut versions)? {
                all_effective = false;
                break;
            }
            let origin_key = (
                normalize_entity_type(&link.target_type).to_string(),
                link.target_id.clone(),
            );
            let traced = *origin.entry(origin_key).or_insert_with(|| {
                has_traceable_origin(&connection, &link.target_type, &link.target_id)
                    .unwrap_or(false)
            });
            if !traced {
                all_effective = false;
                break;
            }
        }
        if all_effective {
            deliverable_complete += 1;
        }
    }

    let deliverable_total = draft_ids.len();
    let evidence_completeness = if deliverable_total == 0 {
        100.0
    } else {
        ((deliverable_complete as f64 / deliverable_total as f64) * 10_000.0).round() / 100.0
    };
    let broken_link_count = broken_links.len();
    let orphan_asset_count = orphan_assets.len();

    Ok(ProjectHealth {
        evidence_completeness,
        version_drift_count: drift_links.len(),
        broken_orphan_count: broken_link_count + orphan_asset_count,
        unresolved_contradiction_count: unresolved_contradictions.len(),
        broken_link_count,
        orphan_asset_count,
        bound_link_count,
        total_link_count: links.len(),
        deliverable_total,
        deliverable_complete,
        drift_links,
        broken_links,
        orphan_assets,
        unresolved_contradictions,
    })
}

pub fn update_evidence_link_status(
    project_path: &str,
    link_id: &str,
    status: &str,
) -> Result<(), String> {
    if !CONTRADICTION_STATUSES.contains(&status) {
        return Err("链接状态必须是 待核实 / 已解释 / 已定性 / 已关闭 之一。".into());
    }
    let mut connection = open_database(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("启动链接状态更新事务失败：{e}"))?;
    let rows = transaction
        .execute(
            "UPDATE evidence_links SET status = ?1 WHERE id = ?2",
            params![status, link_id],
        )
        .map_err(|e| format!("更新链接状态失败：{e}"))?;
    if rows == 0 {
        return Err("未找到指定证据链接。".into());
    }
    let now = now_string();
    let resolved_at = if CONTRADICTION_RESOLVED_STATUSES.contains(&status) {
        Some(now.as_str())
    } else {
        None
    };
    if table_exists(&transaction, "contradiction_cards")? {
        transaction
            .execute(
                "UPDATE contradiction_cards
                    SET status = ?1,
                        resolved_at = CASE WHEN ?1 = '待核实' THEN NULL
                                           ELSE COALESCE(resolved_at, ?2) END,
                        updated_at = ?3
                  WHERE link_id = ?4",
                params![status, resolved_at, now, link_id],
            )
            .map_err(|e| format!("同步矛盾登记卡状态失败：{e}"))?;
    }
    transaction
        .commit()
        .map_err(|e| format!("提交链接状态更新失败：{e}"))?;
    Ok(())
}

fn affected_deliverables(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
    source_label: &str,
    target_type: &str,
    target_id: &str,
    target_label: &str,
) -> Result<Vec<String>, String> {
    let source_norm = normalize_entity_type(source_type);
    let target_norm = normalize_entity_type(target_type);
    let mut ids = std::collections::HashSet::new();
    if source_norm == "deliverable" {
        ids.insert(source_id.to_string());
    }
    if target_norm == "deliverable" {
        ids.insert(target_id.to_string());
    }
    let mut statement = connection
        .prepare(
            "SELECT draft_id FROM deliverable_sources
              WHERE (source_type = ?1 AND source_id = ?2)
                 OR (source_type = ?3 AND source_id = ?4)",
        )
        .map_err(|e| format!("读取成果来源关联失败：{e}"))?;
    let rows = statement
        .query_map(
            params![source_norm, source_id, target_norm, target_id],
            |row| row.get::<_, String>(0),
        )
        .map_err(|e| e.to_string())?;
    for row in rows {
        ids.insert(row.map_err(|e| format!("解析成果来源关联失败：{e}"))?);
    }
    let mut statement = connection
        .prepare(
            "SELECT source_id FROM evidence_links
              WHERE source_type = 'deliverable'
                AND ((target_type = ?1 AND target_id = ?2)
                  OR (target_type = ?3 AND target_id = ?4))",
        )
        .map_err(|e| format!("读取成果证据关联失败：{e}"))?;
    let rows = statement
        .query_map(
            params![source_norm, source_id, target_norm, target_id],
            |row| row.get::<_, String>(0),
        )
        .map_err(|e| e.to_string())?;
    for row in rows {
        ids.insert(row.map_err(|e| format!("解析成果证据关联失败：{e}"))?);
    }

    // report_drafts 以 sources_json 汇总来源，正文显式提及冲突对象名称/编号时视为相关成果。
    let mut terms = Vec::new();
    for (entity_type, entity_id, label) in [
        (source_norm, source_id, source_label),
        (target_norm, target_id, target_label),
    ] {
        if entity_type == "deliverable" {
            continue;
        }
        if label.chars().count() >= 3 {
            terms.push(label.to_string());
        }
        if entity_id.chars().count() >= 6 {
            terms.push(entity_id.to_string());
        }
        if entity_type == "anomaly" {
            if let Some(issue_number) = connection
                .query_row(
                    "SELECT issue_number FROM anomalies WHERE id = ?1",
                    params![entity_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| format!("读取异常编号失败：{e}"))?
            {
                terms.push(issue_number);
            }
        }
    }
    if !terms.is_empty() && table_exists(connection, "report_drafts")? {
        let mut statement = connection
            .prepare("SELECT id FROM report_drafts")
            .map_err(|e| format!("读取成果草稿失败：{e}"))?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let draft_ids = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("解析成果草稿失败：{e}"))?;
        for draft_id in draft_ids {
            let content: String = connection
                .query_row(
                    "SELECT title || char(10) || content_markdown FROM report_drafts WHERE id = ?1",
                    params![draft_id],
                    |row| row.get(0),
                )
                .map_err(|e| format!("读取成果正文失败：{e}"))?;
            if terms.iter().any(|term| content.contains(term.as_str())) {
                ids.insert(draft_id);
            }
        }
    }
    let mut result: Vec<String> = ids.into_iter().collect();
    result.sort();
    Ok(result)
}

fn build_contradiction_card(
    connection: &Connection,
    row: &ContradictionCardRow,
) -> Result<ContradictionCard, String> {
    let (
        id,
        link_id,
        conflict_type,
        status,
        conclusion,
        owner,
        resolved_at,
        created_at,
        updated_at,
        source_type,
        source_id,
        target_type,
        target_id,
    ) = row;
    let source = build_party(connection, source_type, source_id)?;
    let target = build_party(connection, target_type, target_id)?;
    let affected_deliverable_ids = affected_deliverables(
        connection,
        source_type,
        source_id,
        &source.label,
        target_type,
        target_id,
        &target.label,
    )?;
    Ok(ContradictionCard {
        id: id.clone(),
        link_id: link_id.clone(),
        conflict_type: conflict_type.clone(),
        status: status.clone(),
        conclusion: conclusion.clone(),
        owner: owner.clone(),
        resolved_at: resolved_at.clone(),
        created_at: created_at.clone(),
        updated_at: updated_at.clone(),
        source,
        target,
        affected_deliverable_ids,
    })
}

pub fn get_contradiction_cards(project_path: &str) -> Result<Vec<ContradictionCard>, String> {
    let connection = open_database(project_path)?;
    if !table_exists(&connection, "contradiction_cards")? {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare(
            "SELECT c.id, c.link_id, c.conflict_type, c.status, c.conclusion, c.owner,
                    c.resolved_at, c.created_at, c.updated_at,
                    l.source_type, l.source_id, l.target_type, l.target_id
               FROM contradiction_cards c
               JOIN evidence_links l ON l.id = c.link_id
              ORDER BY CASE WHEN c.status = '待核实' THEN 0 ELSE 1 END,
                       c.updated_at DESC, c.id",
        )
        .map_err(|e| format!("读取矛盾登记卡失败：{e}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, String>(12)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut cards = Vec::new();
    for row in rows {
        cards.push(build_contradiction_card(
            &connection,
            &row.map_err(|e| format!("解析矛盾登记卡失败：{e}"))?,
        )?);
    }
    Ok(cards)
}

pub fn upsert_contradiction_card(
    project_path: &str,
    input: ContradictionCardInput,
) -> Result<ContradictionCard, String> {
    if !CONFLICT_TYPES.contains(&input.conflict_type.as_str()) {
        return Err(format!("冲突类型必须是：{}", CONFLICT_TYPES.join(" / ")));
    }
    if !CONTRADICTION_STATUSES.contains(&input.status.as_str()) {
        return Err(format!(
            "矛盾状态必须是：{}",
            CONTRADICTION_STATUSES.join(" / ")
        ));
    }
    let conclusion = input.conclusion.trim();
    let owner = input.owner.trim();
    if conclusion.len() > 4000 {
        return Err("结论不得超过 4000 字符。".into());
    }
    if owner.len() > 120 {
        return Err("责任人不得超过 120 字符。".into());
    }
    if CONTRADICTION_RESOLVED_STATUSES.contains(&input.status.as_str())
        && (conclusion.is_empty() || owner.is_empty())
    {
        return Err("闭环矛盾必须填写结论与责任人。".into());
    }

    let mut connection = open_database(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("启动矛盾登记卡事务失败：{e}"))?;
    let link_exists: Option<i32> = transaction
        .query_row(
            "SELECT 1 FROM evidence_links WHERE id = ?1 AND relation_type = 'contradicts'",
            params![input.link_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("读取矛盾边失败：{e}"))?;
    if link_exists.is_none() {
        return Err("未找到对应的 contradicts 矛盾边。".into());
    }
    let now = now_string();
    let resolved_at = if CONTRADICTION_RESOLVED_STATUSES.contains(&input.status.as_str()) {
        Some(now.as_str())
    } else {
        None
    };
    transaction
        .execute(
            "INSERT INTO contradiction_cards
                (id, link_id, conflict_type, status, conclusion, owner, resolved_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
             ON CONFLICT(link_id) DO UPDATE SET
                conflict_type = excluded.conflict_type,
                status = excluded.status,
                conclusion = excluded.conclusion,
                owner = excluded.owner,
                resolved_at = CASE
                    WHEN excluded.status = '待核实' THEN NULL
                    WHEN contradiction_cards.status = excluded.status
                         AND contradiction_cards.resolved_at IS NOT NULL THEN contradiction_cards.resolved_at
                    ELSE excluded.resolved_at
                END,
                updated_at = excluded.updated_at",
            params![
                format!("cc-{}", input.link_id),
                input.link_id,
                input.conflict_type,
                input.status,
                conclusion,
                owner,
                resolved_at,
                now
            ],
        )
        .map_err(|e| format!("保存矛盾登记卡失败：{e}"))?;
    transaction
        .execute(
            "UPDATE evidence_links SET status = ?1 WHERE id = ?2",
            params![input.status, input.link_id],
        )
        .map_err(|e| format!("同步矛盾边状态失败：{e}"))?;
    crate::knowledge_store::append_change(
        &transaction,
        "矛盾状态变更",
        "evidence_link",
        &input.link_id,
        &format!(
            "矛盾登记卡更新为{}（{}冲突）",
            input.status, input.conflict_type
        ),
        owner,
        &conclusion.chars().take(500).collect::<String>(),
    )?;
    let card_row = transaction
        .query_row(
            "SELECT c.id, c.link_id, c.conflict_type, c.status, c.conclusion, c.owner,
                    c.resolved_at, c.created_at, c.updated_at,
                    l.source_type, l.source_id, l.target_type, l.target_id
               FROM contradiction_cards c
               JOIN evidence_links l ON l.id = c.link_id
              WHERE c.link_id = ?1",
            params![input.link_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                ))
            },
        )
        .map_err(|e| format!("回读矛盾登记卡失败：{e}"))?;
    let card = build_contradiction_card(&transaction, &card_row)?;
    transaction
        .commit()
        .map_err(|e| format!("提交矛盾登记卡失败：{e}"))?;
    Ok(card)
}

pub fn get_deliverable_contradiction_gate(
    project_path: &str,
    deliverable_id: &str,
) -> Result<DeliverableContradictionGate, String> {
    let connection = open_database(project_path)?;
    let mut exists = false;
    if table_exists(&connection, "deliverable_drafts")? {
        exists = connection
            .query_row(
                "SELECT 1 FROM deliverable_drafts WHERE id = ?1",
                params![deliverable_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(|e| format!("读取成果条目失败：{e}"))?
            .is_some();
    }
    if !exists && table_exists(&connection, "report_drafts")? {
        exists = connection
            .query_row(
                "SELECT 1 FROM report_drafts WHERE id = ?1",
                params![deliverable_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(|e| format!("读取成果草稿失败：{e}"))?
            .is_some();
    }
    if !exists {
        return Err("未找到指定成果条目。".into());
    }
    let all = get_contradiction_cards(project_path)?;
    let cards: Vec<ContradictionCard> = all
        .into_iter()
        .filter(|card| {
            card.affected_deliverable_ids
                .iter()
                .any(|id| id == deliverable_id)
        })
        .collect();
    let unresolved_count = cards
        .iter()
        .filter(|card| !CONTRADICTION_RESOLVED_STATUSES.contains(&card.status.as_str()))
        .count();
    Ok(DeliverableContradictionGate {
        deliverable_id: deliverable_id.to_string(),
        can_issue: unresolved_count == 0,
        unresolved_count,
        cards,
    })
}

pub fn ensure_deliverable_contradictions_resolved(
    project_path: &str,
    deliverable_id: &str,
) -> Result<(), String> {
    let gate = get_deliverable_contradiction_gate(project_path, deliverable_id)?;
    if !gate.can_issue {
        return Err(format!(
            "该成果条目存在 {} 项未决矛盾，出具前须在矛盾登记卡中全部闭环。",
            gate.unresolved_count
        ));
    }
    Ok(())
}

pub fn bind_evidence_link_version(
    project_path: &str,
    link_id: &str,
    target_version_no: i64,
    target_sha256: &str,
) -> Result<(), String> {
    if target_version_no < 0 || target_sha256.len() != 64 {
        return Err("版本号必须非负且目标哈希必须为 64 位 SHA-256。".into());
    }
    let connection = open_database(project_path)?;
    let mut rows = connection
        .execute(
            "UPDATE evidence_links SET target_version_no = ?1, target_sha256 = ?2 WHERE id = ?3",
            params![target_version_no, target_sha256, link_id],
        )
        .map_err(|e| format!("绑定链接版本失败：{e}"))?;
    if rows == 0 {
        rows = connection
            .execute(
                "UPDATE deliverable_sources SET source_version = ?1, source_sha256 = ?2 WHERE id = ?3",
                params![target_version_no.to_string(), target_sha256, link_id],
            )
            .map_err(|e| format!("绑定成果来源版本失败：{e}"))?;
    }
    if rows == 0 {
        return Err("未找到指定证据链接。".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    fn project() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "apm-health-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        crate::project_store::initialize_project(
            &path.to_string_lossy(),
            "health-project",
            "健康度项目",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        path
    }

    fn seed(path: &Path, sql: &str) {
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        db.execute_batch(sql).unwrap();
        drop(db);
    }

    const H1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const H2: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    #[test]
    fn empty_project_has_full_completeness_and_zero_alerts() {
        let path = project();
        let health = get_project_health(&path.to_string_lossy()).unwrap();
        assert_eq!(health.evidence_completeness, 100.0);
        assert_eq!(health.version_drift_count, 0);
        assert_eq!(health.broken_orphan_count, 0);
        assert_eq!(health.unresolved_contradiction_count, 0);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn health_detects_drift_broken_orphan_and_unresolved_contradiction() {
        let path = project();
        seed(
            &path,
            &format!(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
                 VALUES ('a1','a1.xlsx','已链接资料',10,'{H1}','now'),
                        ('a2','a2.xlsx','孤立资料',10,'{H1}','now');
                 INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
                 VALUES ('av1','a1',1,'v1/a1.xlsx',10,'{H1}','now'),
                        ('av2','a1',2,'v2/a1.xlsx',10,'{H2}','now');
                 INSERT INTO sql_scripts (id, title, dialect, category, current_version_id, created_at, updated_at)
                 VALUES ('s1','资金核对','MySQL','银行','sv2','now','now');
                 INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at)
                 VALUES ('sv1','s1',1,'SELECT 1','{H1}','now'),
                        ('sv2','s1',2,'SELECT 2','{H2}','now');
                 INSERT INTO anomalies (id, issue_number, title, category, status, created_at, updated_at)
                 VALUES ('n1','APM-1','异常收入','收入','待核实','now','now');
                 INSERT INTO deliverable_templates (id, name, output_format, version_no, template_content, created_at, updated_at)
                 VALUES ('t1','事实确认书模板','markdown',1,'# 事实确认书','now','now');
                 INSERT INTO deliverable_drafts (id, template_id, template_version, title, status, created_at, updated_at)
                 VALUES ('d1','t1',1,'事实确认书','draft','now','now');
                 INSERT INTO evidence_links
                   (id, source_type, source_id, target_type, target_id, relation_type, created_at,
                    target_version_no, target_sha256, status)
                 VALUES
                 ('l1','deliverable','d1','asset','a1','evidence','now',1,'{H1}','已定性'),
                 ('l2','deliverable','d1','script','s1','evidence','now',2,'{H2}','已定性'),
                 ('l3','deliverable','d1','asset','missing','evidence','now',0,'','待核实'),
                 ('l4','anomaly','n1','asset','a1','contradicts','now',0,'','待核实');"
            ),
        );
        let health = get_project_health(&path.to_string_lossy()).unwrap();
        assert_eq!(health.deliverable_total, 1);
        assert_eq!(health.deliverable_complete, 0);
        assert_eq!(health.evidence_completeness, 0.0);
        assert_eq!(health.version_drift_count, 1);
        assert_eq!(health.broken_link_count, 1);
        assert_eq!(health.orphan_asset_count, 1);
        assert_eq!(health.broken_orphan_count, 2);
        assert_eq!(health.unresolved_contradiction_count, 1);
        assert_eq!(health.bound_link_count, 2);

        update_evidence_link_status(&path.to_string_lossy(), "l4", "已解释").unwrap();
        let resolved = get_project_health(&path.to_string_lossy()).unwrap();
        assert_eq!(resolved.unresolved_contradiction_count, 0);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn complete_evidence_chain_reaches_full_completeness() {
        let path = project();
        seed(
            &path,
            &format!(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
                 VALUES ('a1','a1.xlsx','银行流水',10,'{H1}','now');
                 INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
                 VALUES ('av1','a1',1,'v1/a1.xlsx',10,'{H1}','now');
                 INSERT INTO deliverable_templates (id, name, output_format, version_no, template_content, created_at, updated_at)
                 VALUES ('t1','事实确认书模板','markdown',1,'# 事实确认书','now','now');
                 INSERT INTO deliverable_drafts (id, template_id, template_version, title, status, created_at, updated_at)
                 VALUES ('d1','t1',1,'事实确认书','draft','now','now');
                 INSERT INTO evidence_links
                   (id, source_type, source_id, target_type, target_id, relation_type, created_at,
                    target_version_no, target_sha256, status)
                 VALUES ('l1','deliverable','d1','asset','a1','evidence','now',1,'{H1}','已定性');"
            ),
        );
        let health = get_project_health(&path.to_string_lossy()).unwrap();
        assert_eq!(health.deliverable_complete, 1);
        assert_eq!(health.evidence_completeness, 100.0);
        assert_eq!(health.version_drift_count, 0);
        assert_eq!(health.broken_orphan_count, 0);
        assert_eq!(health.unresolved_contradiction_count, 0);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rebinding_drift_link_restores_chain_health() {
        let path = project();
        seed(
            &path,
            &format!(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
                 VALUES ('a1','a1.xlsx','银行流水',10,'{H2}','now');
                 INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
                 VALUES ('av1','a1',1,'v1/a1.xlsx',10,'{H1}','now'),
                        ('av2','a1',2,'v2/a1.xlsx',10,'{H2}','now');
                 INSERT INTO deliverable_templates (id, name, output_format, version_no, template_content, created_at, updated_at)
                 VALUES ('t1','事实确认书模板','markdown',1,'# 事实确认书','now','now');
                 INSERT INTO deliverable_drafts (id, template_id, template_version, title, status, created_at, updated_at)
                 VALUES ('d1','t1',1,'事实确认书','draft','now','now');
                 INSERT INTO evidence_links
                   (id, source_type, source_id, target_type, target_id, relation_type, created_at,
                    target_version_no, target_sha256, status)
                 VALUES ('l1','deliverable','d1','asset','a1','evidence','now',1,'{H1}','已定性');"
            ),
        );
        let drifted = get_project_health(&path.to_string_lossy()).unwrap();
        assert_eq!(drifted.version_drift_count, 1);
        assert_eq!(drifted.drift_links[0].current_version_no, 2);
        assert_eq!(drifted.drift_links[0].current_sha256, H2);
        bind_evidence_link_version(&path.to_string_lossy(), "l1", 2, H2).unwrap();
        let healed = get_project_health(&path.to_string_lossy()).unwrap();
        assert_eq!(healed.version_drift_count, 0);
        assert_eq!(healed.evidence_completeness, 100.0);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn contradiction_card_carries_parties_versions_and_gates_deliverable() {
        let path = project();
        seed(
            &path,
            &format!(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
                 VALUES ('a1','a1.xlsx','银行流水',10,'{H1}','now');
                 INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
                 VALUES ('av1','a1',1,'v1/a1.xlsx',10,'{H1}','now');
                 INSERT INTO sql_scripts (id, title, dialect, category, current_version_id, created_at, updated_at)
                 VALUES ('s1','收入核对','MySQL','收入','sv1','now','now');
                 INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at)
                 VALUES ('sv1','s1',3,'SELECT 3','{H2}','now');
                 INSERT INTO anomalies (id, issue_number, title, category, status, created_at, updated_at)
                 VALUES ('n1','APM-1','收入口径冲突','收入','待核实','now','now');
                 INSERT INTO deliverable_templates (id, name, output_format, version_no, template_content, created_at, updated_at)
                 VALUES ('t1','事实确认书模板','markdown',1,'# 事实确认书','now','now');
                 INSERT INTO deliverable_drafts (id, template_id, template_version, title, status, created_at, updated_at)
                 VALUES ('d1','t1',1,'事实确认书','draft','now','now');
                 INSERT INTO evidence_links
                   (id, source_type, source_id, target_type, target_id, relation_type, created_at,
                    target_version_no, target_sha256, status)
                 VALUES
                 ('l1','anomaly','n1','asset','a1','contradicts','now',1,'{H1}','待核实'),
                 ('l2','deliverable','d1','anomaly','n1','evidence','now',0,'','已定性');"
            ),
        );
        let project_path = path.to_string_lossy().to_string();
        let invalid = upsert_contradiction_card(
            &project_path,
            ContradictionCardInput {
                link_id: "l1".into(),
                conflict_type: "金额".into(),
                status: "已定性".into(),
                conclusion: "".into(),
                owner: "".into(),
            },
        );
        assert!(invalid.is_err());

        let card = upsert_contradiction_card(
            &project_path,
            ContradictionCardInput {
                link_id: "l1".into(),
                conflict_type: "金额".into(),
                status: "已解释".into(),
                conclusion: "流水含跨期调节项，已与账面核对一致。".into(),
                owner: "张复核".into(),
            },
        )
        .unwrap();
        assert_eq!(card.conflict_type, "金额");
        assert_eq!(card.status, "已解释");
        assert_eq!(card.owner, "张复核");
        assert_eq!(card.source.entity_id, "n1");
        assert_eq!(card.target.entity_id, "a1");
        assert_eq!(card.target.label, "银行流水");
        assert_eq!(card.target.version_no, 1);
        assert_eq!(card.target.sha256, H1);
        assert_eq!(card.affected_deliverable_ids, vec!["d1".to_string()]);
        assert!(card.resolved_at.is_some());

        let cards = get_contradiction_cards(&project_path).unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0], card);
        let gate = get_deliverable_contradiction_gate(&project_path, "d1").unwrap();
        assert!(gate.can_issue);
        assert_eq!(gate.unresolved_count, 0);
        assert_eq!(gate.cards.len(), 1);
        let health = get_project_health(&project_path).unwrap();
        assert_eq!(health.unresolved_contradiction_count, 0);

        update_evidence_link_status(&project_path, "l1", "待核实").unwrap();
        let reopened = get_contradiction_cards(&project_path).unwrap();
        assert_eq!(reopened[0].status, "待核实");
        assert!(reopened[0].resolved_at.is_none());
        let blocked = get_deliverable_contradiction_gate(&project_path, "d1").unwrap();
        assert!(!blocked.can_issue);
        assert_eq!(blocked.unresolved_count, 1);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn v9_contradiction_edges_migrate_with_default_cards() {
        let path = project();
        seed(
            &path,
            "INSERT INTO anomalies (id, issue_number, title, category, status, created_at, updated_at)
             VALUES ('n1','APM-1','口径冲突','收入','待核实','now','now');
             INSERT INTO evidence_links
               (id, source_type, source_id, target_type, target_id, relation_type, created_at, status)
             VALUES ('l1','anomaly','n1','anomaly','n1','contradicts','now','已定性');
             DROP TABLE contradiction_cards;
             PRAGMA user_version = 9;",
        );
        crate::project_store::initialize_project(
            &path.to_string_lossy(),
            "health-project",
            "健康度项目",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        let cards = get_contradiction_cards(&path.to_string_lossy()).unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].link_id, "l1");
        assert_eq!(cards[0].status, "已定性");
        assert_eq!(cards[0].conflict_type, "口径");
        assert!(cards[0].resolved_at.is_some());
        crate::test_support::remove_dir_all_retry(&path);
    }
}
