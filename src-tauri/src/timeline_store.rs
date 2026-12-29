//! FR-3.4 对象时间轴回溯：按对象聚合其直接记录、一跳关联对象与变更日志，
//! 按时间倒序输出，供复核与交接时还原「某脚本 / 某疑点」的完整演变过程。

use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;

pub const TIMELINE_ENTITY_TYPES: &[&str] = &[
    "script",
    "sql_run",
    "suspicion",
    "anomaly",
    "log",
    "asset",
    "deliverable",
    "compiled",
    "summary",
];

const MAX_EVENTS: usize = 500;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    pub id: String,
    pub occurred_at: String,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub title: String,
    pub summary: String,
    pub actor: String,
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
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| format!("设置数据库等待时间失败：{error}"))?;
    Ok(connection)
}

fn has_table(connection: &Connection, name: &str) -> Result<bool, String> {
    crate::knowledge_store::table_exists(connection, name)
}

#[allow(clippy::too_many_arguments)]
fn push_event(
    events: &mut Vec<TimelineEvent>,
    occurred_at: String,
    event_type: &str,
    entity_type: &str,
    entity_id: &str,
    title: impl AsRef<str>,
    summary: impl AsRef<str>,
    actor: impl AsRef<str>,
) {
    events.push(TimelineEvent {
        id: format!("{entity_type}:{entity_id}:{event_type}:{}", events.len()),
        occurred_at,
        event_type: event_type.to_string(),
        entity_type: entity_type.to_string(),
        entity_id: entity_id.to_string(),
        title: title.as_ref().chars().take(120).collect(),
        summary: summary.as_ref().chars().take(500).collect(),
        actor: actor.as_ref().chars().take(60).collect(),
    });
}

