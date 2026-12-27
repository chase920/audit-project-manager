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
             (id, entity_type, title, body, tags, relative_path, updated_at,
              title_tokens, body_tokens, tags_tokens)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                document.id,
                document.entity_type,
                document.title,
                document.body,
                document.tags,
                document.relative_path,
                document.updated_at,
                cjk_pretokenize(document.title),
                cjk_pretokenize(document.body),
                cjk_pretokenize(document.tags)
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
                "SELECT id, issue_number, title, category, status, description, updated_at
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
                    row.get::<_, String>(6)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (id, issue_number, title, category, status, description, updated) =
                row.map_err(|error| error.to_string())?;
            insert_document(
                &transaction,
                SearchDocument {
                    id: &id,
                    entity_type: "anomaly",
                    title: &title,
                    body: &format!("{issue_number} {category} {status} {description}"),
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

fn is_cjk(character: char) -> bool {
    ('\u{3400}'..='\u{9FFF}').contains(&character) || ('\u{F900}'..='\u{FAFF}').contains(&character)
}

/// 中文预分词：把连续汉字展开为 1/2/3-gram，保留英文与数字原词，
/// 使 FTS5 unicode61 在不依赖 LIKE 的前提下命中任意中文子串。
fn cjk_pretokenize(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() * 3);
    let mut i = 0;
    while i < chars.len() {
        if is_cjk(chars[i]) {
            let start = i;
            while i < chars.len() && is_cjk(chars[i]) {
                i += 1;
            }
            let segment = &chars[start..i];
            let max_gram = segment.len().min(3);
            for gram in 1..=max_gram {
                for offset in 0..=segment.len() - gram {
                    for ch in &segment[offset..offset + gram] {
                        out.push(*ch);
                    }
                    out.push(' ');
                }
            }
        } else {
            if chars[i].is_whitespace() {
                out.push(' ');
            } else {
                out.push(chars[i]);
            }
            i += 1;
        }
    }
    out
}

fn fts_match_expression(query: &str) -> String {
    let chars: Vec<char> = query.chars().collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if is_cjk(chars[i]) {
            let start = i;
            while i < chars.len() && is_cjk(chars[i]) {
                i += 1;
            }
            let segment = &chars[start..i];
            let gram = segment.len().min(2);
            for offset in 0..=segment.len() - gram {
                tokens.push(segment[offset..offset + gram].iter().collect());
            }
        } else if !chars[i].is_whitespace() {
            let start = i;
            while i < chars.len() && !is_cjk(chars[i]) && !chars[i].is_whitespace() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            for piece in word.split(|ch: char| !ch.is_ascii_alphanumeric()) {
                if !piece.is_empty() {
                    tokens.push(piece.to_lowercase());
                }
            }
        } else {
            i += 1;
        }
    }
    tokens
        .into_iter()
        .map(|token| format!("\"{}\"", token.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn cjk_snippet(title: &str, body: &str, tags: &str, query: &str) -> String {
    let needle = query.to_lowercase();
    for source in [body, title, tags] {
        let lower = source.to_lowercase();
        let Some(start) = lower.find(&needle) else {
            continue;
        };
        let end = start + needle.len();
        let mut context_start = start;
        let mut chars_before = 0usize;
        for (index, _) in source.char_indices().rev() {
            if index >= start {
                continue;
            }
            chars_before += 1;
            context_start = index;
            if chars_before >= 24 {
                break;
            }
        }
        let mut context_end = end;
        let mut chars_after = 0usize;
        for (index, character) in source.char_indices() {
            if index < end {
                continue;
            }
            chars_after += 1;
            context_end = index + character.len_utf8();
            if chars_after >= 24 {
                break;
            }
        }
        let prefix = if context_start > 0 { "…" } else { "" };
        let suffix = if context_end < source.len() {
            "…"
        } else {
            ""
        };
        return format!(
            "{prefix}{}⟦{}⟧{}{suffix}",
            &source[context_start..start],
            &source[start..end],
            &source[end..context_end]
        );
    }
    String::new()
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
    let expression = fts_match_expression(query);
    if expression.is_empty() {
        return Ok(Vec::new());
    }
    let match_query = format!(
        "(title_tokens : ({expression}) OR body_tokens : ({expression}) OR tags_tokens : ({expression}))"
    );
    let (_root, connection) = project_database(project_path)?;
    // 中文与英文统一走 FTS5 预分词索引，不再使用字面 LIKE 兜底。
    let mut statement = connection
        .prepare(
            "SELECT id, entity_type, title, body, tags, relative_path, updated_at
             FROM search_documents
             WHERE search_documents MATCH ?1
             ORDER BY bm25(search_documents, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 10.0, 1.0, 4.0),
                      updated_at DESC, id
             LIMIT ?2",
        )
        .map_err(|error| format!("准备全文检索失败：{error}"))?;
    let rows = statement
        .query_map(params![match_query, limit as i64], |row| {
            let title: String = row.get(2)?;
            let body: String = row.get(3)?;
            let tags: String = row.get(4)?;
            let snippet = cjk_snippet(&title, &body, &tags, query);
            Ok(SearchHit {
                id: row.get(0)?,
                entity_type: row.get(1)?,
                title,
                snippet,
                relative_path: row.get(5)?,
                updated_at: row.get(6)?,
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
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn indexes_sql_current_version_content_without_running_sql() {
        let path = project();
        seed(&path, "INSERT INTO sql_scripts (id, title, dialect, category, current_version_id, created_at, updated_at) VALUES ('s1', '资金核对', 'MySQL', '银行', 'v1', 'now', 'now'); INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at) VALUES ('v1', 's1', 1, 'SELECT account_no FROM bank_ledger', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hits = search_project(&path.to_string_lossy(), "bank_ledger", 10).unwrap();
        assert_eq!(hits[0].entity_type, "sql");
        crate::test_support::remove_dir_all_retry(&path);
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
        crate::test_support::remove_dir_all_retry(&path);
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
        crate::test_support::remove_dir_all_retry(&path);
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
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn empty_query_returns_no_hits_and_long_query_is_rejected() {
        let path = project();
        assert!(search_project(&path.to_string_lossy(), "   ", 10)
            .unwrap()
            .is_empty());
        assert!(search_project(&path.to_string_lossy(), &"检".repeat(257), 10).is_err());
        crate::test_support::remove_dir_all_retry(&path);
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
        crate::test_support::remove_dir_all_retry(&path);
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
        crate::test_support::remove_dir_all_retry(&first);
        crate::test_support::remove_dir_all_retry(&second);
    }

    #[test]
    fn indexes_document_template_content() {
        let path = project();
        seed(&path, "INSERT INTO document_templates (id, name, output_format, version_no, template_content, created_at, updated_at) VALUES ('t1', '资金核查模板', 'markdown', 1, '核对银行账户余额与对账单', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hits = search_project(&path.to_string_lossy(), "对账单", 10).unwrap();
        assert_eq!(hits[0].entity_type, "template");
        assert_eq!(hits[0].id, "t1");
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn trims_search_query_whitespace() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('a4', 'assets/余额.txt', '余额.txt', 1, 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hits = search_project(&path.to_string_lossy(), "  余额  ", 10).unwrap();
        assert_eq!(hits.len(), 1);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn search_is_case_insensitive_for_ascii() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('a5', 'assets/BankLedger.txt', 'BankLedger.txt', 1, 'ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(
            search_project(&path.to_string_lossy(), "bankledger", 10)
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn search_snippet_marks_matching_terms() {
        let path = project();
        seed(&path, "INSERT INTO audit_logs (id, log_date, title, category, tags_json, body_markdown, created_at, updated_at) VALUES ('l2', '2026-12-21', '现金盘点', '现场', '[]', '核对现金盘点表及库存现金', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hit = search_project(&path.to_string_lossy(), "库存现金", 10)
            .unwrap()
            .remove(0);
        assert!(hit.snippet.contains("⟦") && hit.snippet.contains("⟧"));
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn unknown_search_term_returns_empty_results() {
        let path = project();
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(
            search_project(&path.to_string_lossy(), "不存在的检索词", 10)
                .unwrap()
                .is_empty()
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn excludes_soft_deleted_assets_from_index() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at, deleted_at) VALUES ('a6', 'assets/deleted.txt', '已删除资料特征词.txt', 1, 'abababababababababababababababababababababababababababababababab', 'now', 'deleted')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 0);
        assert!(
            search_project(&path.to_string_lossy(), "已删除资料特征词", 10)
                .unwrap()
                .is_empty()
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn source_fingerprint_changes_when_indexed_source_changes() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('a7', 'assets/before.txt', '更新前特征词.txt', 1, 'acacacacacacacacacacacacacacacacacacacacacacacacacacacacacacacac', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        let before: String = db
            .query_row(
                "SELECT source_fingerprint FROM search_index_meta WHERE id=1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        db.execute(
            "UPDATE assets SET original_name='更新后特征词.txt' WHERE id='a7'",
            [],
        )
        .unwrap();
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        let after: String = db
            .query_row(
                "SELECT source_fingerprint FROM search_index_meta WHERE id=1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_ne!(before, after);
        drop(db);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn zero_limit_uses_default_limit() {
        let path = project();
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        for index in 0..55 {
            db.execute(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES (?1, ?2, ?3, 1, ?4, 'now')",
                params![format!("default-{index}"),format!("assets/default-{index}.txt"),format!("default-token-{index}.txt"),format!("{:064x}",index+1000)],
            ).unwrap();
        }
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(
            search_project(&path.to_string_lossy(), "default-token", 0)
                .unwrap()
                .len(),
            DEFAULT_LIMIT
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn accepts_query_at_exact_character_limit() {
        let path = project();
        assert!(search_project(&path.to_string_lossy(), &"z".repeat(MAX_QUERY_CHARS), 10).is_ok());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_uninitialized_project_path() {
        let path = std::env::temp_dir().join(format!(
            "apm-search-missing-{}",
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        assert!(search_project(&path.to_string_lossy(), "term", 10).is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn indexes_only_current_sql_script_version() {
        let path = project();
        seed(&path, "INSERT INTO sql_scripts (id, title, dialect, category, current_version_id, created_at, updated_at) VALUES ('s2', '版本检索', 'SQLite', '测试', 'v-new', 'now', 'now'); INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at) VALUES ('v-old', 's2', 1, 'SELECT old_secret_token', '1111111111111111111111111111111111111111111111111111111111111111', 'now'); INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at) VALUES ('v-new', 's2', 2, 'SELECT current_public_token', '2222222222222222222222222222222222222222222222222222222222222222', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(
            search_project(&path.to_string_lossy(), "old_secret_token", 10)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            search_project(&path.to_string_lossy(), "current_public_token", 10).unwrap()[0].id,
            "s2"
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn search_result_contains_stable_entity_fields() {
        let path = project();
        seed(&path, "INSERT INTO anomalies (id, issue_number, title, category, status, description, created_at, updated_at) VALUES ('n2', 'APM-2', '应收账款异常', '往来', '待核实', '客户余额差异待核实', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hit = search_project(&path.to_string_lossy(), "APM-2", 10)
            .unwrap()
            .remove(0);
        assert_eq!(hit.id, "n2");
        assert_eq!(hit.title, "应收账款异常");
        assert_eq!(hit.entity_type, "anomaly");
        assert!(!hit.updated_at.is_empty());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn indexes_anomaly_issue_number() {
        let path = project();
        seed(&path, "INSERT INTO anomalies (id, issue_number, title, category, status, description, created_at, updated_at) VALUES ('n3', 'APM-SEARCH-3', '应收款核对', '往来', '待核实', '客户余额需要核查', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let hit = search_project(&path.to_string_lossy(), "APM-SEARCH-3", 10)
            .unwrap()
            .remove(0);
        assert_eq!(hit.id, "n3");
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rebuild_indexes_assets_added_after_previous_rebuild() {
        let path = project();
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 0);
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('a8', 'assets/new.txt', '新增后索引.txt', 1, 'abababababababababababababababababababababababababababababababab', 'now')");
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 1);
        assert_eq!(
            search_project(&path.to_string_lossy(), "新增后索引", 10)
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rebuild_removes_deleted_log_records() {
        let path = project();
        seed(&path, "INSERT INTO audit_logs (id, log_date, title, category, tags_json, body_markdown, created_at, updated_at) VALUES ('l3', '2026-12-21', '待删除日志', '检查', '[]', '唯一日志检索词', 'now', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        db.execute("DELETE FROM audit_logs WHERE id='l3'", [])
            .unwrap();
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(
            search_project(&path.to_string_lossy(), "唯一日志检索词", 10)
                .unwrap()
                .is_empty()
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn search_handles_quoted_query_characters() {
        let path = project();
        seed(&path, "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES ('a9', 'assets/quote.txt', '引号测试资料.txt', 1, 'cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert!(search_project(&path.to_string_lossy(), "引号\"测试", 10).is_ok());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn search_metadata_records_index_version() {
        let path = project();
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        let version: i64 = db
            .query_row(
                "SELECT index_version FROM search_index_meta WHERE id=1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(version, 1);
        drop(db);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_project_root_symlink() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let path = project();
            let link = path.with_extension("link");
            symlink(&path, &link).unwrap();
            assert!(search_project(link.to_str().unwrap(), "term", 10).is_err());
            fs::remove_file(link).unwrap();
            crate::test_support::remove_dir_all_retry(&path);
        }
    }

    #[test]
    fn rejects_database_symlink() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let path = project();
            let database = path.join(".audit/project.db");
            let moved = path.join(".audit/project-real.db");
            fs::rename(&database, &moved).unwrap();
            symlink(&moved, &database).unwrap();
            assert!(search_project(&path.to_string_lossy(), "term", 10).is_err());
            fs::remove_file(&database).unwrap();
            fs::rename(moved, database).unwrap();
            crate::test_support::remove_dir_all_retry(&path);
        }
    }

    #[test]
    fn search_limit_is_never_greater_than_one_hundred() {
        let path = project();
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        for index in 0..150 {
            db.execute(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at) VALUES (?1, ?2, ?3, 1, ?4, 'now')",
                params![format!("hard-limit-{index}"),format!("assets/hard-limit-{index}.txt"),format!("hard-limit-token-{index}.txt"),format!("{:064x}",index+2000)],
            ).unwrap();
        }
        drop(db);
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(
            search_project(&path.to_string_lossy(), "hard-limit-token", usize::MAX)
                .unwrap()
                .len(),
            MAX_LIMIT
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn indexes_sql_dialect_and_category_fields() {
        let path = project();
        seed(&path, "INSERT INTO sql_scripts (id, title, dialect, category, current_version_id, created_at, updated_at) VALUES ('s3', '成本费用核查', 'PostgreSQL', '成本费用', 'v3', 'now', 'now'); INSERT INTO sql_script_versions (id, script_id, version_no, content, content_sha256, created_at) VALUES ('v3', 's3', 1, 'SELECT 1', '3333333333333333333333333333333333333333333333333333333333333333', 'now')");
        rebuild_search_index(&path.to_string_lossy()).unwrap();
        assert_eq!(
            search_project(&path.to_string_lossy(), "PostgreSQL", 10).unwrap()[0].id,
            "s3"
        );
        assert_eq!(
            search_project(&path.to_string_lossy(), "成本费用", 10).unwrap()[0].entity_type,
            "sql"
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rebuild_without_sources_creates_empty_index_metadata() {
        let path = project();
        assert_eq!(rebuild_search_index(&path.to_string_lossy()).unwrap(), 0);
        let db = Connection::open(path.join(".audit/project.db")).unwrap();
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM search_documents", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
        let fingerprint: String = db
            .query_row(
                "SELECT source_fingerprint FROM search_index_meta WHERE id=1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fingerprint.len(), 64);
        drop(db);
        crate::test_support::remove_dir_all_retry(&path);
    }
}
