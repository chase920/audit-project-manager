use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const REGISTRY_FILE: &str = "project-registry.json";
const MAX_PROJECTS: usize = 100;
const MAX_ID_CHARS: usize = 128;
const MAX_NAME_CHARS: usize = 160;
const MAX_PATH_CHARS: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectEntry {
    pub id: String,
    pub name: String,
    pub path: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectRegistry {
    pub version: u32,
    pub active_project_id: Option<String>,
    pub projects: Vec<ProjectEntry>,
}

impl Default for ProjectRegistry {
    fn default() -> Self {
        Self { version: 1, active_project_id: None, projects: Vec::new() }
    }
}

fn is_absolute_path(value: &str) -> bool {
    let path = Path::new(value);
    if path.is_absolute() || value.starts_with('/') { return true; }
    let bytes = value.as_bytes();
    // Recognize drive-rooted Windows paths even when validation runs on Unix.
    (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/'))
        || value.starts_with("\\\\")
}
fn validate_registry(registry: &ProjectRegistry) -> Result<(), String> {
    if registry.version != 1 {
        return Err(format!("不支持的项目注册表版本：{}", registry.version));
    }
    if registry.projects.len() > MAX_PROJECTS {
        return Err(format!("最近项目数量不能超过 {MAX_PROJECTS} 个"));
    }
    let mut ids = HashSet::new();
    let mut paths = HashSet::new();
    for (index, project) in registry.projects.iter().enumerate() {
        let id = project.id.trim();
        let name = project.name.trim();
        let path = project.path.trim();
        if id.is_empty() || id.chars().count() > MAX_ID_CHARS
            || project.id.chars().any(char::is_control) {
            return Err(format!("第 {} 个项目的标识无效", index + 1));
        }
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS
            || project.name.chars().any(char::is_control) {
            return Err(format!("第 {} 个项目的名称无效", index + 1));
        }
        if path.is_empty() || path.chars().count() > MAX_PATH_CHARS
            || project.path.chars().any(char::is_control) {
            return Err(format!("第 {} 个项目的路径无效", index + 1));
        }
        if !is_absolute_path(path) {
            return Err(format!("第 {} 个项目路径必须是绝对路径", index + 1));
        }
        if !ids.insert(id.to_string()) {
            return Err("项目注册表中存在重复项目标识".into());
        }
        // Keep path comparison case-insensitive for Windows, where paths are
        // ordinarily case-insensitive. This also prevents duplicate aliases
        // differing only by letter case from filling the recent-project list.
        let normalized = path.replace('\\', "/").trim_end_matches('/').to_lowercase();
        if !paths.insert(normalized) {
            return Err("项目注册表中存在重复项目路径".into());
        }
    }
    if let Some(active) = registry.active_project_id.as_deref() {
        if !registry.projects.iter().any(|project| project.id == active) {
            return Err("当前项目不在最近项目列表中".into());
        }
    }
    Ok(())
}

fn registry_path(app_data_dir: &Path) -> Result<PathBuf, String> {
    if !app_data_dir.is_absolute() {
        return Err("应用数据目录必须是绝对路径".into());
    }
    if let Ok(metadata) = fs::symlink_metadata(app_data_dir) {
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err("应用数据目录不能是符号链接或特殊文件".into());
        }
    }
    fs::create_dir_all(app_data_dir)
        .map_err(|error| format!("无法创建应用数据目录：{error}"))?;
    let root = app_data_dir.canonicalize()
        .map_err(|error| format!("无法解析应用数据目录：{error}"))?;
    let path = root.join(REGISTRY_FILE);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err("项目注册表必须是普通文件，不能是符号链接".into());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("无法检查项目注册表：{error}")),
    }
    Ok(path)
}

pub fn load(app_data_dir: &Path) -> Result<ProjectRegistry, String> {
    let path = registry_path(app_data_dir)?;
    if !path.exists() {
        return Ok(ProjectRegistry::default());
    }
    let bytes = fs::read(&path).map_err(|error| format!("读取项目注册表失败：{error}"))?;
    let registry: ProjectRegistry = serde_json::from_slice(&bytes)
        .map_err(|error| format!("项目注册表内容损坏：{error}"))?;
    validate_registry(&registry)?;
    Ok(registry)
}

