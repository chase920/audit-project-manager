use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{collections::HashMap, path::Path};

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

pub fn get_project_health(project_path: &str) -> Result<ProjectHealth, String> {
    let connection = open_database(project_path)?;
    let links = load_links(&connection)?;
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

        if link.relation_type == "contradicts"
            && !CONTRADICTION_RESOLVED_STATUSES.contains(&link.status.as_str())
        {
            unresolved_contradictions.push(make_issue(
                "contradiction",
                link,
                None,
                format!("矛盾边尚未闭环（{}）", link.status),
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
            link.relation_type == "contradicts"
                && !CONTRADICTION_RESOLVED_STATUSES.contains(&link.status.as_str())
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
    if !matches!(status, "待核实" | "已解释" | "已定性" | "已关闭") {
        return Err("链接状态必须是 待核实 / 已解释 / 已定性 / 已关闭 之一。".into());
    }
    let connection = open_database(project_path)?;
    let rows = connection
        .execute(
            "UPDATE evidence_links SET status = ?1 WHERE id = ?2",
            params![status, link_id],
        )
        .map_err(|e| format!("更新链接状态失败：{e}"))?;
    if rows == 0 {
        return Err("未找到指定证据链接。".into());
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
}
