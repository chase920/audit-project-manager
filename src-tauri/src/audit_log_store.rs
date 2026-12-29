use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_LOG_BYTES: usize = 256 * 1024;
const MAX_TAGS: usize = 20;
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
        "log-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn project_db(project_path: &str) -> Result<Connection, String> {
    // open_project validates the project root and applies all pending schema migrations.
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogInput {
    pub log_date: String,
    pub title: String,
    pub category: String,
    pub tags: Vec<String>,
    pub body_markdown: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogRecord {
    pub id: String,
    pub log_date: String,
    pub title: String,
    pub category: String,
    pub tags: Vec<String>,
    pub body_markdown: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LogLinkRecord {
    pub source_type: String,
    pub source_id: String,
    pub target_type: String,
    pub target_id: String,
    pub relation_type: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ParsedLink {
    target_type: String,
    target_id: String,
}

fn parse_links(markdown: &str) -> Result<Vec<ParsedLink>, String> {
    let mut links = Vec::new();
    let mut seen = HashSet::new();
    let mut cursor = 0;
    while let Some(start) = markdown[cursor..].find("[[") {
        let content_start = cursor + start + 2;
        let Some(end) = markdown[content_start..].find("]]") else {
            return Err("发现未闭合的内部链接标记，应使用 [[类型:标识|显示文字]]。".into());
        };
        let raw = &markdown[content_start..content_start + end];
        let target = raw.split('|').next().unwrap_or("").trim();
        let (target_type, target_id) = target
            .split_once(':')
            .ok_or("内部链接格式无效，应使用 [[asset:标识]]、[[sql:标识]] 或 [[log:标识]]。")?;
        let target_type = target_type.trim();
        let target_id = target_id.trim();
        if !matches!(target_type, "asset" | "sql" | "log")
            || target_id.is_empty()
            || target_id.len() > 128
            || !target_id.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
            })
        {
            return Err(format!("不支持的内部链接目标：{target}"));
        }
        let link = ParsedLink {
            target_type: target_type.to_string(),
            target_id: target_id.to_string(),
        };
        if seen.insert(link.clone()) {
            links.push(link);
        }
        cursor = content_start + end + 2;
    }
    Ok(links)
}

fn validate_input(input: &AuditLogInput) -> Result<Vec<String>, String> {
    if input.log_date.trim().is_empty() || input.log_date.chars().count() > 40 {
        return Err("日志日期不能为空且不得超过 40 个字符。".into());
    }
    if input.title.trim().is_empty() || input.title.chars().count() > 120 {
        return Err("日志标题不能为空且不得超过 120 个字符。".into());
    }
    if input.category.trim().is_empty() || input.category.chars().count() > 40 {
        return Err("日志分类不能为空且不得超过 40 个字符。".into());
    }
    if input.body_markdown.len() > MAX_LOG_BYTES {
        return Err("日志正文不得超过 256 KiB。".into());
    }
    if input.tags.len() > MAX_TAGS {
        return Err("单篇日志最多设置 20 个标签。".into());
    }
    let mut tags = Vec::new();
    for tag in &input.tags {
        let value = tag.trim();
        if value.is_empty() || value.chars().count() > 32 {
            return Err("日志标签不能为空且不得超过 32 个字符。".into());
        }
        if !tags.iter().any(|existing| existing == value) {
            tags.push(value.to_string());
        }
    }
    Ok(tags)
}

fn target_exists(
    connection: &Connection,
    target_type: &str,
    target_id: &str,
) -> Result<bool, String> {
    let table = match target_type {
        "asset" => "assets",
        "sql" => "sql_scripts",
        "log" => "audit_logs",
        _ => return Err("内部链接目标类型无效。".into()),
    };
    connection
        .query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = ?1)"),
            [target_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("校验内部链接目标失败：{error}"))
}

