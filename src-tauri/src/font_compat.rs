//! 信创字体兼容探测与别名映射（U6）。
//!
//! 通过 `fc-list` 探测本机可用字体，将审计文书常用的中文字体名映射到
//! UOS/WPS/永中环境下的真实字体，并在缺失时给出明确的回退提示。
//! 本模块只读系统字体，不修改任何配置；探测失败时优雅降级为内置映射。

use std::collections::BTreeSet;
use std::process::Command;

/// 字体别名映射：文书要求字体 → 候选字体列表（按优先级）。
pub const FONT_ALIASES: &[(&str, &[&str])] = &[
    (
        "仿宋_GB2312",
        &[
            "FangSong",
            "仿宋",
            "Noto Serif CJK SC",
            "Source Han Serif SC",
            "文泉驿正黑",
        ],
    ),
    (
        "仿宋",
        &[
            "FangSong",
            "仿宋",
            "Noto Serif CJK SC",
            "Source Han Serif SC",
        ],
    ),
    (
        "宋体",
        &[
            "SimSun",
            "宋体",
            "Noto Serif CJK SC",
            "Source Han Serif SC",
            "WenQuanYi Zen Hei",
        ],
    ),
    (
        "黑体",
        &[
            "SimHei",
            "黑体",
            "Noto Sans CJK SC",
            "Source Han Sans SC",
            "文泉驿正黑",
        ],
    ),
    (
        "楷体",
        &["KaiTi", "楷体", "Noto Serif CJK SC", "Source Han Serif SC"],
    ),
    (
        "微软雅黑",
        &[
            "Microsoft YaHei",
            "Noto Sans CJK SC",
            "Source Han Sans SC",
            "文泉驿正黑",
        ],
    ),
];

#[derive(Debug, Clone, serde::Serialize)]
pub struct FontResolution {
    pub requested: String,
    pub resolved: String,
    pub available: bool,
    pub fallback_hint: Option<String>,
}

/// 探测系统已安装字体名称集合。fc-list 缺失或执行失败时返回空集合。
pub fn installed_fonts() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let output = match Command::new("fc-list").arg("--format=%{family}\n").output() {
        Ok(output) => output,
        Err(_) => return names,
    };
    if !output.status.success() {
        return names;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        for family in line.split(',') {
            let family = family.trim();
            if !family.is_empty() {
                names.insert(family.to_string());
            }
        }
    }
    names
}

/// 判断某个字体名是否在已安装集合中（大小写与空白不敏感）。
pub fn is_installed(installed: &BTreeSet<String>, name: &str) -> bool {
    let needle = name.trim().to_lowercase();
    installed
        .iter()
        .any(|font| font.trim().to_lowercase() == needle)
}

/// 解析一个文书要求字体：优先精确命中，其次按别名候选顺序回退。
/// 探测不到任何候选时保留原名称并给出提示，绝不静默改名。
pub fn resolve_font(requested: &str, installed: &BTreeSet<String>) -> FontResolution {
    let requested = requested.trim();
    if requested.is_empty() {
        return FontResolution {
            requested: String::new(),
            resolved: String::new(),
            available: false,
            fallback_hint: Some("字体名为空".into()),
        };
    }
    if is_installed(installed, requested) {
        return FontResolution {
            requested: requested.into(),
            resolved: requested.into(),
            available: true,
            fallback_hint: None,
        };
    }
    let candidates = FONT_ALIASES
        .iter()
        .find(|(alias, _)| alias.eq_ignore_ascii_case(requested))
        .map(|(_, candidates)| *candidates)
        .unwrap_or(&[]);
    for candidate in candidates {
        if is_installed(installed, candidate) {
            return FontResolution {
                requested: requested.into(),
                resolved: (*candidate).into(),
                available: false,
                fallback_hint: Some(format!(
                    "本机未安装「{requested}」，已回退为「{candidate}」"
                )),
            };
        }
    }
    FontResolution {
        requested: requested.into(),
        resolved: requested.into(),
        available: false,
        fallback_hint: Some(format!(
            "本机未安装「{requested}」且无可用回退字体，导出保留原字体名，请在 WPS/永中打开时确认排版"
        )),
    }
}

/// 对一组文书字体批量解析，返回按请求顺序排列的结果。
pub fn resolve_fonts(requested: &[String], installed: &BTreeSet<String>) -> Vec<FontResolution> {
    requested
        .iter()
        .map(|name| resolve_font(name, installed))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_installed() -> BTreeSet<String> {
        [
            "SimSun",
            "Noto Serif CJK SC",
            "Noto Sans CJK SC",
            "文泉驿正黑",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    #[test]
    fn exact_font_is_resolved_without_hint() {
        let installed = sample_installed();
        let result = resolve_font("SimSun", &installed);
        assert!(result.available);
        assert_eq!(result.resolved, "SimSun");
        assert!(result.fallback_hint.is_none());
    }

    #[test]
    fn missing_font_falls_back_to_alias() {
        let installed = sample_installed();
        let result = resolve_font("仿宋_GB2312", &installed);
        assert!(!result.available);
        assert_eq!(result.resolved, "Noto Serif CJK SC");
        assert!(result.fallback_hint.unwrap().contains("回退"));
    }

    #[test]
    fn unknown_font_keeps_original_name() {
        let installed = sample_installed();
        let result = resolve_font("某专有字体", &installed);
        assert!(!result.available);
        assert_eq!(result.resolved, "某专有字体");
        assert!(result.fallback_hint.unwrap().contains("保留原字体名"));
    }

    #[test]
    fn empty_font_is_rejected() {
        let result = resolve_font("  ", &sample_installed());
        assert!(result.requested.is_empty());
        assert!(!result.available);
    }

    #[test]
    fn case_insensitive_matching() {
        let installed = sample_installed();
        assert!(is_installed(&installed, "simsun"));
        assert!(is_installed(&installed, "  SimSun  "));
    }

    #[test]
    fn batch_resolution_preserves_order() {
        let installed = sample_installed();
        let results = resolve_fonts(&["宋体".into(), "黑体".into()], &installed);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].requested, "宋体");
        assert_eq!(results[1].requested, "黑体");
    }

    #[test]
    fn installed_fonts_never_panics_without_fc_list() {
        let _ = installed_fonts();
    }
}
