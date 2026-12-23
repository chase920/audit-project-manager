import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { X } from "lucide-react";

type SheetPreview = { name: string; rows: string[][]; truncated: boolean };
type OfficePreview = { format: string; paragraphs: string[]; sheets: SheetPreview[]; truncated: boolean };

export default function OfficePreviewModal({
  projectPath,
  relativePath,
  title,
  onClose,
}: {
  projectPath: string;
  relativePath: string;
  title: string;
  onClose: () => void;
}) {
  const [preview, setPreview] = useState<OfficePreview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError("");
    invoke<OfficePreview>("read_project_office_preview", { projectPath, relativePath })
      .then((result) => { if (!cancelled) setPreview(result); })
      .catch((reason: unknown) => { if (!cancelled) setError(String(reason)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [projectPath, relativePath]);

  return (
    <div
      className="overlay-backdrop"
      role="presentation"
      onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}
    >
      <section className="preview-dialog" role="dialog" aria-modal="true" aria-label="Office 文档预览">
        <header className="preview-header">
          <div className="preview-title-wrap">
            <strong className="preview-title">{title}</strong>
            <small className="preview-subtitle">本地只读预览 · {preview?.format.toUpperCase() || "Office"}</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={18} /></button>
        </header>
        <div className="preview-body">
          {loading ? <p className="preview-hint">正在读取并解析 Office 文件…</p>
            : error ? <p role="alert" className="preview-error">{error}</p>
            : preview?.format === "docx" ? (
              <article className="preview-doc">
                {preview.paragraphs.length === 0 ? <p className="preview-muted">文档中未提取到正文文本。</p>
                  : preview.paragraphs.map((paragraph, index) => <p key={index}>{paragraph}</p>)}
              </article>
            ) : preview?.format === "pptx" ? (
              <article className="preview-slides">
                {preview.paragraphs.length === 0 ? <p className="preview-muted">幻灯片中未提取到文本。</p> : preview.paragraphs.map((paragraph, index) => (
                  <section key={index} className="preview-slide"><b>幻灯片 {index + 1}</b><p>{paragraph}</p></section>
                ))}
              </article>
            ) : preview?.format === "xlsx" ? (
              <div>
                {preview.sheets.map((sheet) => (
                  <section key={sheet.name} className="preview-sheet">
                    <h3>{sheet.name}</h3>
                    {sheet.rows.length === 0 ? <p className="preview-muted">工作表为空或没有可预览的单元格。</p> : (
                      <div className="preview-table-wrap">
                        <table className="preview-table">
                          <tbody>{sheet.rows.map((row, rowIndex) => (
                            <tr key={rowIndex}>{row.map((cell, cellIndex) => <td key={cellIndex}>{cell}</td>)}</tr>
                          ))}</tbody>
                        </table>
                      </div>
                    )}
                  </section>
                ))}
              </div>
            ) : null}
          {preview?.truncated && <p className="preview-truncated">为保障性能，当前仅显示文件前部的有限内容；原始文件未被修改。</p>}
        </div>
      </section>
    </div>
  );
}
