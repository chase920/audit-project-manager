use rusqlite::{params, Connection, TransactionBehavior};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const MAX_QUERY_CHARS: usize = 256;
const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 100;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub id: String,
    pub entity_type: String,
    pub title: String,
    pub snippet: String,
    pub relative_path: String,
    pub updated_at: String,
}

fn project_database(project_path: &str) -> Result<(PathBuf, Connection), String> {
    crate::project_store::open_project(project_path)?;
    let root = Path::new(project_path);
    let metadata =
        fs::symlink_metadata(root).map_err(|error| format!("无法读取项目目录：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let root = root
        .canonicalize()
        .map_err(|error| format!("无法解析项目目录：{error}"))?;
    let database = root.join(".audit").join("project.db");
    let metadata =
        fs::symlink_metadata(&database).map_err(|error| format!("无法读取项目数据库：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    let connection =
        Connection::open(&database).map_err(|error| format!("打开项目数据库失败：{error}"))?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| error.to_string())?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    Ok((root, connection))
}

struct SearchDocument<'a> {
    id: &'a str,
    entity_type: &'a str,
    title: &'a str,
    body: &'a str,
    tags: &'a str,
    relative_path: &'a str,
    updated_at: &'a str,
}

fn insert_document(
    connection: &Connection,
    document: SearchDocument<'_>,
    fingerprint: &mut Sha256,
) -> Result<(), String> {
    for value in [
        document.id,
        document.entity_type,
        document.title,
        document.body,
        document.tags,
        document.relative_path,
        document.updated_at,
    ] {
        fingerprint.update(value.as_bytes());
        fingerprint.update([0]);
    }
    connection
        .execute(
            "INSERT INTO search_documents
             (id, entity_type, title, body, tags, relative_path, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                document.id,
                document.entity_type,
                document.title,
                document.body,
                document.tags,
                document.relative_path,
                document.updated_at
            ],
        )
        .map_err(|error| format!("写入全文索引失败：{error}"))?;
    Ok(())
}

pub fn rebuild_search_index(project_path: &str) -> Result<usize, String> {
    let (_root, mut connection) = project_database(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动索引重建事务失败：{error}"))?;
    transaction
        .execute("DELETE FROM search_documents", [])
        .map_err(|error| format!("清空旧索引失败：{error}"))?;
    let mut indexed = 0usize;
    let mut fingerprint = Sha256::new();

    {
        let mut statement = transaction
            .prepare(
                "SELECT id, original_name, relative_path, category, metadata_json, imported_at
                 FROM assets WHERE deleted_at IS NULL ORDER BY id",
            )
            .map_err(|error| format!("准备资料索引查询失败：{error}"))?;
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
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, title, path, category, metadata, updated) =
                row.map_err(|error| error.to_string())?;
            insert_document(
                &transaction,
                SearchDocument {
                    id: &id,
                    entity_type: "asset",
                    title: &title,
                    body: &format!("{path} {category} {metadata}"),
                    tags: &metadata,
                    relative_path: &path,
                    updated_at: &updated,
                },
                &mut fingerprint,
            )?;
            indexed += 1;
        }
    }
    {
        let mut statement = transaction
            .prepare(
                "SELECT s.id, s.title, s.dialect, s.category, COALESCE(v.content, ''), s.updated_at
                 FROM sql_scripts s
                 LEFT JOIN sql_script_versions v ON v.id = s.current_version_id ORDER BY s.id",
            )
            .map_err(|error| format!("准备 SQL 索引查询失败：{error}"))?;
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
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, title, dialect, category, content, updated) =
                row.map_err(|error| error.to_string())?;
            insert_document(
                &transaction,
                SearchDocument {
                    id: &id,
                    entity_type: "sql",
                    title: &title,
                    body: &format!("{dialect} {category} {content}"),
                    tags: &category,
                    relative_path: "",
                    updated_at: &updated,
                },
                &mut fingerprint,
            )?;
            indexed += 1;
        }
    }
    {
        let mut statement = transaction
            .prepare(
                "SELECT id, title, category, tags_json, body_markdown, updated_at
                 FROM audit_logs ORDER BY id",
            )
            .map_err(|error| format!("准备日志索引查询失败：{error}"))?;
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
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, title, category, tags, body, updated) =
                row.map_err(|error| error.to_string())?;
            insert_document(
                &transaction,
                SearchDocument {
                    id: &id,
                    entity_type: "log",
                    title: &title,
                    body: &format!("{category} {body}"),
                    tags: &tags,
                    relative_path: "",
                    updated_at: &updated,
                },
                &mut fingerprint,
            )?;
            indexed += 1;
        }
    }
    {
        let mut statement = transaction
            .prepare(
                "SELECT id, title, category, status, description, updated_at
                 FROM anomalies ORDER BY id",
            )
            .map_err(|error| format!("准备异常事项索引查询失败：{error}"))?;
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
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, title, category, status, description, updated) =
                row.map_err(|error| error.to_string())?;
            insert_document(
                &transaction,
                SearchDocument {
                    id: &id,
                    entity_type: "anomaly",
                    title: &title,
                    body: &format!("{category} {status} {description}"),
                    tags: "",
                    relative_path: "",
                    updated_at: &updated,
                },
                &mut fingerprint,
            )?;
            indexed += 1;
        }
    }
    {
        let mut statement = transaction
            .prepare(
                "SELECT id, name, template_content, updated_at
                 FROM document_templates ORDER BY id",
            )
            .map_err(|error| format!("准备模板索引查询失败：{error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, title, content, updated) = row.map_err(|error| error.to_string())?;
            insert_document(
                &transaction,
                SearchDocument {
                    id: &id,
                    entity_type: "template",
                    title: &title,
                    body: &content,
                    tags: "",
                    relative_path: "",
                    updated_at: &updated,
                },
                &mut fingerprint,
            )?;
            indexed += 1;
        }
    }

    let fingerprint = format!("{:x}", fingerprint.finalize());
    transaction
        .execute(
            "INSERT INTO search_index_meta (id, index_version, indexed_at, source_fingerprint)
             VALUES (1, 1, strftime('%s', 'now'), ?1)
             ON CONFLICT(id) DO UPDATE SET index_version = excluded.index_version,
                 indexed_at = excluded.indexed_at, source_fingerprint = excluded.source_fingerprint",
            [&fingerprint],
        )
        .map_err(|error| format!("更新索引状态失败：{error}"))?;
    transaction
        .commit()
        .map_err(|error| format!("提交全文索引失败：{error}"))?;
    Ok(indexed)
}

