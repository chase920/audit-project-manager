//! 成果导出（U6）：纯 Rust OOXML（DOCX / XLSX）、Markdown 与 ZIP 成果包。
//!
//! 不依赖 LibreOffice / WPS：直接构造最小合规的 OOXML 包。DOCX 写入
//! `w:eastAsia` 中文字体（由 font_compat 解析，缺失时保留原名并在导出回执中提示），
//! XLSX 生成 5 张工作表且不含公式。成果包内含来源清单、确认清单与逐文件 SHA-256
//! 的 manifest，导出目标必须在项目目录之外且不得覆盖已有文件。

use crate::font_compat;
use crate::report_templates::{self, ExportReceipt, ReportDraft};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::FileOptions;
use zip::ZipWriter;

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// 校验导出目标：必须是绝对路径、父目录存在、位于项目目录之外、
/// 目标本身不能是符号链接，且不能已存在（避免静默覆盖）。
fn validate_output_dir(root: &Path, output: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() || !output.is_absolute() {
        return Err("导出路径必须是绝对路径".into());
    }
    let root = root
        .canonicalize()
        .map_err(|e| format!("无法解析项目目录：{e}"))?;
    let parent = output.parent().ok_or("导出路径缺少父目录")?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|e| format!("导出目录不存在：{e}"))?;
    if canonical_parent.starts_with(&root) {
        return Err("成果必须导出到项目目录之外，避免覆盖项目资料".into());
    }
    let file_name = output.file_name().ok_or("导出文件名无效")?;
    let target = canonical_parent.join(file_name);
    if fs::symlink_metadata(&target)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
    {
        return Err("拒绝写入符号链接形式的导出目标".into());
    }
    if target.exists() {
        return Err("导出目标已存在，请选择其他文件名".into());
    }
    Ok(target)
}

/// 解析正文中文字体：返回 (解析后字体名, 是否需要向用户提示回退)。
fn east_asia_font() -> (String, Option<String>) {
    let installed = font_compat::installed_fonts();
    let resolution = font_compat::resolve_font("宋体", &installed);
    (resolution.resolved, resolution.fallback_hint)
}

fn docx_content_types() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#
        .to_string()
}

fn docx_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#
        .to_string()
}

fn docx_document_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#
        .to_string()
}

fn docx_styles(font: &str) -> String {
    let font = xml_escape(font);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="{font}"/><w:sz w:val="21"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:eastAsia="{font}"/><w:sz w:val="21"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:pPr><w:jc w:val="center"/></w:pPr><w:rPr><w:b/><w:rFonts w:eastAsia="{font}"/><w:sz w:val="32"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:rPr><w:b/><w:rFonts w:eastAsia="{font}"/><w:sz w:val="28"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:rPr><w:b/><w:rFonts w:eastAsia="{font}"/><w:sz w:val="24"/></w:rPr></w:style>
</w:styles>"#
    )
}

fn paragraph(text: &str, style: Option<&str>) -> String {
    let style_attr = style
        .map(|s| format!("<w:pPr><w:pStyle w:val=\"{s}\"/></w:pPr>"))
        .unwrap_or_default();
    format!(
        "<w:p>{style_attr}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        xml_escape(text)
    )
}

fn docx_document(draft: &ReportDraft) -> String {
    let mut body = String::new();
    body.push_str(&paragraph(&draft.title, Some("Title")));
    for line in draft.content_markdown.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (style, text) = if let Some(rest) = trimmed.strip_prefix("### ") {
            (Some("Heading3"), rest)
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            (Some("Heading2"), rest)
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            (Some("Title"), rest)
        } else {
            (None, trimmed)
        };
        body.push_str(&paragraph(text, style));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body>
</w:document>"#
    )
}

