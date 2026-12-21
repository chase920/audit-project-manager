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
      role="presentation"
      onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}
      style={{ position: "fixed", inset: 0, zIndex: 10000, background: "rgba(10,15,25,.72)", display: "flex", alignItems: "center", justifyContent: "center", padding: 18 }}
    >
      <section role="dialog" aria-modal="true" aria-label="Office 文档预览" style={{ width: "min(1100px, 100%)", height: "min(92vh, 900px)", display: "flex", flexDirection: "column", background: "var(--surface, #fff)", color: "var(--text, #111827)", border: "1px solid var(--border)", borderRadius: 14, overflow: "hidden", boxShadow: "0 24px 80px rgba(0,0,0,.35)" }}>
        <header style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12, padding: "12px 16px", borderBottom: "1px solid var(--border)" }}>
          <div style={{ minWidth: 0 }}>
            <strong style={{ display: "block", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{title}</strong>
            <small style={{ color: "var(--muted)" }}>本地只读预览 · {preview?.format.toUpperCase() || "Office"}</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={18} /></button>
        </header>
        <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: 20 }}>
          {loading ? <p style={{ color: "var(--muted)", fontSize: 13 }}>正在读取并解析 Office 文件…</p>
            : error ? <p role="alert" style={{ color: "var(--danger, #b42318)", fontSize: 13, overflowWrap: "anywhere" }}>{error}</p>
            : preview?.format === "docx" ? (
              <article style={{ maxWidth: 820, margin: "0 auto", lineHeight: 1.8, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
                {preview.paragraphs.length === 0 ? <p style={{ color: "var(--muted)" }}>文档中未提取到正文文本。</p>
                  : preview.paragraphs.map((paragraph, index) => <p key={index} style={{ margin: "0 0 12px" }}>{paragraph}</p>)}
              </article>
            ) : preview?.format === "pptx" ? (
              <article style={{ maxWidth: 900, margin: "0 auto", lineHeight: 1.8, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
                {preview.paragraphs.length === 0 ? <p style={{ color: "var(--muted)" }}>幻灯片中未提取到文本。</p> : preview.paragraphs.map((paragraph, index) => <section key={index} style={{ margin: "0 0 18px", padding: 14, border: "1px solid var(--border)", borderRadius: 8 }}><b>幻灯片 {index + 1}</b><p>{paragraph}</p></section>)}
              </article>
            ) : preview?.format === "xlsx" ? (
              <div>
                {preview.sheets.map((sheet) => (
                  <section key={sheet.name} style={{ marginBottom: 18 }}>
                    <h3 style={{ fontSize: 14, margin: "0 0 10px" }}>{sheet.name}</h3>
                    {sheet.rows.length === 0 ? <p style={{ color: "var(--muted)" }}>工作表为空或没有可预览的单元格。</p> : (
                      <div style={{ overflow: "auto", border: "1px solid var(--border)", borderRadius: 8 }}>
                        <table style={{ borderCollapse: "collapse", width: "100%", fontSize: 12 }}>
                          <tbody>{sheet.rows.map((row, rowIndex) => (
                            <tr key={rowIndex}>{row.map((cell, cellIndex) => <td key={cellIndex} style={{ borderBottom: "1px solid var(--border)", borderRight: "1px solid var(--border)", padding: "7px 9px", minWidth: 80, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{cell}</td>)}</tr>
                          ))}</tbody>
                        </table>
                      </div>
                    )}
                  </section>
                ))}
              </div>
            ) : null}
          {preview?.truncated && <p style={{ marginTop: 16, color: "var(--muted)", fontSize: 12 }}>为保障性能，当前仅显示文件前部的有限内容；原始文件未被修改。</p>}
        </div>
      </section>
    </div>
  );
}