pub fn search_project(
    project_path: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<SearchHit>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(format!("搜索内容不得超过 {MAX_QUERY_CHARS} 个字符。"));
    }
    let limit = if limit == 0 {
        DEFAULT_LIMIT
    } else {
        limit.min(MAX_LIMIT)
    };
    let (_root, connection) = project_database(project_path)?;
    let phrase = format!("\"{}\"", query.replace('"', "\"\""));
    let mut statement = connection
        .prepare(
            "SELECT id, entity_type, title, snippet(search_documents, 3, '⟦', '⟧', '…', 24),
                    relative_path, updated_at
             FROM search_documents
             WHERE search_documents MATCH ?1
             ORDER BY bm25(search_documents), updated_at DESC
             LIMIT ?2",
        )
        .map_err(|error| format!("准备全文检索失败：{error}"))?;
    let rows = statement
        .query_map(params![phrase, limit as i64], |row| {
            Ok(SearchHit {
                id: row.get(0)?,
                entity_type: row.get(1)?,
                title: row.get(2)?,
                snippet: row.get(3)?,
                relative_path: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })
        .map_err(|error| format!("执行全文检索失败：{error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取全文检索结果失败：{error}"))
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
            "apm-search-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        crate::project_store::initialize_project(
            &path.to_string_lossy(),
            "search-project",
            "检索项目",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        path
    }

    fn seed(path: &Path, sql: &str) {
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        db.execute_batch(sql).unwrap();
        drop(db);
    }

    #[test]
    fn indexes_and_finds_asset_filename_and_metadata() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at) VALUES ('a1', '01_调阅资料/公共/银行流水.xlsx', '银行流水.xlsx', 12, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', '银行', '{\"tags\":[\"资金\"],\"note\":\"账户明细\"}', 'now')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        let hits = search_project(&path.to_string_lossy(), "银行流水", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entity_type, "asset");
        assert_eq!(hits[0].relative_path, "01_调阅资料/公共/银行流水.xlsx");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn indexes_sql_current_version_content_without_running_sql() {
        let path = project();
        seed(&path, "INSERT INTO sql_scripts (id, title, dialect, category, current_version_id, created_at, updated_at) VALUES ('s1', '资金核对', 'MySQL', '银行', 'v1', 'now', 'now'); INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at) VALUES ('v1', 's1', 1, 'SELECT account_no FROM bank_ledger', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hits = search_project(&path.to_string_lossy(), "bank_ledger", 10).unwrap();
        assert_eq!(hits[0].entity_type, "sql");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn indexes_audit_log_body_and_tags() {
        let path = project();
        seed(&path, "INSERT INTO audit_logs (id, log_date, title, category, tags_json, body_markdown, created_at, updated_at) VALUES ('l1', '2026-12-21', '现场盘点', '现场检查', '[\"存货\"]', '核对仓库盘点表与总账', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(
            search_project(&path.to_string_lossy(), "仓库盘点表", 10).unwrap()[0].id,
            "l1"
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn indexes_anomaly_title_and_description() {
        let path = project();
        seed(&path, "INSERT INTO anomalies (id, issue_number, title, category, status, description, created_at, updated_at) VALUES ('n1', 'APM-1', '异常收入', '收入', '待核实', '合同金额与入账金额不一致', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(
            search_project(&path.to_string_lossy(), "合同金额", 10).unwrap()[0].entity_type,
            "anomaly"
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rebuild_is_idempotent_and_removes_deleted_records() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('a2', 'a.txt', '旧文件.txt', 1, 'cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc', 'now')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let first_fingerprint: String = db
            .query_row(
                "SELECT source_fingerprint FROM search_index_meta WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        let (indexed_at, fingerprint): (String, String) = db
            .query_row(
                "SELECT indexed_at, source_fingerprint FROM search_index_meta WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert!(!indexed_at.is_empty());
        assert_eq!(fingerprint.len(), 64);
        assert_eq!(fingerprint, first_fingerprint);
        db.execute("DELETE FROM assets WHERE id = 'a2'", [])
            .unwrap();
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(search_project(&path.to_string_lossy(), "旧文件", 10)
            .unwrap()
            .is_empty());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn empty_query_returns_no_hits_and_long_query_is_rejected() {
        let path = project();
        assert!(search_project(&path.to_string_lossy(), "   ", 10)
            .unwrap()
            .is_empty());
        assert!(search_project(&path.to_string_lossy(), &"检".repeat(257), 10).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn query_limit_is_bounded() {
        let path = project();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        for index in 0..125 {
            db.execute(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
                 VALUES (?1, ?2, ?3, 1, ?4, 'now')",
                params![
                    format!("limit-{index}"),
                    format!("assets/limit-{index}.txt"),
                    format!("limit-token-{index}.txt"),
                    format!("{:064x}", index + 1)
                ],
            )
            .unwrap();
        }
        drop(db);
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 125);
        assert_eq!(
            search_project(&path.to_string_lossy(), "limit", 1000)
                .unwrap()
                .len(),
            MAX_LIMIT
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn search_is_project_scoped() {
        let first = project();
        let second = project();
        seed(&first, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('a3', 'secret.txt', '机密测试词.txt', 1, 'dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', 'now')");
        rebuild_search_index(&first.to_string_lossy()).unwrap();
        rebuild_search_index(&second.to_string_lossy()).unwrap();
        assert!(search_project(&second.to_string_lossy(), "机密测试词", 10)
            .unwrap()
            .is_empty());
        fs::remove_dir_all(first).unwrap();
        fs::remove_dir_all(second).unwrap();
    }

    #[test]
    fn indexes_template_name_and_body() {
        let path = project();
        seed(&path, "INSERT INTO document_templates (id, name, template_content, updated_at) VALUES ('t1', '资金审计报告模板', '银行余额调节表核验步骤', 'now')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        assert_eq!(search_project(&path.to_string_lossy(), "余额调节表", 10).unwrap()[0].entity_type, "template");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn indexes_sql_script_title() {
        let path = project();
        seed(&path, "INSERT INTO sql_scripts (id, title, dialect, category, created_at, updated_at) VALUES ('s-title', '应收账款账龄分析', 'MySQL', '收入', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "账龄分析", 10).unwrap()[0].id, "s-title");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn indexes_log_title() {
        let path = project();
        seed(&path, "INSERT INTO audit_logs (id, log_date, title, category, tags_json, body_markdown, created_at, updated_at) VALUES ('l-title', '2026-12-21', '采购合同抽查', '采购', '[]', '检查采购合同审批流程', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "合同抽查", 10).unwrap()[0].id, "l-title");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn indexes_anomaly_status() {
        let path = project();
        seed(&path, "INSERT INTO anomalies (id, issue_number, title, category, status, description, created_at, updated_at) VALUES ('n-status', 'APM-2', '库存差异', '存货', '待整改', '盘点数量与账面记录存在差异', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "待整改", 10).unwrap()[0].entity_type, "anomaly");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn trims_search_query_whitespace() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('trim-1', 'trim.txt', '银行流水', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "  银行流水  ", 10).unwrap().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn latin_search_is_case_insensitive() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('case-1', 'ledger.txt', 'BankLedger.txt', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "bankledger", 10).unwrap().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn quoted_search_input_is_handled_as_a_literal_phrase() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('quote-1', 'quote.txt', '银行流水', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(search_project(&path.to_string_lossy(), "银行\"流水", 10).is_ok());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn zero_limit_uses_default_limit() {
        let path = project();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        for index in 0..60 {
            db.execute("INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES (?1, ?2, ?3, 1, ?4, 'now')",
                params![format!("default-{index}"), format!("default/{index}.txt"), format!("default-token-{index}"), format!("{:064x}", index + 1)]).unwrap();
        }
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "default", 0).unwrap().len(), DEFAULT_LIMIT);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn limit_one_returns_one_hit() {
        let path = project();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        for index in 0..5 {
            db.execute("INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES (?1, ?2, ?3, 1, ?4, 'now')",
                params![format!("one-{index}"), format!("one/{index}.txt"), format!("one-token-{index}"), format!("{:064x}", index + 1)]).unwrap();
        }
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "one", 1).unwrap().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn maximum_query_length_is_accepted() {
        let path = project();
        assert!(search_project(&path.to_string_lossy(), &"x".repeat(MAX_QUERY_CHARS), 10).is_ok());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn empty_project_search_returns_no_results() {
        let path = project();
        assert!(search_project(&path.to_string_lossy(), "not-present", 10).unwrap().is_empty());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn no_match_returns_empty_results() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('nomatch-1', 'a.txt', '银行流水', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(search_project(&path.to_string_lossy(), "不存在的词条", 10).unwrap().is_empty());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn index_rebuild_count_includes_template_records() {
        let path = project();
        seed(&path, "INSERT INTO document_templates (id, name, template_content, updated_at) VALUES ('t-count', '报告模板', '模板内容', 'now')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn index_rebuild_count_spans_multiple_entity_types() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('multi-a', 'a.txt', '资料', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now'); INSERT INTO audit_logs (id, log_date, title, category, tags_json, body_markdown, created_at, updated_at) VALUES ('multi-l', '2026-12-21', '日志', '检查', '[]', '正文', 'now', 'now')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 2);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn source_fingerprint_changes_when_asset_changes() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('fingerprint-1', 'a.txt', '初始资料', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let before: String = db.query_row("SELECT source_fingerprint FROM search_index_meta WHERE id=1", [], |row| row.get(0)).unwrap();
        db.execute("UPDATE assets SET original_name='更新资料' WHERE id='fingerprint-1'", []).unwrap();
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let after: String = db.query_row("SELECT source_fingerprint FROM search_index_meta WHERE id=1", [], |row| row.get(0)).unwrap();
        assert_ne!(before, after);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn index_rebuild_keeps_document_count_stable() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('stable-1', 'a.txt', '稳定索引', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let count:i64 = db.query_row("SELECT COUNT(*) FROM search_documents", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn search_hit_contains_title_and_updated_timestamp() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('hit-1', 'assets/hit.txt', '检索标题', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', '2026-12-21')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hit = search_project(&path.to_string_lossy(), "检索标题", 10).unwrap().remove(0);
        assert_eq!(hit.title, "检索标题");
        assert_eq!(hit.updated_at, "2026-12-21");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn search_hit_contains_relative_path() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('path-1', '03_审计证据/银行/流水.xlsx', '银行流水', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hit = search_project(&path.to_string_lossy(), "银行流水", 10).unwrap().remove(0);
        assert_eq!(hit.relative_path, "03_审计证据/银行/流水.xlsx");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn sql_search_uses_only_current_version_content() {
        let path = project();
        seed(&path, "INSERT INTO sql_scripts (id, title, dialect, category, current_version_id, created_at, updated_at) VALUES ('sql-current', '脚本版本测试', 'MySQL', '审计', 'v-current', 'now', 'now'); INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at) VALUES ('v-old', 'sql-current', 1, 'OLD_UNIQUE_TOKEN', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 'now'), ('v-current', 'sql-current', 2, 'CURRENT_UNIQUE_TOKEN', 'cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(search_project(&path.to_string_lossy(), "OLD_UNIQUE_TOKEN", 10).unwrap().is_empty());
        assert_eq!(search_project(&path.to_string_lossy(), "CURRENT_UNIQUE_TOKEN", 10).unwrap()[0].id, "sql-current");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn search_results_include_expected_entity_type() {
        let path = project();
        seed(&path, "INSERT INTO audit_logs (id, log_date, title, category, tags_json, body_markdown, created_at, updated_at) VALUES ('type-log', '2026-12-21', '专项检查日志', '审计', '[]', '记录内容', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(search_project(&path.to_string_lossy(), "专项检查日志", 10).unwrap()[0].entity_type, "log");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn index_fingerprint_is_sha256_hex() {
        let path = project();
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let fingerprint:String = db.query_row("SELECT source_fingerprint FROM search_index_meta WHERE id=1", [], |row| row.get(0)).unwrap();
        assert_eq!(fingerprint.len(), 64);
        assert!(fingerprint.chars().all(|ch| ch.is_ascii_hexdigit()));
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn search_rejects_nonexistent_project_path() {
        assert!(search_project("missing-project-path", "query", 10).is_err());
    }

    #[test]
    fn rebuild_rejects_nonexistent_project_path() {
        assert!(rebuild_search_index("missing-project-path").is_err());
    }

    #[test]
    fn search_does_not_mutate_project_business_records() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('readonly-1', 'a.txt', '只读检索', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let before:i64 = db.query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0)).unwrap();
        drop(db);
        search_project(&path.to_string_lossy(), "只读检索", 10).unwrap();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let after:i64 = db.query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0)).unwrap();
        assert_eq!(before, after);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn search_index_metadata_timestamp_is_written() {
        let path = project();
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit").join("project.db")).unwrap();
        let indexed_at:String = db.query_row("SELECT indexed_at FROM search_index_meta WHERE id=1", [], |row| row.get(0)).unwrap();
        assert!(!indexed_at.is_empty());
        fs::remove_dir_all(path).unwrap();
    }


}
