use crate::project_backup::{create_backup, restore_backup};
use crate::project_store;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const MANIFEST: &str = ".audit-backup-manifest.json";

struct Fixture {
    temp: TempDir,
    project: PathBuf,
    backup_parent: PathBuf,
    restore_parent: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let backup_parent = temp.path().join("backups");
        let restore_parent = temp.path().join("restores");
        fs::create_dir_all(&backup_parent).unwrap();
        fs::create_dir_all(&restore_parent).unwrap();
        project_store::create_project(&project, name).unwrap();
        Self { temp, project, backup_parent, restore_parent }
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> PathBuf {
        let target = self.project.join(relative);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, bytes).unwrap();
        target
    }

    fn backup(&self) -> PathBuf {
        PathBuf::from(create_backup(&self.project, &self.backup_parent).unwrap().path)
    }

    fn restore(&self, backup: &Path) -> PathBuf {
        PathBuf::from(restore_backup(backup, &self.restore_parent).unwrap().path)
    }

    fn assert_round_trip(&self, relative: &str, expected: &[u8]) {
        self.write(relative, expected);
        let backup = self.backup();
        let restored = self.restore(&backup);
        assert_eq!(fs::read(restored.join(relative)).unwrap(), expected);
    }
}

fn count_files(root: &Path) -> usize {
    fn visit(path: &Path, count: &mut usize) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let metadata = entry.file_type().unwrap();
            if metadata.is_dir() {
                visit(&entry.path(), count);
            } else if metadata.is_file() {
                *count += 1;
            }
        }
    }
    let mut count = 0;
    visit(root, &mut count);
    count
}

fn read_manifest(backup: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(backup.join(MANIFEST)).unwrap()).unwrap()
}

