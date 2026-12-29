use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_IMPORT_BYTES: u64 = 512 * 1024 * 1024;
static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetImportResult {
    pub status: String,
    pub asset_id: Option<String>,
    pub original_name: String,
    pub relative_path: Option<String>,
    pub size_bytes: u64,
    pub sha256: String,
    pub media_type: String,
    pub category: String,
    pub duplicate_asset_id: Option<String>,
}

fn project_root(path: &str) -> Result<PathBuf, String> {
    let root = Path::new(path);
    let metadata = fs::symlink_metadata(root).map_err(|e| format!("无法读取项目目录：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("项目目录必须是普通目录，不能是符号链接。".into());
    }
    let root = root
        .canonicalize()
        .map_err(|e| format!("无法解析项目目录：{e}"))?;
    let audit = root.join(".audit");
    let audit_meta = fs::symlink_metadata(&audit).map_err(|e| format!("项目尚未初始化：{e}"))?;
    if audit_meta.file_type().is_symlink() || !audit_meta.is_dir() {
        return Err("项目元数据目录无效。".into());
    }
    let database = audit.join("project.db");
    let database_meta =
        fs::symlink_metadata(&database).map_err(|e| format!("项目数据库不存在：{e}"))?;
    if database_meta.file_type().is_symlink() || !database_meta.is_file() {
        return Err("项目数据库必须是普通文件。".into());
    }
    Ok(root)
}

fn category(value: &str) -> Result<&'static str, String> {
    match value.trim() {
        "公共" | "公共资料" => Ok("公共资料"),
        "专门" | "专门资料" => Ok("专门资料"),
        "未分类" | "" => Ok("未分类"),
        _ => Err("资料分类仅支持：公共资料、专门资料、未分类。".into()),
    }
}

fn detect_media_type(path: &Path, prefix: &[u8]) -> Result<&'static str, String> {
    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_zip = prefix.starts_with(b"PK\x03\x04");
    let is_7z = prefix.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]);
    let is_ole = prefix.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    let media = match extension.as_str() {
        "pdf" if prefix.starts_with(b"%PDF-") => "application/pdf",
        "png" if prefix.starts_with(b"\x89PNG\r\n\x1a\n") => "image/png",
        "jpg" | "jpeg" if prefix.starts_with(&[0xff, 0xd8, 0xff]) => "image/jpeg",
        "gif" if prefix.starts_with(b"GIF87a") || prefix.starts_with(b"GIF89a") => "image/gif",
        "docx" | "dotx" if is_zip => {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        }
        "docm" | "dotm" if is_zip => "application/vnd.ms-word.document.macroEnabled.12",
        "xlsx" | "xltx" if is_zip => {
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        }
        "xlsm" | "xltm" if is_zip => "application/vnd.ms-excel.sheet.macroEnabled.12",
        "pptx" | "ppsx" | "potx" if is_zip => {
            "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        }
        "pptm" | "ppsm" | "potm" if is_zip => {
            "application/vnd.ms-powerpoint.presentation.macroEnabled.12"
        }
        "xlsb" if is_zip => "application/vnd.ms-excel.sheet.binary.macroEnabled.12",
        "doc" if is_ole => "application/msword",
        "xls" if is_ole => "application/vnd.ms-excel",
        "ppt" | "pps" if is_ole => "application/vnd.ms-powerpoint",
        "wps" | "wpt" if is_ole || is_zip => "application/vnd.kingsoft.wps",
        "et" | "ett" if is_ole || is_zip => "application/vnd.kingsoft.et",
        "dps" | "dpt" if is_ole || is_zip => "application/vnd.kingsoft.dps",
        "zip" if is_zip => "application/zip",
        "ofd" if is_zip => "application/vnd.ofd-document",
        "7z" if is_7z => "application/x-7z-compressed",
        "docx" | "dotx" | "docm" | "dotm" | "xlsx" | "xltx" | "xlsm" | "xltm" | "pptx" | "ppsx"
        | "potx" | "pptm" | "ppsm" | "potm" | "xlsb" | "doc" | "xls" | "ppt" | "pps" | "wps"
        | "wpt" | "et" | "ett" | "dps" | "dpt" | "ofd" | "7z" | "zip" => {
            return Err("办公文档扩展名与文件签名不匹配，文件可能已损坏或被伪装。".into());
        }
        "txt" | "csv" | "sql" | "md" | "json" => {
            if prefix.contains(&0) || std::str::from_utf8(prefix).is_err() {
                return Err("文本文件内容不是有效 UTF-8，或包含二进制空字节。".into());
            }
            match extension.as_str() {
                "csv" => "text/csv",
                "sql" => "text/x-sql",
                "md" => "text/markdown",
                "json" => "application/json",
                _ => "text/plain",
            }
        }
        _ => return Err("暂不支持该文件类型，或文件内容签名与扩展名不匹配。".into()),
    };
    Ok(media)
}