fn read_log(connection: &Connection, log_id: &str) -> Result<AuditLogRecord, String> {
    connection
        .query_row(
            "SELECT id, log_date, title, category, tags_json, body_markdown, created_at, updated_at
         FROM audit_logs WHERE id = ?1",
            [log_id],
            |row| {
                let tags_json: String = row.get(4)?;
                let tags = serde_json::from_str(&tags_json).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        4,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?;
                Ok(AuditLogRecord {
                    id: row.get(0)?,
                    log_date: row.get(1)?,
                    title: row.get(2)?,
                    category: row.get(3)?,
                    tags,
                    body_markdown: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            },
        )
        .map_err(|error| format!("读取检查日志失败：{error}"))
}

pub fn create_audit_log(
    project_path: &str,
    input: &AuditLogInput,
) -> Result<AuditLogRecord, String> {
    save_audit_log(project_path, None, input)
}

pub fn update_audit_log(
    project_path: &str,
    log_id: &str,
    input: &AuditLogInput,
) -> Result<AuditLogRecord, String> {
    save_audit_log(project_path, Some(log_id), input)
}

fn save_audit_log(
    project_path: &str,
    existing_id: Option<&str>,
    input: &AuditLogInput,
) -> Result<AuditLogRecord, String> {
    let tags = validate_input(input)?;
    let links = parse_links(&input.body_markdown)?;
    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动日志保存事务失败：{error}"))?;
    let log_id = existing_id.map(str::to_string).unwrap_or_else(id);
    let timestamp = now();
    if let Some(existing_id) = existing_id {
        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM audit_logs WHERE id = ?1)",
                [existing_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if !exists {
            return Err("待编辑的检查日志不存在。".into());
        }
    }
    for link in &links {
        if link.target_type == "log" && link.target_id == log_id {
            return Err("检查日志不能链接到自身。".into());
        }
        if !target_exists(&transaction, &link.target_type, &link.target_id)? {
            return Err(format!(
                "内部链接目标不存在：{}:{}",
                link.target_type, link.target_id
            ));
        }
    }
    let tags_json = serde_json::to_string(&tags).map_err(|error| error.to_string())?;
    if existing_id.is_some() {
        transaction
            .execute(
                "UPDATE audit_logs SET log_date = ?2, title = ?3, category = ?4, tags_json = ?5,
             body_markdown = ?6, updated_at = ?7 WHERE id = ?1",
                params![
                    log_id,
                    input.log_date.trim(),
                    input.title.trim(),
                    input.category.trim(),
                    tags_json,
                    input.body_markdown,
                    timestamp
                ],
            )
            .map_err(|error| format!("更新检查日志失败：{error}"))?;
    } else {
        transaction.execute(
            "INSERT INTO audit_logs (id, log_date, title, category, tags_json, body_markdown, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![log_id, input.log_date.trim(), input.title.trim(), input.category.trim(), tags_json, input.body_markdown, timestamp],
        ).map_err(|error| format!("创建检查日志失败：{error}"))?;
    }
    transaction
        .execute(
            "DELETE FROM evidence_links WHERE source_type = 'log' AND source_id = ?1",
            [&log_id],
        )
        .map_err(|error| format!("更新日志链接失败：{error}"))?;
    let link_count = links.len();
    for link in links {
        transaction.execute(
            "INSERT INTO evidence_links (id, source_type, source_id, target_type, target_id, relation_type, created_at)
             VALUES (?1, 'log', ?2, ?3, ?4, 'references', ?5)",
            params![format!("link-{}-{}", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed)), log_id, link.target_type, link.target_id, timestamp],
        ).map_err(|error| format!("保存日志链接失败：{error}"))?;
    }
    crate::knowledge_store::append_change(
        &transaction,
        "链接增删",
        "log",
        &log_id,
        &format!(
            "检查日志「{}」保存，维护 {} 条引用链接",
            input.title.trim(),
            link_count
        ),
        "",
        "",
    )?;
    transaction
        .commit()
        .map_err(|error| format!("提交检查日志失败：{error}"))?;
    let connection = project_db(project_path)?;
    read_log(&connection, &log_id)
}

pub fn get_audit_log(project_path: &str, log_id: &str) -> Result<AuditLogRecord, String> {
    let connection = project_db(project_path)?;
    read_log(&connection, log_id)
}

pub fn list_audit_logs(
    project_path: &str,
    query: &str,
    category: &str,
) -> Result<Vec<AuditLogRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection.prepare(
        "SELECT id FROM audit_logs
         WHERE (?1 = '' OR title LIKE '%' || ?1 || '%' OR body_markdown LIKE '%' || ?1 || '%' OR tags_json LIKE '%' || ?1 || '%')
           AND (?2 = '' OR category = ?2)
         ORDER BY log_date DESC, updated_at DESC"
    ).map_err(|error| format!("准备日志列表查询失败：{error}"))?;
    let ids = statement
        .query_map(params![query.trim(), category.trim()], |row| {
            row.get::<_, String>(0)
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    ids.iter()
        .map(|log_id| read_log(&connection, log_id))
        .collect()
}

pub fn list_log_links(project_path: &str, log_id: &str) -> Result<Vec<LogLinkRecord>, String> {
    let connection = project_db(project_path)?;
    let mut statement = connection.prepare(
        "SELECT source_type, source_id, target_type, target_id, relation_type, created_at
         FROM evidence_links WHERE source_type = 'log' AND source_id = ?1 ORDER BY created_at, target_type, target_id"
    ).map_err(|error| error.to_string())?;
    let records = statement
        .query_map([log_id], |row| {
            Ok(LogLinkRecord {
                source_type: row.get(0)?,
                source_id: row.get(1)?,
                target_type: row.get(2)?,
                target_id: row.get(3)?,
                relation_type: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(records)
}

pub fn list_log_backlinks(
    project_path: &str,
    target_type: &str,
    target_id: &str,
) -> Result<Vec<LogLinkRecord>, String> {
    if !matches!(target_type, "asset" | "sql" | "log") {
        return Err("反向链接目标类型无效。".into());
    }
    let connection = project_db(project_path)?;
    let mut statement = connection
        .prepare(
            "SELECT source_type, source_id, target_type, target_id, relation_type, created_at
         FROM evidence_links WHERE source_type = 'log' AND target_type = ?1 AND target_id = ?2
         ORDER BY created_at DESC",
        )
        .map_err(|error| error.to_string())?;
    let records = statement
        .query_map(params![target_type, target_id], |row| {
            Ok(LogLinkRecord {
                source_type: row.get(0)?,
                source_id: row.get(1)?,
                target_type: row.get(2)?,
                target_id: row.get(3)?,
                relation_type: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(records)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogTemplateInput {
    pub id: Option<String>,
    pub name: String,
    pub template_content: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogTemplateRecord {
    pub id: String,
    pub name: String,
    pub version_no: u32,
    pub template_content: String,
    pub updated_at: String,
}

const DEFAULT_LOG_TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "builtin-log-daily",
        "日常检查记录",
        "## 检查目标\n\n## 检查范围\n\n## 检查过程\n\n## 检查发现\n\n## 后续安排\n",
    ),
    (
        "builtin-log-funds",
        "资金检查记录",
        "## 检查目标\n\n## 资金账户与期间\n\n## 余额核对\n\n## 大额收支及异常\n\n## 证据与结论\n\n## 后续安排\n",
    ),
    (
        "builtin-log-interview",
        "现场访谈记录",
        "## 访谈对象与岗位\n\n## 访谈时间和地点\n\n## 访谈问题\n\n## 对方陈述\n\n## 待核实事项\n\n## 后续跟进\n",
    ),
];

pub fn list_audit_log_templates(project_path: &str) -> Result<Vec<AuditLogTemplateRecord>, String> {
    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动日志模板读取事务失败：{error}"))?;
    let timestamp = now();
    for (template_id, name, content) in DEFAULT_LOG_TEMPLATES {
        transaction
            .execute(
                "INSERT OR IGNORE INTO document_templates
             (id, name, output_format, version_no, template_content, created_at, updated_at)
             VALUES (?1, ?2, 'audit-log-markdown', 1, ?3, ?4, ?4)",
                params![template_id, name, content, timestamp],
            )
            .map_err(|error| format!("初始化日志模板失败：{error}"))?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    let connection = project_db(project_path)?;
    let mut statement = connection
        .prepare(
            "SELECT id, name, version_no, template_content, updated_at
         FROM document_templates WHERE output_format = 'audit-log-markdown'
         ORDER BY id",
        )
        .map_err(|error| error.to_string())?;
    let records = statement
        .query_map([], |row| {
            Ok(AuditLogTemplateRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                version_no: row.get::<_, i64>(2)?.max(0) as u32,
                template_content: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(records)
}

pub fn save_audit_log_template(
    project_path: &str,
    input: &AuditLogTemplateInput,
) -> Result<AuditLogTemplateRecord, String> {
    if input.name.trim().is_empty()
        || input.name.chars().count() > 60
        || input.template_content.trim().is_empty()
        || input.template_content.len() > 16 * 1024
    {
        return Err("模板名称须为 1 至 60 个字符，模板正文须为 1 至 16 KiB。".into());
    }
    let mut connection = project_db(project_path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let timestamp = now();
    let template_id = if let Some(template_id) = input.id.as_deref() {
        if template_id.starts_with("builtin-")
            || template_id.trim().is_empty()
            || template_id.len() > 128
        {
            return Err("内置模板不可覆盖，模板编号无效。".into());
        }
        let version: Option<i64> = transaction.query_row(
            "SELECT version_no FROM document_templates WHERE id = ?1 AND output_format = 'audit-log-markdown'",
            [template_id],
            |row| row.get(0),
        ).optional().map_err(|error| error.to_string())?;
        let next_version = version.ok_or_else(|| "待更新的自定义模板不存在。".to_string())? + 1;
        transaction.execute(
            "UPDATE document_templates SET name = ?2, version_no = ?3, template_content = ?4, updated_at = ?5
             WHERE id = ?1 AND output_format = 'audit-log-markdown'",
            params![template_id, input.name.trim(), next_version, input.template_content, timestamp],
        ).map_err(|error| format!("更新日志模板失败：{error}"))?;
        template_id.to_string()
    } else {
        let template_id = format!(
            "log-template-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        );
        transaction.execute(
            "INSERT INTO document_templates (id, name, output_format, version_no, template_content, created_at, updated_at)
             VALUES (?1, ?2, 'audit-log-markdown', 1, ?3, ?4, ?4)",
            params![template_id, input.name.trim(), input.template_content, timestamp],
        ).map_err(|error| format!("创建日志模板失败：{error}"))?;
        template_id
    };
    transaction.commit().map_err(|error| error.to_string())?;
    list_audit_log_templates(project_path)?
        .into_iter()
        .find(|template| template.id == template_id)
        .ok_or_else(|| "保存后的日志模板未能读取。".into())
}

pub fn render_audit_log_template(
    project_path: &str,
    template_id: &str,
    log_date: &str,
) -> Result<String, String> {
    if log_date.chars().count() > 40 {
        return Err("日志日期不得超过 40 个字符。".into());
    }
    let connection = project_db(project_path)?;
    let content: String = connection
        .query_row(
            "SELECT template_content FROM document_templates
         WHERE id = ?1 AND output_format = 'audit-log-markdown'",
            [template_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "日志模板不存在。".to_string())?;
    let project_name: String = connection
        .query_row("SELECT name FROM project LIMIT 1", [], |row| row.get(0))
        .optional()
        .map_err(|error| error.to_string())?
        .unwrap_or_default();
    Ok(content
        .replace("{{date}}", log_date)
        .replace("{{project_name}}", &project_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

    fn project() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "apm-log-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        crate::project_store::initialize_project(
            path.to_str().unwrap(),
            "log-test",
            "日志测试项目",
            None,
            "标准 SQL",
            &[],
        )
        .unwrap();
        path
    }

    fn input(body: &str) -> AuditLogInput {
        AuditLogInput {
            log_date: "2026-12-20".into(),
            title: "资金检查".into(),
            category: "资金检查".into(),
            tags: vec!["银行".into(), "重点".into()],
            body_markdown: body.into(),
        }
    }

    #[test]
    fn creates_and_persists_markdown_log() {
        let path = project();
        let record = create_audit_log(path.to_str().unwrap(), &input("# 检查\n发现差异")).unwrap();
        assert_eq!(record.title, "资金检查");
        assert_eq!(record.tags.len(), 2);
        assert_eq!(
            get_audit_log(path.to_str().unwrap(), &record.id).unwrap(),
            record
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn updates_log_without_changing_its_identity() {
        let path = project();
        let created = create_audit_log(path.to_str().unwrap(), &input("初稿")).unwrap();
        let updated =
            update_audit_log(path.to_str().unwrap(), &created.id, &input("复核后内容")).unwrap();
        assert_eq!(updated.id, created.id);
        assert_ne!(updated.updated_at, "");
        assert_eq!(updated.body_markdown, "复核后内容");
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn lists_logs_by_text_and_category() {
        let path = project();
        create_audit_log(path.to_str().unwrap(), &input("现金盘点")).unwrap();
        let mut second = input("银行流水核对");
        second.category = "银行".into();
        create_audit_log(path.to_str().unwrap(), &second).unwrap();
        assert_eq!(
            list_audit_logs(path.to_str().unwrap(), "流水", "")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            list_audit_logs(path.to_str().unwrap(), "", "银行")
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_invalid_and_oversized_log_fields() {
        let path = project();
        let mut invalid = input("body");
        invalid.title = " ".into();
        assert!(create_audit_log(path.to_str().unwrap(), &invalid).is_err());
        let mut oversized = input(&"x".repeat(MAX_LOG_BYTES + 1));
        assert!(create_audit_log(path.to_str().unwrap(), &oversized).is_err());
        oversized = input("body");
        oversized.tags = (0..=MAX_TAGS).map(|n| format!("tag-{n}")).collect();
        assert!(create_audit_log(path.to_str().unwrap(), &oversized).is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_malformed_or_missing_internal_links() {
        let path = project();
        assert!(create_audit_log(path.to_str().unwrap(), &input("[[asset:bad/id]]")).is_err());
        assert!(create_audit_log(path.to_str().unwrap(), &input("[[asset:missing-id]]")).is_err());
        assert!(create_audit_log(path.to_str().unwrap(), &input("[[unsupported:id]]")).is_err());
        assert!(create_audit_log(path.to_str().unwrap(), &input("[[asset:unterminated")).is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn deduplicates_links_and_lists_backlinks() {
        let path = project();
        let connection = project_db(path.to_str().unwrap()).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-1', 'assets/a.txt', 'a.txt', 1, ?1, 'now')",
            ["a".repeat(64)],
        ).unwrap();
        drop(connection);
        let record = create_audit_log(
            path.to_str().unwrap(),
            &input("[[asset:asset-1|原始资料]] [[asset:asset-1]]"),
        )
        .unwrap();
        assert_eq!(
            list_log_links(path.to_str().unwrap(), &record.id)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            list_log_backlinks(path.to_str().unwrap(), "asset", "asset-1")
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_self_referencing_log_links() {
        let path = project();
        let record = create_audit_log(path.to_str().unwrap(), &input("普通日志")).unwrap();
        assert!(update_audit_log(
            path.to_str().unwrap(),
            &record.id,
            &input(&format!("[[log:{}]]", record.id))
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }
    #[test]
    fn parses_asset_sql_and_log_link_types() {
        let links = parse_links("[[asset:a-1]] [[sql:sql_2]] [[log:log-3]]").unwrap();
        assert_eq!(links.len(), 3);
        assert_eq!(links[0].target_type, "asset");
        assert_eq!(links[1].target_type, "sql");
        assert_eq!(links[2].target_type, "log");
    }

    #[test]
    fn parses_link_caption_without_changing_target() {
        let links = parse_links("见 [[asset:asset-9|银行对账单原件]]").unwrap();
        assert_eq!(links[0].target_id, "asset-9");
    }

    #[test]
    fn deduplicates_repeated_links_in_markdown_parser() {
        assert_eq!(
            parse_links("[[asset:a]] [[asset:a|同一资料]]")
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn rejects_empty_link_target() {
        assert!(parse_links("[[asset:]]").is_err());
    }

    #[test]
    fn rejects_missing_link_type_separator() {
        assert!(parse_links("[[asset-only]]").is_err());
    }

    #[test]
    fn rejects_link_type_case_mismatch() {
        assert!(parse_links("[[Asset:asset-1]]").is_err());
    }

    #[test]
    fn rejects_link_identifier_with_spaces() {
        assert!(parse_links("[[asset:asset id]]").is_err());
    }

    #[test]
    fn rejects_link_identifier_over_limit() {
        assert!(parse_links(&format!("[[asset:{}]]", "a".repeat(129))).is_err());
    }

    #[test]
    fn accepts_underscore_link_identifier() {
        assert_eq!(
            parse_links("[[sql:script_01]]").unwrap()[0].target_id,
            "script_01"
        );
    }

    #[test]
    fn accepts_hyphen_link_identifier() {
        assert_eq!(
            parse_links("[[log:daily-log-01]]").unwrap()[0].target_id,
            "daily-log-01"
        );
    }

    #[test]
    fn validates_date_required() {
        let mut value = input("body");
        value.log_date = " ".into();
        assert!(validate_input(&value).is_err());
    }

    #[test]
    fn validates_date_length() {
        let mut value = input("body");
        value.log_date = "d".repeat(41);
        assert!(validate_input(&value).is_err());
    }

    #[test]
    fn validates_title_maximum_length() {
        let mut value = input("body");
        value.title = "题".repeat(121);
        assert!(validate_input(&value).is_err());
    }

    #[test]
    fn validates_category_required() {
        let mut value = input("body");
        value.category = " ".into();
        assert!(validate_input(&value).is_err());
    }

    #[test]
    fn validates_category_maximum_length() {
        let mut value = input("body");
        value.category = "类".repeat(41);
        assert!(validate_input(&value).is_err());
    }

    #[test]
    fn deduplicates_and_trims_tags() {
        let mut value = input("body");
        value.tags = vec![" 重点 ".into(), "重点".into(), "银行".into()];
        assert_eq!(validate_input(&value).unwrap(), vec!["重点", "银行"]);
    }

    #[test]
    fn rejects_empty_tag() {
        let mut value = input("body");
        value.tags = vec![" ".into()];
        assert!(validate_input(&value).is_err());
    }

    #[test]
    fn rejects_tag_over_maximum_length() {
        let mut value = input("body");
        value.tags = vec!["t".repeat(33)];
        assert!(validate_input(&value).is_err());
    }

    #[test]
    fn rejects_nonexistent_log_during_update() {
        let path = project();
        assert!(update_audit_log(path.to_str().unwrap(), "missing-log", &input("body")).is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn updating_log_replaces_stale_outgoing_links() {
        let path = project();
        let connection = project_db(path.to_str().unwrap()).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-old', 'assets/old.txt', 'old.txt', 1, ?1, 'now')",
            ["a".repeat(64)],
        ).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-new', 'assets/new.txt', 'new.txt', 1, ?1, 'now')",
            ["b".repeat(64)],
        ).unwrap();
        drop(connection);
        let created =
            create_audit_log(path.to_str().unwrap(), &input("[[asset:asset-old]]")).unwrap();
        update_audit_log(
            path.to_str().unwrap(),
            &created.id,
            &input("[[asset:asset-new]]"),
        )
        .unwrap();
        let links = list_log_links(path.to_str().unwrap(), &created.id).unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].target_id, "asset-new");
        assert!(
            list_log_backlinks(path.to_str().unwrap(), "asset", "asset-old")
                .unwrap()
                .is_empty()
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn failed_update_keeps_original_log_and_links() {
        let path = project();
        let connection = project_db(path.to_str().unwrap()).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, imported_at)
             VALUES ('asset-ok', 'assets/ok.txt', 'ok.txt', 1, ?1, 'now')",
            ["c".repeat(64)],
        ).unwrap();
        drop(connection);
        let created =
            create_audit_log(path.to_str().unwrap(), &input("[[asset:asset-ok]]")).unwrap();
        assert!(update_audit_log(
            path.to_str().unwrap(),
            &created.id,
            &input("[[asset:missing]]")
        )
        .is_err());
        assert_eq!(
            get_audit_log(path.to_str().unwrap(), &created.id)
                .unwrap()
                .body_markdown,
            "[[asset:asset-ok]]"
        );
        assert_eq!(
            list_log_links(path.to_str().unwrap(), &created.id)
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn links_to_existing_sql_scripts_are_recorded() {
        let path = project();
        let script = crate::sql_store::create_sql_script(
            path.to_str().unwrap(),
            "脚本",
            "MySQL",
            "",
            "SELECT 1;",
        )
        .unwrap();
        let record = create_audit_log(
            path.to_str().unwrap(),
            &input(&format!("[[sql:{}]]", script.id)),
        )
        .unwrap();
        assert_eq!(
            list_log_links(path.to_str().unwrap(), &record.id).unwrap()[0].target_type,
            "sql"
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn links_to_existing_logs_are_recorded_and_backlinked() {
        let path = project();
        let first = create_audit_log(path.to_str().unwrap(), &input("原始日志")).unwrap();
        let second = create_audit_log(
            path.to_str().unwrap(),
            &input(&format!("[[log:{}]]", first.id)),
        )
        .unwrap();
        let backlinks = list_log_backlinks(path.to_str().unwrap(), "log", &first.id).unwrap();
        assert_eq!(backlinks.len(), 1);
        assert_eq!(backlinks[0].source_id, second.id);
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_invalid_backlink_target_type() {
        let path = project();
        assert!(list_log_backlinks(path.to_str().unwrap(), "unknown", "id").is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn filters_logs_by_category_and_keyword_independently() {
        let path = project();
        let mut a = input("合同付款记录");
        a.category = "合同".into();
        create_audit_log(path.to_str().unwrap(), &a).unwrap();
        let mut b = input("银行余额记录");
        b.category = "资金".into();
        create_audit_log(path.to_str().unwrap(), &b).unwrap();
        assert_eq!(
            list_audit_logs(path.to_str().unwrap(), "合同", "")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            list_audit_logs(path.to_str().unwrap(), "", "资金")
                .unwrap()
                .len(),
            1
        );
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn supports_empty_markdown_body() {
        let path = project();
        let mut value = input("");
        value.tags.clear();
        let saved = create_audit_log(path.to_str().unwrap(), &value).unwrap();
        assert!(saved.body_markdown.is_empty());
        assert!(saved.tags.is_empty());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_markdown_over_byte_limit_even_with_unicode() {
        let path = project();
        let value = input(&"界".repeat(MAX_LOG_BYTES / 2 + 1));
        assert!(create_audit_log(path.to_str().unwrap(), &value).is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }
    #[test]
    fn seeds_default_log_templates_idempotently() {
        let path = project();
        let first = list_audit_log_templates(path.to_str().unwrap()).unwrap();
        let second = list_audit_log_templates(path.to_str().unwrap()).unwrap();
        assert_eq!(first.len(), 3);
        assert_eq!(second.len(), 3);
        assert!(first
            .iter()
            .any(|template| template.id == "builtin-log-funds"));
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn creates_and_updates_custom_log_template_versions() {
        let path = project();
        let created = save_audit_log_template(
            path.to_str().unwrap(),
            &AuditLogTemplateInput {
                id: None,
                name: "自定义模板".into(),
                template_content: "## 检查目标".into(),
            },
        )
        .unwrap();
        assert_eq!(created.version_no, 1);
        let updated = save_audit_log_template(
            path.to_str().unwrap(),
            &AuditLogTemplateInput {
                id: Some(created.id.clone()),
                name: "自定义模板（二）".into(),
                template_content: "## 新检查目标".into(),
            },
        )
        .unwrap();
        assert_eq!(updated.version_no, 2);
        assert_eq!(updated.template_content, "## 新检查目标");
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_overwriting_builtin_log_template() {
        let path = project();
        list_audit_log_templates(path.to_str().unwrap()).unwrap();
        assert!(save_audit_log_template(
            path.to_str().unwrap(),
            &AuditLogTemplateInput {
                id: Some("builtin-log-daily".into()),
                name: "替换内置".into(),
                template_content: "内容".into()
            },
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_invalid_log_template_fields() {
        let path = project();
        assert!(save_audit_log_template(
            path.to_str().unwrap(),
            &AuditLogTemplateInput {
                id: None,
                name: " ".into(),
                template_content: "内容".into()
            },
        )
        .is_err());
        assert!(save_audit_log_template(
            path.to_str().unwrap(),
            &AuditLogTemplateInput {
                id: None,
                name: "名称".into(),
                template_content: " ".into()
            },
        )
        .is_err());
        assert!(save_audit_log_template(
            path.to_str().unwrap(),
            &AuditLogTemplateInput {
                id: None,
                name: "名称".into(),
                template_content: "x".repeat(16 * 1024 + 1)
            },
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn renders_log_template_project_and_date_tokens() {
        let path = project();
        let template = save_audit_log_template(
            path.to_str().unwrap(),
            &AuditLogTemplateInput {
                id: None,
                name: "日期模板".into(),
                template_content: "{{project_name}} / {{date}}".into(),
            },
        )
        .unwrap();
        let rendered =
            render_audit_log_template(path.to_str().unwrap(), &template.id, "2026-12-20").unwrap();
        assert!(rendered.contains("日志测试项目"));
        assert!(rendered.contains("2026-12-20"));
        crate::test_support::remove_dir_all_retry(&path);
    }

    #[test]
    fn rejects_rendering_missing_template_and_oversized_date() {
        let path = project();
        assert!(render_audit_log_template(path.to_str().unwrap(), "missing", "today").is_err());
        assert!(
            render_audit_log_template(path.to_str().unwrap(), "missing", &"d".repeat(41)).is_err()
        );
        crate::test_support::remove_dir_all_retry(&path);
    }
}