pub fn save(app_data_dir: &Path, registry: &ProjectRegistry) -> Result<(), String> {
    validate_registry(registry)?;
    let path = registry_path(app_data_dir)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(|error| format!("读取系统时间失败：{error}"))?.as_nanos();
    let temp = path.with_file_name(format!(".{REGISTRY_FILE}.{}.{}.tmp", std::process::id(), stamp));
    let bytes = serde_json::to_vec_pretty(registry)
        .map_err(|error| format!("序列化项目注册表失败：{error}"))?;
    let write_result = (|| -> Result<(), String> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&temp)
            .map_err(|error| format!("创建项目注册表临时文件失败：{error}"))?;
        file.write_all(&bytes).map_err(|error| format!("写入项目注册表失败：{error}"))?;
        file.sync_all().map_err(|error| format!("同步项目注册表失败：{error}"))?;
        // Rename on the same volume keeps the completed JSON from being observed
        // half-written. On Windows, replace an existing destination via a
        // guarded backup/rollback sequence because rename does not replace it.
        #[cfg(windows)]
        {
            if path.exists() {
                let backup = path.with_file_name(format!(".{REGISTRY_FILE}.{}.{}.bak", std::process::id(), stamp));
                if backup.exists() {
                    fs::remove_file(&backup).map_err(|error| format!("清理旧注册表备份失败：{error}"))?;
                }
                fs::rename(&path, &backup).map_err(|error| format!("暂存旧项目注册表失败：{error}"))?;
                if let Err(error) = fs::rename(&temp, &path) {
                    let _ = fs::rename(&backup, &path);
                    return Err(format!("发布新项目注册表失败：{error}"));
                }
                fs::remove_file(backup).map_err(|error| format!("清理项目注册表备份失败：{error}"))?;
            } else {
                fs::rename(&temp, &path).map_err(|error| format!("发布项目注册表失败：{error}"))?;
            }
        }
        #[cfg(not(windows))]
        fs::rename(&temp, &path).map_err(|error| format!("原子发布项目注册表失败：{error}"))?;
        if let Ok(directory) = OpenOptions::new().read(true).open(app_data_dir) {
            let _ = directory.sync_all();
        }
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    write_result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn fixture() -> (TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("app-data");
        fs::create_dir(&dir).unwrap();
        (temp, dir)
    }

    fn entry(id: &str, name: &str, path: &str) -> ProjectEntry {
        ProjectEntry { id: id.into(), name: name.into(), path: path.into(), updated: "2026-12-18".into() }
    }

    fn registry(projects: Vec<ProjectEntry>) -> ProjectRegistry {
        ProjectRegistry { version: 1, active_project_id: projects.first().map(|p| p.id.clone()), projects }
    }

    #[test] fn missing_registry_loads_empty_default() {
        let (_temp, dir) = fixture();
        assert_eq!(load(&dir).unwrap(), ProjectRegistry::default());
    }

    #[test] fn saves_and_reloads_multiple_projects() {
        let (_temp, dir) = fixture();
        let value = registry(vec![entry("one", "项目一", "/tmp/project-one"), entry("two", "项目二", "/tmp/project-two")]);
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap(), value);
    }

    #[test] fn persists_active_project_selection() {
        let (_temp, dir) = fixture();
        let mut value = registry(vec![entry("one", "项目一", "/tmp/project-one")]);
        value.active_project_id = Some("one".into());
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap().active_project_id.as_deref(), Some("one"));
    }

    #[test] fn clears_active_project_selection() {
        let (_temp, dir) = fixture();
        let mut value = registry(vec![entry("one", "项目一", "/tmp/project-one")]);
        value.active_project_id = None;
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap().active_project_id, None);
    }

    #[test] fn rejects_relative_app_data_directory() {
        assert!(registry_path(Path::new("relative/app-data")).is_err());
    }

    #[test] fn rejects_relative_project_paths() {
        let value = registry(vec![entry("one", "项目一", "relative/project")]);
        assert!(validate_registry(&value).unwrap_err().contains("绝对路径"));
    }

    #[test] fn rejects_empty_project_id() {
        assert!(validate_registry(&registry(vec![entry("", "项目", "/tmp/p")])).is_err());
    }

    #[test] fn rejects_whitespace_project_id() {
        assert!(validate_registry(&registry(vec![entry("   ", "项目", "/tmp/p")])).is_err());
    }

    #[test] fn rejects_empty_project_name() {
        assert!(validate_registry(&registry(vec![entry("one", " ", "/tmp/p")])).is_err());
    }

    #[test] fn rejects_empty_project_path() {
        assert!(validate_registry(&registry(vec![entry("one", "项目", "")])).is_err());
    }

    #[test] fn rejects_control_characters_in_id() {
        assert!(validate_registry(&registry(vec![entry("one\n", "项目", "/tmp/p")])).is_err());
    }

    #[test] fn rejects_control_characters_in_name() {
        assert!(validate_registry(&registry(vec![entry("one", "项\t目", "/tmp/p")])).is_err());
    }

    #[test] fn rejects_control_characters_in_path() {
        assert!(validate_registry(&registry(vec![entry("one", "项目", "/tmp/p\n")])).is_err());
    }

    #[test] fn rejects_unsupported_registry_version() {
        let mut value = ProjectRegistry::default();
        value.version = 2;
        assert!(validate_registry(&value).unwrap_err().contains("版本"));
    }

    #[test] fn rejects_missing_active_project_reference() {
        let mut value = ProjectRegistry::default();
        value.active_project_id = Some("missing".into());
        assert!(validate_registry(&value).unwrap_err().contains("不在"));
    }

    #[test] fn rejects_duplicate_project_ids() {
        let value = registry(vec![entry("same", "项目一", "/tmp/a"), entry("same", "项目二", "/tmp/b")]);
        assert!(validate_registry(&value).unwrap_err().contains("重复项目标识"));
    }

    #[test] fn rejects_duplicate_project_paths() {
        let value = registry(vec![entry("one", "项目一", "/tmp/a"), entry("two", "项目二", "/tmp/a")]);
        assert!(validate_registry(&value).unwrap_err().contains("重复项目路径"));
    }

    #[test] fn rejects_duplicate_windows_paths_case_insensitively() {
        let value = registry(vec![entry("one", "项目一", "C:/Audit/Case"), entry("two", "项目二", "c:/audit/case")]);
        assert!(validate_registry(&value).is_err());
    }

    #[test] fn allows_empty_project_list() {
        assert!(validate_registry(&ProjectRegistry::default()).is_ok());
    }

    #[test] fn allows_windows_absolute_project_path() {
        assert!(validate_registry(&registry(vec![entry("one", "项目", "C:/Audit/Project")])).is_ok());
    }

    #[test] fn allows_unicode_project_names_and_paths() {
        assert!(validate_registry(&registry(vec![entry("one", "天津分部审计", "/审计项目/天津分部")])).is_ok());
    }

    #[test] fn rejects_more_than_one_hundred_projects() {
        let projects = (0..101).map(|i| entry(&format!("p{i}"), &format!("项目{i}"), &format!("/tmp/p{i}"))).collect();
        assert!(validate_registry(&registry(projects)).unwrap_err().contains("不能超过"));
    }

    #[test] fn accepts_exactly_one_hundred_projects() {
        let projects = (0..100).map(|i| entry(&format!("p{i}"), &format!("项目{i}"), &format!("/tmp/p{i}"))).collect();
        assert!(validate_registry(&registry(projects)).is_ok());
    }

    #[test] fn rejects_overlong_project_id() {
        assert!(validate_registry(&registry(vec![entry(&"i".repeat(129), "项目", "/tmp/p")])).is_err());
    }

    #[test] fn accepts_maximum_project_id_length() {
        assert!(validate_registry(&registry(vec![entry(&"i".repeat(128), "项目", "/tmp/p")])).is_ok());
    }

    #[test] fn rejects_overlong_project_name() {
        assert!(validate_registry(&registry(vec![entry("one", &"名".repeat(161), "/tmp/p")])).is_err());
    }

    #[test] fn accepts_maximum_project_name_length() {
        assert!(validate_registry(&registry(vec![entry("one", &"名".repeat(160), "/tmp/p")])).is_ok());
    }

    #[test] fn rejects_overlong_project_path() {
        assert!(validate_registry(&registry(vec![entry("one", "项目", &format!("/{}", "a".repeat(4096)))] )).is_err());
    }

    #[test] fn accepts_maximum_project_path_length() {
        assert!(validate_registry(&registry(vec![entry("one", "项目", &format!("/{}", "a".repeat(4095)))] )).is_ok());
    }

    #[test] fn rejects_corrupt_json_registry() {
        let (_temp, dir) = fixture();
        fs::write(dir.join(REGISTRY_FILE), b"{invalid").unwrap();
        assert!(load(&dir).unwrap_err().contains("损坏"));
    }

    #[test] fn rejects_registry_with_invalid_schema_version() {
        let (_temp, dir) = fixture();
        fs::write(dir.join(REGISTRY_FILE), br#"{"version":99,"active_project_id":null,"projects":[]}"#).unwrap();
        assert!(load(&dir).unwrap_err().contains("版本"));
    }

    #[cfg(unix)]
    #[test] fn rejects_registry_symlink() {
        let (_temp, dir) = fixture();
        let target = dir.join("real.json");
        fs::write(&target, br#"{"version":1,"active_project_id":null,"projects":[]}"#).unwrap();
        #[cfg(unix)] std::os::unix::fs::symlink(&target, dir.join(REGISTRY_FILE)).unwrap();
         assert!(load(&dir).unwrap_err().contains("符号链接"));
    }

    #[cfg(unix)]
    #[test] fn rejects_app_data_symlink() {
        let (_temp, dir) = fixture();
        let target = dir.with_file_name("real-app-data");
        fs::create_dir(&target).unwrap();
        let alias = dir.with_file_name("app-data-link");
        #[cfg(unix)] std::os::unix::fs::symlink(&target, &alias).unwrap();
         assert!(load(&alias).unwrap_err().contains("符号链接"));
    }

    #[test] fn rejects_active_id_not_present_in_projects() {
        let mut value = ProjectRegistry::default();
        value.active_project_id = Some("ghost".into());
        assert!(validate_registry(&value).is_err());
    }

    #[test] fn round_trips_names_with_spaces_and_punctuation() {
        let (_temp, dir) = fixture();
        let value = registry(vec![entry("one", "审计项目 (2026) + 复核", "/tmp/audit-project")]);
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap(), value);
    }

    #[test] fn keeps_stale_project_paths_in_registry_for_recovery() {
        let (_temp, dir) = fixture();
        let value = registry(vec![entry("one", "离线项目", "/missing/offline/project")]);
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap().projects.len(), 1);
    }

    #[test] fn save_rejects_invalid_registry_without_mutating_existing_file() {
        let (_temp, dir) = fixture();
        let valid = registry(vec![entry("one", "项目", "/tmp/a")]);
        save(&dir, &valid).unwrap();
        let before = fs::read(dir.join(REGISTRY_FILE)).unwrap();
        let invalid = registry(vec![entry("", "项目", "/tmp/b")]);
        assert!(save(&dir, &invalid).is_err());
        assert_eq!(fs::read(dir.join(REGISTRY_FILE)).unwrap(), before);
    }

    #[test] fn repeated_saves_replace_existing_registry() {
        let (_temp, dir) = fixture();
        let first = registry(vec![entry("one", "项目一", "/tmp/a")]);
        let second = registry(vec![entry("two", "项目二", "/tmp/b")]);
        save(&dir, &first).unwrap();
        save(&dir, &second).unwrap();
        assert_eq!(load(&dir).unwrap(), second);
    }

    #[test] fn save_creates_missing_app_data_directory() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("nested/app-data");
        save(&dir, &ProjectRegistry::default()).unwrap();
        assert!(dir.join(REGISTRY_FILE).is_file());
    }

    #[test] fn registry_file_is_utf8_json() {
        let (_temp, dir) = fixture();
        save(&dir, &registry(vec![entry("one", "审计项目", "/tmp/a")])).unwrap();
        let text = fs::read_to_string(dir.join(REGISTRY_FILE)).unwrap();
        assert!(text.contains("审计项目"));
    }

    #[test] fn registry_contains_no_project_file_contents() {
        let (_temp, dir) = fixture();
        save(&dir, &registry(vec![entry("one", "项目", "/tmp/a")])).unwrap();
        let text = fs::read_to_string(dir.join(REGISTRY_FILE)).unwrap();
        assert!(!text.contains("SELECT "));
        assert!(!text.contains("sha256"));
        assert!(!text.contains("project.db"));
    }

    #[test] fn duplicate_paths_with_trailing_separator_are_rejected() {
        let value = registry(vec![entry("one", "项目一", "/tmp/a/"), entry("two", "项目二", "/tmp/a")]);
        assert!(validate_registry(&value).is_err());
    }

    #[test] fn registry_is_bounded_to_reasonable_json_size() {
        let projects = (0..100).map(|i| entry(&format!("p{i}"), &"项目".repeat(40), &format!("/tmp/{}", "p".repeat(100)))).collect();
        let value = registry(projects);
        assert!(serde_json::to_vec(&value).unwrap().len() < 1_000_000);
    }

    #[test] fn active_project_must_be_exact_id_match() {
        let mut value = registry(vec![entry("Project-A", "项目", "/tmp/a")]);
        value.active_project_id = Some("project-a".into());
        assert!(validate_registry(&value).is_err());
    }
    #[test] fn rejects_whitespace_only_project_path() {
        assert!(validate_registry(&registry(vec![entry("one", "项目", "   ")])).is_err());
    }

    #[test] fn rejects_tab_in_project_name() {
        assert!(validate_registry(&registry(vec![entry("one", "项目\t名称", "/tmp/p")])).is_err());
    }

    #[test] fn rejects_newline_in_project_path() {
        assert!(validate_registry(&registry(vec![entry("one", "项目", "/tmp/p\n")])).is_err());
    }

    #[test] fn rejects_empty_active_project_id() {
        let mut value = registry(vec![entry("one", "项目", "/tmp/p")]);
        value.active_project_id = Some(String::new());
        assert!(validate_registry(&value).is_err());
    }

    #[test] fn accepts_null_active_project_id() {
        let mut value = registry(vec![entry("one", "项目", "/tmp/p")]);
        value.active_project_id = None;
        assert!(validate_registry(&value).is_ok());
    }

    #[test] fn rejects_windows_path_aliases_with_mixed_separators() {
        let value = registry(vec![
            entry("one", "项目一", "C:\\Audit\\Project"),
            entry("two", "项目二", "c:/audit/project"),
        ]);
        assert!(validate_registry(&value).unwrap_err().contains("重复项目路径"));
    }

    #[test] fn accepts_unc_project_paths() {
        assert!(validate_registry(&registry(vec![entry("one", "共享项目", "\\\\server\\share\\audit")])).is_ok());
    }

    #[test] fn preserves_recent_project_order() {
        let (_temp, dir) = fixture();
        let value = registry(vec![
            entry("one", "最近项目", "/tmp/one"),
            entry("two", "较早项目", "/tmp/two"),
            entry("three", "更早项目", "/tmp/three"),
        ]);
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap().projects.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            vec!["one", "two", "three"]);
    }

    #[test] fn rejects_registry_file_that_is_a_directory() {
        let (_temp, dir) = fixture();
        fs::create_dir(dir.join(REGISTRY_FILE)).unwrap();
        assert!(load(&dir).unwrap_err().contains("普通文件"));
    }

    #[test] fn overwrites_registry_when_active_project_changes() {
        let (_temp, dir) = fixture();
        let mut value = registry(vec![entry("one", "项目一", "/tmp/one"), entry("two", "项目二", "/tmp/two")]);
        value.active_project_id = Some("one".into());
        save(&dir, &value).unwrap();
        value.active_project_id = Some("two".into());
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap().active_project_id.as_deref(), Some("two"));
    }

    #[test] fn stale_registry_entries_do_not_require_project_directories_to_exist() {
        let (_temp, dir) = fixture();
        let value = registry(vec![entry("offline", "移动硬盘项目", "Z:/审计项目/离线")]);
        save(&dir, &value).unwrap();
        assert_eq!(load(&dir).unwrap(), value);
    }

    #[test] fn recognizes_posix_rooted_paths_on_all_build_hosts() {
        assert!(is_absolute_path("/var/lib/audit-project"));
        assert!(is_absolute_path("/审计项目/天津分部"));
    }

}