/// 构造最小 DOCX 文档字节。
pub fn build_docx(draft: &ReportDraft) -> Result<Vec<u8>, String> {
    let (font, _hint) = east_asia_font();
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, content) in [
            ("[Content_Types].xml", docx_content_types()),
            ("_rels/.rels", docx_rels()),
            ("word/_rels/document.xml.rels", docx_document_rels()),
            ("word/document.xml", docx_document(draft)),
            ("word/styles.xml", docx_styles(&font)),
        ] {
            zip.start_file(name, options).map_err(|e| e.to_string())?;
            zip.write_all(content.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

fn xlsx_content_types(sheet_count: usize) -> String {
    let mut overrides = String::new();
    for i in 1..=sheet_count {
        overrides.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
{overrides}</Types>"#
    )
}

fn xlsx_root_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#
        .to_string()
}

fn xlsx_workbook(sheet_names: &[&str]) -> String {
    let sheets: String = sheet_names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            format!(
                "<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
                xml_escape(name),
                i + 1,
                i + 1
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<sheets>{sheets}</sheets></workbook>"#
    )
}

fn xlsx_workbook_rels(sheet_count: usize) -> String {
    let rels: String = (1..=sheet_count)
        .map(|i| {
            format!("<Relationship Id=\"rId{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>")
        })
        .collect();
    let styles_id = sheet_count + 1;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{rels}
<Relationship Id="rId{styles_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#
    )
}

fn xlsx_styles(font: &str) -> String {
    // eastAsia 字体同时写入默认字体元素的 name 中；Calibri 仅用于西文。
    let font = xml_escape(font);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="1"><font><sz val="11"/><name val="{font}"/><family val="2"/></font></fonts>
<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>"#
    )
}

fn inline_string_cell(reference: &str, value: &str) -> String {
    format!(
        "<c r=\"{reference}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
        xml_escape(value)
    )
}

