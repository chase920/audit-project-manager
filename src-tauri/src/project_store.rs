use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const CURRENT_SCHEMA_VERSION: i64 = 13;

pub fn current_schema_version() -> i64 {
    CURRENT_SCHEMA_VERSION
}

const MIGRATIONS: &[(i64, &str)] = &[
    (
        1,
        "CREATE TABLE project (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 80),
            audit_period TEXT,
            dialect TEXT NOT NULL DEFAULT '标准 SQL',
            tags_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );",
    ),
    (
        2,
        "CREATE UNIQUE INDEX idx_project_singleton ON project((1));\n        CREATE TABLE audit_stage_tasks (
            id TEXT PRIMARY KEY NOT NULL,
            stage_key TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL,
            is_completed INTEGER NOT NULL DEFAULT 0 CHECK(is_completed IN (0, 1)),
            updated_at TEXT NOT NULL
        );
        CREATE TABLE assets (
            id TEXT PRIMARY KEY NOT NULL,
            relative_path TEXT NOT NULL UNIQUE,
            original_name TEXT NOT NULL,
            media_type TEXT,
            size_bytes INTEGER NOT NULL CHECK(size_bytes >= 0),
            sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
            category TEXT NOT NULL DEFAULT '未分类',
            metadata_json TEXT NOT NULL DEFAULT '{}',
            imported_at TEXT NOT NULL,
            deleted_at TEXT
        );
        CREATE INDEX idx_assets_sha256 ON assets(sha256);
        CREATE INDEX idx_assets_category ON assets(category);
        CREATE TABLE asset_versions (
            id TEXT PRIMARY KEY NOT NULL,
            asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
            version_no INTEGER NOT NULL CHECK(version_no > 0),
            relative_path TEXT NOT NULL UNIQUE,
            size_bytes INTEGER NOT NULL CHECK(size_bytes >= 0),
            sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            UNIQUE(asset_id, version_no)
        );
        CREATE TABLE sql_scripts (
            id TEXT PRIMARY KEY NOT NULL,
            title TEXT NOT NULL,
            dialect TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT '未分类',
            current_version_id TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE sql_script_versions (
            id TEXT PRIMARY KEY NOT NULL,
            script_id TEXT NOT NULL REFERENCES sql_scripts(id) ON DELETE RESTRICT,
            version_no INTEGER NOT NULL CHECK(version_no > 0),
            content TEXT NOT NULL,
            content_sha256 TEXT NOT NULL CHECK(length(content_sha256) = 64),
            change_note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            UNIQUE(script_id, version_no),
            UNIQUE(script_id, id)
        );
        CREATE INDEX idx_sql_versions_script ON sql_script_versions(script_id, version_no);
        CREATE TABLE sql_run_records (
            id TEXT PRIMARY KEY NOT NULL,
            script_id TEXT NOT NULL REFERENCES sql_scripts(id) ON DELETE RESTRICT,
            script_version_id TEXT NOT NULL,
            run_at TEXT NOT NULL,
            executor TEXT NOT NULL DEFAULT '',
            environment TEXT NOT NULL DEFAULT '',
            outcome TEXT NOT NULL,
            summary TEXT NOT NULL DEFAULT '',
            note TEXT NOT NULL DEFAULT '',
            FOREIGN KEY(script_id, script_version_id)
                REFERENCES sql_script_versions(script_id, id) ON DELETE RESTRICT
        );
        CREATE INDEX idx_sql_runs_version ON sql_run_records(script_version_id, run_at);
        CREATE TABLE audit_logs (
            id TEXT PRIMARY KEY NOT NULL,
            log_date TEXT NOT NULL,
            title TEXT NOT NULL,
            body_markdown TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX idx_audit_logs_date ON audit_logs(log_date);
        CREATE TABLE anomalies (
            id TEXT PRIMARY KEY NOT NULL,
            issue_number TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT '待分类',
            status TEXT NOT NULL DEFAULT '待核实',
            description TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX idx_anomalies_status ON anomalies(status);
        CREATE TABLE evidence_links (
            id TEXT PRIMARY KEY NOT NULL,
            source_type TEXT NOT NULL,
            source_id TEXT NOT NULL,
            target_type TEXT NOT NULL,
            target_id TEXT NOT NULL,
            relation_type TEXT NOT NULL,
            created_at TEXT NOT NULL,
            UNIQUE(source_type, source_id, target_type, target_id, relation_type)
        );
        CREATE INDEX idx_evidence_source ON evidence_links(source_type, source_id);
        CREATE INDEX idx_evidence_target ON evidence_links(target_type, target_id);
        CREATE TABLE document_templates (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            output_format TEXT NOT NULL,
            version_no INTEGER NOT NULL DEFAULT 1 CHECK(version_no > 0),
            template_content TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE search_index_meta (
            id INTEGER PRIMARY KEY CHECK(id = 1),
            index_version INTEGER NOT NULL DEFAULT 1,
            indexed_at TEXT,
            source_fingerprint TEXT
        );
        CREATE TABLE backup_records (
            id TEXT PRIMARY KEY NOT NULL,
            backup_path TEXT NOT NULL,
            manifest_sha256 TEXT NOT NULL CHECK(length(manifest_sha256) = 64),
            created_at TEXT NOT NULL,
            status TEXT NOT NULL,
            manifest_json TEXT NOT NULL
        );",
    ),
    (
        3,
        "CREATE TABLE asset_duplicate_references (
            id TEXT PRIMARY KEY NOT NULL,
            asset_id TEXT NOT NULL REFERENCES assets(id) ON DELETE RESTRICT,
            source_name TEXT NOT NULL,
            source_path TEXT NOT NULL,
            sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
            created_at TEXT NOT NULL,
            UNIQUE(asset_id, source_path)
        );
        CREATE INDEX idx_asset_duplicate_references_asset
            ON asset_duplicate_references(asset_id, created_at);",
    ),
    (
        4,
        "ALTER TABLE audit_logs ADD COLUMN category TEXT NOT NULL DEFAULT '日常检查';
        ALTER TABLE audit_logs ADD COLUMN tags_json TEXT NOT NULL DEFAULT '[]';
        CREATE INDEX idx_audit_logs_category_date ON audit_logs(category, log_date);",
    ),
    (
        5,
        "CREATE TABLE search_assets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            asset_id TEXT NOT NULL UNIQUE REFERENCES assets(id) ON DELETE RESTRICT,
            title TEXT NOT NULL,
            body TEXT NOT NULL,
            updated_at TEXT NOT NULL DEFAULT ''
        );
        CREATE VIRTUAL TABLE search_assets_fts USING fts5(
            title, body, content='search_assets', content_rowid='id', tokenize='unicode61'
        );
        CREATE TRIGGER search_assets_ai AFTER INSERT ON search_assets BEGIN
            INSERT INTO search_assets_fts(rowid, title, body)
            VALUES (new.id, new.title, new.body);
        END;
        CREATE TRIGGER search_assets_ad AFTER DELETE ON search_assets BEGIN
            INSERT INTO search_assets_fts(search_assets_fts, rowid, title, body)
            VALUES ('delete', old.id, old.title, old.body);
        END;
        CREATE TRIGGER search_assets_au AFTER UPDATE ON search_assets BEGIN
            INSERT INTO search_assets_fts(search_assets_fts, rowid, title, body)
            VALUES ('delete', old.id, old.title, old.body);
            INSERT INTO search_assets_fts(rowid, title, body)
            VALUES (new.id, new.title, new.body);
        END;",
    ),
    (
        6,
        "ALTER TABLE anomalies ADD COLUMN occurrence_date TEXT NOT NULL DEFAULT '';
        ALTER TABLE anomalies ADD COLUMN assigned_to TEXT NOT NULL DEFAULT '';
        ALTER TABLE anomalies ADD COLUMN resolution TEXT NOT NULL DEFAULT '';
        ALTER TABLE anomalies ADD COLUMN review_note TEXT NOT NULL DEFAULT '';
        ALTER TABLE anomalies ADD COLUMN closed_at TEXT;
        CREATE INDEX idx_anomalies_category_date ON anomalies(category, occurrence_date);
        CREATE TABLE anomaly_status_history (
            id TEXT PRIMARY KEY NOT NULL,
            anomaly_id TEXT NOT NULL REFERENCES anomalies(id) ON DELETE RESTRICT,
            from_status TEXT NOT NULL,
            to_status TEXT NOT NULL,
            actor TEXT NOT NULL DEFAULT '',
            note TEXT NOT NULL DEFAULT '',
            changed_at TEXT NOT NULL
        );
        CREATE INDEX idx_anomaly_history_anomaly ON anomaly_status_history(anomaly_id, changed_at);
        ALTER TABLE evidence_links ADD COLUMN source_snapshot_json TEXT NOT NULL DEFAULT '{}';
        ALTER TABLE evidence_links ADD COLUMN source_sha256 TEXT NOT NULL DEFAULT '';
        ALTER TABLE evidence_links ADD COLUMN source_version TEXT NOT NULL DEFAULT '';
        CREATE INDEX idx_evidence_links_anomaly ON evidence_links(source_type, source_id, target_type);",
    ),    (
        7,
        "CREATE VIRTUAL TABLE search_documents USING fts5(
            id UNINDEXED,
            entity_type UNINDEXED,
            title,
            body,
            tags,
            relative_path UNINDEXED,
            updated_at UNINDEXED,
            tokenize = 'unicode61 remove_diacritics 2'
        );",
    ),
    (
        8,
        "CREATE TABLE deliverable_templates (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            output_format TEXT NOT NULL CHECK(output_format IN ('markdown', 'docx', 'xlsx')),
            version_no INTEGER NOT NULL DEFAULT 1 CHECK(version_no > 0),
            template_content TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE deliverable_template_versions (
            id TEXT PRIMARY KEY NOT NULL,
            template_id TEXT NOT NULL REFERENCES deliverable_templates(id) ON DELETE RESTRICT,
            version_no INTEGER NOT NULL CHECK(version_no > 0),
            output_format TEXT NOT NULL,
            template_content TEXT NOT NULL,
            created_at TEXT NOT NULL,
            UNIQUE(template_id, version_no)
        );
        CREATE INDEX idx_deliverable_template_versions ON deliverable_template_versions(template_id, version_no);
        CREATE TABLE deliverable_drafts (
            id TEXT PRIMARY KEY NOT NULL,
            template_id TEXT NOT NULL REFERENCES deliverable_templates(id) ON DELETE RESTRICT,
            template_version INTEGER NOT NULL CHECK(template_version > 0),
            title TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft', 'reviewed', 'confirmed', 'exported')),
            body_markdown TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            reviewed_at TEXT,
            confirmed_at TEXT
        );
        CREATE INDEX idx_deliverable_drafts_status ON deliverable_drafts(status, updated_at);
        CREATE TABLE deliverable_sources (
            id TEXT PRIMARY KEY NOT NULL,
            draft_id TEXT NOT NULL REFERENCES deliverable_drafts(id) ON DELETE RESTRICT,
            source_type TEXT NOT NULL,
            source_id TEXT NOT NULL,
            source_version TEXT NOT NULL DEFAULT '',
            source_sha256 TEXT NOT NULL CHECK(length(source_sha256) = 64),
            field_path TEXT NOT NULL,
            snapshot_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            UNIQUE(draft_id, source_type, source_id, field_path)
        );
        CREATE INDEX idx_deliverable_sources_draft ON deliverable_sources(draft_id);
        CREATE TABLE deliverable_status_history (
            id TEXT PRIMARY KEY NOT NULL,
            draft_id TEXT NOT NULL REFERENCES deliverable_drafts(id) ON DELETE RESTRICT,
            from_status TEXT NOT NULL,
            to_status TEXT NOT NULL,
            actor TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            changed_at TEXT NOT NULL
        );
        CREATE INDEX idx_deliverable_history_draft ON deliverable_status_history(draft_id, changed_at);
        CREATE TABLE deliverable_exports (
            id TEXT PRIMARY KEY NOT NULL,
            draft_id TEXT NOT NULL REFERENCES deliverable_drafts(id) ON DELETE RESTRICT,
            output_format TEXT NOT NULL,
            relative_path TEXT NOT NULL,
            size_bytes INTEGER NOT NULL CHECK(size_bytes >= 0),
            sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
            exported_at TEXT NOT NULL,
            status TEXT NOT NULL
        );",
    ),
    (
        9,
        "ALTER TABLE evidence_links ADD COLUMN target_version_no INTEGER NOT NULL DEFAULT 0;
        ALTER TABLE evidence_links ADD COLUMN target_sha256 TEXT NOT NULL DEFAULT '';
        ALTER TABLE evidence_links ADD COLUMN status TEXT NOT NULL DEFAULT '待核实'
            CHECK(status IN ('待核实', '已解释', '已定性', '已关闭'));
        UPDATE evidence_links
           SET relation_type = 'reference'
         WHERE relation_type NOT IN
             ('reference', 'embed', 'derive', 'evidence', 'contradicts', 'supports', 'supersedes');
        CREATE INDEX idx_evidence_links_target_version
            ON evidence_links(target_type, target_id, target_version_no);
        CREATE INDEX idx_evidence_links_status ON evidence_links(relation_type, status);
        DROP TABLE IF EXISTS search_documents;
        CREATE VIRTUAL TABLE search_documents USING fts5(
            id UNINDEXED,
            entity_type UNINDEXED,
            title,
            body,
            tags,
            relative_path UNINDEXED,
            updated_at UNINDEXED,
            title_tokens,
            body_tokens,
            tags_tokens,
            tokenize = 'unicode61 remove_diacritics 2'
        );
        UPDATE search_index_meta SET source_fingerprint = NULL WHERE id = 1;",
    ),
    (
        10,
        "CREATE TABLE IF NOT EXISTS contradiction_cards (
            id TEXT PRIMARY KEY NOT NULL,
            link_id TEXT NOT NULL UNIQUE REFERENCES evidence_links(id) ON DELETE CASCADE,
            conflict_type TEXT NOT NULL DEFAULT '口径'
                CHECK(conflict_type IN ('金额', '口径', '时点', '主体')),
            status TEXT NOT NULL DEFAULT '待核实'
                CHECK(status IN ('待核实', '已解释', '已定性', '已关闭')),
            conclusion TEXT NOT NULL DEFAULT '',
            owner TEXT NOT NULL DEFAULT '',
            resolved_at TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_contradiction_cards_status ON contradiction_cards(status);
        INSERT INTO contradiction_cards
            (id, link_id, conflict_type, status, conclusion, owner, resolved_at, created_at, updated_at)
        SELECT 'cc-' || l.id, l.id, '口径', l.status, '', '',
               CASE WHEN l.status IN ('已解释', '已定性', '已关闭') THEN strftime('%s','now') ELSE NULL END,
               strftime('%s','now'), strftime('%s','now')
          FROM evidence_links l
         WHERE l.relation_type = 'contradicts'
           AND NOT EXISTS (SELECT 1 FROM contradiction_cards c WHERE c.link_id = l.id);",
    ),
    (
        11,
        "CREATE TABLE IF NOT EXISTS compiled_pages (
            id TEXT PRIMARY KEY NOT NULL,
            kind TEXT NOT NULL CHECK(kind IN ('问题卡片', '稳定知识页')),
            title TEXT NOT NULL,
            summary TEXT NOT NULL DEFAULT '',
            body_markdown TEXT NOT NULL DEFAULT '',
            source_log_id TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT '待核实'
                CHECK(status IN ('待核实', '已确认', '已归档')),
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_compiled_pages_kind ON compiled_pages(kind, status);
        CREATE INDEX IF NOT EXISTS idx_compiled_pages_source ON compiled_pages(source_log_id);
        CREATE TABLE IF NOT EXISTS knowledge_change_log (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            event_type TEXT NOT NULL CHECK(event_type IN
                ('资料导入', '资料删除', '分类变更', '版本跳跃', '链接增删',
                 '矛盾状态变更', '日志提升', '异常状态变更')),
            entity_type TEXT NOT NULL,
            entity_id TEXT NOT NULL,
            summary TEXT NOT NULL,
            actor TEXT NOT NULL DEFAULT '',
            reason TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_knowledge_change_log_type
            ON knowledge_change_log(event_type, seq);
        CREATE INDEX IF NOT EXISTS idx_knowledge_change_log_entity
            ON knowledge_change_log(entity_type, entity_id);
        CREATE TRIGGER IF NOT EXISTS trg_knowledge_change_log_no_update
        BEFORE UPDATE ON knowledge_change_log
        BEGIN
            SELECT RAISE(ABORT, '知识库变更日志为 append-only，禁止修改。');
        END;
        CREATE TRIGGER IF NOT EXISTS trg_knowledge_change_log_no_delete
        BEFORE DELETE ON knowledge_change_log
        BEGIN
            SELECT RAISE(ABORT, '知识库变更日志为 append-only，禁止删除。');
        END;",
    ),
    (
        12,
        "CREATE TABLE IF NOT EXISTS material_summaries (
            id TEXT PRIMARY KEY NOT NULL,
            asset_id TEXT NOT NULL,
            title TEXT NOT NULL,
            source_sha256 TEXT NOT NULL CHECK(length(source_sha256) = 64),
            source_path TEXT NOT NULL DEFAULT '',
            document_type TEXT NOT NULL DEFAULT '其他'
                CHECK(document_type IN ('合同', '报表', '事实确认书', '其他')),
            key_fields_json TEXT NOT NULL DEFAULT '[]',
            entities_json TEXT NOT NULL DEFAULT '[]',
            period TEXT NOT NULL DEFAULT '',
            amount TEXT NOT NULL DEFAULT '',
            page_refs_json TEXT NOT NULL DEFAULT '[]',
            body_markdown TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT '待人工确认'
                CHECK(status IN ('待人工确认', '已确认', '已驳回')),
            confirmed_by TEXT NOT NULL DEFAULT '',
            confirmed_at TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_material_summaries_asset
            ON material_summaries(asset_id, status);",
    ),
    (
        13,
        "CREATE TABLE IF NOT EXISTS suspicion_items (
            id TEXT PRIMARY KEY NOT NULL,
            suspicion_no TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            source_run_id TEXT NOT NULL DEFAULT '',
            source_script_id TEXT NOT NULL DEFAULT '',
            source_version_id TEXT NOT NULL DEFAULT '',
            source_version_no INTEGER NOT NULL DEFAULT 0,
            source_sha256 TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT '待核实'
                CHECK(status IN ('待核实', '已转异常', '已排除')),
            raised_by TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_suspicion_items_status
            ON suspicion_items(status, created_at);
        CREATE INDEX IF NOT EXISTS idx_suspicion_items_run
            ON suspicion_items(source_run_id);
        CREATE TABLE IF NOT EXISTS sql_snippets (
            id TEXT PRIMARY KEY NOT NULL,
            title TEXT NOT NULL UNIQUE,
            dialect TEXT NOT NULL DEFAULT '标准 SQL',
            category TEXT NOT NULL DEFAULT '通用',
            body TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_sql_snippets_category
            ON sql_snippets(category, title);",
    ),

];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub folder_path: String,
    pub audit_period: Option<String>,
    pub dialect: String,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub checklist: HashMap<String, bool>,
}

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn ensure_dir(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(format!("受管目录不是普通目录：{}", path.display()));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(path).map_err(|e| format!("创建目录失败 {}：{e}", path.display()))?;
        }
        Err(error) => return Err(format!("检查目录失败 {}：{error}", path.display())),
    }
    Ok(())
}

