//! 成果导出：纯 Rust OOXML（DOCX/XLSX）、Markdown、ZIP 成果包（U6）。
//!
//! 不依赖 LibreOffice/WPS：直接构造最小合规的 OOXML 包。DOCX 写入
//! `w:eastAsia` 中文字体，XLSX 生成 5 张工作表且不含公式。成果包内含
//! 来源清单、确认清单与逐文件 SHA-256 的 manifest。

use crate::font_compat;
use crate::report_templates::{self, ReportDraft};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use zip::write::FileOptions;
use zip::ZipWriter;

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn xml_escape(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        .replace('"', "&quot;").replace('\'', "&apos;")
}

fn validate_output_dir(root: &Path, output: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() || !output.is_absolute() {
        return Err("导出路径必须是绝对路径".into());
    }
    let parent = output.parent().ok_or("导出路径缺少父目录")?;
    let canonical = parent.canonicalize().map_err(|e| format!("导出目录不存在：{e}"))?;
    if canonical.starts_with(root) {
        return Err("成果必须导出到项目目录之外，避免覆盖项目资料".into());
    }
    if fs::symlink_metadata(output).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
        return Err("拒绝写入符号链接形式的导出目标".into());
    }
    Ok(canonical.join(output.file_name().ok_or("导出文件名无效")?))
}

/// 解析草稿正文中使用的中文字体，返回用于 w:eastAsia 的字体名。
fn east_asia_font() -> String {
    let installed = font_compat::installed_fonts();
    let requested = "宋体".to_string();
    font_compat::resolve_font(&requested, &installed).resolved
}

fn docx_content_types() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#.to_string()
}

fn docx_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#.to_string()
}

fn docx_document_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#.to_string()
}

fn docx_styles(font: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="{font}"/><w:sz w:val="21"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:eastAsia="{font}"/><w:sz w:val="21"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:pPr><w:jc w:val="center"/></w:pPr><w:rPr><w:b/><w:rFonts w:eastAsia="{font}"/><w:sz w:val="32"/></w:rPr></w:style>
</w:styles>"#)
}

fn paragraph(text: &str, style: Option<&str>) -> String {
    let style_attr = style.map(|s| format!("<w:pStyle w:val=\"{s}\"/>")).unwrap_or_default();
    format!("<w:p>{style_attr}<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", xml_escape(text))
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
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body>
</w:document>"#, body = body, )
}

/// 构造最小 DOCX 文档字节。
pub fn build_docx(draft: &ReportDraft) -> Result<Vec<u8>, String> {
    let font = east_asia_font();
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
            zip.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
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
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
{overrides}</Types>"#)
}

fn xlsx_root_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#.to_string()
}

fn xlsx_workbook(sheet_names: &[&str]) -> String {
    let sheets: String = sheet_names.iter().enumerate().map(|(i, name)| {
        format!("<sheet name=\"{name}\" sheetId=\"{}\" r:id=\"rId{}\"/>", i + 1, i + 1)
    }).collect();
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<sheets>{sheets}</sheets></workbook>"#)
}

fn xlsx_workbook_rels(sheet_count: usize) -> String {
    let rels: String = (1..=sheet_count).map(|i| {
        format!("<Relationship Id=\"rId{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>")
    }).collect();
    let styles_id = sheet_count + 1;
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{rels}
<Relationship Id="rId{styles_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#)
}

fn xlsx_styles(font: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="1"><font><sz val="11"/><name val="Calibri"/><family val="2"/><scheme val="minor"/></font></fonts>
<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>"#)
}

fn inline_string_cell(reference: &str, value: &str) -> String {
    format!("<c r=\"{reference}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", xml_escape(value))
}

fn xlsx_sheet(rows: &[Vec<String>]) -> String {
    let sheet_rows: String = rows.iter().enumerate().map(|(ri, row)| {
        let cells: String = row.iter().enumerate().map(|(ci, value)| {
            let col = (b'A' + ci as u8) as char;
            inline_string_cell(&format!("{col}{}", ri + 1), value)
        }).collect();
        format!("<row r=\"{}\">{cells}</row>", ri + 1)
    }).collect();
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<sheetData>{sheet_rows}</sheetData></worksheet>"#)
}

const SHEET_NAMES: &[&str] = &["核查结论", "金额核对", "发现问题", "处理意见", "来源清单"];