fn collect_related(
    connection: &Connection,
    entity_type: &str,
    entity_id: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut related: Vec<(String, String)> = vec![(entity_type.to_string(), entity_id.to_string())];

    // 外键派生：SQL 脚本 → 人工运行记录 → 疑点数据（这条链路不走 evidence_links）。
    if has_table(connection, "sql_run_records")? && related.iter().any(|(kind, _)| kind == "script")
    {
        let mut statement = connection
            .prepare("SELECT id, script_id FROM sql_run_records ORDER BY run_at DESC LIMIT 500")
            .map_err(|error| format!("准备 SQL 运行关联查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| format!("查询 SQL 运行关联失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取 SQL 运行关联失败：{error}"))?;
        for (run_id, script_id) in rows {
            if related
                .iter()
                .any(|(kind, id)| kind == "script" && id == &script_id)
            {
                let item = ("sql_run".to_string(), run_id);
                if !related.contains(&item) {
                    related.push(item);
                }
            }
        }
    }
    if has_table(connection, "suspicion_items")?
        && related.iter().any(|(kind, _)| kind == "sql_run")
    {
        let mut statement = connection
            .prepare("SELECT id, source_run_id FROM suspicion_items LIMIT 500")
            .map_err(|error| format!("准备疑点关联查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| format!("查询疑点关联失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取疑点关联失败：{error}"))?;
        for (suspicion_id, run_id) in rows {
            if !run_id.is_empty()
                && related
                    .iter()
                    .any(|(kind, id)| kind == "sql_run" && id == &run_id)
            {
                let item = ("suspicion".to_string(), suspicion_id);
                if !related.contains(&item) {
                    related.push(item);
                }
            }
        }
    }

    // 证据语义边双向两跳扩展，覆盖疑点 → 异常 → 成果等下游链路。
    if has_table(connection, "evidence_links")? {
        let mut statement = connection
            .prepare(
                "SELECT source_type, source_id FROM evidence_links
                  WHERE target_type = ?1 AND target_id = ?2
                 UNION
                 SELECT target_type, target_id FROM evidence_links
                  WHERE source_type = ?1 AND source_id = ?2",
            )
            .map_err(|error| format!("准备关联对象查询失败：{error}"))?;
        for _ in 0..2 {
            let mut added: Vec<(String, String)> = Vec::new();
            for (kind, id) in related.clone() {
                let rows = statement
                    .query_map(params![kind, id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })
                    .map_err(|error| format!("查询关联对象失败：{error}"))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| format!("读取关联对象失败：{error}"))?;
                for item in rows {
                    if !related.contains(&item) && !added.contains(&item) {
                        added.push(item);
                    }
                }
            }
            if added.is_empty() {
                break;
            }
            related.extend(added);
        }
    }
    Ok(related)
}

pub fn get_object_timeline(
    project_path: &str,
    entity_type: &str,
    entity_id: &str,
) -> Result<Vec<TimelineEvent>, String> {
    if !TIMELINE_ENTITY_TYPES.contains(&entity_type) {
        return Err(format!("不支持的时间轴对象类型：{entity_type}"));
    }
    if entity_id.trim().is_empty() || entity_id.len() > 120 {
        return Err("时间轴对象 ID 无效。".into());
    }
    let connection = project_db(project_path)?;
    let mut events: Vec<TimelineEvent> = Vec::new();
    let related = collect_related(&connection, entity_type, entity_id)?;

    if has_table(&connection, "knowledge_change_log")? {
        let mut statement = connection
            .prepare(
                "SELECT seq, event_type, entity_type, entity_id, summary, actor, created_at
                 FROM knowledge_change_log
                 ORDER BY seq DESC LIMIT 500",
            )
            .map_err(|error| format!("准备变更日志时间轴查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })
            .map_err(|error| format!("查询变更日志时间轴失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取变更日志时间轴失败：{error}"))?;
        for (seq, event_type, target_type, target_id, summary, actor, created_at) in rows {
            if related
                .iter()
                .any(|(kind, id)| kind == &target_type && id == &target_id)
            {
                push_event(
                    &mut events,
                    created_at,
                    &format!("变更日志 · {event_type}"),
                    &target_type,
                    &target_id,
                    format!("知识变更 #{seq}"),
                    &summary,
                    &actor,
                );
            }
        }
    }

    if has_table(&connection, "sql_run_records")? {
        let mut statement = connection
            .prepare(
                "SELECT r.id, r.script_id, r.run_at, r.executor, r.outcome, r.summary, r.note
                 FROM sql_run_records r
                 ORDER BY r.run_at DESC, r.id DESC LIMIT 500",
            )
            .map_err(|error| format!("准备 SQL 运行时间轴查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })
            .map_err(|error| format!("查询 SQL 运行时间轴失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取 SQL 运行时间轴失败：{error}"))?;
        for (run_id, script_id, run_at, executor, outcome, summary, note) in rows {
            let matched = related.iter().any(|(kind, id)| {
                (kind == "sql_run" && id == &run_id) || (kind == "script" && id == &script_id)
            });
            if matched {
                push_event(
                    &mut events,
                    run_at,
                    "SQL 人工运行",
                    "sql_run",
                    &run_id,
                    format!("脚本 {script_id} 运行（{outcome}）"),
                    if summary.is_empty() { &note } else { &summary },
                    &executor,
                );
            }
        }
    }

    if has_table(&connection, "suspicion_items")? {
        let mut statement = connection
            .prepare(
                "SELECT id, suspicion_no, title, description, source_run_id, status, raised_by, created_at
                 FROM suspicion_items ORDER BY created_at DESC, suspicion_no DESC LIMIT 500",
            )
            .map_err(|error| format!("准备疑点时间轴查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })
            .map_err(|error| format!("查询疑点时间轴失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取疑点时间轴失败：{error}"))?;
        for (suspicion_id, no, title, description, run_id, status, raised_by, created_at) in rows {
            let matched = related.iter().any(|(kind, id)| {
                (kind == "suspicion" && id == &suspicion_id)
                    || (!run_id.is_empty() && kind == "sql_run" && id == &run_id)
            });
            if matched {
                push_event(
                    &mut events,
                    created_at,
                    "疑点登记",
                    "suspicion",
                    &suspicion_id,
                    format!("{no} {title}"),
                    if description.is_empty() {
                        &status
                    } else {
                        &description
                    },
                    &raised_by,
                );
            }
        }
    }

    if has_table(&connection, "anomaly_status_history")? {
        let mut statement = connection
            .prepare(
                "SELECT h.id, h.anomaly_id, a.issue_number, a.title, h.from_status,
                        h.to_status, h.actor, h.note, h.changed_at
                 FROM anomaly_status_history h
                 JOIN anomalies a ON a.id = h.anomaly_id
                 ORDER BY h.changed_at DESC, h.id DESC LIMIT 500",
            )
            .map_err(|error| format!("准备异常状态时间轴查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                ))
            })
            .map_err(|error| format!("查询异常状态时间轴失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取异常状态时间轴失败：{error}"))?;
        for (history_id, anomaly_id, no, title, from, to, actor, note, changed_at) in rows {
            if related
                .iter()
                .any(|(kind, id)| kind == "anomaly" && id == &anomaly_id)
            {
                push_event(
                    &mut events,
                    changed_at,
                    "异常状态变更",
                    "anomaly",
                    &history_id,
                    format!("{no} {title}：{from} → {to}"),
                    &note,
                    &actor,
                );
            }
        }
    }

    if has_table(&connection, "audit_logs")? {
        let mut statement = connection
            .prepare(
                "SELECT id, log_date, title, body_markdown FROM audit_logs
                 ORDER BY log_date DESC, id DESC LIMIT 500",
            )
            .map_err(|error| format!("准备日志时间轴查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|error| format!("查询日志时间轴失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取日志时间轴失败：{error}"))?;
        for (log_id, log_date, title, body) in rows {
            if related
                .iter()
                .any(|(kind, id)| kind == "log" && id == &log_id)
            {
                push_event(
                    &mut events,
                    log_date,
                    "检查日志",
                    "log",
                    &log_id,
                    title,
                    &body,
                    "",
                );
            }
        }
    }

    if has_table(&connection, "evidence_links")? {
        let mut statement = connection
            .prepare(
                "SELECT id, source_type, source_id, target_type, target_id, relation_type, created_at
                 FROM evidence_links
                 WHERE (source_type = ?1 AND source_id = ?2)
                    OR (target_type = ?1 AND target_id = ?2)
                 ORDER BY created_at DESC, id DESC LIMIT 500",
            )
            .map_err(|error| format!("准备链接时间轴查询失败：{error}"))?;
        let rows = statement
            .query_map(params![entity_type, entity_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })
            .map_err(|error| format!("查询链接时间轴失败：{error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("读取链接时间轴失败：{error}"))?;
        for (link_id, from_type, from_id, to_type, to_id, relation, created_at) in rows {
            push_event(
                &mut events,
                created_at,
                &format!("证据链接 · {relation}"),
                &from_type,
                &link_id,
                format!(
                    "{from_type}:{} → {to_type}:{}",
                    from_id.chars().take(16).collect::<String>(),
                    to_id.chars().take(16).collect::<String>()
                ),
                "证据链语义边",
                "",
            );
        }
    }

    events.sort_by(|a, b| b.occurred_at.cmp(&a.occurred_at).then(b.id.cmp(&a.id)));
    events.truncate(MAX_EVENTS);
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::remove_dir_all_retry;

    #[test]
    fn timeline_aggregates_sql_run_suspicion_and_promotion() {
        let root = std::env::temp_dir().join(format!(
            "apm-timeline-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.to_str().unwrap();
        crate::project_store::initialize_project(
            path,
            "proj-timeline",
            "时间轴测试",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();

        let script =
            crate::sql_store::create_sql_script(path, "差异核查", "标准 SQL", "核查", "SELECT 1;")
                .unwrap();
        let version =
            crate::sql_store::create_sql_script_version(path, &script.id, "首版", "SELECT 1;")
                .unwrap();
        let run = crate::sql_store::record_manual_sql_run(
            path,
            &script.id,
            &version.id,
            &crate::sql_store::SqlManualRunInput {
                run_at: "2026-12-29 09:00:00".into(),
                executor: "审计员A".into(),
                environment: "本地".into(),
                outcome: "manual-success".into(),
                summary: "发现差异".into(),
                note: "".into(),
            },
        )
        .unwrap();
        let suspicion = crate::suspicion_store::create_suspicion_item(
            path,
            &crate::suspicion_store::SuspicionInput {
                title: "金额差异".into(),
                description: "需核实".into(),
                source_run_id: run.id.clone(),
                raised_by: "审计员A".into(),
                reason: "人工登记".into(),
            },
        )
        .unwrap()
        .suspicion;
        crate::suspicion_store::promote_suspicion_to_anomaly(
            path,
            &suspicion.id,
            &crate::suspicion_store::PromoteSuspicionInput {
                title: "金额差异异常".into(),
                category: "金额".into(),
                description: "".into(),
                occurrence_date: "2026-12-29".into(),
                assigned_to: "复核人B".into(),
                actor: "项目经理C".into(),
                reason: "已立项".into(),
            },
        )
        .unwrap();

        let events = get_object_timeline(path, "script", &script.id).unwrap();
        assert!(events.iter().any(|e| e.event_type == "SQL 人工运行"));
        assert!(events.iter().any(|e| e.event_type == "疑点登记"));
        assert!(events.iter().any(|e| e.event_type == "异常状态变更"));
        assert!(events.iter().any(|e| e.event_type.starts_with("变更日志")));
        assert!(events
            .windows(2)
            .all(|w| w[0].occurred_at >= w[1].occurred_at));

        let suspicion_events = get_object_timeline(path, "suspicion", &suspicion.id).unwrap();
        assert!(!suspicion_events.is_empty());
        assert!(get_object_timeline(path, "unknown", "x").is_err());
        drop(events);
        drop(suspicion_events);
        remove_dir_all_retry(&root);
    }
}