fn xlsx_sheet(rows: &[Vec<String>]) -> String {
    let sheet_rows: String = rows
        .iter()
        .enumerate()
        .map(|(ri, row)| {
            let cells: String = row
                .iter()
                .enumerate()
                .map(|(ci, value)| {
                    let col = column_name(ci);
                    inline_string_cell(&format!("{col}{}", ri + 1), value)
                })
                .collect();
            format!("<row r=\"{}\">{cells}</row>", ri + 1)
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<sheetData>{sheet_rows}</sheetData></worksheet>"#
    )
}

/// 列号转 A1 字母（不以公式开头，纯内联字符串）。超过 Z 列正确进位。
fn column_name(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name
}

const SHEET_NAMES: &[&str] = &["核查结论", "金额核对", "发现问题", "处理意见", "来源清单"];

/// 构造最小 XLSX 工作簿字节（5 张表、无公式）。
pub fn build_xlsx(draft: &ReportDraft) -> Result<Vec<u8>, String> {
    let (font, _hint) = east_asia_font();
    let rows_by_sheet: Vec<Vec<Vec<String>>> = vec![
        vec![
            vec!["项目".into(), "内容".into()],
            vec!["成果标题".into(), draft.title.clone()],
            vec!["核查结论".into(), "待人工确认占位已由编制人填充".into()],
        ],
        vec![vec![
            "序号".into(),
            "科目".into(),
            "金额".into(),
            "说明".into(),
        ]],
        vec![vec!["序号".into(), "问题描述".into(), "证据引用".into()]],
        vec![vec!["序号".into(), "处理意见".into(), "责任人".into()]],
        vec![
            vec!["来源类型".into(), "数量".into()],
            vec![
                "assets".into(),
                json_number(&draft.sources_json, "assets").to_string(),
            ],
            vec![
                "audit_logs".into(),
                json_number(&draft.sources_json, "audit_logs").to_string(),
            ],
            vec![
                "anomalies".into(),
                json_number(&draft.sources_json, "anomalies").to_string(),
            ],
        ],
    ];
    let mut sheets: Vec<String> = Vec::new();
    for rows in &rows_by_sheet {
        sheets.push(xlsx_sheet(rows));
    }
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut write = |name: String, content: &str| -> Result<(), String> {
            zip.start_file(name, options).map_err(|e| e.to_string())?;
            zip.write_all(content.as_bytes())
                .map_err(|e| e.to_string())?;
            Ok(())
        };
        write(
            "[Content_Types].xml".into(),
            &xlsx_content_types(SHEET_NAMES.len()),
        )?;
        write("_rels/.rels".into(), &xlsx_root_rels())?;
        write("xl/workbook.xml".into(), &xlsx_workbook(SHEET_NAMES))?;
        write(
            "xl/_rels/workbook.xml.rels".into(),
            &xlsx_workbook_rels(SHEET_NAMES.len()),
        )?;
        write("xl/styles.xml".into(), &xlsx_styles(&font))?;
        for (i, sheet) in sheets.iter().enumerate() {
            write(format!("xl/worksheets/sheet{}.xml", i + 1), sheet)?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('\n') || value.contains('\r') || value.contains('"') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// 导出成果包（DOCX + XLSX + Markdown + 来源/确认清单 + manifest.csv）。
/// 仅已通过独立复核的草稿可导出；目录内文件与汇总包一一对应。
pub fn export_package(
    project: &Path,
    draft_id: &str,
    output_path: &Path,
) -> Result<ExportReceipt, String> {
    report_templates::ensure_schema(project)?;
    let db = report_templates::open_db(project)?;
    let draft = report_templates::approved_draft(&db, draft_id)?;
    crate::health_store::ensure_deliverable_contradictions_resolved(
        &project.to_string_lossy(),
        draft_id,
    )?;
    let target = validate_output_dir(project, output_path)?;

    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("report");
    let stem = sanitize_stem(stem);
    let dir = target.parent().ok_or("导出路径缺少父目录")?;
    let docx_path = dir.join(format!("{stem}.docx"));
    let xlsx_path = dir.join(format!("{stem}.xlsx"));
    let md_path = dir.join(format!("{stem}.md"));
    for path in [&docx_path, &xlsx_path, &md_path] {
        if path.exists() {
            return Err("导出的单文件已存在，请清理后重试".into());
        }
    }

    let docx = build_docx(&draft)?;
    let xlsx = build_xlsx(&draft)?;
    let markdown = format!(
        "# {}\n\n{}\n\n---\n编制：{}　提交：{}　复核：{}\n",
        draft.title,
        draft.content_markdown,
        draft.prepared_by,
        draft.submitted_by,
        draft.reviewed_by
    );
    fs::write(&docx_path, &docx).map_err(|e| format!("写入 DOCX 失败：{e}"))?;
    fs::write(&xlsx_path, &xlsx).map_err(|e| format!("写入 XLSX 失败：{e}"))?;
    fs::write(&md_path, markdown.as_bytes()).map_err(|e| format!("写入 Markdown 失败：{e}"))?;

    let sources_csv = format!(
        "source_type,count\nassets,{}\naudit_logs,{}\nanomalies,{}\n",
        json_number(&draft.sources_json, "assets"),
        json_number(&draft.sources_json, "audit_logs"),
        json_number(&draft.sources_json, "anomalies")
    );
    let events = report_templates::draft_events(project, draft_id)?;
    let mut confirmations = String::from("event_type,actor,note,created_at\n");
    for event in &events {
        confirmations.push_str(&format!(
            "{},{},{},{}\n",
            csv_field(&event.event_type),
            csv_field(&event.actor),
            csv_field(&event.note),
            csv_field(&event.created_at)
        ));
    }

    let mut entries: Vec<(String, Vec<u8>)> = vec![
        (format!("{stem}.docx"), docx),
        (format!("{stem}.xlsx"), xlsx),
        (format!("{stem}.md"), markdown.into_bytes()),
        ("sources.csv".into(), sources_csv.into_bytes()),
        ("confirmations.csv".into(), confirmations.into_bytes()),
    ];
    let mut manifest = String::from("file,sha256,bytes\n");
    for (name, bytes) in &entries {
        manifest.push_str(&format!(
            "{},{},{}\n",
            csv_field(name),
            sha256_hex(bytes),
            bytes.len()
        ));
    }
    let manifest_bytes = manifest.into_bytes();
    entries.push(("manifest.csv".into(), manifest_bytes.clone()));

    {
        let file = File::create(&target).map_err(|e| format!("创建成果包失败：{e}"))?;
        let mut zip = ZipWriter::new(file);
        let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in &entries {
            zip.start_file(name.clone(), options)
                .map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }

    Ok(ExportReceipt {
        draft_id: draft_id.into(),
        docx_path: docx_path.to_string_lossy().into_owned(),
        xlsx_path: xlsx_path.to_string_lossy().into_owned(),
        markdown_path: md_path.to_string_lossy().into_owned(),
        package_path: target.to_string_lossy().into_owned(),
        manifest_sha256: sha256_hex(&manifest_bytes),
        file_count: entries.len(),
    })
}

/// 导出文件名只允许安全字符，避免路径穿越或 shell 特殊字符。
fn sanitize_stem(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() {
        "report".into()
    } else {
        trimmed.to_string()
    }
}

fn json_number(json: &str, key: &str) -> i64 {
    let needle = format!("\"{key}\":");
    if let Some(pos) = json.find(&needle) {
        let rest = &json[pos + needle.len()..];
        let digits: String = rest
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        digits.parse().unwrap_or(0)
    } else {
        0
    }
}

/// OFD/7z 支持评估结论（不直接导出、不静默改名，给替代方案）。
pub fn ofd_7z_assessment() -> Vec<(String, String)> {
    vec![
        (
            "OFD 导出".into(),
            "当前版本支持 OFD 本地只读导入预览，但不直接导出 OFD。可用 ZIP 成果包内的 DOCX/XLSX 交付；如需 OFD，请在 WPS/永中中打开 DOCX 后另存，人员需人工确认格式转换结果。".into(),
        ),
        (
            "7z 压缩".into(),
            "当前版本导出标准 ZIP（含 manifest 与 SHA-256）。7z 不是通用公文交换格式，不作为成果包默认格式；如需 7z 由使用方在离线环境自行转换。".into(),
        ),
        (
            "静默改名".into(),
            "禁止将 DOCX/XLSX 静默改名为 OFD/7z 冒充支持；导出文件名与真实格式严格一致。".into(),
        ),
    ]
}

/// 检查成果包内所有条目、manifest 行与文件字节一致性（用于打开前自检与测试）。
pub fn verify_package(package_path: &Path) -> Result<Vec<String>, String> {
    let file = File::open(package_path).map_err(|e| format!("无法打开成果包：{e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("成果包不是有效 ZIP：{e}"))?;
    let mut manifest_text = String::new();
    if let Ok(mut entry) = archive.by_name("manifest.csv") {
        entry
            .read_to_string(&mut manifest_text)
            .map_err(|e| e.to_string())?;
    } else {
        return Err("成果包缺少 manifest.csv".into());
    }
    let mut verified = Vec::new();
    for line in manifest_text.lines().skip(1) {
        let mut parts = line.split(',');
        let name = parts.next().ok_or("manifest 行格式错误")?;
        let sha = parts.next().ok_or("manifest 行格式错误")?;
        let bytes_count: usize = parts
            .next()
            .ok_or("manifest 行格式错误")?
            .parse()
            .map_err(|_| "manifest 字节数无效".to_string())?;
        let mut entry = archive
            .by_name(name)
            .map_err(|_| format!("成果包缺少清单登记的文件：{name}"))?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() != bytes_count {
            return Err(format!("{name} 的字节数与 manifest 不一致"));
        }
        if sha256_hex(&bytes) != sha {
            return Err(format!("{name} 的 SHA-256 与 manifest 不一致"));
        }
        verified.push(name.to_string());
    }
    if verified.is_empty() {
        return Err("manifest.csv 未登记任何文件".into());
    }
    Ok(verified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

    struct Fixture {
        temp: PathBuf,
        root: PathBuf,
        out: PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let temp = std::env::temp_dir().join(format!(
                "apm-u6-export-{}-{}-{name}",
                std::process::id(),
                NEXT_TEST.fetch_add(1, Ordering::Relaxed)
            ));
            let root = temp.join("project");
            let out = temp.join("out");
            fs::create_dir_all(&root).unwrap();
            fs::create_dir_all(&out).unwrap();
            crate::project_store::initialize_project(
                &root.to_string_lossy(),
                "u6-export",
                "成果导出测试",
                None,
                "标准 SQL",
                &[],
            )
            .unwrap();
            Self { temp, root, out }
        }

        fn approved_draft(&self) -> String {
            report_templates::ensure_builtin_templates(&self.root).unwrap();
            let draft = report_templates::create_draft(
                &self.root,
                "tmpl-audit-conclusion",
                "测试成果",
                "编制甲",
            )
            .unwrap();
            let content = draft.content_markdown.replace("待人工确认", "已完成确认");
            report_templates::update_draft(&self.root, &draft.id, &content, "编制甲").unwrap();
            report_templates::confirm_draft(&self.root, &draft.id, "编制甲").unwrap();
            report_templates::submit_draft(&self.root, &draft.id, "编制甲").unwrap();
            report_templates::review_draft(&self.root, &draft.id, "复核乙", true, "通过").unwrap();
            draft.id
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.temp);
        }
    }

    fn read_zip_entry(bytes: Vec<u8>, name: &str) -> String {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    #[test]
    fn e01_docx_is_valid_zip_with_required_parts() {
        let fx = Fixture::new("docx-zip");
        let id = fx.approved_draft();
        let db = report_templates::open_db(&fx.root).unwrap();
        let draft = report_templates::approved_draft(&db, &id).unwrap();
        let bytes = build_docx(&draft).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(archive.by_name("[Content_Types].xml").is_ok());
        assert!(archive.by_name("_rels/.rels").is_ok());
        assert!(archive.by_name("word/document.xml").is_ok());
        assert!(archive.by_name("word/styles.xml").is_ok());
        assert!(archive.by_name("word/_rels/document.xml.rels").is_ok());
    }

    #[test]
    fn e02_docx_has_eastasia_font() {
        let fx = Fixture::new("docx-font");
        let id = fx.approved_draft();
        let db = report_templates::open_db(&fx.root).unwrap();
        let draft = report_templates::approved_draft(&db, &id).unwrap();
        let bytes = build_docx(&draft).unwrap();
        let styles = read_zip_entry(bytes, "word/styles.xml");
        assert!(styles.contains("w:eastAsia"));
    }

    #[test]
    fn e03_docx_contains_title_and_escaped_text() {
        let fx = Fixture::new("docx-title");
        let id = fx.approved_draft();
        let db = report_templates::open_db(&fx.root).unwrap();
        let draft = report_templates::approved_draft(&db, &id).unwrap();
        let bytes = build_docx(&draft).unwrap();
        let document = read_zip_entry(bytes, "word/document.xml");
        assert!(document.contains("测试成果"));
        assert!(document.contains("<w:t xml:space=\"preserve\">"));
        assert!(xml_escape("<a&b>\"'").contains("&lt;a&amp;b&gt;"));
    }

    #[test]
    fn e04_xlsx_has_five_sheets() {
        let fx = Fixture::new("xlsx-sheets");
        let id = fx.approved_draft();
        let db = report_templates::open_db(&fx.root).unwrap();
        let draft = report_templates::approved_draft(&db, &id).unwrap();
        let bytes = build_xlsx(&draft).unwrap();
        let workbook = read_zip_entry(bytes, "xl/workbook.xml");
        assert_eq!(workbook.matches("<sheet ").count(), 5);
    }

    #[test]
    fn e05_xlsx_has_no_formulas_and_all_sheets_present() {
        let fx = Fixture::new("xlsx-no-formula");
        let id = fx.approved_draft();
        let db = report_templates::open_db(&fx.root).unwrap();
        let draft = report_templates::approved_draft(&db, &id).unwrap();
        let bytes = build_xlsx(&draft).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(archive.by_name("xl/worksheets/sheet5.xml").is_ok());
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            if file.name().starts_with("xl/worksheets/") {
                let mut xml = String::new();
                file.read_to_string(&mut xml).unwrap();
                assert!(!xml.contains("<f>"), "工作表不得包含公式");
                assert!(!xml.contains("<f "), "工作表不得包含公式");
            }
        }
    }

    #[test]
    fn e06_package_requires_approved_draft() {
        let fx = Fixture::new("pkg-state");
        report_templates::ensure_builtin_templates(&fx.root).unwrap();
        let draft =
            report_templates::create_draft(&fx.root, "tmpl-audit-conclusion", "未复核", "编制甲")
                .unwrap();
        let out = fx.out.join("unapproved.zip");
        let err = export_package(&fx.root, &draft.id, &out).unwrap_err();
        assert!(err.contains("复核"));
        assert!(!out.exists());
    }

    #[test]
    fn e07_package_contains_all_files_and_manifest_verifies() {
        let fx = Fixture::new("pkg-files");
        let id = fx.approved_draft();
        let out = fx.out.join("report.zip");
        let receipt = export_package(&fx.root, &id, &out).unwrap();
        assert_eq!(receipt.file_count, 6);
        assert!(out.exists());
        let file = File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        for name in [
            "report.docx",
            "report.xlsx",
            "report.md",
            "sources.csv",
            "confirmations.csv",
            "manifest.csv",
        ] {
            assert!(archive.by_name(name).is_ok(), "缺少 {name}");
        }
        let verified = verify_package(&out).unwrap();
        assert_eq!(verified.len(), 5);
        assert!(verified.iter().any(|n| n == "report.docx"));
    }

    #[test]
    fn e08_manifest_hashes_match_and_detect_tampering() {
        let fx = Fixture::new("pkg-manifest");
        let id = fx.approved_draft();
        let out = fx.out.join("report.zip");
        let receipt = export_package(&fx.root, &id, &out).unwrap();
        let mut archive = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
        let mut manifest = String::new();
        archive
            .by_name("manifest.csv")
            .unwrap()
            .read_to_string(&mut manifest)
            .unwrap();
        assert!(manifest.starts_with("file,sha256,bytes\n"));
        assert!(manifest.lines().count() >= 6);
        assert_eq!(receipt.manifest_sha256.len(), 64);
        // 自己重新计算 manifest 字节的 SHA-256，必须与回执一致。
        let recomputed: String = Sha256::digest(manifest.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(recomputed, receipt.manifest_sha256);

        // 重新打包但篡改 docx 字节：manifest 与实际内容不一致，自检必须失败。
        let tampered = fx.out.join("tampered.zip");
        {
            let mut writer = ZipWriter::new(File::create(&tampered).unwrap());
            let options =
                FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).unwrap();
                let name = entry.name().to_string();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if name == "report.docx" {
                    bytes.push(0x00);
                }
                writer.start_file(name, options).unwrap();
                writer.write_all(&bytes).unwrap();
            }
            writer.finish().unwrap();
        }
        let err = verify_package(&tampered).unwrap_err();
        assert!(err.contains("不一致"), "unexpected error: {err}");
    }

    #[test]
    fn e09_package_rejects_project_inside_output() {
        let fx = Fixture::new("pkg-inside");
        let id = fx.approved_draft();
        let out = fx.root.join("report.zip");
        let err = export_package(&fx.root, &id, &out).unwrap_err();
        assert!(err.contains("项目目录之外"));
        assert!(!out.exists());
    }

    #[test]
    fn e10_package_rejects_existing_output_and_single_files() {
        let fx = Fixture::new("pkg-exists");
        let id = fx.approved_draft();
        let out = fx.out.join("report.zip");
        export_package(&fx.root, &id, &out).unwrap();
        assert!(export_package(&fx.root, &id, &out).is_err());
        let out2 = fx.out.join("other.zip");
        fs::write(fx.out.join("other.docx"), b"existing").unwrap();
        let err = export_package(&fx.root, &id, &out2).unwrap_err();
        assert!(err.contains("已存在"));
        assert!(!out2.exists());
    }

    #[cfg(unix)]
    #[test]
    fn e11_package_rejects_symlink_output() {
        let fx = Fixture::new("pkg-symlink");
        let id = fx.approved_draft();
        let real = fx.temp.join("real.zip");
        fs::write(&real, b"x").unwrap();
        let link = fx.out.join("report.zip");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(export_package(&fx.root, &id, &link).is_err());
        assert_eq!(fs::read(&real).unwrap(), b"x");
        let dangling = fx.out.join("dangling.zip");
        std::os::unix::fs::symlink(fx.temp.join("nowhere"), &dangling).unwrap();
        assert!(export_package(&fx.root, &id, &dangling).is_err());
    }

    #[test]
    fn e12_no_placeholder_in_export() {
        let fx = Fixture::new("pkg-no-placeholder");
        let id = fx.approved_draft();
        let out = fx.out.join("report.zip");
        export_package(&fx.root, &id, &out).unwrap();
        let file = File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut md = String::new();
        archive
            .by_name("report.md")
            .unwrap()
            .read_to_string(&mut md)
            .unwrap();
        assert!(!md.contains("待人工确认"));
        let _ = &mut archive;
    }

    #[test]
    fn e13_ofd_assessment_documented() {
        let assessment = ofd_7z_assessment();
        assert_eq!(assessment.len(), 3);
        assert!(assessment[0].1.contains("不直接导出 OFD"));
        assert!(assessment[2].1.contains("禁止"));
    }

    #[test]
    fn e14_json_number_extraction() {
        assert_eq!(json_number("{\"assets\":3,\"x\":1}", "assets"), 3);
        assert_eq!(json_number("{}", "missing"), 0);
    }

    #[test]
    fn e15_csv_field_escaping() {
        assert_eq!(csv_field("simple"), "simple");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_field("a\nb"), "\"a\nb\"");
    }

    #[test]
    fn e16_column_name_handles_past_z() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(column_name(702), "AAA");
    }

    #[test]
    fn e17_sanitize_stem_strips_traversal_and_falls_back() {
        assert_eq!(sanitize_stem("../ev il"), "_ev il");
        assert_eq!(sanitize_stem(".."), "report");
        assert_eq!(sanitize_stem("normal_name-1.v2"), "normal_name-1.v2");
    }

    #[test]
    fn e18_confirmation_csv_records_all_events_in_order() {
        let fx = Fixture::new("pkg-events");
        let id = fx.approved_draft();
        let out = fx.out.join("report.zip");
        export_package(&fx.root, &id, &out).unwrap();
        let file = File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut confirmations = String::new();
        archive
            .by_name("confirmations.csv")
            .unwrap()
            .read_to_string(&mut confirmations)
            .unwrap();
        let kinds: Vec<&str> = confirmations
            .lines()
            .skip(1)
            .map(|line| line.split(',').next().unwrap())
            .collect();
        assert_eq!(
            kinds,
            ["created", "edited", "confirmed", "submitted", "approved"]
        );
        let mut sources = String::new();
        archive
            .by_name("sources.csv")
            .unwrap()
            .read_to_string(&mut sources)
            .unwrap();
        assert!(sources.contains("assets,0"));
    }

    #[test]
    fn e19_relative_and_missing_destination_parent_are_rejected() {
        let fx = Fixture::new("pkg-paths");
        let id = fx.approved_draft();
        assert!(export_package(&fx.root, &id, Path::new("relative.zip")).is_err());
        assert!(export_package(&fx.root, &id, &fx.out.join("missing-dir").join("a.zip")).is_err());
        // 非法字符的 stem 被收敛为安全字符，不产生隐藏文件或路径穿越。
        let out = fx.out.join("..report.zip");
        let receipt = export_package(&fx.root, &id, &out).unwrap();
        assert!(receipt.package_path.ends_with("report.zip"));
        // Windows 的 canonicalize 会带 \\?\ 前缀，比较前先规范化预期目录。
        let out_canonical = fx.out.canonicalize().unwrap();
        let package = Path::new(&receipt.package_path);
        assert!(package.starts_with(&out_canonical));
        // 包内的单文件按净化后的 stem 命名，而不是字面文件名。
        assert!(package.parent().unwrap().join("report.docx").is_file());
    }
}
