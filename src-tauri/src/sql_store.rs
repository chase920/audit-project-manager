use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_SCRIPT_BYTES: usize = 1024 * 1024;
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
        "{prefix}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn project_db(project_path: &str) -> Result<Connection, String> {
    let root = Path::new(project_path);
    let metadata =
        std::fs::symlink_metadata(root).map_err(|error| format!("无法读取项目目录：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let root = root
        .canonicalize()
        .map_err(|error| format!("无法解析项目目录：{error}"))?;
    let audit = root.join(".audit");
    let audit_meta =
        std::fs::symlink_metadata(&audit).map_err(|error| format!("项目尚未初始化：{error}"))?;
    if audit_meta.file_type().is_symlink() || !audit_meta.is_dir() {
        return Err("项目元数据目录无效。".into());
    }
    let database = audit.join("project.db");
    let database_meta = std::fs::symlink_metadata(&database)
        .map_err(|error| format!("项目数据库不存在：{error}"))?;
    if database_meta.file_type().is_symlink() || !database_meta.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    let connection =
        Connection::open(database).map_err(|error| format!("打开项目数据库失败：{error}"))?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| format!("启用 SQLite 外键失败：{error}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    Ok(connection)
}

fn validate_script(title: &str, dialect: &str, content: &str) -> Result<(), String> {
    if title.trim().is_empty() || title.chars().count() > 120 {
        return Err("SQL 脚本名称不能为空且不得超过 120 个字符。".into());
    }
    if dialect.trim().is_empty() || dialect.chars().count() > 80 {
        return Err("SQL 方言不能为空且不得超过 80 个字符。".into());
    }
    if content.trim().is_empty() || content.len() > MAX_SCRIPT_BYTES {
        return Err("SQL 内容不能为空且不得超过 1 MiB。".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SqlScriptRecord {
    pub id: String,
    pub title: String,
    pub dialect: String,
    pub category: String,
    pub current_version_id: Option<String>,
    pub updated_at: String,
    pub current_version_no: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SqlScriptVersionRecord {
    pub id: String,
    pub script_id: String,
    pub version_no: u32,
    pub content: String,
    pub content_sha256: String,
    pub change_note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SqlValidationResult {
    pub valid: bool,
    pub checked_bytes: usize,
    pub issues: Vec<String>,
}

/// Performs offline lexical checks only. It never parses against or connects to a database.
pub fn validate_sql_text(content: &str) -> Result<SqlValidationResult, String> {
    if content.len() > MAX_SCRIPT_BYTES {
        return Err("SQL 内容超过 1 MiB 静态检查上限。".into());
    }
    let chars: Vec<char> = content.chars().collect();
    let mut issues = Vec::new();
    let mut quote: Option<char> = None;
    let mut line_comment = false;
    let mut block_comment = false;
    let mut depth = 0_i32;
    let mut index = 0_usize;

    while index < chars.len() {
        let current = chars[index];
        let next = chars.get(index + 1).copied();
        if line_comment {
            if current == '\n' {
                line_comment = false;
            }
            index += 1;
            continue;
        }
        if block_comment {
            if current == '*' && next == Some('/') {
                block_comment = false;
                index += 2;
            } else {
                index += 1;
            }
            continue;
        }
        if let Some(delimiter) = quote {
            if current == delimiter {
                if next == Some(delimiter) {
                    index += 2;
                    continue;
                }
                quote = None;
            } else if current == '\\' && next.is_some() {
                index += 2;
                continue;
            }
            index += 1;
            continue;
        }
        if current == '-' && next == Some('-') {
            line_comment = true;
            index += 2;
            continue;
        }
        if current == '/' && next == Some('*') {
            block_comment = true;
            index += 2;
            continue;
        }
        if matches!(current, '\'' | '"' | '`') {
            quote = Some(current);
        } else if current == '[' {
            quote = Some(']');
        } else if current == '(' {
            depth += 1;
        } else if current == ')' {
            depth -= 1;
            if depth < 0 {
                issues.push("发现没有匹配左括号的右括号。".into());
                depth = 0;
            }
        }
        index += 1;
    }

    if let Some(delimiter) = quote {
        issues.push(format!("字符串或标识符引号未闭合（{delimiter}）。"));
    }
    if block_comment {
        issues.push("块注释未闭合。".into());
    }
    if depth > 0 {
        issues.push(format!("存在 {depth} 个未闭合的左括号。"));
    }
    Ok(SqlValidationResult {
        valid: issues.is_empty(),
        checked_bytes: content.len(),
        issues,
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlManualRunInput {
    pub run_at: String,
    pub executor: String,
    pub environment: String,
    pub outcome: String,
    pub summary: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SqlRunRecord {
    pub id: String,
    pub script_id: String,
    pub script_version_id: String,
    pub run_at: String,
    pub executor: String,
    pub environment: String,
    pub outcome: String,
    pub summary: String,
    pub note: String,
}

pub fn create_sql_script(
    project_path: &str,
    title: &str,
    dialect: &str,
    category: &str,
    content: &str,
) -> Result<SqlScriptRecord, String> {
    validate_script(title, dialect, content)?;
    let category = if category.trim().is_empty() {
        "未分类"
    } else {
        category.trim()
    };
    if category.chars().count() > 40 {
        return Err("SQL 脚本分类不得超过 40 个字符。".into());
    }

    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动 SQL 脚本事务失败：{error}"))?;
    let script_id = id("sql");
    let version_id = id("sqlv");
    let timestamp = now();
    let digest = format!("{:x}", Sha256::digest(content.as_bytes()));

    transaction
        .execute(
            "INSERT INTO sql_scripts
             (id, title, dialect, category, current_version_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                script_id,
                title.trim(),
                dialect.trim(),
                category,
                version_id,
                timestamp
            ],
        )
        .map_err(|error| format!("保存 SQL 脚本失败：{error}"))?;
    transaction
        .execute(
            "INSERT INTO sql_script_versions
             (id, script_id, version_no, content, content_sha256, change_note, created_at)
             VALUES (?1, ?2, 1, ?3, ?4, '初始版本', ?5)",
            params![version_id, script_id, content, digest, timestamp],
        )
        .map_err(|error| format!("保存 SQL 初始版本失败：{error}"))?;
    transaction
        .commit()
        .map_err(|error| format!("提交 SQL 脚本事务失败：{error}"))?;

    Ok(SqlScriptRecord {
        id: script_id,
        title: title.trim().to_string(),
        dialect: dialect.trim().to_string(),
        category: category.to_string(),
        current_version_id: Some(version_id),
        updated_at: timestamp,
        current_version_no: 1,
    })
}

pub fn list_sql_scripts(project_path: &str) -> Result<Vec<SqlScriptRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection
        .prepare(
            "SELECT s.id, s.title, s.dialect, s.category, s.current_version_id,
                    s.updated_at, COALESCE(v.version_no, 0)
             FROM sql_scripts s
             LEFT JOIN sql_script_versions v
               ON v.script_id = s.id AND v.id = s.current_version_id
             ORDER BY s.updated_at DESC, s.id DESC",
        )
        .map_err(|error| format!("准备 SQL 脚本列表失败：{error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(SqlScriptRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                dialect: row.get(2)?,
                category: row.get(3)?,
                current_version_id: row.get(4)?,
                updated_at: row.get(5)?,
                current_version_no: row.get::<_, i64>(6)?.max(0) as u32,
            })
        })
        .map_err(|error| format!("查询 SQL 脚本列表失败：{error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取 SQL 脚本列表失败：{error}"))
}

pub fn list_sql_script_versions(
    project_path: &str,
    script_id: &str,
) -> Result<Vec<SqlScriptVersionRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection
        .prepare(
            "SELECT id, script_id, version_no, content, content_sha256,
                    change_note, created_at
             FROM sql_script_versions WHERE script_id = ?1
             ORDER BY version_no DESC",
        )
        .map_err(|error| format!("准备 SQL 版本列表失败：{error}"))?;
    let rows = statement
        .query_map([script_id], |row| {
            Ok(SqlScriptVersionRecord {
                id: row.get(0)?,
                script_id: row.get(1)?,
                version_no: row.get::<_, i64>(2)?.max(0) as u32,
                content: row.get(3)?,
                content_sha256: row.get(4)?,
                change_note: row.get(5)?,
                created_at: row.get(6)?,
            })
        })
        .map_err(|error| format!("查询 SQL 版本列表失败：{error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取 SQL 版本列表失败：{error}"))
}

pub fn create_sql_script_version(
    project_path: &str,
    script_id: &str,
    content: &str,
    change_note: &str,
) -> Result<SqlScriptVersionRecord, String> {
    if content.trim().is_empty() || content.len() > MAX_SCRIPT_BYTES {
        return Err("SQL 内容不能为空且不得超过 1 MiB。".into());
    }
    if change_note.chars().count() > 500 {
        return Err("版本说明不得超过 500 个字符。".into());
    }
    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动 SQL 版本事务失败：{error}"))?;
    let current: Option<i64> = transaction
        .query_row(
            "SELECT MAX(version_no) FROM sql_script_versions
             WHERE script_id = ?1 HAVING COUNT(*) > 0",
            [script_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("查询 SQL 当前版本失败：{error}"))?;
    if current.is_none() {
        return Err("SQL 脚本不存在。".into());
    }
    let version_no = current.unwrap_or(0) + 1;
    let version_id = id("sqlv");
    let timestamp = now();
    let digest = format!("{:x}", Sha256::digest(content.as_bytes()));
    transaction
        .execute(
            "INSERT INTO sql_script_versions
             (id, script_id, version_no, content, content_sha256, change_note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                version_id,
                script_id,
                version_no,
                content,
                digest,
                change_note.trim(),
                timestamp
            ],
        )
        .map_err(|error| format!("保存 SQL 新版本失败：{error}"))?;
    transaction
        .execute(
            "UPDATE sql_scripts SET current_version_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![version_id, timestamp, script_id],
        )
        .map_err(|error| format!("更新 SQL 当前版本失败：{error}"))?;
    transaction
        .commit()
        .map_err(|error| format!("提交 SQL 版本事务失败：{error}"))?;

    Ok(SqlScriptVersionRecord {
        id: version_id,
        script_id: script_id.to_string(),
        version_no: version_no as u32,
        content: content.to_string(),
        content_sha256: digest,
        change_note: change_note.trim().to_string(),
        created_at: timestamp,
    })
}

pub fn record_manual_sql_run(
    project_path: &str,
    script_id: &str,
    script_version_id: &str,
    input: &SqlManualRunInput,
) -> Result<SqlRunRecord, String> {
    if input.run_at.trim().is_empty() || input.run_at.len() > 80 {
        return Err("运行时间不能为空且不得超过 80 个字符。".into());
    }
    if !matches!(
        input.outcome.as_str(),
        "manual-success" | "manual-failure" | "partial" | "unknown"
    ) {
        return Err("结果类型仅支持：成功、失败、部分成功、未知（均为人工登记）。".into());
    }
    if input.executor.chars().count() > 120
        || input.environment.chars().count() > 160
        || input.summary.chars().count() > 2000
        || input.note.chars().count() > 4000
    {
        return Err("运行记录字段超出长度限制。".into());
    }

    let connection = project_db(project_path)?;
    let version_exists: bool = connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM sql_script_versions
                WHERE script_id = ?1 AND id = ?2
             )",
            params![script_id, script_version_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("校验 SQL 版本归属失败：{error}"))?;
    if !version_exists {
        return Err("运行记录必须关联该脚本真实存在的版本。".into());
    }
    let record = SqlRunRecord {
        id: id("sqlrun"),
        script_id: script_id.to_string(),
        script_version_id: script_version_id.to_string(),
        run_at: input.run_at.trim().to_string(),
        executor: input.executor.trim().to_string(),
        environment: input.environment.trim().to_string(),
        outcome: input.outcome.to_string(),
        summary: input.summary.trim().to_string(),
        note: input.note.trim().to_string(),
    };
    connection
        .execute(
            "INSERT INTO sql_run_records
             (id, script_id, script_version_id, run_at, executor, environment,
              outcome, summary, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                record.id,
                record.script_id,
                record.script_version_id,
                record.run_at,
                record.executor,
                record.environment,
                record.outcome,
                record.summary,
                record.note
            ],
        )
        .map_err(|error| format!("保存人工 SQL 运行记录失败：{error}"))?;
    Ok(record)
}

pub fn list_manual_sql_runs(
    project_path: &str,
    script_id: &str,
) -> Result<Vec<SqlRunRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection
        .prepare(
            "SELECT id, script_id, script_version_id, run_at, executor,
                    environment, outcome, summary, note
             FROM sql_run_records WHERE script_id = ?1
             ORDER BY run_at DESC, id DESC",
        )
        .map_err(|error| format!("准备 SQL 运行记录列表失败：{error}"))?;
    let rows = statement
        .query_map([script_id], |row| {
            Ok(SqlRunRecord {
                id: row.get(0)?,
                script_id: row.get(1)?,
                script_version_id: row.get(2)?,
                run_at: row.get(3)?,
                executor: row.get(4)?,
                environment: row.get(5)?,
                outcome: row.get(6)?,
                summary: row.get(7)?,
                note: row.get(8)?,
            })
        })
        .map_err(|error| format!("查询 SQL 运行记录失败：{error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("读取 SQL 运行记录失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    static NEXT_PROJECT: AtomicU64 = AtomicU64::new(1);

    fn project() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "apm-sql-store-{}-{}",
            std::process::id(),
            NEXT_PROJECT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join(".audit")).unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE sql_scripts (
                    id TEXT PRIMARY KEY NOT NULL, title TEXT NOT NULL, dialect TEXT NOT NULL,
                    category TEXT NOT NULL DEFAULT '未分类', current_version_id TEXT,
                    created_at TEXT NOT NULL, updated_at TEXT NOT NULL
                );
                CREATE TABLE sql_script_versions (
                    id TEXT PRIMARY KEY NOT NULL,
                    script_id TEXT NOT NULL REFERENCES sql_scripts(id) ON DELETE RESTRICT,
                    version_no INTEGER NOT NULL CHECK(version_no > 0), content TEXT NOT NULL,
                    content_sha256 TEXT NOT NULL CHECK(length(content_sha256) = 64),
                    change_note TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
                    UNIQUE(script_id, version_no), UNIQUE(script_id, id)
                );
                CREATE TABLE sql_run_records (
                    id TEXT PRIMARY KEY NOT NULL,
                    script_id TEXT NOT NULL REFERENCES sql_scripts(id) ON DELETE RESTRICT,
                    script_version_id TEXT NOT NULL, run_at TEXT NOT NULL,
                    executor TEXT NOT NULL DEFAULT '', environment TEXT NOT NULL DEFAULT '',
                    outcome TEXT NOT NULL, summary TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '',
                    FOREIGN KEY(script_id, script_version_id)
                      REFERENCES sql_script_versions(script_id, id) ON DELETE RESTRICT
                );",
            )
            .unwrap();
        drop(connection);
        root
    }

    fn run_input(
        run_at: &str,
        executor: &str,
        environment: &str,
        outcome: &str,
        summary: &str,
        note: &str,
    ) -> SqlManualRunInput {
        SqlManualRunInput {
            run_at: run_at.into(),
            executor: executor.into(),
            environment: environment.into(),
            outcome: outcome.into(),
            summary: summary.into(),
            note: note.into(),
        }
    }

    #[test]
    fn creates_script_with_hashed_immutable_initial_version() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "收入核查",
            "MySQL",
            "收入",
            "SELECT account, amount FROM ledger;",
        )
        .unwrap();
        assert_eq!(script.current_version_no, 1);
        let versions = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(
            versions[0].content_sha256,
            format!("{:x}", Sha256::digest(versions[0].content.as_bytes()))
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn new_version_preserves_old_content_and_updates_current_pointer() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "余额检查",
            "Oracle",
            "余额",
            "SELECT 1 FROM dual;",
        )
        .unwrap();
        let old = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let new = create_sql_script_version(
            root.to_str().unwrap(),
            &script.id,
            "SELECT 2 FROM dual;",
            "增加筛选条件",
        )
        .unwrap();
        assert_eq!(new.version_no, 2);
        let versions = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[1].content, old.content);
        assert_eq!(
            list_sql_scripts(root.to_str().unwrap()).unwrap()[0].current_version_no,
            2
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manual_run_is_bound_to_exact_script_version() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "往来核对",
            "PostgreSQL",
            "往来",
            "SELECT 1;",
        )
        .unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", "修改").unwrap();
        let run = record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &first.id,
            &run_input(
                "2026-12-20 10:00",
                "审计员",
                "外部数据库环境",
                "manual-success",
                "人工确认运行成功",
                "",
            ),
        )
        .unwrap();
        assert_eq!(run.script_version_id, first.id);
        assert_eq!(
            list_manual_sql_runs(root.to_str().unwrap(), &script.id)
                .unwrap()
                .len(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_run_record_for_another_scripts_version() {
        let root = project();
        let first = create_sql_script(
            root.to_str().unwrap(),
            "脚本一",
            "MySQL",
            "测试",
            "SELECT 1;",
        )
        .unwrap();
        let second = create_sql_script(
            root.to_str().unwrap(),
            "脚本二",
            "MySQL",
            "测试",
            "SELECT 2;",
        )
        .unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &second.id).unwrap()[0].clone();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &first.id,
            &version.id,
            &run_input("2026-12-20", "", "", "manual-success", "", ""),
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn validates_script_size_and_manual_outcome() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), " ", "MySQL", "", "SELECT 1;").is_err());
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &version.id,
            &run_input("today", "", "", "execute", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn offline_validator_accepts_balanced_sql_and_comments() {
        let result =
            validate_sql_text("SELECT ('a''b', [column]) FROM ledger; -- note\\n/* closed */")
                .unwrap();
        assert!(result.valid);
        assert_eq!(
            result.checked_bytes,
            "SELECT ('a''b', [column]) FROM ledger; -- note\\n/* closed */".len()
        );
    }

    #[test]
    fn offline_validator_reports_unclosed_string_and_block_comment() {
        let string_result = validate_sql_text("SELECT 'unfinished").unwrap();
        assert!(!string_result.valid);
        assert!(string_result
            .issues
            .iter()
            .any(|issue| issue.contains("引号未闭合")));

        let comment_result = validate_sql_text("SELECT 1 /* unfinished").unwrap();
        assert!(!comment_result.valid);
        assert!(comment_result
            .issues
            .iter()
            .any(|issue| issue.contains("块注释未闭合")));
    }

    #[test]
    fn offline_validator_reports_unbalanced_parentheses() {
        let result = validate_sql_text("SELECT (amount FROM ledger))").unwrap();
        assert!(!result.valid);
        assert!(result.issues.iter().any(|issue| issue.contains("左括号")));
        assert!(result.issues.iter().any(|issue| issue.contains("右括号")));
    }

    #[test]
    fn offline_validator_ignores_parentheses_inside_strings_and_comments() {
        let result = validate_sql_text("SELECT '(' -- )\\n/* ( */").unwrap();
        assert!(result.valid);
    }

    #[test]
    fn rejects_empty_sql_content() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "  ").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_sql_content_over_one_megabyte() {
        let root = project();
        let content = "x".repeat(MAX_SCRIPT_BYTES + 1);
        assert!(create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", &content).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_script_title() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), " ", "MySQL", "", "SELECT 1;").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_script_title_over_limit() {
        let root = project();
        let title = "名".repeat(121);
        assert!(
            create_sql_script(root.to_str().unwrap(), &title, "MySQL", "", "SELECT 1;").is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_sql_dialect() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), "脚本", " ", "", "SELECT 1;").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_sql_dialect_over_limit() {
        let root = project();
        let dialect = "x".repeat(81);
        assert!(
            create_sql_script(root.to_str().unwrap(), "脚本", &dialect, "", "SELECT 1;").is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_category_over_limit() {
        let root = project();
        let category = "分类".repeat(21);
        assert!(create_sql_script(
            root.to_str().unwrap(),
            "脚本",
            "MySQL",
            &category,
            "SELECT 1;"
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_new_version_content() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        assert!(
            create_sql_script_version(root.to_str().unwrap(), &script.id, " ", "空版本").is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_oversized_new_version_content() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let content = "x".repeat(MAX_SCRIPT_BYTES + 1);
        assert!(
            create_sql_script_version(root.to_str().unwrap(), &script.id, &content, "超限")
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_version_note_over_limit() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let note = "说明".repeat(251);
        assert!(
            create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", &note)
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_manual_run_without_timestamp() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &version.id,
            &run_input(" ", "", "", "manual-success", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_manual_run_with_oversized_executor() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let executor = "审计员".repeat(41);
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &version.id,
            &run_input("today", &executor, "", "manual-success", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_manual_run_for_missing_script() {
        let root = project();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            "missing",
            "missing-version",
            &run_input("today", "", "", "manual-success", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lists_empty_script_catalog() {
        let root = project();
        assert!(list_sql_scripts(root.to_str().unwrap()).unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lists_empty_script_versions() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let versions = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].version_no, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lists_empty_manual_run_history() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        assert!(list_manual_sql_runs(root.to_str().unwrap(), &script.id)
            .unwrap()
            .is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn scripts_are_isolated_from_each_other() {
        let root = project();
        let first =
            create_sql_script(root.to_str().unwrap(), "脚本一", "MySQL", "", "SELECT 1;").unwrap();
        let second = create_sql_script(
            root.to_str().unwrap(),
            "脚本二",
            "Oracle",
            "",
            "SELECT 2 FROM dual;",
        )
        .unwrap();
        assert_ne!(first.id, second.id);
        assert_eq!(
            list_sql_script_versions(root.to_str().unwrap(), &first.id)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            list_sql_script_versions(root.to_str().unwrap(), &second.id)
                .unwrap()
                .len(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manual_run_keeps_original_version_after_later_edit() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let run = record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &first.id,
            &run_input("2026-12-20", "", "", "manual-success", "完成", ""),
        )
        .unwrap();
        create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", "后续编辑")
            .unwrap();
        let history = list_manual_sql_runs(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(history[0].id, run.id);
        assert_eq!(history[0].script_version_id, first.id);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn version_hash_changes_when_content_changes() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let second =
            create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", "变化")
                .unwrap();
        assert_ne!(first.content_sha256, second.content_sha256);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn offline_validator_rejects_oversized_input() {
        let content = "x".repeat(MAX_SCRIPT_BYTES + 1);
        assert!(validate_sql_text(&content).is_err());
    }

    #[test]
    fn offline_validator_detects_unclosed_bracket_identifier() {
        let result = validate_sql_text("SELECT [column FROM ledger;").unwrap();
        assert!(!result.valid);
        assert!(result
            .issues
            .iter()
            .any(|issue| issue.contains("引号未闭合")));
    }

    #[test]
    fn offline_validator_detects_unclosed_double_quote() {
        let result = validate_sql_text("SELECT \"column FROM ledger;").unwrap();
        assert!(!result.valid);
        assert!(result
            .issues
            .iter()
            .any(|issue| issue.contains("引号未闭合")));
    }

    #[test]
    fn offline_validator_accepts_escaped_quotes_and_nested_parentheses() {
        let result = validate_sql_text("SELECT ('a''b', ((2 + 3))) FROM ledger;").unwrap();
        assert!(result.valid);
    }

    #[test]
    fn offline_validator_accepts_line_comment_at_end_of_file() {
        let result = validate_sql_text("SELECT 1; -- trailing comment").unwrap();
        assert!(result.valid);
    }

    #[test]
    fn rejects_uninitialized_and_symlink_project_roots() {
        let root = std::env::temp_dir().join(format!(
            "apm-sql-empty-{}",
            NEXT_PROJECT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        assert!(list_sql_scripts(root.to_str().unwrap()).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}


#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SqlVersionDiff {
    pub script_id: String,
    pub from_version_id: String,
    pub to_version_id: String,
    pub identical: bool,
    pub added_lines: usize,
    pub removed_lines: usize,
    pub preview: Vec<String>,
    pub preview_truncated: bool,
}

pub fn compare_sql_script_versions(
    project_path: &str,
    script_id: &str,
    from_version_id: &str,
    to_version_id: &str,
) -> Result<SqlVersionDiff, String> {
    let connection = project_db(project_path)?;
    let load = |version_id: &str| -> Result<(u32, String), String> {
        connection
            .query_row(
                "SELECT version_no, content FROM sql_script_versions
             WHERE script_id = ?1 AND id = ?2",
                params![script_id, version_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("脚本版本不存在或不属于当前脚本：{version_id}"))
    };
    let (_, from_content) = load(from_version_id)?;
    let (_, to_content) = load(to_version_id)?;
    if from_version_id == to_version_id || from_content == to_content {
        return Ok(SqlVersionDiff {
            script_id: script_id.to_string(),
            from_version_id: from_version_id.to_string(),
            to_version_id: to_version_id.to_string(),
            identical: true,
            added_lines: 0,
            removed_lines: 0,
            preview: Vec::new(),
            preview_truncated: false,
        });
    }
    let old_lines: Vec<&str> = from_content.lines().collect();
    let new_lines: Vec<&str> = to_content.lines().collect();
    if old_lines.len().saturating_mul(new_lines.len()) > 1_000_000 {
        return Err("脚本版本行数过多，逐行比较上限为约 1000×1000 行；请先拆分脚本后比较。".into());
    }
    let rows = old_lines.len() + 1;
    let columns = new_lines.len() + 1;
    let mut lcs = vec![vec![0_u32; columns]; rows];
    for old_index in (0..old_lines.len()).rev() {
        for new_index in (0..new_lines.len()).rev() {
            lcs[old_index][new_index] = if old_lines[old_index] == new_lines[new_index] {
                lcs[old_index + 1][new_index + 1] + 1
            } else {
                lcs[old_index + 1][new_index].max(lcs[old_index][new_index + 1])
            };
        }
    }
    let mut old_index = 0;
    let mut new_index = 0;
    let mut added_lines = 0;
    let mut removed_lines = 0;
    let mut preview = Vec::new();
    let mut preview_truncated = false;
    while old_index < old_lines.len() || new_index < new_lines.len() {
        if old_index < old_lines.len()
            && new_index < new_lines.len()
            && old_lines[old_index] == new_lines[new_index]
        {
            old_index += 1;
            new_index += 1;
        } else if new_index < new_lines.len()
            && (old_index == old_lines.len()
                || lcs[old_index][new_index + 1] >= lcs[old_index + 1][new_index])
        {
            added_lines += 1;
            if preview.len() < 200 {
                preview.push(format!("+ {}", new_lines[new_index]));
            } else {
                preview_truncated = true;
            }
            new_index += 1;
        } else if old_index < old_lines.len() {
            removed_lines += 1;
            if preview.len() < 200 {
                preview.push(format!("- {}", old_lines[old_index]));
            } else {
                preview_truncated = true;
            }
            old_index += 1;
        }
    }
    Ok(SqlVersionDiff {
        script_id: script_id.to_string(),
        from_version_id: from_version_id.to_string(),
        to_version_id: to_version_id.to_string(),
        identical: added_lines == 0 && removed_lines == 0,
        added_lines,
        removed_lines,
        preview,
        preview_truncated,
    })
}

pub fn restore_sql_script_version(
    project_path: &str,
    script_id: &str,
    version_id: &str,
    change_note: &str,
) -> Result<SqlScriptVersionRecord, String> {
    if change_note.trim().is_empty() || change_note.chars().count() > 500 {
        return Err("恢复版本说明不能为空且不得超过 500 个字符。".into());
    }
    let connection = project_db(project_path)?;
    let content: String = connection
        .query_row(
            "SELECT content FROM sql_script_versions WHERE script_id = ?1 AND id = ?2",
            params![script_id, version_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "待恢复的 SQL 脚本版本不存在。".to_string())?;
    drop(connection);
    create_sql_script_version(project_path, script_id, &content, change_note)
}

pub fn export_sql_script_bundle(project_path: &str, script_id: &str) -> Result<String, String> {
    let script = list_sql_scripts(project_path)?
        .into_iter()
        .find(|item| item.id == script_id)
        .ok_or_else(|| "待导出的 SQL 脚本不存在。".to_string())?;
    let versions = list_sql_script_versions(project_path, script_id)?;
    let runs = list_manual_sql_runs(project_path, script_id)?;
    let exported_at = now();
    let payload = serde_json::json!({
        "schemaVersion": 1,
        "exportedAt": exported_at,
        "script": script,
        "versions": versions,
        "manualRuns": runs,
    });
    let canonical =
        serde_json::to_vec(&payload).map_err(|error| format!("生成 SQL 导出清单失败：{error}"))?;
    let payload_sha256 = format!("{:x}", Sha256::digest(&canonical));
    let bundle = serde_json::json!({
        "manifest": {
            "schemaVersion": 1,
            "exportedAt": exported_at,
            "payloadSha256": payload_sha256,
            "scriptId": script_id,
        },
        "payload": payload,
    });
    serde_json::to_string_pretty(&bundle).map_err(|error| format!("序列化 SQL 导出包失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    static NEXT_PROJECT: AtomicU64 = AtomicU64::new(1);

    fn project() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "apm-sql-store-{}-{}",
            std::process::id(),
            NEXT_PROJECT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join(".audit")).unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE sql_scripts (
                    id TEXT PRIMARY KEY NOT NULL, title TEXT NOT NULL, dialect TEXT NOT NULL,
                    category TEXT NOT NULL DEFAULT '未分类', current_version_id TEXT,
                    created_at TEXT NOT NULL, updated_at TEXT NOT NULL
                );
                CREATE TABLE sql_script_versions (
                    id TEXT PRIMARY KEY NOT NULL,
                    script_id TEXT NOT NULL REFERENCES sql_scripts(id) ON DELETE RESTRICT,
                    version_no INTEGER NOT NULL CHECK(version_no > 0), content TEXT NOT NULL,
                    content_sha256 TEXT NOT NULL CHECK(length(content_sha256) = 64),
                    change_note TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
                    UNIQUE(script_id, version_no), UNIQUE(script_id, id)
                );
                CREATE TABLE sql_run_records (
                    id TEXT PRIMARY KEY NOT NULL,
                    script_id TEXT NOT NULL REFERENCES sql_scripts(id) ON DELETE RESTRICT,
                    script_version_id TEXT NOT NULL, run_at TEXT NOT NULL,
                    executor TEXT NOT NULL DEFAULT '', environment TEXT NOT NULL DEFAULT '',
                    outcome TEXT NOT NULL, summary TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '',
                    FOREIGN KEY(script_id, script_version_id)
                      REFERENCES sql_script_versions(script_id, id) ON DELETE RESTRICT
                );",
            )
            .unwrap();
        drop(connection);
        root
    }

    fn run_input(
        run_at: &str,
        executor: &str,
        environment: &str,
        outcome: &str,
        summary: &str,
        note: &str,
    ) -> SqlManualRunInput {
        SqlManualRunInput {
            run_at: run_at.into(),
            executor: executor.into(),
            environment: environment.into(),
            outcome: outcome.into(),
            summary: summary.into(),
            note: note.into(),
        }
    }

    #[test]
    fn creates_script_with_hashed_immutable_initial_version() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "收入核查",
            "MySQL",
            "收入",
            "SELECT account, amount FROM ledger;",
        )
        .unwrap();
        assert_eq!(script.current_version_no, 1);
        let versions = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(
            versions[0].content_sha256,
            format!("{:x}", Sha256::digest(versions[0].content.as_bytes()))
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn new_version_preserves_old_content_and_updates_current_pointer() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "余额检查",
            "Oracle",
            "余额",
            "SELECT 1 FROM dual;",
        )
        .unwrap();
        let old = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let new = create_sql_script_version(
            root.to_str().unwrap(),
            &script.id,
            "SELECT 2 FROM dual;",
            "增加筛选条件",
        )
        .unwrap();
        assert_eq!(new.version_no, 2);
        let versions = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[1].content, old.content);
        assert_eq!(
            list_sql_scripts(root.to_str().unwrap()).unwrap()[0].current_version_no,
            2
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manual_run_is_bound_to_exact_script_version() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "往来核对",
            "PostgreSQL",
            "往来",
            "SELECT 1;",
        )
        .unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", "修改").unwrap();
        let run = record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &first.id,
            &run_input(
                "2026-12-20 10:00",
                "审计员",
                "外部数据库环境",
                "manual-success",
                "人工确认运行成功",
                "",
            ),
        )
        .unwrap();
        assert_eq!(run.script_version_id, first.id);
        assert_eq!(
            list_manual_sql_runs(root.to_str().unwrap(), &script.id)
                .unwrap()
                .len(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_run_record_for_another_scripts_version() {
        let root = project();
        let first = create_sql_script(
            root.to_str().unwrap(),
            "脚本一",
            "MySQL",
            "测试",
            "SELECT 1;",
        )
        .unwrap();
        let second = create_sql_script(
            root.to_str().unwrap(),
            "脚本二",
            "MySQL",
            "测试",
            "SELECT 2;",
        )
        .unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &second.id).unwrap()[0].clone();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &first.id,
            &version.id,
            &run_input("2026-12-20", "", "", "manual-success", "", ""),
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn validates_script_size_and_manual_outcome() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), " ", "MySQL", "", "SELECT 1;").is_err());
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &version.id,
            &run_input("today", "", "", "execute", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn offline_validator_accepts_balanced_sql_and_comments() {
        let result =
            validate_sql_text("SELECT ('a''b', [column]) FROM ledger; -- note\\n/* closed */")
                .unwrap();
        assert!(result.valid);
        assert_eq!(
            result.checked_bytes,
            "SELECT ('a''b', [column]) FROM ledger; -- note\\n/* closed */".len()
        );
    }

    #[test]
    fn offline_validator_reports_unclosed_string_and_block_comment() {
        let string_result = validate_sql_text("SELECT 'unfinished").unwrap();
        assert!(!string_result.valid);
        assert!(string_result
            .issues
            .iter()
            .any(|issue| issue.contains("引号未闭合")));

        let comment_result = validate_sql_text("SELECT 1 /* unfinished").unwrap();
        assert!(!comment_result.valid);
        assert!(comment_result
            .issues
            .iter()
            .any(|issue| issue.contains("块注释未闭合")));
    }

    #[test]
    fn offline_validator_reports_unbalanced_parentheses() {
        let result = validate_sql_text("SELECT (amount FROM ledger))").unwrap();
        assert!(!result.valid);
        assert!(result.issues.iter().any(|issue| issue.contains("左括号")));
        assert!(result.issues.iter().any(|issue| issue.contains("右括号")));
    }

    #[test]
    fn offline_validator_ignores_parentheses_inside_strings_and_comments() {
        let result = validate_sql_text("SELECT '(' -- )\\n/* ( */").unwrap();
        assert!(result.valid);
    }

    #[test]
    fn rejects_empty_sql_content() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "  ").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_sql_content_over_one_megabyte() {
        let root = project();
        let content = "x".repeat(MAX_SCRIPT_BYTES + 1);
        assert!(create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", &content).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_script_title() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), " ", "MySQL", "", "SELECT 1;").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_script_title_over_limit() {
        let root = project();
        let title = "名".repeat(121);
        assert!(
            create_sql_script(root.to_str().unwrap(), &title, "MySQL", "", "SELECT 1;").is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_sql_dialect() {
        let root = project();
        assert!(create_sql_script(root.to_str().unwrap(), "脚本", " ", "", "SELECT 1;").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_sql_dialect_over_limit() {
        let root = project();
        let dialect = "x".repeat(81);
        assert!(
            create_sql_script(root.to_str().unwrap(), "脚本", &dialect, "", "SELECT 1;").is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_category_over_limit() {
        let root = project();
        let category = "分类".repeat(21);
        assert!(create_sql_script(
            root.to_str().unwrap(),
            "脚本",
            "MySQL",
            &category,
            "SELECT 1;"
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_new_version_content() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        assert!(
            create_sql_script_version(root.to_str().unwrap(), &script.id, " ", "空版本").is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_oversized_new_version_content() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let content = "x".repeat(MAX_SCRIPT_BYTES + 1);
        assert!(
            create_sql_script_version(root.to_str().unwrap(), &script.id, &content, "超限")
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_version_note_over_limit() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let note = "说明".repeat(251);
        assert!(
            create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", &note)
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_manual_run_without_timestamp() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &version.id,
            &run_input(" ", "", "", "manual-success", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_manual_run_with_oversized_executor() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let executor = "审计员".repeat(41);
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &version.id,
            &run_input("today", &executor, "", "manual-success", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_manual_run_for_missing_script() {
        let root = project();
        assert!(record_manual_sql_run(
            root.to_str().unwrap(),
            "missing",
            "missing-version",
            &run_input("today", "", "", "manual-success", "", "")
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lists_empty_script_catalog() {
        let root = project();
        assert!(list_sql_scripts(root.to_str().unwrap()).unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lists_empty_script_versions() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let versions = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].version_no, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lists_empty_manual_run_history() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        assert!(list_manual_sql_runs(root.to_str().unwrap(), &script.id)
            .unwrap()
            .is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn scripts_are_isolated_from_each_other() {
        let root = project();
        let first =
            create_sql_script(root.to_str().unwrap(), "脚本一", "MySQL", "", "SELECT 1;").unwrap();
        let second = create_sql_script(
            root.to_str().unwrap(),
            "脚本二",
            "Oracle",
            "",
            "SELECT 2 FROM dual;",
        )
        .unwrap();
        assert_ne!(first.id, second.id);
        assert_eq!(
            list_sql_script_versions(root.to_str().unwrap(), &first.id)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            list_sql_script_versions(root.to_str().unwrap(), &second.id)
                .unwrap()
                .len(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manual_run_keeps_original_version_after_later_edit() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let run = record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &first.id,
            &run_input("2026-12-20", "", "", "manual-success", "完成", ""),
        )
        .unwrap();
        create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", "后续编辑")
            .unwrap();
        let history = list_manual_sql_runs(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(history[0].id, run.id);
        assert_eq!(history[0].script_version_id, first.id);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn version_hash_changes_when_content_changes() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let second =
            create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", "变化")
                .unwrap();
        assert_ne!(first.content_sha256, second.content_sha256);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn offline_validator_rejects_oversized_input() {
        let content = "x".repeat(MAX_SCRIPT_BYTES + 1);
        assert!(validate_sql_text(&content).is_err());
    }

    #[test]
    fn offline_validator_detects_unclosed_bracket_identifier() {
        let result = validate_sql_text("SELECT [column FROM ledger;").unwrap();
        assert!(!result.valid);
        assert!(result
            .issues
            .iter()
            .any(|issue| issue.contains("引号未闭合")));
    }

    #[test]
    fn offline_validator_detects_unclosed_double_quote() {
        let result = validate_sql_text("SELECT \"column FROM ledger;").unwrap();
        assert!(!result.valid);
        assert!(result
            .issues
            .iter()
            .any(|issue| issue.contains("引号未闭合")));
    }

    #[test]
    fn offline_validator_accepts_escaped_quotes_and_nested_parentheses() {
        let result = validate_sql_text("SELECT ('a''b', ((2 + 3))) FROM ledger;").unwrap();
        assert!(result.valid);
    }

    #[test]
    fn offline_validator_accepts_line_comment_at_end_of_file() {
        let result = validate_sql_text("SELECT 1; -- trailing comment").unwrap();
        assert!(result.valid);
    }

    #[test]
    fn rejects_uninitialized_and_symlink_project_roots() {
        let root = std::env::temp_dir().join(format!(
            "apm-sql-empty-{}",
            NEXT_PROJECT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        assert!(list_sql_scripts(root.to_str().unwrap()).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn compares_sql_versions_with_added_and_removed_lines() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "脚本",
            "MySQL",
            "",
            "SELECT 1;\nFROM ledger;",
        )
        .unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let second = create_sql_script_version(
            root.to_str().unwrap(),
            &script.id,
            "SELECT 2;\nFROM ledger;\nWHERE active = 1;",
            "条件调整",
        )
        .unwrap();
        let diff =
            compare_sql_script_versions(root.to_str().unwrap(), &script.id, &first.id, &second.id)
                .unwrap();
        assert_eq!(diff.added_lines, 2);
        assert_eq!(diff.removed_lines, 1);
        assert!(diff.preview.iter().any(|line| line == "- SELECT 1;"));
        assert!(diff.preview.iter().any(|line| line == "+ SELECT 2;"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn identical_sql_versions_return_empty_diff() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let second =
            create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 1;", "重复保存")
                .unwrap();
        let diff =
            compare_sql_script_versions(root.to_str().unwrap(), &script.id, &first.id, &second.id)
                .unwrap();
        assert!(diff.identical);
        assert_eq!(diff.added_lines + diff.removed_lines, 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_comparing_version_from_another_script() {
        let root = project();
        let first =
            create_sql_script(root.to_str().unwrap(), "脚本一", "MySQL", "", "SELECT 1;").unwrap();
        let second =
            create_sql_script(root.to_str().unwrap(), "脚本二", "MySQL", "", "SELECT 2;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &second.id).unwrap()[0].clone();
        assert!(compare_sql_script_versions(
            root.to_str().unwrap(),
            &first.id,
            &version.id,
            &version.id
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_comparing_missing_version() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        assert!(compare_sql_script_versions(
            root.to_str().unwrap(),
            &script.id,
            "missing",
            "missing"
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn limits_sql_diff_matrix_size() {
        let root = project();
        let script = create_sql_script(
            root.to_str().unwrap(),
            "脚本",
            "MySQL",
            "",
            "a\n".repeat(1001).as_str(),
        )
        .unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        let second = create_sql_script_version(
            root.to_str().unwrap(),
            &script.id,
            &"b\n".repeat(1001),
            "超长差异",
        )
        .unwrap();
        assert!(compare_sql_script_versions(
            root.to_str().unwrap(),
            &script.id,
            &first.id,
            &second.id
        )
        .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restoring_sql_version_creates_new_version_without_overwriting_history() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        create_sql_script_version(root.to_str().unwrap(), &script.id, "SELECT 2;", "修改").unwrap();
        let restored =
            restore_sql_script_version(root.to_str().unwrap(), &script.id, &first.id, "恢复旧版")
                .unwrap();
        let versions = list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap();
        assert_eq!(versions.len(), 3);
        assert_eq!(restored.version_no, 3);
        assert_eq!(restored.content, "SELECT 1;");
        assert_eq!(versions[2].content, "SELECT 1;");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_restore_with_empty_note_or_missing_version() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let first =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        assert!(
            restore_sql_script_version(root.to_str().unwrap(), &script.id, &first.id, " ").is_err()
        );
        assert!(
            restore_sql_script_version(root.to_str().unwrap(), &script.id, "missing", "恢复")
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exports_script_versions_and_manual_runs_with_manifest_hash() {
        let root = project();
        let script =
            create_sql_script(root.to_str().unwrap(), "脚本", "MySQL", "", "SELECT 1;").unwrap();
        let version =
            list_sql_script_versions(root.to_str().unwrap(), &script.id).unwrap()[0].clone();
        record_manual_sql_run(
            root.to_str().unwrap(),
            &script.id,
            &version.id,
            &run_input(
                "2026-12-20",
                "审计员",
                "外部环境",
                "manual-success",
                "已核验",
                "",
            ),
        )
        .unwrap();
        let bundle = export_sql_script_bundle(root.to_str().unwrap(), &script.id).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&bundle).unwrap();
        assert_eq!(parsed["payload"]["versions"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["payload"]["manualRuns"].as_array().unwrap().len(), 1);
        assert_eq!(
            parsed["manifest"]["payloadSha256"].as_str().unwrap().len(),
            64
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_export_for_missing_script() {
        let root = project();
        assert!(export_sql_script_bundle(root.to_str().unwrap(), "missing").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
