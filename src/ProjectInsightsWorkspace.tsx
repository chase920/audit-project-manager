import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { Activity, AlertTriangle, Archive, BookOpen, Braces, ClipboardList, Database, FileSearch, FolderOpen, RefreshCw, Search, ShieldCheck, FileText, FileSpreadsheet } from "lucide-react";

type Stats = {
  asset_count: number; daily_log_count: number; open_anomaly_count: number;
  in_progress_anomaly_count: number; resolved_anomaly_count: number;
  sql_script_count: number; sql_run_count: number; deliverable_count: number;
  audit_task_count: number; active_task_count: number; blocked_task_count: number; completed_task_count: number;
  overdue_task_count: number; due_soon_task_count: number; unassigned_task_count: number; tasks_without_evidence_count: number;
};
type SearchResult = { id: string; entity_type: string; entity_label: string; title: string; snippet: string; updated_at: string };
type Activity = { id: string; entity_type: string; entity_label: string; title: string; updated_at: string };
type Integrity = {
  database_status: string; missing_asset_count: number; missing_deliverable_count: number;
  missing_asset_snapshot_count: number; missing_deliverable_snapshot_count: number;
  missing_sql_artifact_count: number;
  asset_hash_mismatch_count: number; deliverable_hash_mismatch_count: number;
  asset_snapshot_hash_mismatch_count: number; deliverable_snapshot_hash_mismatch_count: number;
  sql_script_hash_mismatch_count: number; sql_artifact_hash_mismatch_count: number;
  foreign_key_violation_count: number; orphan_link_count: number; checked_at: string; issues: string[];
};
const emptyStats: Stats = {
  asset_count: 0, daily_log_count: 0, open_anomaly_count: 0, in_progress_anomaly_count: 0,
  resolved_anomaly_count: 0, sql_script_count: 0, sql_run_count: 0, deliverable_count: 0,
  audit_task_count: 0, active_task_count: 0, blocked_task_count: 0, completed_task_count: 0,
  overdue_task_count: 0, due_soon_task_count: 0, unassigned_task_count: 0, tasks_without_evidence_count: 0,
};

