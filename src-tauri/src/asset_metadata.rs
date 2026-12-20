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
    requested_category: &str,
    tags: &[String],
    source: &str,
    source_date: &str,
    responsible: &str,
    note: &str,
) -> Result<AssetMetadataRecord, String> {
    let category = category(requested_category)?.to_string();
    if tags.len() > 30
        || tags.iter().any(|tag| tag.trim().is_empty() || tag.chars().count() > 40)
        || source.chars().count() > 160
        || source_date.chars().count() > 40
        || responsible.chars().count() > 120
        || note.chars().count() > 2000
    {
        return Err("资料标签或来源、日期、责任人、备注字段超出长度限制。".into());
    }
    let mut unique_tags = std::collections::BTreeSet::new();
    for tag in tags {
        unique_tags.insert(tag.trim().to_string());
    }

    let root = project_root(project_path)?;
    let database = root.join(".audit").join("project.db");
    let mut connection =
        Connection::open(database).map_err(|error| format!("打开项目数据库失败：{error}"))?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("启动资料元数据事务失败：{error}"))?;
    let existing: String = transaction
        .query_row(
            "SELECT metadata_json FROM assets WHERE id = ?1 AND deleted_at IS NULL",
            [asset_id],
            |row| row.get(0),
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
    object.insert("source".into(), serde_json::Value::String(source.trim().into()));
    object.insert(
        "sourceDate".into(),
        serde_json::Value::String(source_date.trim().into()),
    );
    object.insert(
        "responsible".into(),
        serde_json::Value::String(responsible.trim().into()),
    );
    object.insert("note".into(), serde_json::Value::String(note.trim().into()));
    let serialized =
        serde_json::to_string(&metadata).map_err(|error| format!("序列化资料元数据失败：{error}"))?;
    transaction
        .execute(
            "UPDATE assets SET category = ?1, metadata_json = ?2
             WHERE id = ?3 AND deleted_at IS NULL",
            params![category, serialized, asset_id],
        )
        .map_err(|error| format!("更新资料元数据失败：{error}"))?;
    transaction
        .commit()
        .map_err(|error| format!("提交资料元数据事务失败：{error}"))?;
    parse_asset_metadata(category, &serialized)
}