fn write_manifest(backup: &Path, value: &serde_json::Value) {
    fs::write(backup.join(MANIFEST), serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

#[test]
fn matrix_round_trips_plain_text() {
    let fixture = Fixture::new("文本往返");
    fixture.assert_round_trip("底稿.txt", "审计底稿内容".as_bytes());
}

#[test]
fn matrix_round_trips_utf8_chinese_names() {
    let fixture = Fixture::new("中文名称");
    fixture.assert_round_trip("01_调阅资料/公共/天津分部/银行流水.csv", "日期,金额\n2026-12-01,100".as_bytes());
}

#[test]
fn matrix_round_trips_nested_directories() {
    let fixture = Fixture::new("多级目录");
    fixture.assert_round_trip("a/b/c/d/e/f/nested.txt", b"nested");
}

#[test]
fn matrix_round_trips_empty_files() {
    let fixture = Fixture::new("空文件");
    fixture.assert_round_trip("empty.bin", b"");
}

#[test]
fn matrix_round_trips_binary_bytes() {
    let fixture = Fixture::new("二进制文件");
    fixture.assert_round_trip("raw.bin", &[0, 1, 2, 3, 127, 128, 254, 255]);
}

#[test]
fn matrix_round_trips_null_bytes() {
    let fixture = Fixture::new("空字节");
    fixture.assert_round_trip("payload.dat", b"\0\0\0abc\0");
}

#[test]
fn matrix_round_trips_line_endings() {
    let fixture = Fixture::new("换行符");
    fixture.assert_round_trip("line-endings.txt", b"one\r\ntwo\nthree\r");
}

#[test]
fn matrix_round_trips_large_fixture() {
    let fixture = Fixture::new("大文件样本");
    let payload = (0..=255).cycle().take(1024 * 1024).collect::<Vec<_>>();
    fixture.assert_round_trip("large.bin", &payload);
}

#[test]
fn matrix_round_trips_multiple_extensions() {
    let fixture = Fixture::new("多格式");
    let files = [
        ("a.pdf", b"%PDF-1.7".as_slice()),
        ("b.csv", b"a,b\n1,2".as_slice()),
        ("c.sql", b"SELECT 1;".as_slice()),
        ("d.docx", b"PK\x03\x04".as_slice()),
        ("e.xlsx", b"PK\x03\x04".as_slice()),
        ("f.json", b"{\"ok\":true}".as_slice()),
    ];
    for (name, bytes) in files {
        fixture.write(name, bytes);
    }
    let backup = fixture.backup();
    let restored = fixture.restore(&backup);
    for (name, bytes) in files {
        assert_eq!(fs::read(restored.join(name)).unwrap(), bytes);
    }
}

#[test]
fn matrix_preserves_duplicate_names_in_separate_folders() {
    let fixture = Fixture::new("重复文件名");
    fixture.write("部门甲/result.csv", "甲".as_bytes());
    fixture.write("部门乙/result.csv", "乙".as_bytes());
    let restored = fixture.restore(&fixture.backup());
    assert_eq!(fs::read(restored.join("部门甲/result.csv")).unwrap(), "甲".as_bytes());
    assert_eq!(fs::read(restored.join("部门乙/result.csv")).unwrap(), "乙".as_bytes());
}

#[test]
fn matrix_preserves_hidden_user_files() {
    let fixture = Fixture::new("隐藏文件");
    fixture.assert_round_trip(".review-notes", b"private review note");
}

#[test]
fn matrix_preserves_dotfiles_in_nested_folders() {
    let fixture = Fixture::new("嵌套隐藏文件");
    fixture.assert_round_trip("config/.audit-local", b"not internal metadata");
}

#[test]
fn matrix_preserves_unicode_emoji_names() {
    let fixture = Fixture::new("表情文件名");
    fixture.assert_round_trip("资料/复核📄/结果✅.txt", b"done");
}

#[test]
fn matrix_preserves_spaces_and_parentheses() {
    let fixture = Fixture::new("空格括号");
    fixture.assert_round_trip("working papers/round (2)/final copy.txt", b"copy");
}

#[test]
fn matrix_preserves_plus_and_hash_characters_in_names() {
    let fixture = Fixture::new("特殊普通字符");
    fixture.assert_round_trip("reports/2026+Q4#1.csv", b"x");
}

#[test]
fn matrix_preserves_many_small_files() {
    let fixture = Fixture::new("大量小文件");
    for index in 0..180 {
        fixture.write(&format!("batch/{index:04}.txt"), index.to_string().as_bytes());
    }
    let backup = fixture.backup();
    let restored = fixture.restore(&backup);
    for index in 0..180 {
        assert_eq!(fs::read_to_string(restored.join(format!("batch/{index:04}.txt"))).unwrap(), index.to_string());
    }
}

#[test]
fn matrix_preserves_many_nested_files() {
    let fixture = Fixture::new("多层文件");
    for folder in 0..20 {
        for file in 0..5 {
            fixture.write(&format!("level-{folder}/evidence-{file}.txt"), format!("{folder}:{file}").as_bytes());
        }
    }
    let restored = fixture.restore(&fixture.backup());
    assert_eq!(count_files(&restored), 101);
}

#[test]
fn matrix_manifest_contains_file_sizes_and_hashes() {
    let fixture = Fixture::new("清单字段");
    fixture.write("evidence.txt", b"hash me");
    let manifest = read_manifest(&fixture.backup());
    let files = manifest["files"].as_array().unwrap();
    let item = files.iter().find(|entry| entry["path"] == "evidence.txt").unwrap();
    assert_eq!(item["size_bytes"], 7);
    assert_eq!(item["sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn matrix_manifest_lists_nested_paths_with_forward_slashes() {
    let fixture = Fixture::new("路径规范");
    fixture.write("one/two/three.txt", b"x");
    let manifest = read_manifest(&fixture.backup());
    let paths = manifest["files"].as_array().unwrap().iter()
        .map(|item| item["path"].as_str().unwrap()).collect::<Vec<_>>();
    assert!(paths.contains(&"one/two/three.txt"));
}

#[test]
fn matrix_manifest_has_supported_format_version() {
    let fixture = Fixture::new("格式版本");
    let manifest = read_manifest(&fixture.backup());
    assert_eq!(manifest["format_version"], 1);
}

#[test]
fn matrix_manifest_records_creation_timestamp() {
    let fixture = Fixture::new("创建时间");
    let manifest = read_manifest(&fixture.backup());
    assert!(manifest["created_at_unix_ms"].as_u64().is_some());
}

#[test]
fn matrix_restore_removes_backup_manifest_from_project_root() {
    let fixture = Fixture::new("清单不进入项目");
    let restored = fixture.restore(&fixture.backup());
    assert!(!restored.join(MANIFEST).exists());
}

#[test]
fn matrix_restore_preserves_original_project_database() {
    let fixture = Fixture::new("数据库恢复");
    let backup = fixture.backup();
    let restored = fixture.restore(&backup);
    assert!(restored.join(".audit/project.db").is_file());
}

#[test]
fn matrix_restore_produces_a_valid_project() {
    let fixture = Fixture::new("有效项目恢复");
    let restored = fixture.restore(&fixture.backup());
    let report = crate::project_insights::integrity(&restored).unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
}

#[test]
fn matrix_backup_does_not_modify_source_file_contents() {
    let fixture = Fixture::new("源文件不变");
    let original = fixture.write("evidence.txt", b"unchanged");
    let before = fs::read(&original).unwrap();
    let _backup = fixture.backup();
    assert_eq!(fs::read(original).unwrap(), before);
}

#[test]
fn matrix_backup_does_not_remove_source_files() {
    let fixture = Fixture::new("源文件保留");
    let original = fixture.write("evidence.txt", b"keep");
    let _backup = fixture.backup();
    assert!(original.is_file());
}

#[test]
fn matrix_restore_does_not_modify_backup_contents() {
    let fixture = Fixture::new("备份只读");
    fixture.write("evidence.txt", b"stable");
    let backup = fixture.backup();
    let before = fs::read(backup.join("evidence.txt")).unwrap();
    let _restored = fixture.restore(&backup);
    assert_eq!(fs::read(backup.join("evidence.txt")).unwrap(), before);
}

#[test]
fn matrix_rejects_tampered_backup_file() {
    let fixture = Fixture::new("备份篡改");
    fixture.write("evidence.txt", b"original");
    let backup = fixture.backup();
    fs::write(backup.join("evidence.txt"), b"tampered").unwrap();
    let error = restore_backup(&backup, &fixture.restore_parent).unwrap_err();
    assert!(error.contains("校验失败") || error.contains("完整性"));
    assert_eq!(fs::read_dir(&fixture.restore_parent).unwrap().count(), 0);
}

#[test]
fn matrix_rejects_truncated_backup_file() {
    let fixture = Fixture::new("备份截断");
    fixture.write("evidence.bin", &[1, 2, 3, 4, 5, 6]);
    let backup = fixture.backup();
    fs::write(backup.join("evidence.bin"), &[1, 2]).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
    assert_eq!(fs::read_dir(&fixture.restore_parent).unwrap().count(), 0);
}

#[test]
fn matrix_rejects_missing_manifest() {
    let fixture = Fixture::new("缺少清单");
    let backup = fixture.backup();
    fs::remove_file(backup.join(MANIFEST)).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
    assert_eq!(fs::read_dir(&fixture.restore_parent).unwrap().count(), 0);
}

#[test]
fn matrix_rejects_invalid_json_manifest() {
    let fixture = Fixture::new("损坏清单");
    let backup = fixture.backup();
    fs::write(backup.join(MANIFEST), b"{invalid").unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
    assert_eq!(fs::read_dir(&fixture.restore_parent).unwrap().count(), 0);
}

#[test]
fn matrix_rejects_unsupported_manifest_version() {
    let fixture = Fixture::new("未来清单版本");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["format_version"] = serde_json::json!(99);
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).unwrap_err().contains("版本"));
    assert_eq!(fs::read_dir(&fixture.restore_parent).unwrap().count(), 0);
}

#[test]
fn matrix_rejects_empty_manifest_path() {
    let fixture = Fixture::new("空路径清单");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["path"] = serde_json::json!("");
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_absolute_manifest_path() {
    let fixture = Fixture::new("绝对路径清单");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["path"] = serde_json::json!("/tmp/outside.txt");
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_parent_traversal_manifest_path() {
    let fixture = Fixture::new("父目录穿越");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["path"] = serde_json::json!("../outside.txt");
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_nested_parent_traversal_manifest_path() {
    let fixture = Fixture::new("嵌套路径穿越");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["path"] = serde_json::json!("folder/../../outside.txt");
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_windows_drive_manifest_path() {
    let fixture = Fixture::new("盘符路径");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["path"] = serde_json::json!("C:/outside.txt");
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_windows_backslash_manifest_path() {
    let fixture = Fixture::new("反斜杠路径");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["path"] = serde_json::json!("folder\\..\\outside.txt");
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_duplicate_manifest_entries() {
    let fixture = Fixture::new("重复清单项");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    let duplicate = manifest["files"][0].clone();
    manifest["files"].as_array_mut().unwrap().push(duplicate);
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_unlisted_extra_files() {
    let fixture = Fixture::new("额外文件");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    fs::write(backup.join("unexpected.txt"), b"extra").unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).unwrap_err().contains("文件与清单不一致"));
}

#[test]
fn matrix_rejects_removed_listed_files() {
    let fixture = Fixture::new("缺少文件");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    fs::remove_file(backup.join("evidence.txt")).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_changed_manifest_size() {
    let fixture = Fixture::new("清单大小篡改");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["size_bytes"] = serde_json::json!(999);
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_changed_manifest_digest() {
    let fixture = Fixture::new("清单哈希篡改");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["sha256"] = serde_json::json!("0".repeat(64));
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_malformed_manifest_digest() {
    let fixture = Fixture::new("错误哈希格式");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["sha256"] = serde_json::json!("not-a-hash");
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_manifest_with_missing_file_list() {
    let fixture = Fixture::new("清单缺少数组");
    let backup = fixture.backup();
    let manifest = serde_json::json!({
        "format_version": 1,
        "created_at_unix_ms": 1
    });
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_manifest_with_wrong_file_list_type() {
    let fixture = Fixture::new("清单数组类型错误");
    let backup = fixture.backup();
    let manifest = serde_json::json!({
        "format_version": 1,
        "created_at_unix_ms": 1,
        "files": "not-an-array"
    });
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_manifest_file_entry_without_path() {
    let fixture = Fixture::new("缺少路径字段");
    let backup = fixture.backup();
    let manifest = serde_json::json!({
        "format_version": 1,
        "created_at_unix_ms": 1,
        "files": [{"size_bytes": 0, "sha256": "0".repeat(64)}]
    });
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_manifest_file_entry_with_negative_size() {
    let fixture = Fixture::new("负文件大小");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["size_bytes"] = serde_json::json!(-1);
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_manifest_file_entry_with_non_string_hash() {
    let fixture = Fixture::new("非字符串哈希");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let mut manifest = read_manifest(&backup);
    manifest["files"][0]["sha256"] = serde_json::json!(123);
    write_manifest(&backup, &manifest);
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_backup_root_that_is_a_regular_file() {
    let fixture = Fixture::new("备份根是文件");
    let file = fixture.temp.path().join("backup-file");
    fs::write(&file, b"not a directory").unwrap();
    assert!(restore_backup(&file, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_missing_backup_root() {
    let fixture = Fixture::new("备份目录不存在");
    assert!(restore_backup(&fixture.temp.path().join("missing"), &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_relative_backup_root() {
    let fixture = Fixture::new("相对备份路径");
    assert!(restore_backup(Path::new("relative-backup"), &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_relative_restore_parent() {
    let fixture = Fixture::new("相对恢复目录");
    let backup = fixture.backup();
    assert!(restore_backup(&backup, Path::new("relative-destination")).is_err());
}

#[test]
fn matrix_rejects_restore_parent_inside_backup() {
    let fixture = Fixture::new("备份内恢复");
    let backup = fixture.backup();
    assert!(restore_backup(&backup, &backup).is_err());
}

#[test]
fn matrix_rejects_backup_parent_inside_project() {
    let fixture = Fixture::new("项目内备份");
    assert!(create_backup(&fixture.project, &fixture.project).is_err());
}

#[test]
fn matrix_rejects_reserved_manifest_name_in_source() {
    let fixture = Fixture::new("保留名称冲突");
    fixture.write(MANIFEST, b"user content");
    assert!(create_backup(&fixture.project, &fixture.backup_parent).is_err());
}

#[test]
fn matrix_does_not_create_partial_restore_on_corrupt_file() {
    let fixture = Fixture::new("恢复不留残片");
    fixture.write("evidence.txt", b"valid");
    let backup = fixture.backup();
    fs::write(backup.join("evidence.txt"), b"corrupt").unwrap();
    let _ = restore_backup(&backup, &fixture.restore_parent);
    assert_eq!(fs::read_dir(&fixture.restore_parent).unwrap().count(), 0);
}

#[test]
fn matrix_does_not_create_partial_backup_on_integrity_failure() {
    let fixture = Fixture::new("备份不留残片");
    let source = fixture.temp.path().join("source.txt");
    fs::write(&source, b"original").unwrap();
    let asset = crate::asset_import::import_asset(&fixture.project, &source, "specialized", None).unwrap();
    fs::write(fixture.project.join(asset.relative_path), b"tampered").unwrap();
    assert!(create_backup(&fixture.project, &fixture.backup_parent).is_err());
    assert_eq!(fs::read_dir(&fixture.backup_parent).unwrap().count(), 0);
}

#[test]
fn matrix_repeated_backup_and_restore_are_independent() {
    let fixture = Fixture::new("重复备份");
    let original = fixture.write("evidence.txt", b"v1");
    let first = fixture.backup();
    fs::write(&original, b"v2").unwrap();
    let second = fixture.backup();
    let restored_first = fixture.restore(&first);
    let restored_second = fixture.restore(&second);
    assert_eq!(fs::read(restored_first.join("evidence.txt")).unwrap(), b"v1");
    assert_eq!(fs::read(restored_second.join("evidence.txt")).unwrap(), b"v2");
}

#[test]
fn matrix_restore_is_repeatable_from_same_backup() {
    let fixture = Fixture::new("重复恢复");
    fixture.write("evidence.txt", b"stable");
    let backup = fixture.backup();
    let first = fixture.restore(&backup);
    let second = fixture.restore(&backup);
    assert_eq!(fs::read(first.join("evidence.txt")).unwrap(), b"stable");
    assert_eq!(fs::read(second.join("evidence.txt")).unwrap(), b"stable");
}

#[test]
fn matrix_backup_manifest_does_not_list_itself() {
    let fixture = Fixture::new("清单不自引用");
    fixture.write("evidence.txt", b"x");
    let manifest = read_manifest(&fixture.backup());
    assert!(!manifest["files"].as_array().unwrap().iter()
        .any(|item| item["path"] == MANIFEST));
}

#[test]
fn matrix_manifest_file_count_matches_user_files_plus_project_metadata() {
    let fixture = Fixture::new("清单文件数");
    fixture.write("a.txt", b"a");
    fixture.write("b.txt", b"b");
    let backup = fixture.backup();
    let manifest = read_manifest(&backup);
    assert!(manifest["files"].as_array().unwrap().len() >= 3);
}

#[test]
fn matrix_restored_evidence_snapshot_remains_valid() {
    let fixture = Fixture::new("证据快照");
    let source = fixture.temp.path().join("evidence.txt");
    fs::write(&source, b"evidence content").unwrap();
    let asset = crate::asset_import::import_asset(&fixture.project, &source, "public", None).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let report = crate::project_insights::integrity(&restored).unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert_eq!(fs::read(restored.join(asset.relative_path)).unwrap(), b"evidence content");
}

#[test]
fn matrix_restored_daily_log_is_queryable() {
    let fixture = Fixture::new("日志恢复");
    crate::daily_logs::save_daily_log(&fixture.project, None, "2026-12-17", "检查记录", "已核查").unwrap();
    let restored = fixture.restore(&fixture.backup());
    let logs = crate::daily_logs::list_daily_logs(&restored).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].title, "检查记录");
}

#[test]
fn matrix_restored_sql_script_versions_remain_queryable() {
    let fixture = Fixture::new("SQL 版本恢复");
    let first = crate::sql_scripts::save_script(
        &fixture.project, None, "余额核对", None, Some("Oracle"), "初版", "[]", "SELECT 1;", None
    ).unwrap();
    crate::sql_scripts::save_script(
        &fixture.project, Some(&first.id), "余额核对", None, Some("Oracle"), "更新", "[]", "SELECT 2;", None
    ).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let versions = crate::sql_scripts::list_versions(&restored, &first.id).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].version_number, 2);
}

#[test]
fn matrix_restored_sql_external_run_history_remains_queryable() {
    let fixture = Fixture::new("SQL 外部运行恢复");
    let script = crate::sql_scripts::save_script(
        &fixture.project, None, "脚本", None, None, "", "[]", "SELECT 1;", None
    ).unwrap();
    crate::sql_scripts::record_external_run(
        &fixture.project, &script.id, script.current_version_id.as_deref().unwrap(),
        None, Some("外部客户端"), "人工登记", Some("success"), Some(10), Some(1), "成功"
    ).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let runs = crate::sql_scripts::list_runs(&restored, &script.id).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].context, "人工登记");
}

#[test]
fn matrix_restored_anomaly_records_remain_queryable() {
    let fixture = Fixture::new("疑点恢复");
    crate::anomalies::save_anomaly(
        &fixture.project, None, "金额异常", Some("数据质量"), "open", "差异待核实"
    ).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let items = crate::anomalies::list_anomalies(&restored, None, None).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "金额异常");
}

#[test]
fn matrix_restored_deliverables_remain_queryable() {
    let fixture = Fixture::new("成果恢复");
    let source = fixture.temp.path().join("report.docx");
    fs::write(&source, b"report bytes").unwrap();
    crate::deliverables::save(
        &fixture.project, None, "审计报告", "draft", "初稿", &source, Some("初版")
    ).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let items = crate::deliverables::list(&restored).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "审计报告");
}

#[test]
fn matrix_restored_evidence_links_remain_queryable() {
    let fixture = Fixture::new("证据关联恢复");
    let source = fixture.temp.path().join("evidence.txt");
    fs::write(&source, b"evidence").unwrap();
    let asset = crate::asset_import::import_asset(&fixture.project, &source, "public", None).unwrap();
    let log = crate::daily_logs::save_daily_log(
        &fixture.project, None, "2026-12-17", "日志", "关联测试"
    ).unwrap();
    crate::daily_logs::link_asset_to_log(&fixture.project, &log.id, &asset.id).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let links = crate::daily_logs::list_log_assets(&restored, &log.id).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].id, asset.id);
}

#[test]
fn matrix_backup_contains_project_database() {
    let fixture = Fixture::new("数据库在备份中");
    let backup = fixture.backup();
    assert!(backup.join(".audit/project.db").is_file());
}

#[test]
fn matrix_backup_manifest_is_regular_file() {
    let fixture = Fixture::new("清单普通文件");
    let backup = fixture.backup();
    let metadata = fs::symlink_metadata(backup.join(MANIFEST)).unwrap();
    assert!(metadata.is_file());
    assert!(!metadata.file_type().is_symlink());
}

#[test]
fn matrix_restore_destination_is_outside_backup() {
    let fixture = Fixture::new("恢复位置");
    let backup = fixture.backup();
    let restored = fixture.restore(&backup);
    assert!(!restored.starts_with(&backup));
}

#[test]
fn matrix_restore_destination_is_outside_source_project() {
    let fixture = Fixture::new("恢复不覆盖源项目");
    let backup = fixture.backup();
    let restored = fixture.restore(&backup);
    assert_ne!(restored, fixture.project);
    assert!(fixture.project.join(".audit/project.db").is_file());
}

#[test]
fn matrix_manifest_path_separator_is_normalized() {
    let fixture = Fixture::new("斜杠规范");
    fixture.write("a/b.txt", b"x");
    let manifest = read_manifest(&fixture.backup());
    let item = manifest["files"].as_array().unwrap().iter()
        .find(|item| item["path"] == "a/b.txt");
    assert!(item.is_some());
}

#[test]
fn matrix_backup_records_non_ascii_file_names() {
    let fixture = Fixture::new("非 ASCII 文件名");
    fixture.write("审计证据/银行回函.pdf", b"%PDF");
    let manifest = read_manifest(&fixture.backup());
    assert!(manifest["files"].as_array().unwrap().iter()
        .any(|item| item["path"] == "审计证据/银行回函.pdf"));
}

#[test]
fn matrix_backup_records_nested_file_size() {
    let fixture = Fixture::new("嵌套文件大小");
    fixture.write("folder/evidence.txt", b"123456789");
    let manifest = read_manifest(&fixture.backup());
    let item = manifest["files"].as_array().unwrap().iter()
        .find(|item| item["path"] == "folder/evidence.txt").unwrap();
    assert_eq!(item["size_bytes"], 9);
}

#[test]
fn matrix_backup_hash_changes_when_source_changes() {
    let fixture = Fixture::new("源文件变化哈希");
    let file = fixture.write("evidence.txt", b"v1");
    let first = read_manifest(&fixture.backup());
    fs::write(file, b"v2").unwrap();
    let second = read_manifest(&fixture.backup());
    let first_hash = first["files"].as_array().unwrap().iter()
        .find(|item| item["path"] == "evidence.txt").unwrap()["sha256"].clone();
    let second_hash = second["files"].as_array().unwrap().iter()
        .find(|item| item["path"] == "evidence.txt").unwrap()["sha256"].clone();
    assert_ne!(first_hash, second_hash);
}

#[test]
fn matrix_backup_and_restore_keep_file_count_consistent() {
    let fixture = Fixture::new("文件数量一致");
    fixture.write("a.txt", b"a");
    fixture.write("b/c.txt", b"c");
    fixture.write("d/e/f.txt", b"f");
    let backup = fixture.backup();
    let restored = fixture.restore(&backup);
    assert_eq!(count_files(&fixture.project), count_files(&restored));
}

#[test]
fn matrix_empty_project_can_be_backed_up_and_restored() {
    let fixture = Fixture::new("空项目");
    let backup = fixture.backup();
    let restored = fixture.restore(&backup);
    assert!(restored.join(".audit/project.db").is_file());
}

#[test]
fn matrix_project_name_with_punctuation_can_be_restored() {
    let fixture = Fixture::new("专项审计（2026-Q4）");
    fixture.write("evidence.txt", b"x");
    let restored = fixture.restore(&fixture.backup());
    assert!(restored.is_dir());
}

#[test]
fn matrix_repeated_backup_keeps_independent_manifests() {
    let fixture = Fixture::new("独立清单");
    let file = fixture.write("evidence.txt", b"first");
    let first = fixture.backup();
    fs::write(file, b"second").unwrap();
    let second = fixture.backup();
    let first_manifest = read_manifest(&first);
    let second_manifest = read_manifest(&second);
    assert_ne!(first_manifest, second_manifest);
}

#[test]
fn matrix_restore_of_first_backup_does_not_use_latest_source_files() {
    let fixture = Fixture::new("恢复历史版本");
    let file = fixture.write("evidence.txt", b"first");
    let first = fixture.backup();
    fs::write(file, b"second").unwrap();
    let restored = fixture.restore(&first);
    assert_eq!(fs::read(restored.join("evidence.txt")).unwrap(), b"first");
}

#[test]
fn matrix_manifest_is_not_modified_by_restore() {
    let fixture = Fixture::new("清单不变");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    let before = fs::read(backup.join(MANIFEST)).unwrap();
    let _restored = fixture.restore(&backup);
    assert_eq!(fs::read(backup.join(MANIFEST)).unwrap(), before);
}

#[test]
fn matrix_rejects_backup_file_replaced_with_directory() {
    let fixture = Fixture::new("文件替换为目录");
    fixture.write("evidence.txt", b"x");
    let backup = fixture.backup();
    fs::remove_file(backup.join("evidence.txt")).unwrap();
    fs::create_dir(backup.join("evidence.txt")).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_rejects_manifest_replaced_with_directory() {
    let fixture = Fixture::new("清单替换为目录");
    let backup = fixture.backup();
    fs::remove_file(backup.join(MANIFEST)).unwrap();
    fs::create_dir(backup.join(MANIFEST)).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
}

#[test]
fn matrix_restore_failure_leaves_destination_parent_empty() {
    let fixture = Fixture::new("恢复失败无输出");
    fixture.write("evidence.txt", b"original");
    let backup = fixture.backup();
    fs::write(backup.join("evidence.txt"), b"modified");
    let result = restore_backup(&backup, &fixture.restore_parent);
    assert!(result.is_err());
    assert_eq!(fs::read_dir(&fixture.restore_parent).unwrap().count(), 0);
}

#[test]
fn matrix_backup_failure_leaves_parent_empty_when_project_is_invalid() {
    let fixture = Fixture::new("项目无效");
    fs::remove_file(fixture.project.join(".audit/project.db")).unwrap();
    let result = create_backup(&fixture.project, &fixture.backup_parent);
    assert!(result.is_err());
    assert_eq!(fs::read_dir(&fixture.backup_parent).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn matrix_rejects_symlinked_backup_root() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new("备份根符号链接");
    let backup = fixture.backup();
    let link = fixture.temp.path().join("backup-link");
    symlink(&backup, &link).unwrap();
    assert!(restore_backup(&link, &fixture.restore_parent).is_err());
}

#[cfg(unix)]
#[test]
fn matrix_rejects_symlinked_manifest() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new("清单符号链接");
    let backup = fixture.backup();
    let manifest = backup.join(MANIFEST);
    let external = fixture.temp.path().join("external-manifest");
    fs::rename(&manifest, &external).unwrap();
    symlink(&external, &manifest).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).unwrap_err().contains("符号链接"));
}

#[cfg(unix)]
#[test]
fn matrix_rejects_symlinked_nested_payload() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new("嵌套载荷符号链接");
    fixture.write("nested/evidence.txt", b"inside");
    let backup = fixture.backup();
    let target = backup.join("nested/evidence.txt");
    fs::remove_file(&target).unwrap();
    let outside = fixture.temp.path().join("outside.txt");
    fs::write(&outside, b"outside").unwrap();
    symlink(&outside, &target).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).unwrap_err().contains("符号链接"));
    assert_eq!(fs::read(&outside).unwrap(), b"outside");
}

#[cfg(unix)]
#[test]
fn matrix_rejects_symlinked_nested_parent() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new("嵌套父目录符号链接");
    fixture.write("nested/evidence.txt", b"inside");
    let backup = fixture.backup();
    let original = backup.join("nested");
    let moved = backup.join("nested-real");
    fs::rename(&original, &moved).unwrap();
    let outside = fixture.temp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("evidence.txt"), b"external").unwrap();
    symlink(&outside, &original).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).unwrap_err().contains("符号链接"));
}

#[cfg(unix)]
#[test]
fn matrix_rejects_symlinked_source_project_metadata() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new("源元数据链接");
    let external = fixture.temp.path().join("external-project");
    project_store::create_project(&external, "外部项目").unwrap();
    let linked = fixture.temp.path().join("linked-project");
    fs::create_dir(&linked).unwrap();
    symlink(external.join(".audit"), linked.join(".audit")).unwrap();
    assert!(create_backup(&linked, &fixture.backup_parent).unwrap_err().contains("符号链接"));
}

#[cfg(unix)]
#[test]
fn matrix_rejects_symlinked_source_database() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new("源数据库链接");
    let external = fixture.temp.path().join("external-project");
    let created = project_store::create_project(&external, "外部数据库").unwrap();
    let linked = fixture.temp.path().join("linked-project");
    fs::create_dir_all(linked.join(".audit")).unwrap();
    symlink(&created.database_path, linked.join(".audit/project.db")).unwrap();
    assert!(create_backup(&linked, &fixture.backup_parent).unwrap_err().contains("普通文件"));
}

#[test]
fn matrix_backup_manifest_json_is_parseable_after_large_inventory() {
    let fixture = Fixture::new("大量清单");
    for index in 0..90 {
        fixture.write(&format!("records/{index:03}.txt"), b"data");
    }
    let manifest = read_manifest(&fixture.backup());
    assert_eq!(manifest["files"].as_array().unwrap().len(), 91);
}

#[test]
fn matrix_restored_project_can_be_backed_up_again() {
    let fixture = Fixture::new("二次备份");
    fixture.write("evidence.txt", b"round-trip");
    let first = fixture.backup();
    let restored = fixture.restore(&first);
    let second_parent = fixture.temp.path().join("second-backups");
    fs::create_dir(&second_parent).unwrap();
    let second = create_backup(&restored, &second_parent).unwrap();
    assert!(Path::new(&second.path).is_dir());
}

#[test]
fn matrix_restored_project_can_be_opened_by_project_open_module() {
    let fixture = Fixture::new("恢复后打开");
    let restored = fixture.restore(&fixture.backup());
    let opened = crate::project_open::open_project(&restored).unwrap();
    assert_eq!(opened.name, "恢复后打开");
}

#[test]
fn matrix_restored_project_has_no_backup_manifest_in_database() {
    let fixture = Fixture::new("清单不入库");
    let restored = fixture.restore(&fixture.backup());
    let db = rusqlite::Connection::open(restored.join(".audit/project.db")).unwrap();
    let count: i64 = db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
        [MANIFEST],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(count, 0);
}

#[test]
fn matrix_backup_preserves_file_bytes_exactly() {
    let fixture = Fixture::new("字节一致");
    let payload = (0..=255).collect::<Vec<u8>>();
    fixture.write("bytes.bin", &payload);
    let restored = fixture.restore(&fixture.backup());
    assert_eq!(fs::read(restored.join("bytes.bin")).unwrap(), payload);
}

#[test]
fn matrix_backup_preserves_file_size_exactly() {
    let fixture = Fixture::new("大小一致");
    let payload = vec![0x5a; 8193];
    fixture.write("size.bin", &payload);
    let backup = fixture.backup();
    let metadata = fs::metadata(backup.join("size.bin")).unwrap();
    assert_eq!(metadata.len(), payload.len() as u64);
}

#[test]
fn matrix_backup_manifest_hash_matches_sha256_of_payload() {
    use sha2::{Digest, Sha256};
    let fixture = Fixture::new("哈希一致");
    let payload = b"sha256 payload";
    fixture.write("hash.txt", payload);
    let backup = fixture.backup();
    let manifest = read_manifest(&backup);
    let item = manifest["files"].as_array().unwrap().iter()
        .find(|item| item["path"] == "hash.txt").unwrap();
    let expected = format!("{:x}", Sha256::digest(payload));
    assert_eq!(item["sha256"], expected);
}

#[test]
fn matrix_restore_keeps_project_root_files_separate_from_metadata() {
    let fixture = Fixture::new("根目录与元数据");
    fixture.write("审计方案.md", b"plan");
    let restored = fixture.restore(&fixture.backup());
    assert!(restored.join("审计方案.md").is_file());
    assert!(restored.join(".audit/project.db").is_file());
}

#[test]
fn matrix_backup_rejects_special_reserved_name_case_exactly() {
    let fixture = Fixture::new("保留名精确");
    fixture.write(MANIFEST, b"collision");
    let error = create_backup(&fixture.project, &fixture.backup_parent).unwrap_err();
    assert!(error.contains("保留文件名"));
}

#[test]
fn matrix_restore_does_not_follow_unlisted_external_files() {
    let fixture = Fixture::new("不读取外部未列文件");
    let backup = fixture.backup();
    let outside = fixture.temp.path().join("secret.txt");
    fs::write(&outside, b"secret").unwrap();
    fs::copy(&outside, backup.join("unlisted.txt")).unwrap();
    assert!(restore_backup(&backup, &fixture.restore_parent).is_err());
    assert_eq!(fs::read(&outside).unwrap(), b"secret");
}

#[test]
fn matrix_manifest_file_order_is_deterministic_across_backup_runs() {
    let fixture = Fixture::new("清单顺序");
    fixture.write("z.txt", b"z");
    fixture.write("a.txt", b"a");

    // SQLite may update internal metadata between backup runs, so compare the
    // ordered path inventory rather than requiring database content hashes to match.
    let first = read_manifest(&fixture.backup());
    let second = read_manifest(&fixture.backup());
    let paths = |manifest: &serde_json::Value| {
        manifest["files"].as_array().unwrap().iter()
            .map(|item| item["path"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let first_paths = paths(&first);
    let second_paths = paths(&second);
    assert_eq!(
        first_paths, second_paths,
        "backup runs must produce the same ordered file inventory",
    );

    let mut expected = first_paths.clone();
    expected.sort();
    assert_eq!(
        first_paths, expected,
        "backup manifest paths must have stable lexical ordering",
    );
}

#[test]
fn matrix_restore_preserves_sql_text_without_executing_it() {
    let fixture = Fixture::new("SQL 文本不执行");
    let script = "DROP TABLE audit_data;\nSELECT * FROM audit_data;";
    fixture.write("sql/scripts/review.sql", script.as_bytes());
    let restored = fixture.restore(&fixture.backup());
    assert_eq!(fs::read_to_string(restored.join("sql/scripts/review.sql")).unwrap(), script);
}

#[test]
fn matrix_backup_preserves_pdf_bytes_without_parsing() {
    let fixture = Fixture::new("PDF 原始字节");
    let pdf = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF";
    fixture.assert_round_trip("01_调阅资料/公共/sample.pdf", pdf);
}

#[test]
fn matrix_backup_preserves_csv_bom_and_crlf() {
    let fixture = Fixture::new("CSV 原始字节");
    fixture.assert_round_trip("01_调阅资料/专门/source.csv", b"\xef\xbb\xbfA,B\r\n1,2\r\n");
}

#[test]
fn matrix_backup_preserves_office_container_bytes() {
    let fixture = Fixture::new("Office 容器字节");
    fixture.assert_round_trip("04_项目成果/report.xlsx", b"PK\x03\x04synthetic-fixture");
}

#[test]
fn matrix_restore_has_no_extra_manifest_in_user_file_count() {
    let fixture = Fixture::new("恢复用户文件数量");
    fixture.write("one.txt", b"1");
    fixture.write("two.txt", b"2");
    let restored = fixture.restore(&fixture.backup());
    assert!(restored.join("one.txt").exists());
    assert!(restored.join("two.txt").exists());
    assert!(!restored.join(MANIFEST).exists());
}

#[test]
fn matrix_backup_and_restore_preserve_audit_task_history() {
    let fixture = Fixture::new("任务历史");
    let task = crate::audit_tasks::save_task(
        &fixture.project, None, "AUD-MATRIX-01", "矩阵测试任务", "数据质量",
        "复核人", "high", None, None, "检查证据", ""
    ).unwrap();
    crate::audit_tasks::change_status(&fixture.project, &task.id, "in_progress", "开始检查").unwrap();
    crate::audit_tasks::change_status(&fixture.project, &task.id, "blocked", "等待资料").unwrap();
    let restored = fixture.restore(&fixture.backup());
    let tasks = crate::audit_tasks::list_tasks(&restored, None, None).unwrap();
    assert_eq!(tasks.len(), 1);
    let events = crate::audit_tasks::list_events(&restored, &task.id).unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events.iter().filter(|event| event.event_type == "created").count(), 1);
    let status_changes: Vec<_> = events.iter()
        .filter(|event| event.event_type == "status_changed")
        .collect();
    assert_eq!(status_changes.len(), 2);
    assert!(status_changes.iter().any(|event| event.new_status.as_deref() == Some("in_progress")));
    assert!(status_changes.iter().any(|event| event.new_status.as_deref() == Some("blocked")));
}

#[test]
fn matrix_backup_and_restore_preserve_deliverable_version_history() {
    let fixture = Fixture::new("成果版本");
    let source = fixture.temp.path().join("report.docx");
    fs::write(&source, b"v1").unwrap();
    let first = crate::deliverables::save(
        &fixture.project, None, "报告", "draft", "第一版", &source, Some("初稿")
    ).unwrap();
    fs::write(&source, b"v2").unwrap();
    crate::deliverables::save(
        &fixture.project, Some(&first.id), "报告", "review", "第二版", &source, Some("复核稿")
    ).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let versions = crate::deliverables::versions(&restored, &first.id).unwrap();
    assert_eq!(versions.len(), 2);
}

#[test]
fn matrix_backup_and_restore_preserve_sql_run_amendments() {
    let fixture = Fixture::new("SQL 更正");
    let script = crate::sql_scripts::save_script(
        &fixture.project, None, "余额脚本", None, None, "", "[]", "SELECT 1;", None
    ).unwrap();
    let run = crate::sql_scripts::record_external_run(
        &fixture.project, &script.id, script.current_version_id.as_deref().unwrap(),
        None, None, "手工登记", Some("success"), None, None, "初始摘要"
    ).unwrap();
    crate::sql_scripts::amend_run(&fixture.project, &run.id, "更正摘要", "复核发现").unwrap();
    let restored = fixture.restore(&fixture.backup());
    let amendments = crate::sql_export::list_amendments(&restored, &run.id).unwrap();
    assert_eq!(amendments.len(), 1);
    assert_eq!(amendments[0].reason, "复核发现");
}

#[test]
fn matrix_backup_and_restore_preserve_sql_result_artifact() {
    let fixture = Fixture::new("SQL 结果附件");
    let script = crate::sql_scripts::save_script(
        &fixture.project, None, "脚本", None, None, "", "[]", "SELECT 1;", None
    ).unwrap();
    let run = crate::sql_scripts::record_external_run(
        &fixture.project, &script.id, script.current_version_id.as_deref().unwrap(),
        None, None, "外部执行", Some("success"), None, Some(1), "一行"
    ).unwrap();
    let source = fixture.temp.path().join("result.csv");
    fs::write(&source, b"id,value\n1,100\n").unwrap();
    let artifact = crate::sql_scripts::add_run_artifact(&fixture.project, &run.id, &source).unwrap();
    let restored = fixture.restore(&fixture.backup());
    let restored_artifacts = crate::sql_scripts::list_run_artifacts(&restored, &run.id).unwrap();
    assert_eq!(restored_artifacts.len(), 1);
    assert_eq!(fs::read(restored.join(&artifact.relative_path)).unwrap(), b"id,value\n1,100\n");
}