fn root(path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    let metadata = fs::symlink_metadata(path).map_err(|e| format!("无法读取项目文件夹：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目文件夹必须是普通目录，不能是符号链接。".into());
    }
    path.canonicalize()
        .map_err(|e| format!("无法解析项目文件夹：{e}"))
}

fn migrate(connection: &mut Connection) -> Result<(), String> {
    loop {
        let current: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|e| format!("读取数据库 schema 版本失败：{e}"))?;

        if current > CURRENT_SCHEMA_VERSION {
            return Err(format!(
                "数据库版本 {current} 高于当前应用支持版本 {CURRENT_SCHEMA_VERSION}。"
            ));
        }

        let Some((next_version, sql)) = MIGRATIONS
            .iter()
            .copied()
            .find(|(version, _)| *version > current)
        else {
            break;
        };

        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("启动数据库迁移事务失败：{e}"))?;
        let locked_version: i64 = transaction
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|e| format!("读取事务内 schema 版本失败：{e}"))?;

        if locked_version > CURRENT_SCHEMA_VERSION {
            return Err(format!(
                "数据库版本 {locked_version} 高于当前应用支持版本 {CURRENT_SCHEMA_VERSION}。"
            ));
        }
        if locked_version >= next_version {
            transaction
                .commit()
                .map_err(|e| format!("结束并发迁移事务失败：{e}"))?;
            continue;
        }

        transaction
            .execute_batch(sql)
            .map_err(|e| format!("执行数据库迁移 v{next_version} 失败：{e}"))?;
        transaction
            .pragma_update(None, "user_version", next_version)
            .map_err(|e| format!("更新数据库 schema 版本失败：{e}"))?;
        transaction
            .commit()
            .map_err(|e| format!("提交数据库迁移 v{next_version} 失败：{e}"))?;
    }

    Ok(())
}