fn hash_and_stage(source: &Path, staging: &Path, expected_size: u64) -> Result<String, String> {
    let mut input = File::open(source).map_err(|e| format!("无法读取源文件：{e}"))?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging)
        .map_err(|e| format!("无法创建导入暂存文件：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut copied = 0_u64;
    loop {
        let count = input
            .read(&mut buffer)
            .map_err(|e| format!("读取源文件失败：{e}"))?;
        if count == 0 {
            break;
        }
        copied = copied.checked_add(count as u64).ok_or("文件大小溢出。")?;
        if copied > MAX_IMPORT_BYTES || copied > expected_size {
            return Err("源文件大小发生变化或超过 512 MiB 导入上限。".into());
        }
        hasher.update(&buffer[..count]);
        output
            .write_all(&buffer[..count])
            .map_err(|e| format!("写入暂存文件失败：{e}"))?;
    }
    if copied != expected_size {
        return Err("源文件在导入期间发生变化，已取消导入。".into());
    }
    output
        .sync_all()
        .map_err(|e| format!("刷新暂存文件失败：{e}"))?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetRecord {
    pub id: String,
    pub original_name: String,
    pub relative_path: String,
    pub media_type: Option<String>,
    pub size_bytes: u64,
    pub sha256: String,
    pub category: String,
    pub imported_at: String,
    pub version_count: u32,
    pub duplicate_reference_count: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetMetadataUpdate {
    pub category: String,
    pub tags: Vec<String>,
    pub source: String,
    pub source_date: String,
    pub responsible: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetMetadataRecord {
    pub category: String,
    pub tags: Vec<String>,
    pub source: String,
    pub source_date: String,
    pub responsible: String,
    pub note: String,
}

fn parse_asset_metadata(category: String, raw: &str) -> Result<AssetMetadataRecord, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|error| format!("资料元数据损坏：{error}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "资料元数据必须是 JSON 对象。".to_string())?;
    let read_text = |key: &str| {
        object
            .get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let tags = object
        .get("tags")
        .and_then(serde_json::Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Ok(AssetMetadataRecord {
        category,
        tags,
        source: read_text("source"),
        source_date: read_text("sourceDate"),
        responsible: read_text("responsible"),
        note: read_text("note"),
    })
}

pub fn get_asset_metadata(
    project_path: &str,
    asset_id: &str,
) -> Result<AssetMetadataRecord, String> {
    let root = project_root(project_path)?;
    let connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|error| format!("打开项目数据库失败：{error}"))?;
    let (category, metadata): (String, String) = connection
        .query_row(
            "SELECT category, metadata_json FROM assets
             WHERE id = ?1 AND deleted_at IS NULL",
            [asset_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("读取资料元数据失败：{error}"))?
        .ok_or_else(|| "资料不存在或已删除。".to_string())?;
    parse_asset_metadata(category, &metadata)
}

pub fn update_asset_metadata(
    project_path: &str,
    asset_id: &str,
    update: &AssetMetadataUpdate,
) -> Result<AssetMetadataRecord, String> {
    let category = category(&update.category)?.to_string();
    if update.tags.len() > 30
        || update
            .tags
            .iter()
            .any(|tag| tag.trim().is_empty() || tag.chars().count() > 40)
        || update.source.chars().count() > 160
        || update.source_date.chars().count() > 40
        || update.responsible.chars().count() > 120
        || update.note.chars().count() > 2000
    {
        return Err("资料标签或来源、日期、责任人、备注字段超出长度限制。".into());
    }
    let unique_tags: std::collections::BTreeSet<String> = update
        .tags
        .iter()
        .map(|tag| tag.trim().to_string())
        .collect();

    let root = project_root(project_path)?;
    let database = root.join(".audit").join("project.db");
    let mut connection =
        Connection::open(database).map_err(|error| format!("打开项目数据库失败：{error}"))?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动资料元数据事务失败：{error}"))?;
    let (existing, old_category): (String, String) = transaction
        .query_row(
            "SELECT metadata_json, category FROM assets WHERE id = ?1 AND deleted_at IS NULL",
            [asset_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("读取原资料元数据失败：{error}"))?
        .ok_or_else(|| "资料不存在或已删除。".to_string())?;
    let mut metadata: serde_json::Value =
        serde_json::from_str(&existing).map_err(|error| format!("原资料元数据损坏：{error}"))?;
    let object = metadata
        .as_object_mut()
        .ok_or_else(|| "原资料元数据必须是 JSON 对象，拒绝覆盖。".to_string())?;
    object.insert(
        "tags".into(),
        serde_json::Value::Array(
            unique_tags
                .iter()
                .map(|tag| serde_json::Value::String(tag.clone()))
                .collect(),
        ),
    );
    object.insert(
        "source".into(),
        serde_json::Value::String(update.source.trim().into()),
    );
    object.insert(
        "sourceDate".into(),
        serde_json::Value::String(update.source_date.trim().into()),
    );
    object.insert(
        "responsible".into(),
        serde_json::Value::String(update.responsible.trim().into()),
    );
    object.insert(
        "note".into(),
        serde_json::Value::String(update.note.trim().into()),
    );
    let serialized = serde_json::to_string(&metadata)
        .map_err(|error| format!("序列化资料元数据失败：{error}"))?;
    transaction
        .execute(
            "UPDATE assets SET category = ?1, metadata_json = ?2
             WHERE id = ?3 AND deleted_at IS NULL",
            params![category, serialized, asset_id],
        )
        .map_err(|error| format!("更新资料元数据失败：{error}"))?;
    refresh_asset_search_row(&transaction, asset_id)?;
    if old_category != category {
        crate::knowledge_store::append_change(
            &transaction,
            "分类变更",
            "asset",
            asset_id,
            &format!("资料分类由「{}」调整为「{}」", old_category, category),
            "",
            "",
        )?;
    }
    transaction
        .commit()
        .map_err(|error| format!("提交资料元数据事务失败：{error}"))?;
    parse_asset_metadata(category, &serialized)
}

/// 同步单条资料搜索索引行，供元数据更新后调用。
fn refresh_asset_search_row(connection: &Connection, asset_id: &str) -> Result<(), String> {
    connection
        .execute(
            "UPDATE search_assets
             SET title = (SELECT original_name FROM assets WHERE id = ?1),
                 body = (SELECT original_name || ' ' || relative_path || ' ' || category
                         FROM assets WHERE id = ?1)
             WHERE asset_id = ?1",
            [asset_id],
        )
        .map_err(|error| format!("同步资料搜索索引失败：{error}"))?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetVersionComparison {
    pub asset_id: String,
    pub from_version_no: u32,
    pub to_version_no: u32,
    pub same_content: bool,
    pub from_sha256: String,
    pub to_sha256: String,
    pub from_size_bytes: u64,
    pub to_size_bytes: u64,
    pub added_lines: usize,
    pub removed_lines: usize,
    pub text_comparable: bool,
    pub diff_preview: Vec<String>,
    pub preview_truncated: bool,
}

fn resolve_managed_file(root: &Path, relative_path: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative_path);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err("资料版本相对路径无效。".into());
    }
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current)
            .map_err(|error| format!("读取受管资料版本路径失败：{error}"))?;
        if metadata.file_type().is_symlink() {
            return Err("资料版本路径包含符号链接，拒绝读取。".into());
        }
    }
    let metadata = fs::metadata(&current).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("资料版本路径不是普通文件。".into());
    }
    let canonical = current.canonicalize().map_err(|error| error.to_string())?;
    if !canonical.starts_with(root) {
        return Err("资料版本路径超出项目目录。".into());
    }
    Ok(canonical)
}

pub fn compare_asset_versions(
    project_path: &str,
    asset_id: &str,
    from_version_no: u32,
    to_version_no: u32,
) -> Result<AssetVersionComparison, String> {
    if from_version_no == 0 || to_version_no == 0 || from_version_no == to_version_no {
        return Err("请选择两个不同且有效的资料版本。".into());
    }
    let root = project_root(project_path)?;
    let connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|error| format!("打开项目数据库失败：{error}"))?;
    let load = |version_no: u32| -> Result<(String, u64, String), String> {
        connection
            .query_row(
                "SELECT relative_path, size_bytes, sha256 FROM asset_versions
             WHERE asset_id = ?1 AND version_no = ?2",
                params![asset_id, version_no],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get::<_, i64>(1)?.max(0) as u64,
                        row.get(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("资料版本不存在：v{version_no}"))
    };
    let (from_path, from_size, from_sha) = load(from_version_no)?;
    let (to_path, to_size, to_sha) = load(to_version_no)?;
    drop(connection);
    let same_content = from_sha == to_sha;
    let mut result = AssetVersionComparison {
        asset_id: asset_id.to_string(),
        from_version_no,
        to_version_no,
        same_content,
        from_sha256: from_sha,
        to_sha256: to_sha,
        from_size_bytes: from_size,
        to_size_bytes: to_size,
        added_lines: 0,
        removed_lines: 0,
        text_comparable: false,
        diff_preview: Vec::new(),
        preview_truncated: false,
    };
    if same_content || from_size > 1024 * 1024 || to_size > 1024 * 1024 {
        return Ok(result);
    }
    let from_file = resolve_managed_file(&root, &from_path)?;
    let to_file = resolve_managed_file(&root, &to_path)?;
    let from_bytes = fs::read(from_file).map_err(|error| format!("读取旧版本失败：{error}"))?;
    let to_bytes = fs::read(to_file).map_err(|error| format!("读取新版本失败：{error}"))?;
    let (Ok(from_text), Ok(to_text)) = (
        std::str::from_utf8(&from_bytes),
        std::str::from_utf8(&to_bytes),
    ) else {
        return Ok(result);
    };
    let old_lines: Vec<&str> = from_text.lines().collect();
    let new_lines: Vec<&str> = to_text.lines().collect();
    if old_lines.len().saturating_mul(new_lines.len()) > 250_000 {
        return Ok(result);
    }
    let mut lcs = vec![vec![0_u32; new_lines.len() + 1]; old_lines.len() + 1];
    for old_index in (0..old_lines.len()).rev() {
        for new_index in (0..new_lines.len()).rev() {
            lcs[old_index][new_index] = if old_lines[old_index] == new_lines[new_index] {
                lcs[old_index + 1][new_index + 1] + 1
            } else {
                lcs[old_index + 1][new_index].max(lcs[old_index][new_index + 1])
            };
        }
    }
    let (mut old_index, mut new_index) = (0, 0);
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
            result.added_lines += 1;
            if result.diff_preview.len() < 100 {
                result
                    .diff_preview
                    .push(format!("+ {}", new_lines[new_index]));
            } else {
                result.preview_truncated = true;
            }
            new_index += 1;
        } else {
            result.removed_lines += 1;
            if result.diff_preview.len() < 100 {
                result
                    .diff_preview
                    .push(format!("- {}", old_lines[old_index]));
            } else {
                result.preview_truncated = true;
            }
            old_index += 1;
        }
    }
    result.text_comparable = true;
    Ok(result)
}

pub fn bulk_update_asset_metadata(
    project_path: &str,
    asset_ids: &[String],
    category_value: &str,
    tags: &[String],
) -> Result<usize, String> {
    if asset_ids.is_empty() || asset_ids.len() > 500 {
        return Err("批量更新必须选择 1 至 500 份资料。".into());
    }
    let category_value = category(category_value)?.to_string();
    if tags.len() > 30
        || tags
            .iter()
            .any(|tag| tag.trim().is_empty() || tag.chars().count() > 40)
    {
        return Err("批量标签最多 30 个，且每个标签须为 1 至 40 个字符。".into());
    }
    let unique_tags: std::collections::BTreeSet<String> =
        tags.iter().map(|tag| tag.trim().to_string()).collect();
    let root = project_root(project_path)?;
    let mut connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|error| format!("打开项目数据库失败：{error}"))?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动批量元数据事务失败：{error}"))?;
    let mut unique_ids = std::collections::BTreeSet::new();
    for asset_id in asset_ids {
        if !unique_ids.insert(asset_id) {
            continue;
        }
        let existing: String = transaction
            .query_row(
                "SELECT metadata_json FROM assets WHERE id = ?1 AND deleted_at IS NULL",
                [asset_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("读取资料元数据失败：{error}"))?
            .ok_or_else(|| format!("资料不存在或已删除：{asset_id}"))?;
        let mut metadata: serde_json::Value = serde_json::from_str(&existing)
            .map_err(|error| format!("资料元数据损坏，已取消全部批量更新：{error}"))?;
        let object = metadata
            .as_object_mut()
            .ok_or_else(|| "资料元数据必须为 JSON 对象，已取消全部批量更新。".to_string())?;
        object.insert(
            "tags".into(),
            serde_json::Value::Array(
                unique_tags
                    .iter()
                    .cloned()
                    .map(serde_json::Value::String)
                    .collect(),
            ),
        );
        let serialized = serde_json::to_string(&metadata).map_err(|error| error.to_string())?;
        transaction.execute(
            "UPDATE assets SET category = ?1, metadata_json = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![category_value, serialized, asset_id],
        ).map_err(|error| format!("批量更新资料元数据失败：{error}"))?;
        refresh_asset_search_row(&transaction, asset_id)?;
    }
    let updated = unique_ids.len();
    transaction
        .commit()
        .map_err(|error| format!("提交批量元数据事务失败：{error}"))?;
    Ok(updated)
}

pub fn export_asset_manifest(project_path: &str) -> Result<String, String> {
    let mut assets = list_assets(project_path)?;
    // 清单按自然排序键输出（归档编号按数值而非字典序），与界面展示顺序一致。
    assets.sort_by(|left, right| {
        archive_sort_key(&left.original_name)
            .cmp(&archive_sort_key(&right.original_name))
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut entries = Vec::with_capacity(assets.len());
    for asset in assets {
        let asset_id = asset.id.clone();
        let metadata = get_asset_metadata(project_path, &asset_id)?;
        let versions = list_asset_versions(project_path, &asset_id)?;
        let duplicate_references = list_duplicate_references(project_path, &asset_id)?;
        entries.push(serde_json::json!({
            "asset": asset,
            "metadata": metadata,
            "versions": versions,
            "duplicateReferences": duplicate_references,
        }));
    }
    let exported_at = now();
    let payload = serde_json::json!({
        "schemaVersion": 1,
        "exportedAt": exported_at,
        "assetCount": entries.len(),
        "assets": entries,
    });
    let bytes = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    serde_json::to_string_pretty(&serde_json::json!({
        "manifest": {
            "schemaVersion": 1,
            "exportedAt": exported_at,
            "assetCount": entries.len(),
            "payloadSha256": digest,
        },
        "payload": payload,
    }))
    .map_err(|error| format!("生成资料清单导出失败：{error}"))
}

pub fn list_assets(project_path: &str) -> Result<Vec<AssetRecord>, String> {
    let root = project_root(project_path)?;
    let database = root.join(".audit").join("project.db");
    let connection = Connection::open(database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("启用 SQLite 外键约束失败：{e}"))?;
    let mut statement = connection
        .prepare(
            "SELECT a.id, a.original_name, a.relative_path, a.media_type, a.size_bytes,
                a.sha256, a.category, a.imported_at, COUNT(v.id),
                (SELECT COUNT(*) FROM asset_duplicate_references r WHERE r.asset_id = a.id)
         FROM assets a LEFT JOIN asset_versions v ON v.asset_id = a.id
         WHERE a.deleted_at IS NULL
         GROUP BY a.id
         ORDER BY a.imported_at DESC, a.id DESC",
        )
        .map_err(|e| format!("准备资料列表查询失败：{e}"))?;
    let rows = statement
        .query_map([], map_asset_record)
        .map_err(|e| format!("查询资料列表失败：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取资料列表失败：{e}"))
}

fn map_asset_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<AssetRecord> {
    Ok(AssetRecord {
        id: row.get(0)?,
        original_name: row.get(1)?,
        relative_path: row.get(2)?,
        media_type: row.get(3)?,
        size_bytes: row.get::<_, i64>(4)?.max(0) as u64,
        sha256: row.get(5)?,
        category: row.get(6)?,
        imported_at: row.get(7)?,
        version_count: row.get::<_, i64>(8)?.max(0) as u32,
        duplicate_reference_count: row.get::<_, i64>(9)?.max(0) as u32,
    })
}

/// 全文检索资料：最少 2 个字符，通过 FTS5 外部内容索引匹配名称/相对路径/分类。
///
/// 与 `list_assets` 保持相同排序与返回结构，便于前端复用同一列表组件。
pub fn search_assets(project_path: &str, query: &str) -> Result<Vec<AssetRecord>, String> {
    let needle = query.trim();
    if needle.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let root = project_root(project_path)?;
    let database = root.join(".audit").join("project.db");
    let connection = Connection::open(database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let match_expression = format!("\"{}\"", needle.replace('"', "\"\""));
    let mut statement = connection
        .prepare(
            "SELECT a.id, a.original_name, a.relative_path, a.media_type, a.size_bytes,
                a.sha256, a.category, a.imported_at, COUNT(v.id),
                (SELECT COUNT(*) FROM asset_duplicate_references r WHERE r.asset_id = a.id)
         FROM search_assets_fts f
         JOIN search_assets d ON d.rowid = f.rowid
         JOIN assets a ON a.id = d.asset_id
         LEFT JOIN asset_versions v ON v.asset_id = a.id
         WHERE f.search_assets_fts MATCH ?1 AND a.deleted_at IS NULL
         GROUP BY a.id
         ORDER BY a.imported_at DESC, a.id DESC",
        )
        .map_err(|e| format!("准备资料搜索查询失败：{e}"))?;
    let rows = statement
        .query_map([&match_expression], map_asset_record)
        .map_err(|e| format!("执行资料搜索失败：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取资料搜索结果失败：{e}"))
}

/// 索引重建来源：由 `search_assets` 检索的字段集合（名称 + 相对路径 + 分类）。
fn search_source(original_name: &str, relative_path: &str, category: &str) -> String {
    format!("{original_name} {relative_path} {category}")
}

/// 重建资料全文索引（FTS5 外部内容表），返回当前项目被索引的资料数。
///
/// 单个事务内完成：清理已删除资料的索引行、补齐缺失资料、刷新名称/路径/分类
/// 发生变化的索引行，最后对 FTS5 外部内容表执行 `rebuild` 以校验磁盘索引。
/// 幂等：重复执行不会产生重复行，也不会影响其他实体（如 `audit_logs`）。
pub fn rebuild_asset_search_index(project_path: &str) -> Result<usize, String> {
    let root = project_root(project_path)?;
    let database = root.join(".audit").join("project.db");
    let mut connection =
        Connection::open(&database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("启动索引重建事务失败：{e}"))?;

    // 1. 删除已移除/软删除资料对应的索引行。
    transaction
        .execute(
            "DELETE FROM search_assets
             WHERE asset_id NOT IN (SELECT id FROM assets WHERE deleted_at IS NULL)",
            [],
        )
        .map_err(|e| format!("清理失效资料索引失败：{e}"))?;

    // 2. 为尚无索引行的资料补齐来源文本。
    transaction
        .execute(
            "INSERT INTO search_assets(asset_id, title, body)
             SELECT a.id, a.original_name,
                    a.original_name || ' ' || a.relative_path || ' ' || a.category
             FROM assets a
             WHERE a.deleted_at IS NULL
               AND NOT EXISTS (SELECT 1 FROM search_assets s WHERE s.asset_id = a.id)",
            [],
        )
        .map_err(|e| format!("补齐缺失资料索引失败：{e}"))?;

    // 3. 刷新来源文本已变化的索引行（名称/路径/分类任一变化）。
    transaction
        .execute(
            "UPDATE search_assets
             SET title = (SELECT original_name FROM assets WHERE id = search_assets.asset_id),
                 body = (SELECT original_name || ' ' || relative_path || ' ' || category
                         FROM assets WHERE id = search_assets.asset_id)
             WHERE EXISTS (
                 SELECT 1 FROM assets a
                 WHERE a.id = search_assets.asset_id
                   AND (a.original_name <> search_assets.title
                        OR a.original_name || ' ' || a.relative_path || ' ' || a.category
                           <> search_assets.body)
             )",
            [],
        )
        .map_err(|e| format!("刷新过期资料索引失败：{e}"))?;

    // 4. 用外部内容表重建 FTS5 磁盘索引。
    transaction
        .execute(
            "INSERT INTO search_assets_fts(search_assets_fts) VALUES('rebuild')",
            [],
        )
        .map_err(|e| format!("重建资料全文索引失败：{e}"))?;

    let count: i64 = transaction
        .query_row("SELECT COUNT(*) FROM search_assets", [], |row| row.get(0))
        .map_err(|e| format!("统计资料索引数量失败：{e}"))?;
    transaction
        .commit()
        .map_err(|e| format!("提交索引重建事务失败：{e}"))?;
    Ok(count.max(0) as usize)
}

/// 归档排序键：把资料名称/路径规范化为可跨平台排序的文本。
///
/// 统一小写、去除路径分隔符差异，并将连续数字段按数值长度零填充，
/// 使 `资料2` 排在 `资料10` 之前（自然排序），与 Windows/UOS 文件管理器一致。
pub fn archive_sort_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    let mut digits = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
            continue;
        }
        flush_digits(&mut key, &mut digits);
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        if lower == '\\' || lower == '/' {
            key.push('/');
        } else if !lower.is_whitespace() {
            key.push(lower);
        }
    }
    flush_digits(&mut key, &mut digits);
    key
}

fn flush_digits(key: &mut String, digits: &mut String) {
    if digits.is_empty() {
        return;
    }
    let trimmed = digits.trim_start_matches('0');
    // 很长的数字串（超过 20 位，如哈希片段）截断尾部以维持 20 位定长排序键。
    let bounded = if trimmed.len() > 20 {
        &trimmed[..20]
    } else {
        trimmed
    };
    let value = if bounded.is_empty() {
        0u128
    } else {
        bounded.parse::<u128>().unwrap_or(0)
    };
    key.push_str(&format!("{value:020}"));
    digits.clear();
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetVersionRecord {
    pub id: String,
    pub version_no: u32,
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub note: String,
    pub created_at: String,
}

pub fn list_asset_versions(
    project_path: &str,
    asset_id: &str,
) -> Result<Vec<AssetVersionRecord>, String> {
    let root = project_root(project_path)?;
    let connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|e| format!("打开项目数据库失败：{e}"))?;
    let mut statement = connection
        .prepare(
            "SELECT id, version_no, relative_path, size_bytes, sha256, note, created_at
             FROM asset_versions WHERE asset_id = ?1 ORDER BY version_no DESC",
        )
        .map_err(|e| format!("准备资料版本查询失败：{e}"))?;
    let rows = statement
        .query_map([asset_id], |row| {
            Ok(AssetVersionRecord {
                id: row.get(0)?,
                version_no: row.get::<_, i64>(1)?.max(0) as u32,
                relative_path: row.get(2)?,
                size_bytes: row.get::<_, i64>(3)?.max(0) as u64,
                sha256: row.get(4)?,
                note: row.get(5)?,
                created_at: row.get(6)?,
            })
        })
        .map_err(|e| format!("查询资料版本失败：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取资料版本失败：{e}"))
}

fn create_asset_version(
    project_path: &str,
    asset_id: &str,
    source_path: &str,
    note: &str,
) -> Result<AssetVersionRecord, String> {
    let root = project_root(project_path)?;
    if asset_id.is_empty()
        || !asset_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("资料编号格式无效。".into());
    }
    let source = Path::new(source_path);
    let metadata = fs::symlink_metadata(source).map_err(|e| format!("无法读取版本源文件：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("版本源必须是普通文件，不能是符号链接或目录。".into());
    }
    let size = metadata.len();
    if size == 0 || size > MAX_IMPORT_BYTES {
        return Err("版本文件不能为空，且不得超过 512 MiB。".into());
    }
    let mut prefix = [0_u8; 8192];
    let mut probe = File::open(source).map_err(|e| format!("无法读取版本源文件：{e}"))?;
    let prefix_len = probe.read(&mut prefix).map_err(|e| e.to_string())?;
    let media_type = detect_media_type(source, &prefix[..prefix_len])?.to_string();

    let database = root.join(".audit").join("project.db");
    let mut connection =
        Connection::open(database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("启动版本事务失败：{e}"))?;
    let asset: Option<(String, i64)> = transaction
        .query_row(
            "SELECT media_type, COALESCE(MAX(version_no), 0) FROM assets
             LEFT JOIN asset_versions ON asset_versions.asset_id = assets.id
             WHERE assets.id = ?1 AND assets.deleted_at IS NULL GROUP BY assets.id",
            [asset_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("读取资料信息失败：{e}"))?;
    let (expected_media, latest_version) =
        asset.ok_or_else(|| "资料不存在或已删除。".to_string())?;
    if expected_media != media_type {
        return Err("新版本文件类型必须与原资料一致。".into());
    }

    let assets_dir = root.join(".audit").join("assets");
    match fs::symlink_metadata(&assets_dir) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            return Err("资料存储目录无效。".into())
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&assets_dir).map_err(|e| format!("创建资料存储目录失败：{e}"))?
        }
        Err(error) => return Err(format!("检查资料存储目录失败：{error}")),
    }
    let temp_id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let staging = assets_dir.join(format!(".version-{}-{temp_id}.tmp", std::process::id()));
    let hash = match hash_and_stage(source, &staging, size) {
        Ok(value) => value,
        Err(error) => {
            let _ = fs::remove_file(&staging);
            return Err(error);
        }
    };
    let version_no = latest_version
        .checked_add(1)
        .ok_or_else(|| "资料版本号已达到上限。".to_string())?;
    let version_root = root.join(".audit").join("asset-versions");
    match fs::symlink_metadata(&version_root) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            let _ = fs::remove_file(&staging);
            return Err("资料版本目录无效。".into());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if let Err(error) = fs::create_dir(&version_root) {
                let _ = fs::remove_file(&staging);
                return Err(format!("创建资料版本目录失败：{error}"));
            }
        }
        Err(error) => {
            let _ = fs::remove_file(&staging);
            return Err(format!("检查资料版本目录失败：{error}"));
        }
    }
    let asset_version_root = version_root.join(asset_id);
    match fs::symlink_metadata(&asset_version_root) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            let _ = fs::remove_file(&staging);
            return Err("资料专属版本目录无效。".into());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if let Err(error) = fs::create_dir(&asset_version_root) {
                let _ = fs::remove_file(&staging);
                return Err(format!("创建资料专属版本目录失败：{error}"));
            }
        }
        Err(error) => {
            let _ = fs::remove_file(&staging);
            return Err(format!("检查资料专属版本目录失败：{error}"));
        }
    }
    let relative_path = format!(".audit/asset-versions/{asset_id}/v{version_no}-{hash}");
    let destination = root.join(&relative_path);
    if destination.exists() {
        let _ = fs::remove_file(&staging);
        return Err("该版本内容路径已存在，拒绝覆盖。".into());
    }
    if let Err(error) = fs::rename(&staging, &destination) {
        let _ = fs::remove_file(&staging);
        return Err(format!("发布资料版本失败：{error}"));
    }
    let timestamp = now();
    let version_id = format!("{asset_id}-v{version_no}");
    let result = transaction.execute(
        "INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![version_id, asset_id, version_no, relative_path, size as i64, hash, note.trim(), timestamp],
    );
    if let Err(error) = result {
        let _ = fs::remove_file(&destination);
        return Err(format!("保存资料版本记录失败：{error}"));
    }
    if let Err(error) = transaction.execute(
        "UPDATE assets SET relative_path = ?1, size_bytes = ?2, sha256 = ?3, imported_at = ?4 WHERE id = ?5",
        params![relative_path, size as i64, hash, timestamp, asset_id],
    ) {
        let _ = fs::remove_file(&destination);
        return Err(format!("更新资料当前版本失败：{error}"));
    }
    transaction.commit().map_err(|error| {
        let _ = fs::remove_file(&destination);
        format!("提交资料版本事务失败：{error}")
    })?;
    Ok(AssetVersionRecord {
        id: version_id,
        version_no: version_no as u32,
        relative_path,
        size_bytes: size,
        sha256: hash,
        note: note.trim().to_string(),
        created_at: timestamp,
    })
}

