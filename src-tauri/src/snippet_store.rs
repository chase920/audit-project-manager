//! FR-2.2 SQL 片段复用：按标题持久化的片段库，供 SQL 编辑器一键插入。

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn id() -> String {
    format!(
        "snippet-{}-{}",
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
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| format!("设置数据库等待时间失败：{error}"))?;
    Ok(connection)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetInput {
    pub title: String,
    pub dialect: String,
    pub category: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SqlSnippet {
    pub id: String,
    pub title: String,
    pub dialect: String,
    pub category: String,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
}

fn read_snippet(connection: &Connection, snippet_id: &str) -> Result<SqlSnippet, String> {
    connection
        .query_row(
            "SELECT id, title, dialect, category, body, created_at, updated_at
             FROM sql_snippets WHERE id = ?1",
            [snippet_id],
            |row| {
                Ok(SqlSnippet {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    dialect: row.get(2)?,
                    category: row.get(3)?,
                    body: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            },
        )
        .optional()
        .map_err(|error| format!("读取 SQL 片段失败：{error}"))?
        .ok_or_else(|| "SQL 片段不存在。".to_string())
}

pub fn save_sql_snippet(project_path: &str, input: &SnippetInput) -> Result<SqlSnippet, String> {
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 80 {
        return Err("片段标题须为 1 至 80 个字符。".into());
    }
    if input.dialect.chars().count() > 80
        || input.category.chars().count() > 60
        || input.body.trim().is_empty()
        || input.body.chars().count() > 20000
    {
        return Err("片段方言、分类或正文超出长度限制。".into());
    }
    let mut connection = project_db(project_path)?;
    if !crate::knowledge_store::table_exists(&connection, "sql_snippets")? {
        return Err("当前项目数据库不支持 SQL 片段库，请先升级至 schema v13。".into());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动片段保存事务失败：{error}"))?;
    let existing: Option<String> = transaction
        .query_row(
            "SELECT id FROM sql_snippets WHERE title = ?1",
            [title],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("查询同名片段失败：{error}"))?;
    let is_update = existing.is_some();
    let snippet_id = existing.unwrap_or_else(id);
    let timestamp = now();
    if is_update {
        transaction
            .execute(
                "UPDATE sql_snippets
                 SET dialect = ?2, category = ?3, body = ?4, updated_at = ?5
                 WHERE id = ?1",
                params![
                    snippet_id,
                    input.dialect.trim(),
                    input.category.trim(),
                    input.body.trim(),
                    timestamp
                ],
            )
            .map_err(|error| format!("更新 SQL 片段失败：{error}"))?;
    } else {
        transaction
            .execute(
                "INSERT INTO sql_snippets
                 (id, title, dialect, category, body, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    snippet_id,
                    title,
                    input.dialect.trim(),
                    input.category.trim(),
                    input.body.trim(),
                    timestamp
                ],
            )
            .map_err(|error| format!("保存 SQL 片段失败：{error}"))?;
    }
    transaction
        .commit()
        .map_err(|error| format!("提交 SQL 片段失败：{error}"))?;
    let snippet = read_snippet(&connection, &snippet_id)?;
    drop(connection);
    Ok(snippet)
}

pub fn list_sql_snippets(
    project_path: &str,
    category_filter: &str,
) -> Result<Vec<SqlSnippet>, String> {
    let connection = project_db(project_path)?;
    if !crate::knowledge_store::table_exists(&connection, "sql_snippets")? {
        return Ok(Vec::new());
    }
    let filter = category_filter.trim();
    if filter.chars().count() > 60 {
        return Err("分类筛选条件过长。".into());
    }
    let mut statement = connection
        .prepare(
            "SELECT id, title, dialect, category, body, created_at, updated_at
             FROM sql_snippets
             WHERE (?1 = '' OR category = ?1)
             ORDER BY updated_at DESC, title ASC",
        )
        .map_err(|error| format!("准备 SQL 片段列表查询失败：{error}"))?;
    let rows = statement
        .query_map([filter], |row| {
            Ok(SqlSnippet {
                id: row.get(0)?,
                title: row.get(1)?,
                dialect: row.get(2)?,
                category: row.get(3)?,
                body: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })
        .map_err(|error| format!("查询 SQL 片段列表失败：{error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取 SQL 片段列表失败：{error}"))?;
    drop(statement);
    drop(connection);
    Ok(rows)
}

pub fn delete_sql_snippet(project_path: &str, snippet_id: &str) -> Result<bool, String> {
    let connection = project_db(project_path)?;
    if !crate::knowledge_store::table_exists(&connection, "sql_snippets")? {
        return Ok(false);
    }
    let removed = connection
        .execute("DELETE FROM sql_snippets WHERE id = ?1", [snippet_id])
        .map_err(|error| format!("删除 SQL 片段失败：{error}"))?;
    drop(connection);
    Ok(removed > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::remove_dir_all_retry;

    #[test]
    fn snippet_save_upsert_filter_and_delete() {
        let root = std::env::temp_dir().join(format!(
            "apm-snippet-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.to_str().unwrap();
        crate::project_store::initialize_project(
            path,
            "proj-snippet",
            "片段测试",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();

        let first = save_sql_snippet(
            path,
            &SnippetInput {
                title: "截止性测试".into(),
                dialect: "标准 SQL".into(),
                category: "收入".into(),
                body: "SELECT * FROM revenue WHERE posted_at >= '2026-12-31';".into(),
            },
        )
        .unwrap();
        let updated = save_sql_snippet(
            path,
            &SnippetInput {
                title: "截止性测试".into(),
                dialect: "标准 SQL".into(),
                category: "收入".into(),
                body:
                    "SELECT * FROM revenue WHERE posted_at BETWEEN '2026-12-31' AND '2027-01-05';"
                        .into(),
            },
        )
        .unwrap();
        assert_eq!(first.id, updated.id);
        assert_eq!(list_sql_snippets(path, "").unwrap().len(), 1);
        assert_eq!(list_sql_snippets(path, "收入").unwrap().len(), 1);
        assert_eq!(list_sql_snippets(path, "成本").unwrap().len(), 0);
        assert!(delete_sql_snippet(path, &first.id).unwrap());
        assert!(!delete_sql_snippet(path, &first.id).unwrap());
        assert!(save_sql_snippet(
            path,
            &SnippetInput {
                title: "".into(),
                dialect: "".into(),
                category: "".into(),
                body: "".into(),
            }
        )
        .is_err());
        remove_dir_all_retry(&root);
    }
}
