//! S2 交接能力：侧车元数据导出与只读离线证据包（FR-6.2 / FR-6.5 / Q6）。
//!
//! `.audit/project.db` 仍是唯一权威主库；侧车是从主库单向导出的可读视图，
//! 不修改任何原始资料，也不反向写回。证据包面向复核人，明确标注「不加密、需现场管控」，
//! 输出目录必须在项目目录之外且不得已存在，防止覆盖项目资料。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_GRAPH_DEPTH: usize = 6;
const MAX_PACK_NODES: usize = 120;
const DISCLAIMER: &str = "本证据包为只读离线交接材料，**不加密、需现场管控**。请勿通过公共网络传输，交接双方应核对 SHA256SUMS.txt 与 manifest.json。";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SidecarExportResult {
    pub directory: String,
    pub file_count: usize,
    pub object_count: usize,
    pub link_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EvidencePackResult {
    pub output_dir: String,
    pub node_count: usize,
    pub link_count: usize,
    pub copied_files: usize,
    pub manifest_sha256: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct PackNode {
    key: String,
    entity_type: String,
    id: String,
    label: String,
    version_no: i64,
    sha256: String,
    updated_at: String,
    status: String,
    source_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct PackLink {
    id: String,
    source: String,
    target: String,
    relation_type: String,
    status: String,
    target_version_no: i64,
    target_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct PackManifest {
    generated_at: String,
    project_name: String,
    project_db_sha256: String,
    root_deliverable_id: String,
    root_deliverable_title: String,
    disclaimer: String,
    nodes: Vec<PackNode>,
    links: Vec<PackLink>,
    warnings: Vec<String>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // 无外部时间 crate：以 UTC 秒数生成可读时间戳，格式满足 ISO-8601。
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (mp as i64 + if mp < 10 { 3 } else { -9 }) as u32;
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

fn safe_name(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches(|c| c == '_' || c == '.');
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn md_escape(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

fn open_database(project_path: &str) -> Result<(PathBuf, Connection), String> {
    crate::project_store::open_project(project_path)?;
    let root = Path::new(project_path)
        .canonicalize()
        .map_err(|e| format!("无法解析项目目录：{e}"))?;
    let connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    Ok((root, connection))
}

fn load_nodes(connection: &Connection) -> Result<Vec<PackNode>, String> {
    let mut nodes = Vec::new();
    let mut stmt = connection
        .prepare(
            "SELECT id, original_name, relative_path, sha256, imported_at, category
             FROM assets WHERE deleted_at IS NULL",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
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
        let (id, name, path, sha, imported_at, category) = row.map_err(|e| e.to_string())?;
        let latest = connection
            .query_row(
                "SELECT version_no, sha256 FROM asset_versions WHERE asset_id = ?1 ORDER BY version_no DESC LIMIT 1",
                params![id],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let (version_no, sha256) = latest.unwrap_or((1, sha));
        nodes.push(PackNode {
            key: format!("asset:{id}"),
            entity_type: "asset".into(),
            id,
            label: name,
            version_no,
            sha256,
            updated_at: imported_at,
            status: category,
            source_file: path,
        });
    }
    drop(stmt);

    let mut stmt = connection
        .prepare(
            "SELECT s.id, s.title, s.dialect, s.updated_at,
                    COALESCE(v.version_no, 1), COALESCE(v.content_sha256, '')
             FROM sql_scripts s
             LEFT JOIN sql_script_versions v ON v.id = s.current_version_id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, title, dialect, updated_at, version_no, sha256) =
            row.map_err(|e| e.to_string())?;
        let content = connection
            .query_row(
                "SELECT content FROM sql_script_versions WHERE script_id = ?1 AND version_no = ?2",
                params![id, version_no],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        nodes.push(PackNode {
            key: format!("script:{id}"),
            entity_type: "script".into(),
            id,
            label: title,
            version_no,
            sha256,
            updated_at,
            status: dialect,
            source_file: content,
        });
    }
    drop(stmt);

    let mut stmt = connection
        .prepare("SELECT id, title, log_date, body_markdown, updated_at FROM audit_logs")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, title, log_date, body, updated_at) = row.map_err(|e| e.to_string())?;
        nodes.push(PackNode {
            key: format!("log:{id}"),
            entity_type: "log".into(),
            id,
            label: title,
            version_no: 1,
            sha256: sha256_hex(body.as_bytes()),
            updated_at,
            status: log_date,
            source_file: body,
        });
    }
    drop(stmt);

    let mut stmt = connection
        .prepare("SELECT id, issue_number, title, status, description, updated_at FROM anomalies")
        .map_err(|e| e.to_string())?;
    let rows = stmt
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
        let (id, issue_number, title, status, description, updated_at) =
            row.map_err(|e| e.to_string())?;
        nodes.push(PackNode {
            key: format!("anomaly:{id}"),
            entity_type: "anomaly".into(),
            id,
            label: format!("{issue_number} {title}"),
            version_no: 1,
            sha256: sha256_hex(format!("{title}\n{description}").as_bytes()),
            updated_at,
            status,
            source_file: description,
        });
    }
    drop(stmt);

    let mut stmt = connection
        .prepare("SELECT id, title, status, body_markdown, updated_at FROM deliverable_drafts")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, title, status, body, updated_at) = row.map_err(|e| e.to_string())?;
        nodes.push(PackNode {
            key: format!("deliverable:{id}"),
            entity_type: "deliverable".into(),
            id,
            label: title,
            version_no: 1,
            sha256: sha256_hex(body.as_bytes()),
            updated_at,
            status,
            source_file: body,
        });
    }
    drop(stmt);
    Ok(nodes)
}

fn normalize_type(entity_type: &str) -> &str {
    match entity_type {
        "material" => "asset",
        "entry" => "log",
        other => other,
    }
}

fn load_links(connection: &Connection) -> Result<Vec<PackLink>, String> {
    let mut links = Vec::new();
    let mut stmt = connection
        .prepare(
            "SELECT id, source_type, source_id, target_type, target_id,
                    relation_type, status, target_version_no, target_sha256
             FROM evidence_links",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, String>(8)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, st, sid, tt, tid, relation, status, version_no, sha) =
            row.map_err(|e| e.to_string())?;
        links.push(PackLink {
            id,
            source: format!("{}:{sid}", normalize_type(&st)),
            target: format!("{}:{tid}", normalize_type(&tt)),
            relation_type: relation,
            status,
            target_version_no: version_no,
            target_sha256: sha,
        });
    }
    drop(stmt);

    let mut stmt = connection
        .prepare(
            "SELECT id, draft_id, source_type, source_id, source_version, source_sha256, field_path
             FROM deliverable_sources",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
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
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, draft_id, source_type, source_id, source_version, source_sha256, field_path) =
            row.map_err(|e| e.to_string())?;
        let version_no = source_version.parse::<i64>().unwrap_or(0);
        links.push(PackLink {
            id,
            source: format!("deliverable:{draft_id}"),
            target: format!("{}:{source_id}", normalize_type(&source_type)),
            relation_type: "evidence".into(),
            status: format!("来源快照：{field_path}"),
            target_version_no: version_no,
            target_sha256: source_sha256,
        });
    }
    drop(stmt);
    Ok(links)
}

fn validate_output_dir(root: &Path, output: &str) -> Result<PathBuf, String> {
    let target = Path::new(output);
    if !root.is_absolute() || !target.is_absolute() {
        return Err("证据包输出路径必须是绝对路径".into());
    }
    let parent = target.parent().ok_or("输出路径缺少父目录")?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|e| format!("输出父目录不存在：{e}"))?;
    if canonical_parent.starts_with(root) {
        return Err("证据包必须导出到项目目录之外，避免覆盖项目资料".into());
    }
    let name = target.file_name().ok_or("输出目录名无效")?;
    let resolved = canonical_parent.join(name);
    if fs::symlink_metadata(&resolved)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
    {
        return Err("拒绝写入符号链接形式的输出目录".into());
    }
    if resolved.exists() {
        return Err("输出目录已存在，请选择新目录名".into());
    }
    Ok(resolved)
}

fn write_sorted_sums(root: &Path, relative_paths: &[String]) -> Result<String, String> {
    let mut sorted = relative_paths.to_vec();
    sorted.sort();
    sorted.dedup();
    let mut text =
        String::from("# 只读离线证据包 SHA-256 清单\n# 校验方式：sha256sum -c SHA256SUMS.txt\n");
    for rel in &sorted {
        let bytes = fs::read(root.join(rel)).map_err(|e| format!("读取 {rel} 失败：{e}"))?;
        text.push_str(&format!("{}  {rel}\n", sha256_hex(&bytes)));
    }
    fs::write(root.join("SHA256SUMS.txt"), &text)
        .map_err(|e| format!("写入 SHA256SUMS.txt 失败：{e}"))?;
    Ok(sha256_hex(text.as_bytes()))
}

fn copy_node_source(
    sources_dir: &Path,
    node: &PackNode,
    project_root: &Path,
) -> Result<Option<String>, String> {
    let ext = match node.entity_type.as_str() {
        "asset" => Path::new(&node.label)
            .extension()
            .and_then(|v| v.to_str())
            .map(|v| format!(".{v}"))
            .unwrap_or_default(),
        "script" => ".sql".to_string(),
        _ => ".md".to_string(),
    };
    let filename = format!("{}__{}{ext}", node.entity_type, safe_name(&node.id));
    let target = sources_dir.join(&filename);
    if node.entity_type == "asset" {
        let rel = Path::new(&node.source_file);
        if rel.is_absolute() {
            return Ok(None);
        }
        let full = match project_root.join(rel).canonicalize() {
            Ok(path) if path.starts_with(project_root) => path,
            _ => return Ok(None),
        };
        if !full.is_file() {
            return Ok(None);
        }
        let bytes = fs::read(&full).map_err(|e| format!("复制原件失败：{e}"))?;
        if sha256_hex(&bytes) != node.sha256 {
            return Ok(None);
        }
        fs::write(&target, &bytes).map_err(|e| format!("写入证据副本失败：{e}"))?;
    } else {
        let body = match node.entity_type.as_str() {
            "script" => format!(
                "-- 对象：{} / {}\n-- 版本：v{}\n-- SHA-256：{}\n\n{}",
                node.label, node.id, node.version_no, node.sha256, node.source_file
            ),
            "anomaly" => format!(
                "# {}\n\n- ID：{}\n- 状态：{}\n- SHA-256：{}\n\n{}",
                node.label, node.id, node.status, node.sha256, node.source_file
            ),
            _ => format!(
                "# {}\n\n- ID：{}\n- 更新时间：{}\n- SHA-256：{}\n\n{}",
                node.label, node.id, node.updated_at, node.sha256, node.source_file
            ),
        };
        fs::write(&target, body).map_err(|e| format!("写入证据副本失败：{e}"))?;
    }
    let rel = format!("sources/{filename}");
    let digest = sha256_hex(&fs::read(&target).map_err(|e| e.to_string())?);
    fs::write(
        sources_dir.join(format!(
            "{}__{}.sha256",
            node.entity_type,
            safe_name(&node.id)
        )),
        format!("{digest}  {rel}\n"),
    )
    .map_err(|e| format!("写入副本哈希失败：{e}"))?;
    Ok(Some(rel))
}

/// 导出可读侧车元数据（单向视图，项目内 `00_知识库/sidecars/`）。
pub fn export_sidecar_metadata(project_path: &str) -> Result<SidecarExportResult, String> {
    let (project_root, connection) = open_database(project_path)?;
    let nodes = load_nodes(&connection)?;
    let links = load_links(&connection)?;
    drop(connection);

    let out_dir = project_root.join("00_知识库").join("sidecars");
    fs::create_dir_all(&out_dir).map_err(|e| format!("创建侧车目录失败：{e}"))?;
    let by_source: HashMap<&str, Vec<&PackLink>> = {
        let mut map: HashMap<&str, Vec<&PackLink>> = HashMap::new();
        for link in &links {
            map.entry(link.source.as_str()).or_default().push(link);
        }
        map
    };
    let by_target: HashMap<&str, Vec<&PackLink>> = {
        let mut map: HashMap<&str, Vec<&PackLink>> = HashMap::new();
        for link in &links {
            map.entry(link.target.as_str()).or_default().push(link);
        }
        map
    };

    let mut files = Vec::new();
    let mut warnings = Vec::new();
    for node in &nodes {
        let mut text = format!(
            "---\nid: {}\ntype: {}\nlabel: \"{}\"\nversion: {}\nsha256: {}\nupdated_at: {}\nstatus: \"{}\"\n---\n\n# {}\n\n> 侧车元数据由 `.audit/project.db` 单向导出，仅供交接查阅；主库仍为唯一权威。\n",
            node.id,
            node.entity_type,
            md_escape(&node.label),
            node.version_no,
            node.sha256,
            node.updated_at,
            md_escape(&node.status),
            md_escape(&node.label),
        );
        text.push_str("\n## 出链\n\n| 语义 | 目标类型 | 目标 ID | 绑定版本 | 绑定 SHA-256 | 状态 |\n|---|---|---|---|---|---|\n");
        for link in by_source
            .get(node.key.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            let parts: Vec<&str> = link.target.splitn(2, ':').collect();
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                md_escape(&link.relation_type),
                parts.first().copied().unwrap_or(""),
                parts.get(1).copied().unwrap_or(""),
                link.target_version_no,
                if link.target_sha256.is_empty() {
                    "—".into()
                } else {
                    link.target_sha256.chars().take(8).collect::<String>()
                },
                md_escape(&link.status),
            ));
        }
        text.push_str("\n## 反向链接\n\n| 语义 | 来源类型 | 来源 ID | 绑定版本 | 状态 |\n|---|---|---|---|---|\n");
        for link in by_target
            .get(node.key.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            let parts: Vec<&str> = link.source.splitn(2, ':').collect();
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                md_escape(&link.relation_type),
                parts.first().copied().unwrap_or(""),
                parts.get(1).copied().unwrap_or(""),
                link.target_version_no,
                md_escape(&link.status),
            ));
        }
        let filename = format!("{}__{}.meta.md", node.entity_type, safe_name(&node.id));
        let path = out_dir.join(&filename);
        if let Err(err) = fs::write(&path, text) {
            warnings.push(format!("写入 {} 失败：{err}", path.display()));
        } else {
            files.push(filename);
        }
    }

    let index = format!(
        "# 侧车元数据索引\n\n生成时间：{}\n对象数：{}\n链接数：{}\n\n{}\n\n> 本目录为只读交接视图；如需回写关系，请在审计项目管理器中操作 `.audit/project.db`。\n",
        now_iso(),
        nodes.len(),
        links.len(),
        DISCLAIMER,
    );
    fs::write(out_dir.join("INDEX.md"), index).map_err(|e| format!("写入 INDEX.md 失败：{e}"))?;
    files.push("INDEX.md".into());

    Ok(SidecarExportResult {
        directory: out_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        object_count: nodes.len(),
        link_count: links.len(),
        warnings,
    })
}

