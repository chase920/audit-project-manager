import { useCallback, useEffect, useState } from "react";
import type { FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { Download, FileSearch, RefreshCw, ShieldCheck } from "lucide-react";

type CatalogEntry = {
  name: string;
  relative_path: string;
  extension: string;
  category: string;
  size_bytes: number;
  modified_unix_ms: number | null;
  depth: number;
  sha256: string | null;
};
type CatalogReport = {
  root_name: string;
  entries: CatalogEntry[];
  total_files: number;
  total_bytes: number;
  skipped_symlinks: number;
  skipped_special: number;
  truncated: boolean;
};

const categories = ["全部分类", "公共资料", "专门资料", "项目成果", "项目文件", "其他文件"];
const formatBytes = (value: number) => {
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  return `${(value / 1024 / 1024).toFixed(2)} MB`;
};

export default function ProjectFileCatalogWorkspace({ projectPath }: { projectPath: string }) {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("全部分类");
  const [extension, setExtension] = useState("");
  const [minSize, setMinSize] = useState("");
  const [maxSize, setMaxSize] = useState("");
  const [includeHash, setIncludeHash] = useState(false);
  const [report, setReport] = useState<CatalogReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(async () => {
    if (!projectPath || loading) return;
    const lowerBound = minSize === "" ? null : Number(minSize);
    const upperBound = maxSize === "" ? null : Number(maxSize);
    if ((lowerBound !== null && (!Number.isSafeInteger(lowerBound) || lowerBound < 0)) ||
        (upperBound !== null && (!Number.isSafeInteger(upperBound) || upperBound < 0))) {
      setError("文件大小必须是 0 到安全整数范围内的字节数。");
      return;
    }
    if (lowerBound !== null && upperBound !== null && lowerBound > upperBound) {
      setError("最小字节数不能大于最大字节数。");
      return;
    }
    setLoading(true);
    setError("");
    setNotice("");
    try {
      const result = await invoke<CatalogReport>("build_project_catalog", {
        projectPath,
        query: query.trim() || null,
        category: category === "全部分类" ? null : category,
        extension: extension.trim().replace(/^\./, "") || null,
        minSize: lowerBound,
        maxSize: upperBound,
        includeHash,
        limit: 10000,
      });
      setReport(result);
    } catch (reason) {
      setError(String(reason));
      setReport(null);
    } finally {
      setLoading(false);
    }
  }, [projectPath, query, category, extension, minSize, maxSize, includeHash, loading]);

  useEffect(() => { void load(); }, [projectPath]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    await load();
  }

  async function exportCsv() {
    if (!projectPath || exporting) return;
    setExporting(true);
    setError("");
    setNotice("");
    try {
      const outputPath = await save({
        title: "导出项目文件地图",
        defaultPath: "项目文件地图.csv",
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
      if (!outputPath) return;
      const count = await invoke<number>("export_project_file_catalog", { projectPath, outputPath });
      setNotice(`已导出 ${count} 条文件记录。单文件不超过 256 MB 时附带 SHA-256，可用于线下核对。`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setExporting(false);
    }
  }

  return (
    <section className="asset-section">
      <div className="section-heading">
        <div><h2>项目文件地图</h2><span>按目录、资料类别和文件类型建立只读清单</span></div>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="outline-button" onClick={() => void load()} disabled={loading}><RefreshCw size={14} />刷新</button>
          <button className="outline-button" onClick={() => void exportCsv()} disabled={exporting || loading}><Download size={14} />{exporting ? "导出中…" : "导出 CSV"}</button>
        </div>
      </div>
      <form onSubmit={submit} style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit,minmax(145px,1fr))", gap: 9, margin: "14px 0" }}>
        <label className="field-label">文件名 / 路径
          <input value={query} onChange={event => setQuery(event.target.value)} placeholder="搜索文件或目录" maxLength={256} />
        </label>
        <label className="field-label">资料分类
          <select value={category} onChange={event => setCategory(event.target.value)}>
            {categories.map(value => <option key={value}>{value}</option>)}
          </select>
        </label>
        <label className="field-label">扩展名
          <input value={extension} onChange={event => setExtension(event.target.value)} placeholder="例如 pdf / xlsx" maxLength={32} />
        </label>
        <label className="field-label">最小字节数
          <input type="number" min="0" value={minSize} onChange={event => setMinSize(event.target.value)} />
        </label>
        <label className="field-label">最大字节数
          <input type="number" min="0" value={maxSize} onChange={event => setMaxSize(event.target.value)} />
        </label>
        <div style={{ display: "flex", alignItems: "end", gap: 10 }}>
          <label style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12, paddingBottom: 10 }}>
            <input type="checkbox" checked={includeHash} onChange={event => setIncludeHash(event.target.checked)} />计算 SHA-256
          </label>
          <button className="primary-button" type="submit" disabled={loading}><FileSearch size={14} />检索</button>
        </div>
      </form>
      {error && <p role="alert" className="form-error">{error}</p>}
      {notice && <p role="status" className="insights-export-message">{notice}</p>}
      {report && <>
        <div style={{ display: "flex", flexWrap: "wrap", gap: 16, padding: "10px 0", color: "var(--muted)", fontSize: 12 }}>
          <b>{report.root_name}</b><span>扫描文件 {report.total_files} 个</span><span>总大小 {formatBytes(report.total_bytes)}</span>
          <span>当前结果 {report.entries.length} 条</span>
          <span>跳过符号链接 {report.skipped_symlinks}</span><span>跳过特殊文件 {report.skipped_special}</span>
        </div>
        {report.truncated && <p role="status" className="form-error">目录扫描达到安全上限，当前清单可能不完整，请按子目录缩小范围。</p>}
        <div style={{ overflowX: "auto" }}>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 12, minWidth: 620 }}>
            <thead><tr>{["文件 / 相对路径", "分类", "类型", "大小", "SHA-256"].map(label => <th key={label} style={{ textAlign: "left", padding: 9, borderBottom: "1px solid var(--line)" }}>{label}</th>)}</tr></thead>
            <tbody>{report.entries.map(entry => <tr key={entry.relative_path}>
              <td style={{ padding: 9, borderBottom: "1px solid var(--line)", maxWidth: 360, overflowWrap: "anywhere" }}>
                <b>{entry.name}</b><small style={{ display: "block", color: "var(--muted)" }}>{entry.relative_path}</small>
              </td>
              <td style={{ padding: 9, borderBottom: "1px solid var(--line)" }}>{entry.category}</td>
              <td style={{ padding: 9, borderBottom: "1px solid var(--line)" }}>{entry.extension || "—"}</td>
              <td style={{ padding: 9, borderBottom: "1px solid var(--line)", whiteSpace: "nowrap" }}>{formatBytes(entry.size_bytes)}</td>
              <td style={{ padding: 9, borderBottom: "1px solid var(--line)", maxWidth: 180, overflowWrap: "anywhere" }}>{entry.sha256 || "—"}</td>
            </tr>)}</tbody>
          </table>
          {report.entries.length === 0 && <p className="asset-empty">没有符合条件的文件。</p>}
        </div>
        <p style={{ display: "flex", alignItems: "center", gap: 6, color: "var(--muted)", fontSize: 11, marginTop: 12 }}>
          <ShieldCheck size={14} />只读扫描，不修改项目文件；内部 .audit 数据库与快照目录不会出现在清单中。
        </p>
      </>}
    </section>
  );
}