pub fn add_asset_version(
    project_path: &str,
    asset_id: &str,
    source_path: &str,
    note: &str,
) -> Result<AssetVersionRecord, String> {
    create_asset_version(project_path, asset_id, source_path, note)
}

pub fn restore_asset_version(
    project_path: &str,
    asset_id: &str,
    version_no: u32,
) -> Result<AssetVersionRecord, String> {
    let root = project_root(project_path)?;
    let connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|e| format!("打开项目数据库失败：{e}"))?;
    let (relative_path, original_name): (String, String) = connection
        .query_row(
            "SELECT v.relative_path, a.original_name
             FROM asset_versions v
             JOIN assets a ON a.id = v.asset_id
             WHERE v.asset_id = ?1 AND v.version_no = ?2",
            params![asset_id, version_no],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("查询待恢复版本失败：{e}"))?
        .ok_or_else(|| "指定的资料版本不存在。".to_string())?;
    let relative = Path::new(&relative_path);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
        || !relative.starts_with(".audit")
    {
        return Err("资料版本记录路径无效，拒绝恢复。".into());
    }
    let source = root.join(relative);
    let source_metadata =
        fs::symlink_metadata(&source).map_err(|e| format!("无法读取历史版本文件：{e}"))?;
    if source_metadata.file_type().is_symlink() || !source_metadata.is_file() {
        return Err("历史版本文件无效，拒绝恢复。".into());
    }
    let extension = Path::new(&original_name)
        .extension()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .ok_or("原始资料文件扩展名无效，无法恢复。")?;
    let temp_id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let temporary = root.join(".audit").join(format!(
        ".restore-{}-{temp_id}.{extension}",
        std::process::id()
    ));
    let mut source_file = File::open(&source).map_err(|e| format!("打开历史版本文件失败：{e}"))?;
    let mut temporary_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| format!("安全创建恢复临时文件失败：{e}"))?;
    if let Err(error) = std::io::copy(&mut source_file, &mut temporary_file) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("准备历史版本恢复文件失败：{error}"));
    }
    if let Err(error) = temporary_file.sync_all() {
        let _ = fs::remove_file(&temporary);
        return Err(format!("刷新历史版本恢复文件失败：{error}"));
    }
    drop(temporary_file);
    let result = create_asset_version(
        project_path,
        asset_id,
        temporary.to_str().ok_or("恢复临时文件路径编码无效。")?,
        &format!("恢复自版本 {version_no}"),
    );
    let _ = fs::remove_file(&temporary);
    result
}