/// 为选定成果条目导出只读离线证据包（FR-6.5）。
pub fn export_evidence_pack(
    project_path: &str,
    deliverable_id: &str,
    output_dir: &str,
) -> Result<EvidencePackResult, String> {
    let (project_root, connection) = open_database(project_path)?;
    let target = validate_output_dir(&project_root, output_dir)?;
    let project_name = connection
        .query_row("SELECT name FROM project LIMIT 1", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| "审计项目".into());
    let db_bytes = fs::read(project_root.join(".audit").join("project.db"))
        .map_err(|e| format!("读取项目主库失败：{e}"))?;
    let db_sha256 = sha256_hex(&db_bytes);

    let all_nodes = load_nodes(&connection)?;
    let all_links = load_links(&connection)?;
    drop(connection);

    let root_key = format!("deliverable:{deliverable_id}");
    let nodes_by_key: HashMap<String, PackNode> = all_nodes
        .into_iter()
        .map(|node| (node.key.clone(), node))
        .collect();
    let root_node = nodes_by_key
        .get(&root_key)
        .cloned()
        .ok_or_else(|| "未找到指定成果条目".to_string())?;

    let mut adjacency: HashMap<&str, Vec<&str>> = HashMap::new();
    for link in &all_links {
        adjacency
            .entry(link.source.as_str())
            .or_default()
            .push(link.target.as_str());
        adjacency
            .entry(link.target.as_str())
            .or_default()
            .push(link.source.as_str());
    }
    let mut selected: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(String, usize)> = VecDeque::new();
    selected.insert(root_key.clone());
    queue.push_back((root_key.clone(), 0));
    let mut warnings = Vec::new();
    while let Some((key, depth)) = queue.pop_front() {
        if selected.len() >= MAX_PACK_NODES || depth >= MAX_GRAPH_DEPTH {
            if depth >= MAX_GRAPH_DEPTH {
                warnings.push(format!(
                    "证据链深度超过 {MAX_GRAPH_DEPTH} 层，已截断：{key}"
                ));
            }
            continue;
        }
        if let Some(neighbors) = adjacency.get(key.as_str()) {
            for next in neighbors {
                if nodes_by_key.contains_key(*next) && selected.insert((*next).to_string()) {
                    queue.push_back(((*next).to_string(), depth + 1));
                }
            }
        }
    }
    if selected.len() >= MAX_PACK_NODES {
        warnings.push(format!(
            "证据链节点超过 {MAX_PACK_NODES} 个，已按广度优先截断"
        ));
    }

    let mut nodes: Vec<PackNode> = nodes_by_key
        .into_iter()
        .filter(|(key, _)| selected.contains(key))
        .map(|(_, node)| node)
        .collect();
    nodes.sort_by(|a, b| a.entity_type.cmp(&b.entity_type).then(a.id.cmp(&b.id)));
    let links: Vec<PackLink> = all_links
        .into_iter()
        .filter(|link| selected.contains(&link.source) && selected.contains(&link.target))
        .collect();

    fs::create_dir_all(&target).map_err(|e| format!("创建证据包目录失败：{e}"))?;
    let sources_dir = target.join("sources");
    fs::create_dir_all(&sources_dir).map_err(|e| format!("创建 sources 目录失败：{e}"))?;
    let mut written: Vec<String> = Vec::new();
    let mut copied = 0usize;
    let mut source_map: HashMap<String, String> = HashMap::new();
    for node in &nodes {
        match copy_node_source(&sources_dir, node, &project_root)? {
            Some(rel) => {
                source_map.insert(node.key.clone(), rel.clone());
                written.push(rel);
                written.push(format!(
                    "sources/{}__{}.sha256",
                    node.entity_type,
                    safe_name(&node.id)
                ));
                copied += 1;
            }
            None => warnings.push(format!("原件缺失或校验不一致，未复制：{}", node.key)),
        }
    }

    let generated_at = now_iso();
    let manifest = PackManifest {
        generated_at: generated_at.clone(),
        project_name: project_name.clone(),
        project_db_sha256: db_sha256.clone(),
        root_deliverable_id: deliverable_id.to_string(),
        root_deliverable_title: root_node.label.clone(),
        disclaimer: DISCLAIMER.into(),
        nodes: nodes.clone(),
        links: links.clone(),
        warnings: warnings.clone(),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("序列化 manifest 失败：{e}"))?;
    fs::write(target.join("manifest.json"), &manifest_json)
        .map_err(|e| format!("写入 manifest.json 失败：{e}"))?;
    written.push("manifest.json".into());

    let cover = format!(
        "# 只读离线证据包 · {}\n\n- 项目：{}\n- 成果条目：{}（{}）\n- 生成时间：{}\n- 主库 SHA-256：{}\n- 节点 / 链接：{} / {}\n\n> {}\n\n## 使用说明\n\n1. 复核人先运行 `sha256sum -c SHA256SUMS.txt` 校验完整性；\n2. 按 `01_证据链总览.md` 逐跳核验来源、版本与 SHA-256；\n3. 在 `02_签核清单.md` 逐条签核；\n4. `manifest.json` 为机器可读清单，便于二次核验。\n",
        root_node.label,
        project_name,
        root_node.label,
        deliverable_id,
        generated_at,
        db_sha256,
        nodes.len(),
        links.len(),
        DISCLAIMER,
    );
    fs::write(target.join("00_封面与声明.md"), cover).map_err(|e| format!("写入封面失败：{e}"))?;
    written.push("00_封面与声明.md".into());

    let mut overview = format!("# 证据链总览 · {}\n\n> {}\n\n## 证据节点\n\n| 类型 | 标识 | 名称 | 版本 | SHA-256 前 8 位 | 状态 | 副本 |\n|---|---|---|---|---|---|---|\n", root_node.label, DISCLAIMER);
    for node in &nodes {
        overview.push_str(&format!(
            "| {} | `{}` | {} | v{} | {} | {} | {} |\n",
            node.entity_type,
            node.id,
            md_escape(&node.label),
            node.version_no,
            node.sha256.chars().take(8).collect::<String>(),
            md_escape(&node.status),
            source_map
                .get(&node.key)
                .cloned()
                .unwrap_or_else(|| "—".into()),
        ));
    }
    overview.push_str("\n## 语义链接（含版本绑定与矛盾状态）\n\n| 语义 | 来源 | 目标 | 绑定版本 | 绑定 SHA-256 | 状态 |\n|---|---|---|---|---|---|\n");
    for link in &links {
        overview.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            md_escape(&link.relation_type),
            link.source,
            link.target,
            link.target_version_no,
            if link.target_sha256.is_empty() {
                "—".into()
            } else {
                link.target_sha256.chars().take(8).collect::<String>()
            },
            md_escape(&link.status),
        ));
    }
    if !warnings.is_empty() {
        overview.push_str("\n## 导出提示\n\n");
        for item in &warnings {
            overview.push_str(&format!("- {}\n", md_escape(item)));
        }
    }
    fs::write(target.join("01_证据链总览.md"), overview)
        .map_err(|e| format!("写入证据链总览失败：{e}"))?;
    written.push("01_证据链总览.md".into());

    let mut signoff = format!("# 逐条签核清单 · {}\n\n{}\n\n| 序号 | 核验对象 | 版本 / SHA-256 前 8 位 | 复核结论（通过/退回） | 复核人 | 日期 | 备注 |\n|---|---|---|---|---|---|---|\n", root_node.label, DISCLAIMER);
    for (index, node) in nodes.iter().enumerate() {
        signoff.push_str(&format!(
            "| {} | {} · {} | v{} / {} |  |  |  |  |\n",
            index + 1,
            node.entity_type,
            md_escape(&node.label),
            node.version_no,
            node.sha256.chars().take(8).collect::<String>(),
        ));
    }
    fs::write(target.join("02_签核清单.md"), signoff)
        .map_err(|e| format!("写入签核清单失败：{e}"))?;
    written.push("02_签核清单.md".into());

    let sums_sha256 = write_sorted_sums(&target, &written)?;

    Ok(EvidencePackResult {
        output_dir: target.to_string_lossy().to_string(),
        node_count: nodes.len(),
        link_count: links.len(),
        copied_files: copied,
        manifest_sha256: sums_sha256,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("apm_sidecar_{tag}_{nanos}"))
    }

    fn init_sample(path: &Path) -> String {
        fs::create_dir_all(path).expect("create project dir");
        crate::project_store::initialize_project(
            path.to_str().unwrap(),
            "p1",
            "测试项目",
            None,
            "标准 SQL",
            &[],
        )
        .expect("init project");
        let db = Connection::open(path.join(".audit").join("project.db")).expect("open db");
        let ts = now_iso();
        db.execute(
            "INSERT INTO deliverable_templates (id, name, output_format, version_no, template_content, created_at, updated_at)
             VALUES ('t1', '模板', 'markdown', 1, '', ?1, ?1)",
            params![ts],
        )
        .unwrap();
        db.execute(
            "INSERT INTO deliverable_drafts (id, template_id, template_version, title, status, body_markdown, created_at, updated_at)
             VALUES ('d1', 't1', 1, '事实确认书', 'draft', '结论正文', ?1, ?1)",
            params![ts],
        )
        .unwrap();
        db.execute(
            "INSERT INTO assets (id, relative_path, original_name, media_type, size_bytes, sha256, category, metadata_json, imported_at)
             VALUES ('a1', '01_调阅资料/公共/凭证.txt', '凭证.txt', 'text/plain', 5, ?1, '公共', '{}', ?2)",
            params![sha256_hex("凭证A".as_bytes()), ts],
        )
        .unwrap();
        db.execute(
            "INSERT INTO evidence_links (id, source_type, source_id, target_type, target_id, relation_type, status, target_version_no, target_sha256, created_at)
             VALUES ('l1', 'deliverable', 'd1', 'asset', 'a1', 'evidence', '已定性', 1, ?1, ?2)",
            params![sha256_hex("凭证A".as_bytes()), ts],
        )
        .unwrap();
        drop(db);
        "d1".into()
    }

    #[test]
    fn sidecar_exports_readable_markdown_without_touching_sources() {
        let dir = temp_dir("sidecar");
        let deliverable_id = init_sample(&dir);
        let result = export_sidecar_metadata(dir.to_str().unwrap()).expect("export sidecar");
        assert_eq!(result.object_count, 2);
        assert_eq!(result.link_count, 1);
        assert!(result.file_count >= 3);
        assert!(dir.join("00_知识库/sidecars/INDEX.md").is_file());
        let sidecar =
            fs::read_to_string(dir.join("00_知识库/sidecars/deliverable__d1.meta.md")).unwrap();
        assert!(sidecar.contains("evidence"));
        assert!(!dir.join("01_调阅资料/公共/凭证.txt").exists());
        assert!(deliverable_id == "d1");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn evidence_pack_collects_chain_and_writes_sums() {
        let dir = temp_dir("pack");
        let deliverable_id = init_sample(&dir);
        fs::create_dir_all(dir.join("01_调阅资料/公共")).unwrap();
        fs::write(dir.join("01_调阅资料/公共/凭证.txt"), "凭证A").unwrap();
        let out = dir.parent().unwrap().join(format!(
            "{}_pack",
            dir.file_name().unwrap().to_str().unwrap()
        ));
        let result = export_evidence_pack(
            dir.to_str().unwrap(),
            &deliverable_id,
            out.to_str().unwrap(),
        )
        .expect("export pack");
        assert_eq!(result.node_count, 2);
        assert_eq!(result.link_count, 1);
        assert_eq!(result.copied_files, 2);
        assert!(out.join("00_封面与声明.md").is_file());
        assert!(out.join("01_证据链总览.md").is_file());
        assert!(out.join("02_签核清单.md").is_file());
        assert!(out.join("manifest.json").is_file());
        let cover = fs::read_to_string(out.join("00_封面与声明.md")).unwrap();
        assert!(cover.contains("不加密、需现场管控"));
        let sums = fs::read_to_string(out.join("SHA256SUMS.txt")).unwrap();
        assert!(sums.contains("manifest.json"));
        assert_eq!(sha256_hex(sums.as_bytes()), result.manifest_sha256);
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn evidence_pack_rejects_output_inside_project_or_existing_dir() {
        let dir = temp_dir("reject");
        let deliverable_id = init_sample(&dir);
        let inside = dir.join("export_inside");
        assert!(export_evidence_pack(
            dir.to_str().unwrap(),
            &deliverable_id,
            inside.to_str().unwrap()
        )
        .is_err());
        let outside = dir.parent().unwrap().join(format!(
            "{}_pack",
            dir.file_name().unwrap().to_str().unwrap()
        ));
        fs::create_dir_all(&outside).unwrap();
        assert!(export_evidence_pack(
            dir.to_str().unwrap(),
            &deliverable_id,
            outside.to_str().unwrap()
        )
        .is_err());
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }
}