fn db(project_root: &Path) -> Result<Connection, String> {
    let audit_dir = project_root.join(".audit");
    ensure_dir(&audit_dir)?;

    let database_path = audit_dir.join("project.db");
    match fs::symlink_metadata(&database_path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err("项目数据库路径不是普通文件。".into());
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("检查项目数据库失败：{error}")),
    }

    let mut connection =
        Connection::open(&database_path).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("启用 SQLite 外键约束失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| format!("设置 SQLite 并发等待时间失败：{e}"))?;
    migrate(&mut connection)?;
    Ok(connection)
}

fn read(connection: &Connection, project_root: &Path) -> Result<Option<ProjectRecord>, String> {
    let row = connection
        .query_row(
            "SELECT id, name, audit_period, dialect, tags_json, created_at, updated_at
             FROM project LIMIT 1",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("读取项目数据库失败：{e}"))?;

    row.map(
        |(id, name, audit_period, dialect, tags_json, created_at, updated_at)| {
            Ok(ProjectRecord {
                id,
                name,
                folder_path: project_root.to_string_lossy().into_owned(),
                audit_period,
                dialect,
                tags: serde_json::from_str(&tags_json).map_err(|e| format!("项目标签损坏：{e}"))?,
                created_at,
                updated_at,
                checklist: HashMap::new(),
            })
        },
    )
    .transpose()
}

pub fn initialize_project(
    path: &str,
    id: &str,
    name: &str,
    audit_period: Option<&str>,
    dialect: &str,
    tags: &[String],
) -> Result<ProjectRecord, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err("项目名称不能为空且不能超过 80 个字符。".into());
    }
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        return Err("项目标识格式无效。".into());
    }
    if dialect.trim().is_empty() || dialect.len() > 80 {
        return Err("SQL 方言名称无效。".into());
    }

    let project_root = root(path)?;
    for relative_path in [
        "01_调阅资料",
        "01_调阅资料/公共",
        "01_调阅资料/专门",
        "02_SQL脚本",
        "03_检查日志",
        "04_异常数据",
        "05_项目成果",
        "06_附件",
        ".audit/versions",
        ".audit/index",
    ] {
        let mut directory = project_root.clone();
        for component in Path::new(relative_path).components() {
            directory.push(component);
            ensure_dir(&directory)?;
        }
    }

    let connection = db(&project_root)?;
    if let Some(existing) = read(&connection, &project_root)? {
        if existing.id == id && existing.name == name {
            return Ok(existing);
        }
        return Err("该文件夹已包含另一个审计项目，未覆盖现有数据。".into());
    }

    let timestamp = now();
    let tags_json = serde_json::to_string(tags).map_err(|e| e.to_string())?;
    connection
        .execute(
            "INSERT INTO project
             (id, name, audit_period, dialect, tags_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                id,
                name,
                audit_period.filter(|value| !value.trim().is_empty()),
                dialect,
                tags_json,
                timestamp
            ],
        )
        .map_err(|e| format!("写入项目元数据失败：{e}"))?;

    read(&connection, &project_root)?.ok_or_else(|| "项目创建后无法读取记录。".into())
}