const MAX_DIRECTORY_FILES: usize = 5000;
const MAX_DIRECTORY_DEPTH: usize = 32;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetBatchItem {
    pub source_path: String,
    pub result: Option<AssetImportResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetBatchResult {
    pub total: usize,
    pub imported: usize,
    pub duplicates: usize,
    pub referenced: usize,
    pub failed: usize,
    pub items: Vec<AssetBatchItem>,
}

fn collect_directory_files(
    directory: &Path,
    depth: usize,
    files: &mut Vec<Result<PathBuf, String>>,
) -> Result<(), String> {
    if depth > MAX_DIRECTORY_DEPTH {
        return Err(format!(
            "目录层级超过 {MAX_DIRECTORY_DEPTH} 层，已停止递归。"
        ));
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|e| format!("读取目录失败 {}：{e}", directory.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("枚举目录失败：{e}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if files.len() >= MAX_DIRECTORY_FILES {
            return Err(format!("目录文件数量超过 {MAX_DIRECTORY_FILES} 个上限。"));
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("读取文件属性失败 {}：{e}", path.display()))?;
        if metadata.file_type().is_symlink() {
            files.push(Err(format!("拒绝符号链接：{}", path.display())));
        } else if metadata.is_dir() {
            if entry.file_name() != ".audit" {
                collect_directory_files(&path, depth + 1, files)?;
            }
        } else if metadata.is_file() {
            files.push(Ok(path));
        }
    }
    Ok(())
}

pub fn import_assets_from_directory(
    project_path: &str,
    source_directory: &str,
    requested_category: &str,
    duplicate_policy: &str,
) -> Result<AssetBatchResult, String> {
    let root = project_root(project_path)?;
    let source = Path::new(source_directory);
    let metadata = fs::symlink_metadata(source).map_err(|e| format!("无法读取待导入目录：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("批量导入来源必须是普通目录，不能是符号链接。".into());
    }
    let source = source
        .canonicalize()
        .map_err(|e| format!("无法解析待导入目录：{e}"))?;
    if source.starts_with(root.join(".audit")) {
        return Err("不能将项目内部的 .audit 管理目录作为导入来源。".into());
    }
    let _ = category(requested_category)?;
    if !matches!(duplicate_policy, "skip" | "reference") {
        return Err("重复资料处理方式仅支持 skip 或 reference。".into());
    }
    let mut files = Vec::new();
    collect_directory_files(&source, 0, &mut files)?;
    let mut items = Vec::with_capacity(files.len());
    let mut imported = 0;
    let mut duplicates = 0;
    let mut referenced = 0;
    let mut failed = 0;
    for entry in files {
        match entry {
            Err(error) => {
                failed += 1;
                items.push(AssetBatchItem {
                    source_path: String::new(),
                    result: None,
                    error: Some(error),
                });
            }
            Ok(path) => {
                let source_path = path.to_string_lossy().to_string();
                match import_asset(project_path, &source_path, requested_category) {
                    Ok(result) => {
                        if result.status == "imported" {
                            imported += 1;
                        } else {
                            duplicates += 1;
                            if duplicate_policy == "reference" {
                                if let Some(existing_id) = result.duplicate_asset_id.as_deref() {
                                    match create_duplicate_reference(
                                        project_path,
                                        existing_id,
                                        &source_path,
                                        &result.sha256,
                                    ) {
                                        Ok(_) => referenced += 1,
                                        Err(error) => {
                                            failed += 1;
                                            items.push(AssetBatchItem {
                                                source_path,
                                                result: Some(result),
                                                error: Some(error),
                                            });
                                            continue;
                                        }
                                    }
                                }
                            }
                        }
                        items.push(AssetBatchItem {
                            source_path,
                            result: Some(result),
                            error: None,
                        });
                    }
                    Err(error) => {
                        failed += 1;
                        items.push(AssetBatchItem {
                            source_path,
                            result: None,
                            error: Some(error),
                        });
                    }
                }
            }
        }
    }
    Ok(AssetBatchResult {
        total: items.len(),
        imported,
        duplicates,
        referenced,
        failed,
        items,
    })
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetDuplicateReference {
    pub id: String,
    pub asset_id: String,
    pub source_name: String,
    pub source_path: String,
    pub sha256: String,
    pub created_at: String,
}

fn hash_source_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("无法读取重复资料：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut size = 0_u64;
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|e| format!("读取重复资料失败：{e}"))?;
        if count == 0 {
            break;
        }
        size = size.checked_add(count as u64).ok_or("文件大小溢出。")?;
        if size > MAX_IMPORT_BYTES {
            return Err("重复资料超过 512 MiB 校验上限。".into());
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn create_duplicate_reference(
    project_path: &str,
    asset_id: &str,
    source_path: &str,
    expected_sha256: &str,
) -> Result<AssetDuplicateReference, String> {
    let root = project_root(project_path)?;
    let source = Path::new(source_path);
    let metadata =
        fs::symlink_metadata(source).map_err(|e| format!("无法读取重复资料来源：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("重复资料引用来源必须是普通文件。".into());
    }
    let canonical_source = source
        .canonicalize()
        .map_err(|e| format!("无法解析重复资料来源：{e}"))?;
    let source_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .ok_or("无法识别重复资料文件名。")?
        .to_string();
    let actual_hash = hash_source_file(&canonical_source)?;
    if actual_hash != expected_sha256 {
        return Err("重复资料内容在校验期间发生变化，未建立引用。".into());
    }
    let connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|e| format!("打开项目数据库失败：{e}"))?;
    let stored_hash: String = connection
        .query_row(
            "SELECT sha256 FROM assets WHERE id = ?1 AND deleted_at IS NULL",
            [asset_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("读取目标资料失败：{e}"))?
        .ok_or_else(|| "引用目标资料不存在或已删除。".to_string())?;
    if stored_hash != actual_hash {
        return Err("来源文件与目标资料的当前内容哈希不一致，拒绝建立引用。".into());
    }
    let timestamp = now();
    let id = format!(
        "asset-ref-{}-{}",
        std::process::id(),
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
    );
    connection
        .execute(
            "INSERT OR IGNORE INTO asset_duplicate_references
             (id, asset_id, source_name, source_path, sha256, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                asset_id,
                source_name,
                canonical_source.to_string_lossy(),
                actual_hash,
                timestamp
            ],
        )
        .map_err(|e| format!("保存重复资料引用失败：{e}"))?;
    let record = connection
        .query_row(
            "SELECT id, asset_id, source_name, source_path, sha256, created_at
             FROM asset_duplicate_references WHERE asset_id = ?1 AND source_path = ?2",
            params![asset_id, canonical_source.to_string_lossy()],
            |row| {
                Ok(AssetDuplicateReference {
                    id: row.get(0)?,
                    asset_id: row.get(1)?,
                    source_name: row.get(2)?,
                    source_path: row.get(3)?,
                    sha256: row.get(4)?,
                    created_at: row.get(5)?,
                })
            },
        )
        .map_err(|e| format!("读取重复资料引用结果失败：{e}"))?;
    Ok(record)
}

pub fn list_duplicate_references(
    project_path: &str,
    asset_id: &str,
) -> Result<Vec<AssetDuplicateReference>, String> {
    let root = project_root(project_path)?;
    let connection = Connection::open(root.join(".audit").join("project.db"))
        .map_err(|e| format!("打开项目数据库失败：{e}"))?;
    let mut statement = connection
        .prepare(
            "SELECT id, asset_id, source_name, source_path, sha256, created_at
             FROM asset_duplicate_references WHERE asset_id = ?1 ORDER BY created_at DESC, id DESC",
        )
        .map_err(|e| format!("准备重复资料引用查询失败：{e}"))?;
    let rows = statement
        .query_map([asset_id], |row| {
            Ok(AssetDuplicateReference {
                id: row.get(0)?,
                asset_id: row.get(1)?,
                source_name: row.get(2)?,
                source_path: row.get(3)?,
                sha256: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(|e| format!("查询重复资料引用失败：{e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取重复资料引用失败：{e}"))
}

pub fn import_asset(
    project_path: &str,
    source_path: &str,
    requested_category: &str,
) -> Result<AssetImportResult, String> {
    let root = project_root(project_path)?;
    let source = Path::new(source_path);
    let metadata = fs::symlink_metadata(source).map_err(|e| format!("无法读取待导入文件：{e}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("仅允许导入普通文件，不允许符号链接或目录。".into());
    }
    let size = metadata.len();
    if size == 0 || size > MAX_IMPORT_BYTES {
        return Err("文件不能为空，且单文件不得超过 512 MiB。".into());
    }
    let name = source
        .file_name()
        .and_then(|v| v.to_str())
        .filter(|v| !v.trim().is_empty())
        .ok_or("无法识别源文件名。")?
        .to_string();
    let mut prefix = [0_u8; 8192];
    let mut probe = File::open(source).map_err(|e| format!("无法读取源文件：{e}"))?;
    let prefix_len = probe
        .read(&mut prefix)
        .map_err(|e| format!("读取文件签名失败：{e}"))?;
    let media_type = detect_media_type(source, &prefix[..prefix_len])?.to_string();
    let category = category(requested_category)?.to_string();

    let database = root.join(".audit").join("project.db");
    let mut connection =
        Connection::open(&database).map_err(|e| format!("打开项目数据库失败：{e}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("启动资料导入事务失败：{e}"))?;

    let assets_dir = root.join(".audit").join("assets");
    match fs::symlink_metadata(&assets_dir) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            return Err("资料存储目录无效。".into())
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&assets_dir).map_err(|e| format!("创建资料存储目录失败：{e}"))?;
        }
        Err(error) => return Err(format!("检查资料存储目录失败：{error}")),
    }

    let temp_id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let staging = assets_dir.join(format!(".import-{}-{temp_id}.tmp", std::process::id()));
    let hash = match hash_and_stage(source, &staging, size) {
        Ok(value) => value,
        Err(error) => {
            let _ = fs::remove_file(&staging);
            return Err(error);
        }
    };

    let duplicate: Option<(String, String)> = transaction
        .query_row(
            "SELECT id, original_name FROM assets WHERE sha256 = ?1 AND deleted_at IS NULL LIMIT 1",
            [&hash],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("检查重复资料失败：{e}"))?;
    if let Some((existing_id, _)) = duplicate {
        let _ = fs::remove_file(&staging);
        transaction
            .commit()
            .map_err(|e| format!("结束重复检测事务失败：{e}"))?;
        return Ok(AssetImportResult {
            status: "duplicate".into(),
            asset_id: None,
            original_name: name,
            relative_path: None,
            size_bytes: size,
            sha256: hash,
            media_type,
            category,
            duplicate_asset_id: Some(existing_id),
        });
    }

    let relative_path = format!(".audit/assets/{hash}");
    let destination = root.join(&relative_path);
    if destination.exists() {
        let _ = fs::remove_file(&staging);
        return Err("内容地址目标已存在但数据库无对应记录，拒绝覆盖并需进行完整性检查。".into());
    }
    if let Err(error) = fs::rename(&staging, &destination) {
        let _ = fs::remove_file(&staging);
        return Err(format!("发布原始资料失败：{error}"));
    }

    let timestamp = now();
    let id = format!(
        "asset-{}-{}",
        &hash[..16],
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
    );
    if let Err(error) = transaction.execute(
        "INSERT INTO assets (id, relative_path, original_name, media_type, size_bytes, sha256, category, imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, relative_path, name, media_type, size as i64, hash, category, timestamp],
    ) {
        let _ = fs::remove_file(&destination);
        return Err(format!("保存资料元数据失败，原始文件已回滚：{error}"));
    }
    let version_id = format!("{id}-v1");
    if let Err(error) = transaction.execute(
        "INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at)
         VALUES (?1, ?2, 1, ?3, ?4, ?5, '初始导入', ?6)",
        params![version_id, id, relative_path, size as i64, hash, timestamp],
    ) {
        let _ = fs::remove_file(&destination);
        return Err(format!("保存资料初始版本失败，原始文件已回滚：{error}"));
    }
    if let Err(error) = transaction.execute(
        "INSERT INTO search_assets(asset_id, title, body, updated_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            id,
            name,
            search_source(&name, &relative_path, &category),
            timestamp
        ],
    ) {
        let _ = fs::remove_file(&destination);
        return Err(format!("建立资料搜索索引失败，原始文件已回滚：{error}"));
    }
    crate::knowledge_store::append_change(
        &transaction,
        "资料导入",
        "asset",
        &id,
        &format!(
            "导入资料「{}」（{}，{} 字节）",
            name.chars().take(80).collect::<String>(),
            category,
            size
        ),
        "",
        "",
    )?;
    transaction.commit().map_err(|e| {
        let _ = fs::remove_file(&destination);
        format!("提交资料导入事务失败，原始文件已回滚：{e}")
    })?;

    Ok(AssetImportResult {
        status: "imported".into(),
        asset_id: Some(id),
        original_name: name,
        relative_path: Some(relative_path),
        size_bytes: size,
        sha256: hash,
        media_type,
        category,
        duplicate_asset_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);

    /// 与 `project_store` schema v5 一致的精简测试表结构（含 FTS5 外部内容表）。
    const CATALOG_SCHEMA: &str = "CREATE TABLE assets (id TEXT PRIMARY KEY, relative_path TEXT UNIQUE, original_name TEXT, media_type TEXT, size_bytes INTEGER, sha256 TEXT, category TEXT, metadata_json TEXT NOT NULL DEFAULT '{}', imported_at TEXT, deleted_at TEXT);
        CREATE TABLE asset_versions (id TEXT PRIMARY KEY, asset_id TEXT NOT NULL, version_no INTEGER NOT NULL, relative_path TEXT UNIQUE, size_bytes INTEGER, sha256 TEXT, note TEXT, created_at TEXT, UNIQUE(asset_id, version_no));
        CREATE TABLE asset_duplicate_references (id TEXT PRIMARY KEY NOT NULL, asset_id TEXT NOT NULL, source_name TEXT NOT NULL, source_path TEXT NOT NULL, sha256 TEXT NOT NULL, created_at TEXT NOT NULL, UNIQUE(asset_id, source_path));
        CREATE TABLE search_assets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            asset_id TEXT NOT NULL UNIQUE,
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
        END;";

    fn metadata_update(
        category: &str,
        tags: Vec<String>,
        source: &str,
        source_date: &str,
        responsible: &str,
        note: &str,
    ) -> AssetMetadataUpdate {
        AssetMetadataUpdate {
            category: category.into(),
            tags,
            source: source.into(),
            source_date: source_date.into(),
            responsible: responsible.into(),
            note: note.into(),
        }
    }

    fn fixture() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "apm-asset-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join(".audit")).unwrap();
        let db = Connection::open(root.join(".audit/project.db")).unwrap();
        db.execute_batch(CATALOG_SCHEMA).unwrap();
        drop(db);
        let source = root.with_extension("csv");
        fs::write(&source, b"evidence,amount\nA,100\n").unwrap();
        (root, source)
    }

    #[test]
    fn imports_text_file_and_preserves_original_bytes() {
        let (root, source) = fixture();
        let result =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        assert_eq!(result.status, "imported");
        assert_eq!(result.media_type, "text/csv");
        assert_eq!(
            fs::read(root.join(result.relative_path.unwrap())).unwrap(),
            fs::read(&source).unwrap()
        );
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn duplicate_content_is_reported_without_second_copy() {
        let (root, source) = fixture();
        let first = import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let second =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "专门").unwrap();
        assert_eq!(first.status, "imported");
        assert_eq!(second.status, "duplicate");
        assert_eq!(second.duplicate_asset_id, first.asset_id);
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn lists_imported_assets_with_initial_version_count() {
        let (root, source) = fixture();
        import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let assets = list_assets(root.to_str().unwrap()).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(
            assets[0].original_name,
            source.file_name().unwrap().to_string_lossy()
        );
        assert_eq!(assets[0].version_count, 1);
        assert_eq!(assets[0].category, "公共资料");
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn empty_asset_catalog_returns_empty_list() {
        let (root, source) = fixture();
        let assets = list_assets(root.to_str().unwrap()).unwrap();
        assert!(assets.is_empty());
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn creates_immutable_versions_and_lists_them_newest_first() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        fs::write(&source, b"evidence,amount\\nB,200\\n").unwrap();
        let second = add_asset_version(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            source.to_str().unwrap(),
            "补充凭证",
        )
        .unwrap();
        assert_eq!(second.version_no, 2);
        let versions = list_asset_versions(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
        )
        .unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].version_no, 2);
        assert_eq!(versions[0].note, "补充凭证");
        assert_eq!(versions[1].version_no, 1);
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn restoring_old_version_creates_a_new_version_without_overwriting_history() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let original_hash = imported.sha256;
        fs::write(&source, b"evidence,amount\\nB,200\\n").unwrap();
        add_asset_version(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            source.to_str().unwrap(),
            "更新",
        )
        .unwrap();
        let restored = restore_asset_version(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            1,
        )
        .unwrap();
        assert_eq!(restored.version_no, 3);
        assert_eq!(restored.sha256, original_hash);
        assert_eq!(restored.note, "恢复自版本 1");
        let versions = list_asset_versions(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
        )
        .unwrap();
        assert_eq!(versions.len(), 3);
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn refuses_version_with_different_media_type() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let other = root.with_extension("txt");
        fs::write(&other, b"not csv").unwrap();
        assert!(add_asset_version(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            other.to_str().unwrap(),
            "类型不匹配",
        )
        .is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(other).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn recursively_imports_supported_files_and_reports_unsupported_files() {
        let (root, source) = fixture();
        let batch = root.with_extension("batch");
        fs::create_dir_all(batch.join("nested")).unwrap();
        fs::write(batch.join("one.csv"), b"account,amount\\nA,10\\n").unwrap();
        fs::write(
            batch.join("nested").join("two.csv"),
            b"account,amount\\nB,20\\n",
        )
        .unwrap();
        fs::write(batch.join("ignored.exe"), b"MZ").unwrap();
        let report = import_assets_from_directory(
            root.to_str().unwrap(),
            batch.to_str().unwrap(),
            "公共",
            "skip",
        )
        .unwrap();
        assert_eq!(report.total, 3);
        assert_eq!(report.imported, 2);
        assert_eq!(report.duplicates, 0);
        assert_eq!(report.failed, 1);
        assert!(report.items.iter().any(|item| item.error.is_some()));
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&batch);
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn refuses_project_internal_audit_directory_as_batch_source() {
        let (root, source) = fixture();
        let audit = root.join(".audit");
        assert!(import_assets_from_directory(
            root.to_str().unwrap(),
            audit.to_str().unwrap(),
            "公共",
            "skip",
        )
        .is_err());
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[cfg(unix)]
    #[test]
    fn batch_import_reports_and_skips_symlinks() {
        use std::os::unix::fs::symlink;
        let (root, source) = fixture();
        let batch = root.with_extension("batch");
        fs::create_dir_all(&batch).unwrap();
        symlink(&source, batch.join("linked.csv")).unwrap();
        let report = import_assets_from_directory(
            root.to_str().unwrap(),
            batch.to_str().unwrap(),
            "公共",
            "skip",
        )
        .unwrap();
        assert_eq!(report.total, 1);
        assert_eq!(report.failed, 1);
        assert!(report.items[0]
            .error
            .as_deref()
            .unwrap()
            .contains("符号链接"));
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&batch);
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn creates_verified_duplicate_reference_without_copying_file() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let reference = create_duplicate_reference(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            source.to_str().unwrap(),
            &imported.sha256,
        )
        .unwrap();
        assert_eq!(
            reference.source_name,
            source.file_name().unwrap().to_string_lossy()
        );
        let references = list_duplicate_references(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
        )
        .unwrap();
        assert_eq!(references.len(), 1);
        assert_eq!(references[0].sha256, imported.sha256);
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn duplicate_reference_is_idempotent_for_same_source_path() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let first = create_duplicate_reference(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            source.to_str().unwrap(),
            &imported.sha256,
        )
        .unwrap();
        let second = create_duplicate_reference(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            source.to_str().unwrap(),
            &imported.sha256,
        )
        .unwrap();
        assert_eq!(first.id, second.id);
        let references = list_duplicate_references(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
        )
        .unwrap();
        assert_eq!(references.len(), 1);
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn refuses_duplicate_reference_when_source_hash_changed() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        fs::write(&source, b"different content").unwrap();
        assert!(create_duplicate_reference(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            source.to_str().unwrap(),
            &imported.sha256,
        )
        .is_err());
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn asset_metadata_round_trips_tags_source_and_note() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let saved = update_asset_metadata(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            &metadata_update(
                "专门",
                vec!["重点".into(), "资金".into()],
                "银行提供",
                "2026-12-20",
                "张三",
                "核对原件",
            ),
        )
        .unwrap();
        assert_eq!(saved.category, "专门资料");
        assert_eq!(saved.tags, vec!["资金", "重点"]);
        assert_eq!(saved.source, "银行提供");
        assert_eq!(saved.source_date, "2026-12-20");
        assert_eq!(saved.responsible, "张三");
        assert_eq!(saved.note, "核对原件");
        let loaded = get_asset_metadata(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
        )
        .unwrap();
        assert_eq!(loaded, saved);
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn asset_metadata_update_preserves_unknown_json_fields() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        connection
            .execute(
                "UPDATE assets SET metadata_json = '{\"legacyField\":\"keep\"}' WHERE id = ?1",
                [imported.asset_id.as_deref().unwrap()],
            )
            .unwrap();
        drop(connection);
        update_asset_metadata(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            &metadata_update("公共", vec![], "", "", "", ""),
        )
        .unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        let raw: String = connection
            .query_row(
                "SELECT metadata_json FROM assets WHERE id = ?1",
                [imported.asset_id.as_deref().unwrap()],
                |row| row.get(0),
            )
            .unwrap();
        assert!(raw.contains("legacyField"));
        drop(connection);
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn asset_metadata_rejects_invalid_category_and_excessive_tags() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        assert!(update_asset_metadata(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            &metadata_update("../escape", vec![], "", "", "", ""),
        )
        .is_err());
        let tags = (0..31)
            .map(|index| format!("tag-{index}"))
            .collect::<Vec<_>>();
        assert!(update_asset_metadata(
            root.to_str().unwrap(),
            imported.asset_id.as_deref().unwrap(),
            &metadata_update("公共", tags, "", "", "", ""),
        )
        .is_err());
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn asset_metadata_rejects_missing_asset() {
        let (root, source) = fixture();
        assert!(get_asset_metadata(root.to_str().unwrap(), "missing").is_err());
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rejects_extension_signature_mismatch() {
        let (root, source) = fixture();
        let fake = root.with_extension("pdf");
        fs::write(&fake, b"not a pdf").unwrap();
        assert!(import_asset(root.to_str().unwrap(), fake.to_str().unwrap(), "公共").is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(fake).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rejects_unsupported_extension_and_invalid_category() {
        let (root, source) = fixture();
        let unsupported = root.with_extension("exe");
        fs::write(&unsupported, b"MZ").unwrap();
        assert!(import_asset(
            root.to_str().unwrap(),
            unsupported.to_str().unwrap(),
            "公共"
        )
        .is_err());
        assert!(import_asset(
            root.to_str().unwrap(),
            source.to_str().unwrap(),
            "../escape"
        )
        .is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(unsupported).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rejects_empty_files() {
        let (root, source) = fixture();
        let empty = root.with_extension("txt");
        fs::write(&empty, b"").unwrap();
        assert!(import_asset(root.to_str().unwrap(), empty.to_str().unwrap(), "未分类").is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(empty).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_source_symlinks() {
        use std::os::unix::fs::symlink;
        let (root, source) = fixture();
        let link = root.with_extension("link");
        symlink(&source, &link).unwrap();
        assert!(import_asset(root.to_str().unwrap(), link.to_str().unwrap(), "公共").is_err());
        fs::remove_file(link).unwrap();
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rejects_uninitialized_project_directory() {
        let root = std::env::temp_dir().join(format!(
            "apm-no-project-{}",
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        let source = root.with_extension("txt");
        fs::write(&source, b"hello").unwrap();
        assert!(import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").is_err());
        fs::remove_file(source).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rejects_invalid_utf8_text_payload() {
        let (root, source) = fixture();
        let invalid = root.with_extension("txt");
        fs::write(&invalid, [0xff, 0xfe, 0xfd]).unwrap();
        assert!(import_asset(root.to_str().unwrap(), invalid.to_str().unwrap(), "公共").is_err());
        fs::remove_file(source).unwrap();
        fs::remove_file(invalid).unwrap();
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn bulk_metadata_updates_category_and_tags_for_multiple_assets() {
        let (root, _) = fixture();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        for id in ["asset-a", "asset-b"] {
            connection.execute(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at)
                 VALUES (?1, ?2, ?3, 1, ?4, '未分类', '{\"source\":\"被审计单位\"}', 'now')",
                params![id, format!("assets/{id}.txt"), format!("{id}.txt"), "a".repeat(64)],
            ).unwrap();
        }
        drop(connection);
        let updated = bulk_update_asset_metadata(
            root.to_str().unwrap(),
            &["asset-a".into(), "asset-b".into()],
            "公共",
            &["重点".into(), "银行".into()],
        )
        .unwrap();
        assert_eq!(updated, 2);
        let first = get_asset_metadata(root.to_str().unwrap(), "asset-a").unwrap();
        assert_eq!(first.category, "公共资料");
        assert_eq!(first.tags, vec!["重点", "银行"]);
        assert_eq!(first.source, "被审计单位");
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn bulk_metadata_deduplicates_asset_ids() {
        let (root, _) = fixture();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at)
             VALUES ('asset-a', 'assets/a.txt', 'a.txt', 1, ?1, '未分类', '{}', 'now')",
            ["a".repeat(64)],
        ).unwrap();
        drop(connection);
        assert_eq!(
            bulk_update_asset_metadata(
                root.to_str().unwrap(),
                &["asset-a".into(), "asset-a".into()],
                "公共",
                &[]
            )
            .unwrap(),
            1
        );
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn bulk_metadata_rolls_back_when_any_asset_is_missing() {
        let (root, _) = fixture();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at)
             VALUES ('asset-a', 'assets/a.txt', 'a.txt', 1, ?1, '未分类', '{}', 'now')",
            ["a".repeat(64)],
        ).unwrap();
        drop(connection);
        assert!(bulk_update_asset_metadata(
            root.to_str().unwrap(),
            &["asset-a".into(), "missing".into()],
            "公共",
            &[]
        )
        .is_err());
        assert_eq!(
            get_asset_metadata(root.to_str().unwrap(), "asset-a")
                .unwrap()
                .category,
            "未分类"
        );
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn bulk_metadata_rejects_empty_selection_and_more_than_500_assets() {
        let (root, _) = fixture();
        assert!(bulk_update_asset_metadata(root.to_str().unwrap(), &[], "公共", &[]).is_err());
        let ids = (0..501).map(|n| format!("asset-{n}")).collect::<Vec<_>>();
        assert!(bulk_update_asset_metadata(root.to_str().unwrap(), &ids, "公共", &[]).is_err());
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn bulk_metadata_rejects_invalid_tags() {
        let (root, _) = fixture();
        assert!(bulk_update_asset_metadata(
            root.to_str().unwrap(),
            &["asset-a".into()],
            "公共",
            &[" ".into()]
        )
        .is_err());
        assert!(bulk_update_asset_metadata(
            root.to_str().unwrap(),
            &["asset-a".into()],
            "公共",
            &["t".repeat(41)]
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn bulk_metadata_rejects_invalid_category() {
        let (root, _) = fixture();
        assert!(bulk_update_asset_metadata(
            root.to_str().unwrap(),
            &["asset-a".into()],
            "未知分类",
            &[]
        )
        .is_err());
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn exports_asset_manifest_with_versions_metadata_and_sha256() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let manifest = export_asset_manifest(root.to_str().unwrap()).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        assert_eq!(parsed["manifest"]["assetCount"], 1);
        assert_eq!(
            parsed["manifest"]["payloadSha256"].as_str().unwrap().len(),
            64
        );
        assert_eq!(
            parsed["payload"]["assets"][0]["asset"]["id"],
            imported.asset_id.unwrap()
        );
        crate::test_support::remove_dir_all_retry(&root);
    }
    #[test]
    fn compares_text_asset_versions_with_line_diff() {
        let (root, _) = fixture();
        fs::create_dir_all(root.join("versions")).unwrap();
        fs::write(root.join("versions/v1.txt"), "opening\n100\nclosing\n").unwrap();
        fs::write(
            root.join("versions/v2.txt"),
            "opening\n120\nclosing\nreviewed\n",
        )
        .unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at)
             VALUES ('asset-1', 'assets/a.txt', 'a.txt', 1, ?1, '未分类', '{}', 'now')",
            ["a".repeat(64)],
        ).unwrap();
        for (id, number, path, size, hash) in [
            ("v1", 1, "versions/v1.txt", 20, "b".repeat(64)),
            ("v2", 2, "versions/v2.txt", 30, "c".repeat(64)),
        ] {
            connection.execute(
                "INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at)
                 VALUES (?1, 'asset-1', ?2, ?3, ?4, ?5, '', 'now')",
                params![id, number, path, size, hash],
            ).unwrap();
        }
        drop(connection);
        let diff = compare_asset_versions(root.to_str().unwrap(), "asset-1", 1, 2).unwrap();
        assert!(diff.text_comparable);
        assert_eq!(diff.added_lines, 2);
        assert_eq!(diff.removed_lines, 1);
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rejects_comparing_same_or_zero_asset_version() {
        let (root, _) = fixture();
        assert!(compare_asset_versions(root.to_str().unwrap(), "asset-1", 0, 1).is_err());
        assert!(compare_asset_versions(root.to_str().unwrap(), "asset-1", 1, 1).is_err());
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn refuses_asset_version_paths_containing_symlinks() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let (root, _) = fixture();
            fs::create_dir_all(root.join("versions")).unwrap();
            let outside = root.with_extension("outside");
            fs::write(&outside, "secret").unwrap();
            symlink(&outside, root.join("versions/v1.txt")).unwrap();
            fs::write(root.join("versions/v2.txt"), "safe").unwrap();
            let connection = Connection::open(root.join(".audit/project.db")).unwrap();
            connection.execute(
                "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at)
                 VALUES ('asset-1', 'assets/a.txt', 'a.txt', 1, ?1, '未分类', '{}', 'now')",
                ["a".repeat(64)],
            ).unwrap();
            connection.execute(
                "INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at)
                 VALUES ('v1', 'asset-1', 1, 'versions/v1.txt', 6, ?1, '', 'now')",
                ["b".repeat(64)],
            ).unwrap();
            connection.execute(
                "INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at)
                 VALUES ('v2', 'asset-1', 2, 'versions/v2.txt', 4, ?1, '', 'now')",
                ["c".repeat(64)],
            ).unwrap();
            drop(connection);
            assert!(compare_asset_versions(root.to_str().unwrap(), "asset-1", 1, 2).is_err());
            fs::remove_file(root.join("versions/v1.txt")).unwrap();
            fs::remove_file(outside).unwrap();
            crate::test_support::remove_dir_all_retry(&root);
        }
    }

    #[test]
    fn compares_large_asset_versions_by_hash_and_size_only() {
        let (root, _) = fixture();
        fs::create_dir_all(root.join("versions")).unwrap();
        fs::write(root.join("versions/v1.txt"), vec![b'a'; 1024 * 1024 + 1]).unwrap();
        fs::write(root.join("versions/v2.txt"), vec![b'b'; 1024 * 1024 + 1]).unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        connection.execute(
            "INSERT INTO assets (id, relative_path, original_name, size_bytes, sha256, category, metadata_json, imported_at)
             VALUES ('asset-1', 'assets/a.txt', 'a.txt', 1, ?1, '未分类', '{}', 'now')",
            ["a".repeat(64)],
        ).unwrap();
        for (id, number, path, hash) in [
            ("v1", 1, "versions/v1.txt", "b".repeat(64)),
            ("v2", 2, "versions/v2.txt", "c".repeat(64)),
        ] {
            connection.execute(
                "INSERT INTO asset_versions (id, asset_id, version_no, relative_path, size_bytes, sha256, note, created_at)
                 VALUES (?1, 'asset-1', ?2, ?3, 1048577, ?4, '', 'now')",
                params![id, number, path, hash],
            ).unwrap();
        }
        drop(connection);
        let diff = compare_asset_versions(root.to_str().unwrap(), "asset-1", 1, 2).unwrap();
        assert!(!diff.text_comparable);
        assert_eq!(diff.from_size_bytes, 1048577);
        crate::test_support::remove_dir_all_retry(&root);
    }

    // ── U5：资料全文检索 / 索引重建 / 归档排序键 ─────────────────────────

    #[test]
    fn import_writes_search_index_entry_and_finds_by_keyword() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let asset_id = imported.asset_id.unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        let indexed: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM search_assets WHERE asset_id = ?1",
                [&asset_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(indexed, 1);
        drop(connection);
        // fixture 文件名即 <临时目录名>.csv；用文件名中的检索词命中，并验证 2 字符阈值。
        let name = imported.original_name.clone();
        let keyword: String = name.chars().take(10).collect();
        let found = search_assets(root.to_str().unwrap(), &keyword).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, asset_id);
        assert_eq!(found[0].original_name, name);
        assert!(search_assets(
            root.to_str().unwrap(),
            &name.chars().take(1).collect::<String>()
        )
        .unwrap()
        .is_empty());
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rebuild_asset_search_index_repairs_missing_and_stale_rows() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let asset_id = imported.asset_id.unwrap();
        {
            let connection = Connection::open(root.join(".audit/project.db")).unwrap();
            connection.execute("DELETE FROM search_assets", []).unwrap();
        }
        let name = imported.original_name.clone();
        let keyword: String = name.chars().take(10).collect();
        assert!(search_assets(root.to_str().unwrap(), &keyword)
            .unwrap()
            .is_empty());
        let count = rebuild_asset_search_index(root.to_str().unwrap()).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            search_assets(root.to_str().unwrap(), &keyword)
                .unwrap()
                .len(),
            1
        );

        // 篡改标题模拟旧版本索引漂移：重建后按新名称可检索。
        {
            let connection = Connection::open(root.join(".audit/project.db")).unwrap();
            connection.execute("UPDATE search_assets SET title = '旧标题', body = '旧正文' WHERE asset_id = ?1", [&asset_id]).unwrap();
        }
        rebuild_asset_search_index(root.to_str().unwrap()).unwrap();
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        let (title, body): (String, String) = connection
            .query_row(
                "SELECT title, body FROM search_assets WHERE asset_id = ?1",
                [&asset_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(title, name);
        assert!(body.contains(&name));
        assert!(body.contains("公共资料"));
        drop(connection);
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn search_index_drops_rows_for_removed_assets_and_keeps_other_entities() {
        let (root, source) = fixture();
        let imported =
            import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        let asset_id = imported.asset_id.unwrap();
        {
            let connection = Connection::open(root.join(".audit/project.db")).unwrap();
            connection
                .execute("DELETE FROM assets WHERE id = ?1", [&asset_id])
                .unwrap();
            // 模拟另一实体的索引行：重建只应清理资产行，不应触碰它。
            connection.execute_batch("CREATE TABLE IF NOT EXISTS other_entity_index (id INTEGER PRIMARY KEY, note TEXT); INSERT INTO other_entity_index(note) VALUES('保留');").unwrap();
        }
        let count = rebuild_asset_search_index(root.to_str().unwrap()).unwrap();
        assert_eq!(count, 0);
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        let remaining: i64 = connection
            .query_row("SELECT COUNT(*) FROM search_assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
        let other: i64 = connection
            .query_row("SELECT COUNT(*) FROM other_entity_index", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(other, 1);
        drop(connection);
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn rebuild_search_index_is_idempotent() {
        let (root, source) = fixture();
        import_asset(root.to_str().unwrap(), source.to_str().unwrap(), "公共").unwrap();
        assert_eq!(
            rebuild_asset_search_index(root.to_str().unwrap()).unwrap(),
            1
        );
        assert_eq!(
            rebuild_asset_search_index(root.to_str().unwrap()).unwrap(),
            1
        );
        let connection = Connection::open(root.join(".audit/project.db")).unwrap();
        let rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM search_assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 1);
        let fts_rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM search_assets_fts", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(fts_rows, 1);
        drop(connection);
        crate::test_support::remove_dir_all_retry(&root);
    }

    #[test]
    fn archive_sort_key_orders_numerically_and_normalizes_paths() {
        let mut samples = vec!["卷宗10", "卷宗2", "A\\b.txt", "a/B.TXT", " 卷宗1"];
        samples.sort_by_key(|name| archive_sort_key(name));
        // 空白与大小写不影响顺序；Windows 反斜杠与正斜杠等价；数字按数值排序。
        assert_eq!(
            samples,
            vec!["A\\b.txt", "a/B.TXT", " 卷宗1", "卷宗2", "卷宗10"]
        );
        assert_eq!(archive_sort_key("A\\b.txt"), archive_sort_key("a/B.TXT"));
        assert_eq!(archive_sort_key("卷宗02号"), archive_sort_key("卷宗2号"));
    }

    #[test]
    fn recognizes_legacy_office_and_wps_compound_documents() {
        let ole = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
        for (name, expected) in [
            ("old.doc", "application/msword"),
            ("old.xls", "application/vnd.ms-excel"),
            ("old.ppt", "application/vnd.ms-powerpoint"),
            ("audit.wps", "application/vnd.kingsoft.wps"),
            ("audit.et", "application/vnd.kingsoft.et"),
            ("audit.dps", "application/vnd.kingsoft.dps"),
        ] {
            assert_eq!(detect_media_type(Path::new(name), &ole).unwrap(), expected);
        }
    }

    #[test]
    fn recognizes_modern_office_and_wps_zip_containers() {
        let zip = b"PK\x03\x04";
        for (name, expected) in [
            (
                "new.docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            ),
            (
                "new.xlsx",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            ),
            (
                "new.pptx",
                "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            ),
            ("new.xlsm", "application/vnd.ms-excel.sheet.macroEnabled.12"),
            (
                "new.ppsx",
                "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            ),
            ("new.wps", "application/vnd.kingsoft.wps"),
            ("new.et", "application/vnd.kingsoft.et"),
            ("new.dps", "application/vnd.kingsoft.dps"),
        ] {
            assert_eq!(detect_media_type(Path::new(name), zip).unwrap(), expected);
        }
    }

    #[test]
    fn rejects_office_extension_with_wrong_container_signature() {
        for name in [
            "file.doc",
            "file.docx",
            "file.xls",
            "file.xlsx",
            "file.ppt",
            "file.pptx",
            "file.wps",
            "file.et",
            "file.dps",
        ] {
            assert!(
                detect_media_type(Path::new(name), b"not an office document").is_err(),
                "{name}"
            );
        }
    }
}
