import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { Download, FolderTree, Hash, RefreshCw } from "lucide-react";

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

const CATEGORIES = ["公共资料", "专门资料", "项目成果", "项目文件", "其他文件"];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

function formatModified(value: number | null): string {
  if (!value) return "—";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "—";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function shortHash(value: string | null): string {
  if (!value) return "—";
  return `${value.slice(0, 10)}…`;
}

export default function FileMapWorkspace({ projectPath }: { projectPath: string }) {
  const [report, setReport] = useState<CatalogReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [exporting, setExporting] = useState(false);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const [extension, setExtension] = useState("");
  const [minSize, setMinSize] = useState("");
  const [maxSize, setMaxSize] = useState("");
  const [includeHash, setIncludeHash] = useState(false);
  const [limit, setLimit] = useState("500");

  async function loadCatalog() {
    if (!projectPath || loading) return;
    setLoading(true);
    setError("");
    setMessage("");
    try {
      const value = await invoke<CatalogReport>("build_project_catalog", {
        projectPath,
        query: query.trim() || null,
        category: category || null,
        extension: extension.trim().replace(/^\./, "") || null,
        minSize: minSize.trim() ? Number(minSize) : null,
        maxSize: maxSize.trim() ? Number(maxSize) : null,
        includeHash,
        limit: limit.trim() ? Number(limit) : null,
      });
      setReport(value);
    } catch (e) {
      setReport(null);
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    setReport(null);
    setError("");
    setMessage("");
    void loadCatalog();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projectPath]);

  async function exportCatalog() {
    if (exporting || !projectPath) return;
    setExporting(true);
    setError("");
    setMessage("");
    try {
      const outputPath = await save({ defaultPath: "项目文件清单.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (!outputPath) return;
      const count = await invoke<number>("export_project_file_catalog", { projectPath, outputPath });
      setMessage(`已导出 ${count} 个文件的清单：${outputPath}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  }

  const entries = report?.entries ?? [];
  const directoryRows = useMemo(() => {
    const groups = new Map<string, { count: number; bytes: number; depth: number }>();
    for (const entry of entries) {
      const parts = entry.relative_path.split("/");
      const dir = parts.slice(0, -1).join("/") || "（项目根目录）";
      const current = groups.get(dir) ?? { count: 0, bytes: 0, depth: entry.depth };
      current.count += 1;
      current.bytes += entry.size_bytes;
      groups.set(dir, current);
    }
    return Array.from(groups.entries())
      .map(([path, info]) => ({ path, ...info }))
      .sort((a, b) => a.path.localeCompare(b.path));
  }, [entries]);

  return <section className="filemap-workspace">
    <div className="insights-heading">
      <div><h2>文件地图</h2><p>只读扫描项目目录，按目录层级查看文件分布、分类与内容摘要，可导出 CSV 清单留痕。</p></div>
      <div className="insights-actions">
        <button className="outline-button" onClick={() => void exportCatalog()} disabled={exporting || !projectPath}><Download size={14} />{exporting ? "导出中…" : "导出 CSV 清单"}</button>
        <button className="outline-button" onClick={() => void loadCatalog()} disabled={loading}><RefreshCw size={14} />{loading ? "扫描中…" : "重新扫描"}</button>
      </div>
    </div>

    <form className="filemap-filter" onSubmit={(e) => { e.preventDefault(); void loadCatalog(); }}>
      <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="按名称或相对路径筛选…" maxLength={256} aria-label="文件筛选关键词" />
      <select value={category} onChange={(e) => setCategory(e.target.value)} aria-label="按分类筛选">
        <option value="">全部分类</option>
        {CATEGORIES.map((item) => <option key={item} value={item}>{item}</option>)}
      </select>
      <input value={extension} onChange={(e) => setExtension(e.target.value)} placeholder="扩展名，如 pdf" maxLength={32} aria-label="按扩展名筛选" />
      <input value={minSize} onChange={(e) => setMinSize(e.target.value.replace(/[^0-9]/g, ""))} placeholder="最小字节数" inputMode="numeric" aria-label="最小文件大小（字节）" />
      <input value={maxSize} onChange={(e) => setMaxSize(e.target.value.replace(/[^0-9]/g, ""))} placeholder="最大字节数" inputMode="numeric" aria-label="最大文件大小（字节）" />
      <input value={limit} onChange={(e) => setLimit(e.target.value.replace(/[^0-9]/g, ""))} placeholder="结果上限" inputMode="numeric" aria-label="结果数量上限" />
      <label className="filemap-hash-toggle"><input type="checkbox" checked={includeHash} onChange={(e) => setIncludeHash(e.target.checked)} />计算 SHA-256</label>
      <button className="primary-button" type="submit" disabled={loading}><FolderTree size={14} />{loading ? "扫描中…" : "应用筛选"}</button>
    </form>

    {error && <div className="insights-error" role="alert">{error}</div>}
    {message && <div className="insights-export-message" role="status">{message}</div>}

    {report && <div className="filemap-summary">
      <span>项目目录：<b>{report.root_name}</b></span>
      <span>文件总数：<b>{report.total_files}</b></span>
      <span>总大小：<b>{formatBytes(report.total_bytes)}</b></span>
      <span>当前显示：<b>{entries.length}</b></span>
      {report.skipped_symlinks > 0 && <span className="filemap-warn">已跳过 {report.skipped_symlinks} 个符号链接</span>}
      {report.skipped_special > 0 && <span className="filemap-warn">已跳过 {report.skipped_special} 个特殊文件</span>}
      {report.truncated && <span className="filemap-warn">目录规模超过扫描上限，结果已截断</span>}
    </div>}

    <div className="filemap-layout">
      <section className="insights-panel">
        <div className="insights-panel-heading"><div><FolderTree size={16} /><h3>目录分布</h3></div><span>按当前筛选结果聚合</span></div>
        {directoryRows.length === 0 ? <div className="insights-hint">{loading ? "正在扫描项目目录…" : "没有可显示的目录。"}</div> : <ul className="filemap-dirs">
          {directoryRows.map((row) => <li key={row.path}>
            <span className="filemap-dir-path">{row.path}</span>
            <small>{row.count} 个文件 · {formatBytes(row.bytes)}</small>
          </li>)}
        </ul>}
      </section>

      <section className="insights-panel filemap-table-panel">
        <div className="insights-panel-heading"><div><Hash size={16} /><h3>文件清单</h3></div><span>{entries.length} 条记录</span></div>
        {entries.length === 0 ? <div className="insights-hint">{loading ? "正在扫描项目目录…" : "没有符合条件的文件。"}</div> : <div className="filemap-table-wrap">
          <table className="filemap-table">
            <thead><tr><th>文件</th><th>分类</th><th>大小</th><th>层级</th><th>修改时间</th><th>SHA-256</th></tr></thead>
            <tbody>
              {entries.map((entry) => <tr key={entry.relative_path}>
                <td><b>{entry.name}</b><small>{entry.relative_path}</small></td>
                <td><span className="filemap-tag">{entry.category}</span></td>
                <td className="filemap-num">{formatBytes(entry.size_bytes)}</td>
                <td className="filemap-num">{entry.depth}</td>
                <td className="filemap-num">{formatModified(entry.modified_unix_ms)}</td>
                <td><code title={entry.sha256 ?? ""}>{shortHash(entry.sha256)}</code></td>
              </tr>)}
            </tbody>
          </table>
        </div>}
      </section>
    </div>
  </section>;
}
