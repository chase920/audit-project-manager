use crate::{
    anomaly_store, asset_store, audit_log_store, backup_store, deliverable_store, project_store,
    search_store, sql_store,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(1);

struct TestTempDir(PathBuf);
impl TestTempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "apm-integration-{}-{}",
            std::process::id(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cross_module_audit_workflow_survives_backup_and_restore() {
    let temp = TestTempDir::new();
    let project_root = temp.path().join("audit-project");
    let project_path = project_root.to_string_lossy().into_owned();
    fs::create_dir_all(&project_root).unwrap();
    project_store::initialize_project(
        &project_path,
        "round9-integration",
        "第九轮跨模块集成验收",
        Some("2026"),
        "SQLite",
        &[],
    )
    .unwrap();

    let source = temp.path().join("evidence.txt");
    fs::write(&source, "round9-marker 原始证据内容").unwrap();
    let imported =
        asset_store::import_asset(&project_path, source.to_str().unwrap(), "公共资料").unwrap();
    let asset_id = imported.asset_id.expect("资料导入应返回资产 ID");

    let sql = sql_store::create_sql_script(
        &project_path,
        "round9-marker SQL 脚本",
        "SQLite",
        "核查",
        "SELECT 'round9-marker' AS audit_marker;",
    )
    .unwrap();

    let log = audit_log_store::create_audit_log(
        &project_path,
        &audit_log_store::AuditLogInput {
            log_date: "2026-12-21".into(),
            title: "round9-marker 检查日志".into(),
            category: "数据核查".into(),
            tags: vec!["round9".into()],
            body_markdown: "已核对 round9-marker 原始证据。".into(),
        },
    )
    .unwrap();

    let anomaly = anomaly_store::create_anomaly(
        &project_path,
        &anomaly_store::AnomalyInput {
            issue_number: "R9-001".into(),
            title: "round9-marker 异常事项".into(),
            category: "资料差异".into(),
            description: "跨模块回归测试异常描述".into(),
            occurrence_date: "2026-12-21".into(),
            assigned_to: "integration-test".into(),
        },
    )
    .unwrap();
    anomaly_store::link_anomaly_evidence(
        &project_path,
        &anomaly.id,
        "asset",
        &asset_id,
        "supports",
    )
    .unwrap();

    let template = deliverable_store::save_template(
        &project_path,
        &deliverable_store::DeliverableTemplateInput {
            id: None,
            name: "round9-marker 成果模板".into(),
            output_format: "markdown".into(),
            template_content: "# round9-marker 成果草稿".into(),
        },
    )
    .unwrap();
    let draft = deliverable_store::create_draft(
        &project_path,
        &deliverable_store::CreateDraftInput {
            template_id: template.id,
            title: "round9-marker 审计成果".into(),
            body_markdown: String::new(),
            sources: vec![
                deliverable_store::DeliverableSourceInput {
                    source_type: "asset".into(),
                    source_id: asset_id.clone(),
                    field_path: "metadata".into(),
                },
                deliverable_store::DeliverableSourceInput {
                    source_type: "log".into(),
                    source_id: log.id,
                    field_path: "bodyMarkdown".into(),
                },
            ],
        },
    )
    .unwrap();
    deliverable_store::transition_draft(
        &project_path,
        &draft.id,
        "reviewed",
        "integration-test",
        "跨模块来源已复核",
    )
    .unwrap();
    deliverable_store::transition_draft(
        &project_path,
        &draft.id,
        "confirmed",
        "integration-test",
        "跨模块来源确认",
    )
    .unwrap();
    assert_eq!(
        deliverable_store::list_status_history(&project_path, &draft.id)
            .unwrap()
            .len(),
        2
    );

    search_store::rebuild_search_index(&project_path).unwrap();
    let hits = search_store::search_project(&project_path, "round9-marker", 20).unwrap();
    assert!(hits.iter().any(|hit| hit.entity_type == "sql"));
    assert!(hits.iter().any(|hit| hit.entity_type == "anomaly"));

    let backup_path = temp.path().join("project-backup");
    backup_store::backup_project(&project_path, backup_path.to_str().unwrap()).unwrap();
    backup_store::verify_backup(backup_path.to_str().unwrap()).unwrap();

    let restored_path = temp.path().join("restored-project");
    backup_store::restore_project(
        backup_path.to_str().unwrap(),
        restored_path.to_str().unwrap(),
    )
    .unwrap();
    let restored = restored_path.to_string_lossy().into_owned();
    project_store::open_project(&restored).unwrap();
    assert_eq!(asset_store::list_assets(&restored).unwrap().len(), 1);
    assert_eq!(
        anomaly_store::get_anomaly(&restored, &anomaly.id)
            .unwrap()
            .issue_number,
        "R9-001"
    );
    assert_eq!(
        deliverable_store::get_draft(&restored, &draft.id)
            .unwrap()
            .status,
        "confirmed"
    );
    let restored_hits = search_store::search_project(&restored, "round9-marker", 20).unwrap();
    assert!(restored_hits.iter().any(|hit| hit.entity_type == "sql"));
    assert!(!sql.id.is_empty());
}
