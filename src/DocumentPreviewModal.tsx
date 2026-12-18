import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/tauri";
import * as XLSX from "xlsx";
import { ChevronLeft, ChevronRight, FileSpreadsheet, FileText, X } from "lucide-react";

function decodeBase64(encoded: string): Uint8Array {
  const binary = atob(encoded);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function extensionOf(path: string): "docx" | "xlsx" | "" {
  const lower = path.toLowerCase();
  if (lower.endsWith(".docx")) return "docx";
  if (lower.endsWith(".xlsx")) return "xlsx";
  return "";
}

export type DocumentPreviewResult =
  | { kind: "docx"; html: string }
  | { kind: "xlsx"; sheets: { name: string; rows: string[][] }[] };

export default function DocumentPreviewModal({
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
  const kind = extensionOf(relativePath);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [docxHtml, setDocxHtml] = useState("");
  const [sheets, setSheets] = useState<{ name: string; rows: string[][] }[]>([]);
  const [sheetIndex, setSheetIndex] = useState(0);

  useEffect(() => {
    let disposed = false;
    setLoading(true);
    setError("");
    setDocxHtml("");
    setSheets([]);
    setSheetIndex(0);

    async function load() {
      const payload = await invoke<ArrayBuffer | string>("read_project_document", { projectPath, relativePath });
      if (disposed) return;
      const bytes = typeof payload === "string" ? decodeBase64(payload) : new Uint8Array(payload);
      const arrayBuffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
      if (kind === "docx") {
        // @ts-expect-error mammoth 的浏览器构建没有类型声明文件
        const mammoth = await import("mammoth/mammoth.browser.min.js");
        const result = await (mammoth.default ?? mammoth).convertToHtml({ arrayBuffer });
        if (!disposed) {
          setDocxHtml(result.value || "");
          setLoading(false);
        }
        return;
      }
      const workbook = XLSX.read(new Uint8Array(arrayBuffer), { type: "array", cellDates: true });
      const parsed = workbook.SheetNames.map((name) => {
        const sheet = workbook.Sheets[name];
        const rows = XLSX.utils.sheet_to_json<string[]>(sheet, { header: 1, blankrows: true, defval: "", raw: false }) as string[][];
        return { name, rows };
      });
      if (!disposed) {
        setSheets(parsed);
        setLoading(false);
      }
    }

    load().catch((reason: unknown) => {
      if (disposed) return;
      const message = String(reason);
      setError(message.includes("仅支持") || message.includes("格式") || message.includes("为空") || message.includes("上限")
        ? message
        : `文档解析失败：${message}`);
      setLoading(false);
    });

    return () => {
      disposed = true;
    };
  }, [projectPath, relativePath, kind]);

  const activeSheet = sheets[sheetIndex];
  const maxColumns = Math.min(60, activeSheet ? activeSheet.rows.reduce((max, row) => Math.max(max, row.length), 0) : 0);
  const body = (() => {
    if (loading) return <p style={{ color: "var(--muted)", fontSize: "var(--fs-13)" }}>正在读取并解析文档…</p>;
    if (error) return <p role="alert" style={{ color: "var(--danger, #b42318)", fontSize: "var(--fs-13)", maxWidth: 620, overflowWrap: "anywhere" }}>{error}</p>;
    if (kind === "docx") {
      return <article className="docx-preview" style={{ maxWidth: "100%", overflowX: "auto" }} dangerouslySetInnerHTML={{ __html: docxHtml || "<p>（文档内容为空）</p>" }} />;
    }
    if (!activeSheet || activeSheet.rows.length === 0) {
      return <p style={{ color: "var(--muted)", fontSize: "var(--fs-13)" }}>（该表格为空）</p>;
    }
    return (
      <div style={{ maxWidth: "100%", overflow: "auto" }}>
      <table className="xlsx-preview-table">
        <tbody>
          {activeSheet.rows.slice(0, 500).map((row, rowIndex) => (
            <tr key={rowIndex}>
              {Array.from({ length: maxColumns }).map((_unused, columnIndex) => (
                <td key={columnIndex}>{row[columnIndex] ?? ""}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      </div>
    );
  })();

  return (
    <div
      role="presentation"
      onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}
      style={{ position: "fixed", top: 0, right: 0, bottom: 0, left: 0, zIndex: 10000, background: "rgba(10,15,25,.72)", display: "flex", alignItems: "center", justifyContent: "center", padding: "var(--sp-18)" }}
    >
      <section role="dialog" aria-modal="true" aria-label="文档预览" style={{ width: "min(1100px, 100%)", height: "min(92vh, 900px)", display: "flex", flexDirection: "column", background: "var(--surface, #fff)", color: "var(--text, #111827)", border: "1px solid var(--border)", borderRadius: 14, overflow: "hidden", boxShadow: "0 24px 80px rgba(0,0,0,.35)" }}>
        <header data-fg="12" style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "var(--sp-12)", padding: "var(--sp-12) var(--sp-16)", borderBottom: "1px solid var(--border)" }}>
          <div style={{ minWidth: 0 }}>
            <strong style={{ display: "block", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{title}</strong>
            <small data-fg="6" style={{ color: "var(--muted)", display: "flex", alignItems: "center", gap: "var(--sp-6)" }}>
              {kind === "docx" ? <FileText size={12} /> : <FileSpreadsheet size={12} />}本地只读预览 · {kind === "docx" ? "DOCX" : "XLSX"}
            </small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={18} /></button>
        </header>
        <div data-fg="8" style={{ display: "flex", alignItems: "center", justifyContent: "center", flexWrap: "wrap", gap: "var(--sp-8)", padding: "var(--sp-9) var(--sp-12)", borderBottom: "1px solid var(--border)" }}>
          {kind === "xlsx" && sheets.length > 1 ? (
            <>
              <button className="subtle-button" disabled={sheetIndex <= 0} onClick={() => setSheetIndex((value) => Math.max(0, value - 1))}><ChevronLeft size={15} />上一张</button>
              <select aria-label="选择工作表" value={sheetIndex} onChange={(event) => setSheetIndex(Number(event.target.value))}>
                {sheets.map((sheet, index) => <option key={sheet.name} value={index}>{sheet.name}</option>)}
              </select>
              <button className="subtle-button" disabled={sheetIndex >= sheets.length - 1} onClick={() => setSheetIndex((value) => Math.min(sheets.length - 1, value + 1))}>下一张<ChevronRight size={15} /></button>
              <span style={{ fontSize: "var(--fs-12)", fontVariantNumeric: "tabular-nums" }}>{sheetIndex + 1} / {sheets.length} 张</span>
            </>
          ) : <span style={{ fontSize: "var(--fs-12)", color: "var(--muted)" }}>{kind === "docx" ? "DOCX 文档" : "XLSX 表格"}{kind === "xlsx" && activeSheet && activeSheet.rows.length > 500 ? " · 仅显示前 500 行" : ""}</span>}
        </div>
        <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "var(--sp-18)", display: "flex", justifyContent: "center", alignItems: loading || error ? "center" : "flex-start", background: "var(--surface-muted, #eef1f5)" }}>
          {body}
        </div>
      </section>
    </div>
  );
}