pub fn open_project(path: &str) -> Result<ProjectRecord, String> {
    let project_root = root(path)?;
    let database_path = project_root.join(".audit").join("project.db");
    if !database_path.is_file() {
        return Err("该文件夹尚未初始化为审计项目。".into());
    }

    let connection = db(&project_root)?;
    read(&connection, &project_root)?.ok_or_else(|| "该文件夹尚未初始化为审计项目。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    fn temp() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "apm-test-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn creates_schema_and_standard_folders() {
        let path = temp();
        let project = initialize_project(
            &path.to_string_lossy(),
            "p-1",
            "审计项目",
            Some("2026年度"),
            "MySQL",
            &["重点".into()],
        )
        .unwrap();

        assert_eq!(project.tags, vec!["重点"]);
        assert!(path.join(".audit/project.db").is_file());
        assert!(path.join("02_SQL脚本").is_dir());
        assert_eq!(open_project(&path.to_string_lossy()).unwrap(), project);

        let connection = Connection::open(path.join(".audit/project.db")).unwrap();
        let schema_version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(schema_version, CURRENT_SCHEMA_VERSION);

        let table_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master
                 WHERE type = 'table' AND name IN
                 ('assets', 'asset_versions', 'sql_scripts', 'sql_script_versions',
                  'sql_run_records', 'audit_logs', 'anomalies', 'evidence_links',
                  'document_templates', 'search_index_meta', 'backup_records')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 11);

        drop(connection);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn refuses_to_replace_another_project() {
        let path = temp();
        initialize_project(
            &path.to_string_lossy(),
            "p-1",
            "项目一",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();

        assert!(initialize_project(
            &path.to_string_lossy(),
            "p-2",
            "项目二",
            None,
            "标准 SQL",
            &[],
        )
        .is_err());
        assert_eq!(open_project(&path.to_string_lossy()).unwrap().id, "p-1");

        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_invalid_name_and_uninitialized_project() {
        let path = temp();
        assert!(
            initialize_project(&path.to_string_lossy(), "p", " ", None, "标准 SQL", &[],).is_err()
        );
        assert!(open_project(&path.to_string_lossy())
            .unwrap_err()
            .contains("尚未初始化"));
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn migration_is_idempotent() {
        let path = temp();
        let mut connection = Connection::open(path.join("migration.db")).unwrap();
        migrate(&mut connection).unwrap();
        migrate(&mut connection).unwrap();

        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, CURRENT_SCHEMA_VERSION);

        drop(connection);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_database_from_a_newer_application_version() {
        let path = temp();
        let mut connection = Connection::open(path.join("future.db")).unwrap();
        connection.pragma_update(None, "user_version", 999).unwrap();

        let error = migrate(&mut connection).unwrap_err();
        assert!(error.contains("高于当前应用支持版本"));

        drop(connection);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn failed_migration_does_not_advance_schema_version() {
        let path = temp();
        let mut connection = Connection::open(path.join("failed.db")).unwrap();
        connection
            .execute_batch("CREATE TABLE project (id TEXT PRIMARY KEY);")
            .unwrap();
        connection.pragma_update(None, "user_version", 0).unwrap();

        assert!(migrate(&mut connection).is_err());
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 0);

        drop(connection);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn asset_versions_enforce_parent_asset_reference() {
        let path = temp();
        let mut connection = Connection::open(path.join("foreign-keys.db")).unwrap();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .unwrap();
        migrate(&mut connection).unwrap();

        let error = connection.execute(
            "INSERT INTO asset_versions
             (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
             VALUES ('v1', 'missing-asset', 1, 'versions/v1', 10, ?1, 'now')",
            rusqlite::params!["a".repeat(64)],
        );
        assert!(error.is_err());

        drop(connection);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_symlink_project_root() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            let actual = temp();
            let alias = actual.with_extension("alias");
            symlink(&actual, &alias).unwrap();

            assert!(root(&alias.to_string_lossy()).is_err());

            fs::remove_file(alias).unwrap();
            crate::test_support::remove_dir_all_retry(&actual);
        }
    }
    fn assert_rejected(connection: &Connection, sql: &str) {
        assert!(
            connection.execute(sql, []).is_err(),
            "SQL should be rejected: {sql}"
        );
    }

    fn execute_valid(connection: &Connection, sql: &str) {
        connection.execute(sql, []).unwrap();
    }

    fn migrated_connection() -> (PathBuf, Connection) {
        let directory = temp();
        let mut connection = Connection::open(directory.join("test.sqlite")).unwrap();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .unwrap();
        migrate(&mut connection).unwrap();
        (directory, connection)
    }

    #[test]
    fn project_identifier_validation_rejects_invalid_values() {
        let path = temp();
        let invalid_ids = [
            "",
            " ",
            r"contains\backslash",
            r"contains\\backslash",
            r"contains\backslash",
            r"contains\backslash",
            "含有中文",
            &"x".repeat(65),
        ];

        for (index, id) in invalid_ids.iter().enumerate() {
            let result = initialize_project(
                &path.to_string_lossy(),
                id,
                &format!("项目 {index}"),
                None,
                "标准 SQL",
                &[],
            );
            assert!(result.is_err(), "identifier should be rejected: {id}");
        }

        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn project_name_and_dialect_validation_reject_invalid_values() {
        let path = temp();
        for name in ["", " ", &"名".repeat(81)] {
            assert!(initialize_project(
                &path.to_string_lossy(),
                "valid-id",
                name,
                None,
                "标准 SQL",
                &[],
            )
            .is_err());
        }

        for dialect in ["", " ", &"x".repeat(81)] {
            assert!(initialize_project(
                &path.to_string_lossy(),
                "valid-id",
                "有效项目",
                None,
                dialect,
                &[],
            )
            .is_err());
        }

        assert!(!path.join(".audit").exists());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn schema_constraints_reject_invalid_and_duplicate_records() {
        let (directory, connection) = migrated_connection();

        assert_rejected(
            &connection,
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('bad-size', 'assets/bad-size', 'bad.txt', -1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('bad-hash', 'assets/bad-hash', 'bad.txt', 1, 'short', 'now')",
        );
        execute_valid(
            &connection,
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-1', 'assets/one.txt', 'one.txt', 1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-2', 'assets/one.txt', 'two.txt', 1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO asset_versions
             (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
             VALUES ('missing-parent', 'missing', 1, 'versions/missing', 1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO asset_versions
             (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
             VALUES ('zero-version', 'asset-1', 0, 'versions/zero', 1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        execute_valid(
            &connection,
            "INSERT INTO asset_versions
             (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
             VALUES ('asset-v1', 'asset-1', 1, 'versions/asset-v1', 1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO asset_versions
             (id, asset_id, version_no, relative_path, size_bytes, sha256, created_at)
             VALUES ('asset-v1-copy', 'asset-1', 1, 'versions/asset-v1-copy', 1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        execute_valid(
            &connection,
            "INSERT INTO sql_scripts (id, title, dialect, created_at, updated_at)
             VALUES ('script-1', '检查脚本', 'MySQL', 'now', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO sql_script_versions
             (id, script_id, version_no, content, content_sha256, created_at)
             VALUES ('orphan-version', 'missing-script', 1, 'select 1', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        execute_valid(
            &connection,
            "INSERT INTO sql_script_versions
             (id, script_id, version_no, content, content_sha256, created_at)
             VALUES ('script-v1', 'script-1', 1, 'select 1', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO sql_script_versions
             (id, script_id, version_no, content, content_sha256, created_at)
             VALUES ('script-v1-copy', 'script-1', 1, 'select 2', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO sql_run_records
             (id, script_id, script_version_id, run_at, outcome)
             VALUES ('orphan-run', 'missing-script', 'script-v1', 'now', 'success')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO sql_run_records
             (id, script_id, script_version_id, run_at, outcome)
             VALUES ('orphan-version-run', 'script-1', 'missing-version', 'now', 'success')",
        );
        execute_valid(
            &connection,
            "INSERT INTO sql_scripts (id, title, dialect, created_at, updated_at)
             VALUES ('script-2', '另一份脚本', 'MySQL', 'now', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO sql_run_records
             (id, script_id, script_version_id, run_at, outcome)
             VALUES ('mismatched-run', 'script-2', 'script-v1', 'now', 'success')",
        );
        execute_valid(
            &connection,
            "INSERT INTO sql_run_records
             (id, script_id, script_version_id, run_at, outcome)
             VALUES ('run-1', 'script-1', 'script-v1', 'now', 'manual-success')",
        );
        execute_valid(
            &connection,
            "INSERT INTO project
             (id, name, dialect, tags_json, created_at, updated_at)
             VALUES ('first-project', '第一个项目', 'MySQL', '[]', 'now', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO project
             (id, name, dialect, tags_json, created_at, updated_at)
             VALUES ('second-project', '第二项目', 'MySQL', '[]', 'now', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO audit_stage_tasks (id, stage_key, title, is_completed, updated_at)
             VALUES ('stage-bad', 'stage-bad', 'bad', 2, 'now')",
        );
        execute_valid(
            &connection,
            "INSERT INTO audit_stage_tasks (id, stage_key, title, updated_at)
             VALUES ('stage-1', 'planning', '计划', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO audit_stage_tasks (id, stage_key, title, updated_at)
             VALUES ('stage-duplicate', 'planning', '重复', 'now')",
        );
        execute_valid(
            &connection,
            "INSERT INTO anomalies (id, issue_number, title, created_at, updated_at)
             VALUES ('issue-1', 'APM-001', '异常', 'now', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO anomalies (id, issue_number, title, created_at, updated_at)
             VALUES ('issue-duplicate', 'APM-001', '重复编号', 'now', 'now')",
        );
        execute_valid(
            &connection,
            "INSERT INTO evidence_links
             (id, source_type, source_id, target_type, target_id, relation_type, created_at)
             VALUES ('link-1', 'asset', 'asset-1', 'anomaly', 'issue-1', 'supports', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO evidence_links
             (id, source_type, source_id, target_type, target_id, relation_type, created_at)
             VALUES ('link-duplicate', 'asset', 'asset-1', 'anomaly', 'issue-1', 'supports', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO document_templates
             (id, name, output_format, version_no, template_content, created_at, updated_at)
             VALUES ('template-bad', '模板', 'docx', 0, '', 'now', 'now')",
        );
        assert_rejected(
            &connection,
            "INSERT INTO backup_records
             (id, backup_path, manifest_sha256, created_at, status, manifest_json)
             VALUES ('backup-bad', 'backup.zip', 'short', 'now', 'created', '{}')",
        );

        drop(connection);
        crate::test_support::remove_dir_all_retry(&directory);
    }

    #[test]
    fn upgrades_existing_v1_project_without_losing_metadata() {
        let directory = temp();
        fs::create_dir(directory.join(".audit")).unwrap();
        let database_path = directory.join(".audit").join("project.db");
        let connection = Connection::open(&database_path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE project (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                audit_period TEXT,
                dialect TEXT NOT NULL,
                tags_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            INSERT INTO project VALUES
                ('legacy-1', '旧项目', '2025年度', 'Oracle', json_array('保留标签'), 'created', 'updated');
            PRAGMA user_version = 1;",
            )
            .unwrap();
        drop(connection);

        let connection = db(&directory).unwrap();
        let record = read(&connection, &directory).unwrap().unwrap();
        assert_eq!(record.id, "legacy-1");
        assert_eq!(record.name, "旧项目");
        assert_eq!(record.audit_period.as_deref(), Some("2025年度"));
        assert_eq!(record.dialect, "Oracle");
        assert_eq!(record.tags, vec!["保留标签"]);
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, CURRENT_SCHEMA_VERSION);

        drop(connection);
        crate::test_support::remove_dir_all_retry(&directory);
    }

    #[test]
    fn upgrades_v2_database_with_duplicate_reference_table_and_preserves_assets() {
        let directory = temp();
        fs::create_dir(directory.join(".audit")).unwrap();
        let database_path = directory.join(".audit").join("project.db");
        let connection = Connection::open(&database_path).unwrap();
        connection.execute_batch(MIGRATIONS[0].1).unwrap();
        connection.execute_batch(MIGRATIONS[1].1).unwrap();
        connection
            .execute_batch(
                "INSERT INTO project VALUES
                    ('legacy-2', '现有项目', NULL, 'MySQL', '[]', 'created', 'updated');
                INSERT INTO audit_logs (id, log_date, title, body_markdown, created_at, updated_at)
                    VALUES ('log-1', '2026-12-20', '历史日志', '保留内容', 'created', 'updated');
                INSERT INTO assets
                    (id, relative_path, original_name, size_bytes, sha256, imported_at)
                    VALUES ('asset-1', '.audit/assets/hash', 'evidence.csv', 10,
                    'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'now');
                PRAGMA user_version = 2;",
            )
            .unwrap();
        drop(connection);

        let connection = db(&directory).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, CURRENT_SCHEMA_VERSION);
        let (log_category, log_body): (String, String) = connection
            .query_row(
                "SELECT category, body_markdown FROM audit_logs WHERE id = 'log-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(log_category, "日常检查");
        assert_eq!(log_body, "保留内容");
        let asset_name: String = connection
            .query_row(
                "SELECT original_name FROM assets WHERE id = 'asset-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(asset_name, "evidence.csv");
        let table_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master
                 WHERE type = 'table' AND name = 'asset_duplicate_references'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 1);

        drop(connection);
        crate::test_support::remove_dir_all_retry(&directory);
    }

    #[test]
    fn concurrent_schema_migrations_are_serialized_safely() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let directory = temp();
        let database_path = directory.join("concurrent.sqlite");
        let barrier = Arc::new(Barrier::new(2));
        let mut workers = Vec::new();

        for _ in 0..2 {
            let path = database_path.clone();
            let start = Arc::clone(&barrier);
            workers.push(thread::spawn(move || {
                let mut connection = Connection::open(path).unwrap();
                connection
                    .busy_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                start.wait();
                migrate(&mut connection)
            }));
        }

        for worker in workers {
            worker.join().unwrap().unwrap();
        }

        let connection = Connection::open(&database_path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, CURRENT_SCHEMA_VERSION);
        drop(connection);
        crate::test_support::remove_dir_all_retry(&directory);
    }
}