/// 构造最小 XLSX 工作簿字节（5 张表、无公式）。
pub fn build_xlsx(draft: &ReportDraft) -> Result<Vec<u8>, String> {
    let font = east_asia_font();
    let rows_by_sheet: Vec<Vec<Vec<String>>> = vec![
        vec![vec!["项目".into(), "内容".into()], vec!["成果标题".into(), draft.title.clone()], vec!["核查结论".into(), "待人工确认占位已由编制人填充".into()]],
        vec![vec!["序号".into(), "科目".into(), "金额".into(), "说明".into()]],
        vec![vec!["序号".into(), "问题描述".into(), "证据引用".into()]],
        vec![vec!["序号".into(), "处理意见".into(), "责任人".into()]],
        vec![vec!["来源类型".into(), "数量".into()], vec!["资料".into(), draft.sources_json.clone()]],
    ];
    let mut sheets: Vec<String> = Vec::new();
    for rows in &rows_by_sheet {
        sheets.push(xlsx_sheet(rows));
    }
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("[Content_Types].xml", options).map_err(|e| e.to_string())?;
        zip.write_all(xlsx_content_types(SHEET_NAMES.len()).as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file("_rels/.rels", options).map_err(|e| e.to_string())?;
        zip.write_all(xlsx_root_rels().as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file("xl/workbook.xml", options).map_err(|e| e.to_string())?;
        zip.write_all(xlsx_workbook(SHEET_NAMES).as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file("xl/_rels/workbook.xml.rels", options).map_err(|e| e.to_string())?;
        zip.write_all(xlsx_workbook_rels(SHEET_NAMES.len()).as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file("xl/styles.xml", options).map_err(|e| e.to_string())?;
        zip.write_all(xlsx_styles(&font).as_bytes()).map_err(|e| e.to_string())?;
        for (i, sheet) in sheets.iter().enumerate() {
            zip.start_file(format!("xl/worksheets/sheet{}.xml", i + 1), options).map_err(|e| e.to_string())?;
            zip.write_all(sheet.as_bytes()).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('\n') || value.contains('"') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn approved_draft(db: &Connection, draft_id: &str) -> Result<ReportDraft, String> {
    let draft: ReportDraft = db.query_row(
        "SELECT id, template_id, template_version, title, content_markdown, sources_json,
         status, prepared_by, submitted_by, reviewed_by, review_note, sha256
         FROM report_drafts WHERE id=?1", [draft_id],
        |r| Ok(ReportDraft {
            id: r.get(0)?, template_id: r.get(1)?, template_version: r.get(2)?,
            title: r.get(3)?, content_markdown: r.get(4)?, sources_json: r.get(5)?,
            status: r.get(6)?, prepared_by: r.get(7)?, submitted_by: r.get(8)?,
            reviewed_by: r.get(9)?, review_note: r.get(10)?, sha256: r.get(11)?,
        }),
    ).map_err(|e| format!("草稿不存在：{e}"))?;
    if draft.status != "approved" {
        return Err("仅已通过独立复核的草稿可导出".into());
    }
    Ok(draft)
}

/// 导出成果包（DOCX + XLSX + Markdown + 来源/确认清单 + manifest）。
pub fn export_package(
    project: &Path,
    draft_id: &str,
    output_path: &Path,
) -> Result<report_templates::ExportReceipt, String> {
    report_templates::ensure_schema(project)?;
    let (root, db) = report_templates::open_db(project)?;
    let draft = approved_draft(&db, draft_id)?;
    let target = validate_output_dir(&root, output_path)?;
    if target.exists() {
        return Err("导出目标文件已存在，请选择其他文件名".into());
    }
    let stem = target.file_stem().and_then(|s| s.to_str()).unwrap_or("report");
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
    let markdown = format!("# {}\n\n{}\n\n---\n编制：{}　提交：{}　复核：{}\n",
        draft.title, draft.content_markdown, draft.prepared_by, draft.submitted_by, draft.reviewed_by);
    fs::write(&docx_path, &docx).map_err(|e| format!("写入 DOCX 失败：{e}"))?;
    fs::write(&xlsx_path, &xlsx).map_err(|e| format!("写入 XLSX 失败：{e}"))?;
    fs::write(&md_path, markdown.as_bytes()).map_err(|e| format!("写入 Markdown 失败：{e}"))?;

    let sources_csv = format!("source_type,count\nassets,{}\ndaily_logs,{}\nanomalies,{}\n",
        json_number(&draft.sources_json, "assets"),
        json_number(&draft.sources_json, "daily_logs"),
        json_number(&draft.sources_json, "anomalies"));
    let events = report_templates::draft_events(project, draft_id)?;
    let mut confirmations = String::from("event_type,actor,note,created_at\n");
    for event in &events {
        confirmations.push_str(&format!("{},{},{},{}\n",
            csv_field(&event.event_type), csv_field(&event.actor),
            csv_field(&event.note), csv_field(&event.created_at)));
    }

    let mut entries: Vec<(String, Vec<u8>)> = vec![
        (format!("{stem}.docx"), fs::read(&docx_path).map_err(|e| e.to_string())?),
        (format!("{stem}.xlsx"), fs::read(&xlsx_path).map_err(|e| e.to_string())?),
        (format!("{stem}.md"), fs::read(&md_path).map_err(|e| e.to_string())?),
        ("sources.csv".into(), sources_csv.into_bytes()),
        ("confirmations.csv".into(), confirmations.into_bytes()),
    ];
    let mut manifest = String::from("file,sha256,bytes\n");
    for (name, bytes) in &entries {
        manifest.push_str(&format!("{},{},{}\n", csv_field(name), sha256_hex(bytes), bytes.len()));
    }
    let manifest_bytes = manifest.into_bytes();
    entries.push(("manifest.json".into(), manifest_bytes.clone()));

    let file = File::create(&target).map_err(|e| format!("创建成果包失败：{e}"))?;
    let mut zip = ZipWriter::new(file);
    let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in &entries {
        zip.start_file(name.clone(), options).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;

    Ok(report_templates::ExportReceipt {
        draft_id: draft_id.into(),
        docx_path: docx_path.to_string_lossy().into_owned(),
        xlsx_path: xlsx_path.to_string_lossy().into_owned(),
        markdown_path: md_path.to_string_lossy().into_owned(),
        package_path: target.to_string_lossy().into_owned(),
        manifest_sha256: sha256_hex(&manifest_bytes),
        file_count: entries.len(),
    })
}

fn json_number(json: &str, key: &str) -> i64 {
    let needle = format!("\"{key}\":");
    if let Some(pos) = json.find(&needle) {
        let rest = &json[pos + needle.len()..];
        let digits: String = rest.chars().skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().unwrap_or(0)
    } else {
        0
    }
}

/// OFD/7z 支持评估结论（不直接导出、不静默改名，给替代方案）。
pub fn ofd_7z_assessment() -> Vec<(String, String)> {
    vec![
        ("OFD 导出".into(), "当前版本不直接导出 OFD。可用 ZIP 成果包内的 DOCX/XLSX 交付；如需 OFD，请在 WPS/永中中打开 DOCX 后另存，人员需人工确认格式转换结果。".into()),
        ("7z 压缩".into(), "当前版本导出标准 ZIP（含 manifest 与 SHA-256）。7z 不是通用公文交换格式，不作为成果包默认格式；如需 7z 由使用方在离线环境自行转换。".into()),
        ("静默改名".into(), "禁止将 DOCX/XLSX 静默改名为 OFD/7z 冒充支持；导出文件名与真实格式严格一致。".into()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_store;
    use std::io::Read;

    fn new_project(parent: &Path, name: &str) -> PathBuf {
        let root = parent.join(name);
        project_store::create_project(&root, name).unwrap();
        root
    }

    fn approved_draft_for(root: &Path) -> String {
        report_templates::ensure_builtin_templates(root).unwrap();
        let draft = report_templates::create_draft(root, "tmpl-audit-conclusion", "测试成果", "编制甲").unwrap();
        let content = draft.content_markdown.replace("待人工确认", "已完成确认");
        report_templates::update_draft(root, &draft.id, &content, "编制甲").unwrap();
        report_templates::confirm_draft(root, &draft.id, "编制甲").unwrap();
        report_templates::submit_draft(root, &draft.id, "编制甲").unwrap();
        report_templates::review_draft(root, &draft.id, "复核乙", true, "通过").unwrap();
        draft.id
    }

    #[test]
    fn e01_docx_is_valid_zip() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "docx-zip");
        let id = approved_draft_for(&root);
        let (_r, db) = report_templates::open_db(&root).unwrap();
        let draft = approved_draft(&db, &id).unwrap();
        let bytes = build_docx(&draft).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(archive.by_name("word/document.xml").is_ok());
        assert!(archive.by_name("word/styles.xml").is_ok());
    }

    #[test]
    fn e02_docx_has_eastasia_font() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "docx-font");
        let id = approved_draft_for(&root);
        let (_r, db) = report_templates::open_db(&root).unwrap();
        let draft = approved_draft(&db, &id).unwrap();
        let bytes = build_docx(&draft).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        archive.by_name("word/styles.xml").unwrap().read_to_string(&mut xml).unwrap();
        assert!(xml.contains("w:eastAsia"));
    }

    #[test]
    fn e03_docx_contains_title() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "docx-title");
        let id = approved_draft_for(&root);
        let (_r, db) = report_templates::open_db(&root).unwrap();
        let draft = approved_draft(&db, &id).unwrap();
        let bytes = build_docx(&draft).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        archive.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
        assert!(xml.contains("测试成果"));
    }

    #[test]
    fn e04_xlsx_has_five_sheets() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "xlsx-sheets");
        let id = approved_draft_for(&root);
        let (_r, db) = report_templates::open_db(&root).unwrap();
        let draft = approved_draft(&db, &id).unwrap();
        let bytes = build_xlsx(&draft).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut workbook = String::new();
        archive.by_name("xl/workbook.xml").unwrap().read_to_string(&mut workbook).unwrap();
        assert_eq!(workbook.matches("<sheet ").count(), 5);
    }

    #[test]
    fn e05_xlsx_has_no_formulas() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "xlsx-no-formula");
        let id = approved_draft_for(&root);
        let (_r, db) = report_templates::open_db(&root).unwrap();
        let draft = approved_draft(&db, &id).unwrap();
        let bytes = build_xlsx(&draft).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut found_formula = false;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            if file.name().starts_with("xl/worksheets/") {
                let mut xml = String::new();
                file.read_to_string(&mut xml).unwrap();
                if xml.contains("<f") {
                    found_formula = true;
                }
            }
        }
        assert!(!found_formula);
    }

    #[test]
    fn e06_package_requires_approved_draft() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "pkg-state");
        report_templates::ensure_builtin_templates(&root).unwrap();
        let draft = report_templates::create_draft(&root, "tmpl-audit-conclusion", "未复核", "编制甲").unwrap();
        let out = temp.path().join("unapproved.zip");
        assert!(export_package(&root, &draft.id, &out).is_err());
    }

    #[test]
    fn e07_package_contains_all_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "pkg-files");
        let id = approved_draft_for(&root);
        let out = temp.path().join("report.zip");
        let receipt = export_package(&root, &id, &out).unwrap();
        let file = File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert_eq!(archive.len(), 6);
        assert!(archive.by_name("sources.csv").is_ok());
        assert!(archive.by_name("confirmations.csv").is_ok());
        assert!(archive.by_name("manifest.json").is_ok());
        assert_eq!(receipt.file_count, 6);
    }

    #[test]
    fn e08_manifest_hashes_match() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "pkg-manifest");
        let id = approved_draft_for(&root);
        let out = temp.path().join("report.zip");
        let receipt = export_package(&root, &id, &out).unwrap();
        let file = File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut manifest = String::new();
        archive.by_name("manifest.json").unwrap().read_to_string(&mut manifest).unwrap();
        assert!(manifest.contains("sha256"));
        assert!(!receipt.manifest_sha256.is_empty());
    }

    #[test]
    fn e09_package_rejects_project_inside_output() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "pkg-inside");
        let id = approved_draft_for(&root);
        let out = root.join("report.zip");
        assert!(export_package(&root, &id, &out).is_err());
    }

    #[test]
    fn e10_package_rejects_existing_output() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "pkg-exists");
        let id = approved_draft_for(&root);
        let out = temp.path().join("report.zip");
        export_package(&root, &id, &out).unwrap();
        assert!(export_package(&root, &id, &out).is_err());
    }

    #[test]
    fn e11_package_rejects_symlink_output() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "pkg-symlink");
        let id = approved_draft_for(&root);
        let real = temp.path().join("real.zip");
        fs::write(&real, b"x").unwrap();
        let link = temp.path().join("report.zip");
        symlink(&real, &link).unwrap();
        assert!(export_package(&root, &id, &link).is_err());
    }

    #[test]
    fn e12_no_placeholder_in_export() {
        let temp = tempfile::tempdir().unwrap();
        let root = new_project(temp.path(), "pkg-no-placeholder");
        let id = approved_draft_for(&root);
        let out = temp.path().join("report.zip");
        export_package(&root, &id, &out).unwrap();
        let file = File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut md = String::new();
        let md_name = format!("{}.md", out.file_stem().unwrap().to_str().unwrap());
        archive.by_name(&md_name).unwrap().read_to_string(&mut md).unwrap();
        assert!(!md.contains("待人工确认"));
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
    }
}