export default function ProjectInsightsWorkspace({ projectPath, onOpenResult }: { projectPath: string; onOpenResult?: (entityType: string, id: string) => void }) {
  const [stats, setStats] = useState<Stats>(emptyStats);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [entityType, setEntityType] = useState("all");
  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState("");
  const [integrity, setIntegrity] = useState<Integrity | null>(null);
  const [activity, setActivity] = useState<Activity[]>([]);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState("");
  const [exporting, setExporting] = useState(false);
  const [exportMessage, setExportMessage] = useState("");
  const requestSequence = useRef(0);
  const searchSequence = useRef(0);

  async function refreshStats() {
    const sequence = ++requestSequence.current;
    setLoading(true);
    setError("");
    try {
      const value = await invoke<Stats>("get_project_stats", { projectPath });
      if (sequence === requestSequence.current) setStats(value);
    } catch (e) {
      if (sequence === requestSequence.current) setError(String(e));
    } finally {
      if (sequence === requestSequence.current) setLoading(false);
    }
  }

  useEffect(() => {
    const sequence = ++requestSequence.current;
    let cancelled = false;
    setLoading(true);
    setError("");
    setStats(emptyStats);
    setActivity([]);
    setIntegrity(null);
    setResults([]);
    setSearchError("");
    setSearching(false);
    searchSequence.current += 1;
    invoke<Stats>("get_project_stats", { projectPath })
      .then(value => { if (!cancelled) setStats(value); })
      .catch(e => { if (!cancelled) setError(String(e)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    invoke<Activity[]>("list_recent_activity", { projectPath, limit: 15 })
      .then(value => { if (!cancelled) setActivity(value); })
      .catch(e => { if (!cancelled) setError(String(e)); });
    return () => { cancelled = true; if (requestSequence.current === sequence) requestSequence.current += 1; };
  }, [projectPath]);

  async function runSearch(event: React.FormEvent) {
    event.preventDefault();
    if (query.trim().length < 2 || searching) return;
    if (dateFrom && dateTo && dateFrom > dateTo) {
      setSearchError("开始日期不能晚于结束日期。");
      return;
    }
    const sequence = ++searchSequence.current;
    setSearching(true);
    setSearchError("");
    try {
      const value = await invoke<SearchResult[]>("search_project", { projectPath, query: query.trim(), entityType: entityType === "all" ? null : entityType, dateFrom: dateFrom || null, dateTo: dateTo || null });
      if (sequence === searchSequence.current) setResults(value);
    } catch (e) {
      if (sequence === searchSequence.current) {
        setSearchError(String(e));
        setResults([]);
      }
    } finally {
      if (sequence === searchSequence.current) setSearching(false);
    }
  }

  async function exportSummary() {
    if (exporting || !projectPath) return;
    setExporting(true);
    setExportMessage("");
    setError("");
    try {
      const outputPath = await save({ defaultPath: "审计项目汇总报告.md", filters: [{ name: "Markdown", extensions: ["md"] }] });
      if (!outputPath) return;
      setExportMessage(await invoke<string>("export_project_summary", { projectPath, outputPath }));
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  }

  async function exportEvidence() {
    if (exporting || !projectPath) return;
    setExporting(true);
    setExportMessage("");
    setError("");
    try {
      const outputPath = await save({ defaultPath: "审计证据清单.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (!outputPath) return;
      setExportMessage(await invoke<string>("export_evidence_register", { projectPath, outputPath }));
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  }

  async function runIntegrityCheck() {
    if (checking) return;
    setChecking(true);
    setError("");
    try {
      setIntegrity(await invoke<Integrity>("check_project_integrity", { projectPath }));
    } catch (e) {
      setError(String(e));
    } finally {
      setChecking(false);
    }
  }

  async function exportIntegrityReport() {
    if (!integrity || exporting || !projectPath) return;
    setExporting(true);
    setExportMessage("");
    setError("");
    try {
      const outputPath = await save({ defaultPath: "项目完整性检查报告.md", filters: [{ name: "Markdown", extensions: ["md"] }] });
      if (!outputPath) return;
      setExportMessage(await invoke<string>("export_integrity_report", { projectPath, outputPath }));
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  }

  const cards = [
    { label: "项目资料", value: stats.asset_count, icon: FolderOpen },
    { label: "检查日志", value: stats.daily_log_count, icon: BookOpen },
    { label: "待核实疑点", value: stats.open_anomaly_count, icon: FileSearch },
    { label: "整改中疑点", value: stats.in_progress_anomaly_count, icon: AlertTriangle },
    { label: "SQL 脚本", value: stats.sql_script_count, icon: Braces },
    { label: "外部运行留痕", value: stats.sql_run_count, icon: Activity },
    { label: "项目成果", value: stats.deliverable_count, icon: Archive },
    { label: "审计任务", value: stats.audit_task_count, icon: ClipboardList },
    { label: "进行中任务", value: stats.active_task_count, icon: Activity },
    { label: "受阻任务", value: stats.blocked_task_count, icon: AlertTriangle },
    { label: "已完成任务", value: stats.completed_task_count, icon: ShieldCheck },
    { label: "逾期任务", value: stats.overdue_task_count, icon: AlertTriangle },
    { label: "7天内到期", value: stats.due_soon_task_count, icon: Activity },
    { label: "未分配负责人", value: stats.unassigned_task_count, icon: ClipboardList },
    { label: "缺少证据任务", value: stats.tasks_without_evidence_count, icon: FileSearch },
    { label: "已解决/关闭", value: stats.resolved_anomaly_count, icon: ShieldCheck },
  ];

  return <section className="insights-workspace">
    <div className="insights-heading">
      <div><h2>项目驾驶舱</h2><p>集中查看审计项目进展，并检查资料与证据链完整性。</p></div>
      <div className="insights-actions">
        <button className="outline-button" onClick={() => void exportSummary()} disabled={exporting}><FileText size={14} />导出项目报告</button>
        <button className="outline-button" onClick={() => void exportEvidence()} disabled={exporting}><FileSpreadsheet size={14} />导出证据清单</button>
        <button className="outline-button" onClick={() => void refreshStats()} disabled={loading}><RefreshCw size={14} />{loading ? "刷新中…" : "刷新统计"}</button>
      </div>
    </div>
    {error && <div className="insights-error" role="alert">{error}</div>}
    {exportMessage && <div className="insights-export-message" role="status">{exportMessage}</div>}
    <div className="insights-stat-grid">{cards.map(({ label, value, icon: Icon }) =>
      <article className="insights-stat" key={label}><span><Icon size={15} />{label}</span><strong>{loading ? "…" : value}</strong></article>
    )}</div>

    <div className="insights-panels">
      <section className="insights-panel">
        <div className="insights-panel-heading"><div><Search size={16} /><h3>跨模块统一检索</h3></div><span>资料 · 日志 · 疑点 · SQL脚本/运行 · 成果 · 日期范围</span></div>
        <form className="insights-search" onSubmit={runSearch}>
          <select value={entityType} onChange={e => setEntityType(e.target.value)} aria-label="筛选检索类型">
            <option value="all">全部类型</option>
            <option value="asset">项目资料</option>
            <option value="daily_log">检查日志</option>
            <option value="anomaly">异常疑点</option>
            <option value="sql_script">SQL 脚本</option>
            <option value="sql_run">SQL 运行记录</option>
            <option value="deliverable">项目成果</option>
            <option value="audit_task">审计任务</option>
          </select>
          <input value={query} onChange={e => setQuery(e.target.value)} placeholder="输入关键词，例如：RWA、跨境、账户…" maxLength={100} />
          <label className="insights-date-filter">开始日期<input type="date" value={dateFrom} onChange={e => setDateFrom(e.target.value)} aria-label="检索开始日期" /></label>
          <label className="insights-date-filter">结束日期<input type="date" value={dateTo} onChange={e => setDateTo(e.target.value)} aria-label="检索结束日期" /></label>
          <button className="primary-button" type="submit" disabled={query.trim().length < 2 || searching}><Search size={14} />{searching ? "检索中…" : "检索"}</button>
        </form>
        {searchError && <p className="insights-error">{searchError}</p>}
        {results.length > 0 ? <div className="insights-results">{results.map(item =>
          <article className="insights-result insights-result-link" key={item.entity_type + item.id} role={onOpenResult ? "button" : undefined} tabIndex={onOpenResult ? 0 : undefined} title={onOpenResult ? "点击打开对应模块" : undefined} onClick={() => onOpenResult?.(item.entity_type, item.id)} onKeyDown={(event) => { if (onOpenResult && (event.key === "Enter" || event.key === " ")) { event.preventDefault(); onOpenResult(item.entity_type, item.id); } }}>
            <div><span>{item.entity_label}</span><b>{item.title}</b><small>{item.snippet || "暂无摘要"}</small></div>
            <time>{item.updated_at}</time>
          </article>
        )}</div> : <div className="insights-hint">{query.trim().length >= 2 && !searching && !searchError ? "没有找到匹配记录。" : "一次检索项目内七类业务数据，可按类型和更新时间范围筛选，最多展示 100 条结果。"}</div>}
      </section>

      <section className="insights-panel">
        <div className="insights-panel-heading"><div><Database size={16} /><h3>项目完整性检查</h3></div><span>只读检查，不修改项目数据</span></div>
        <p className="insights-check-desc">检查 SQLite 数据库、资料、成果、历史快照、SQL 脚本及运行结果附件的 SHA-256 完整性，以及证据关联是否指向有效记录。</p>
        <button className="outline-button" onClick={() => void runIntegrityCheck()} disabled={checking}><ShieldCheck size={14} />{checking ? "正在检查…" : "立即执行完整性检查"}</button>
        {integrity && <button className="outline-button" onClick={() => void exportIntegrityReport()} disabled={exporting}><FileText size={14} />导出完整性报告</button>}
        {integrity && <div className="integrity-result">
          <div className="integrity-summary"><b>{integrity.database_status === "ok" && integrity.issues.length === 0 ? "检查通过" : "发现需要关注的项目"}</b><small>检查时间标识：{integrity.checked_at}</small></div>
          <div className="integrity-metrics"><span>数据库：{integrity.database_status}</span><span>缺失资料：{integrity.missing_asset_count}</span><span>缺失成果：{integrity.missing_deliverable_count}</span><span>缺失资料快照：{integrity.missing_asset_snapshot_count}</span><span>缺失成果快照：{integrity.missing_deliverable_snapshot_count}</span><span>缺失 SQL 附件：{integrity.missing_sql_artifact_count}</span><span>资料哈希异常：{integrity.asset_hash_mismatch_count}</span><span>成果哈希异常：{integrity.deliverable_hash_mismatch_count}</span><span>资料快照异常：{integrity.asset_snapshot_hash_mismatch_count}</span><span>成果快照异常：{integrity.deliverable_snapshot_hash_mismatch_count}</span><span>SQL 脚本哈希异常：{integrity.sql_script_hash_mismatch_count}</span><span>SQL 结果附件异常：{integrity.sql_artifact_hash_mismatch_count}</span><span>外键违规：{integrity.foreign_key_violation_count}</span><span>异常关联：{integrity.orphan_link_count}</span></div>
          {integrity.issues.length > 0 && <ul>{integrity.issues.map(issue => <li key={issue}>{issue}</li>)}</ul>}
          {integrity.issues.length === 0 && <p>未发现数据库、文件路径、资料/成果快照、SQL 附件、内容哈希、数据库外键或证据关联异常。</p>}
        </div>}
      </section>
    </div>

    <section className="insights-panel insights-activity-panel">
      <div className="insights-panel-heading"><div><Activity size={16} /><h3>最近项目活动</h3></div><span>覆盖六类业务记录，按更新时间排序，最多展示 15 条</span></div>
      {activity.length === 0 ? <div className="insights-hint">当前项目暂无活动记录。</div> : <div className="insights-activity-list">{activity.map(item =>
        <article className="insights-activity-item" key={item.entity_type + item.id}>
          <span>{item.entity_label}</span><b>{item.title}</b><time>{item.updated_at}</time>
        </article>
      )}</div>}
    </section>
  </section>;
}
