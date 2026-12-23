import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Anomaly = { id: string; issueNumber: string; title: string; category: string; status: string; description: string; occurrenceDate: string; assignedTo: string };
type SqlScript = { id: string; title: string; currentVersionId: string | null };
type SqlVersion = { id: string; versionNo: number; changeNote: string };
type SqlDiff = { identical: boolean; addedLines: number; removedLines: number; preview: string[]; previewTruncated: boolean };
type Template = { id: string; name: string; outputFormat: string; versionNo: number };
type Draft = { id: string; title: string; status: string; templateVersion: number };
type SearchHit = { id: string; entityType: string; title: string; snippet: string; relativePath: string };
type Backup = { backupId: string; backupPath: string; manifestSha256: string; fileCount: number; totalBytes: number };

export default function IntegratedWorkbenches({ projectPath }: { projectPath: string }) {
  const [tab, setTab] = useState("anomaly");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [anomalies, setAnomalies] = useState<Anomaly[]>([]);
  const [issueNumber, setIssueNumber] = useState("");
  const [anomalyTitle, setAnomalyTitle] = useState("");
  const [anomalyCategory, setAnomalyCategory] = useState("资金");
  const [anomalyDescription, setAnomalyDescription] = useState("");
  const [anomalyDate, setAnomalyDate] = useState(new Date().toISOString().slice(0, 10));
  const [selectedAnomaly, setSelectedAnomaly] = useState("");
  const [nextStatus, setNextStatus] = useState("核实中");
  const [actor, setActor] = useState("");
  const [transitionNote, setTransitionNote] = useState("");
  const [scripts, setScripts] = useState<SqlScript[]>([]);
  const [versions, setVersions] = useState<SqlVersion[]>([]);
  const [scriptId, setScriptId] = useState("");
  const [fromVersion, setFromVersion] = useState("");
  const [toVersion, setToVersion] = useState("");
  const [diff, setDiff] = useState<SqlDiff | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [templates, setTemplates] = useState<Template[]>([]);
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [templateName, setTemplateName] = useState("");
  const [templateContent, setTemplateContent] = useState("# 审计成果\n\n## 主要发现\n\n## 审计结论\n");
  const [templateId, setTemplateId] = useState("");
  const [draftTitle, setDraftTitle] = useState("");
  const [backupDestination, setBackupDestination] = useState("");
  const [backupPath, setBackupPath] = useState("");
  const [restoreDestination, setRestoreDestination] = useState("");
  const [backup, setBackup] = useState<Backup | null>(null);

  const refreshAnomalies = async () => setAnomalies(await invoke<Anomaly[]>("list_anomalies", { projectPath, query: "", category: "", status: "" }));
  const refreshDeliverables = async () => {
    const [nextTemplates, nextDrafts] = await Promise.all([
      invoke<Template[]>("list_deliverable_templates", { projectPath }),
      invoke<Draft[]>("list_deliverable_drafts", { projectPath }),
    ]);
    setTemplates(nextTemplates); setDrafts(nextDrafts);
    if (!templateId && nextTemplates[0]) setTemplateId(nextTemplates[0].id);
  };
  useEffect(() => {
    let cancelled = false;
    Promise.all([
      invoke<Anomaly[]>("list_anomalies", { projectPath, query: "", category: "", status: "" }),
      invoke<SqlScript[]>("list_sql_scripts", { projectPath }),
      invoke<Template[]>("list_deliverable_templates", { projectPath }),
      invoke<Draft[]>("list_deliverable_drafts", { projectPath }),
    ]).then(([a, s, t, d]) => {
      if (cancelled) return;
      setAnomalies(a); setScripts(s); setTemplates(t); setDrafts(d);
      if (t[0]) setTemplateId(t[0].id);
    }).catch(error => { if (!cancelled) setNotice("读取工作台数据失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [projectPath]);

  const run = async (task: () => Promise<void>) => {
    setBusy(true); setNotice("");
    try { await task(); } catch (error) { setNotice(String(error)); } finally { setBusy(false); }
  };

  const createAnomaly = () => run(async () => {
    await invoke("create_anomaly", { projectPath, input: { issueNumber, title: anomalyTitle, category: anomalyCategory, description: anomalyDescription, occurrenceDate: anomalyDate, assignedTo: "" } });
    setIssueNumber(""); setAnomalyTitle(""); setAnomalyDescription(""); await refreshAnomalies(); setNotice("异常事项已登记。");
  });
  const transitionAnomaly = () => run(async () => {
    if (!selectedAnomaly) throw new Error("请先选择异常事项。");
    await invoke("transition_anomaly_status", { projectPath, anomalyId: selectedAnomaly, input: { toStatus: nextStatus, actor, note: transitionNote } });
    await refreshAnomalies(); setNotice("异常事项状态已更新。");
  });
  const loadVersions = (id: string) => run(async () => {
    setScriptId(id); setDiff(null);
    const rows = await invoke<SqlVersion[]>("list_sql_script_versions", { projectPath, scriptId: id });
    setVersions(rows); setFromVersion(rows[rows.length - 1]?.id || ""); setToVersion(rows[0]?.id || "");
  });
  const compareVersions = () => run(async () => {
    if (!scriptId || !fromVersion || !toVersion) throw new Error("请选择脚本及两个版本。");
    setDiff(await invoke<SqlDiff>("compare_sql_script_versions", { projectPath, scriptId, fromVersionId: fromVersion, toVersionId: toVersion }));
  });
  const search = () => run(async () => {
    await invoke<number>("rebuild_project_search_index", { projectPath });
    setHits(await invoke<SearchHit[]>("search_project", { projectPath, query: searchQuery, limit: 50 }));
  });
  const saveTemplate = () => run(async () => {
    const created = await invoke<Template>("save_deliverable_template", { projectPath, input: { id: null, name: templateName, outputFormat: "markdown", templateContent } });
    setTemplateName(""); await refreshDeliverables(); setTemplateId(created.id); setNotice("成果模板已保存为新版本。");
  });
  const createDraft = () => run(async () => {
    if (!templateId) throw new Error("请先选择成果模板。");
    await invoke("create_deliverable_draft", { projectPath, input: { templateId, title: draftTitle, bodyMarkdown: "", sources: [] } });
    setDraftTitle(""); await refreshDeliverables(); setNotice("成果草稿已创建。");
  });
  const createBackup = () => run(async () => {
    const result = await invoke<Backup>("create_project_backup", { projectPath, destinationPath: backupDestination });
    setBackup(result); setBackupPath(result.backupPath); setNotice("备份已创建，请继续执行完整性校验。");
  });
  const verifyBackup = () => run(async () => {
    const result = await invoke<Backup>("verify_project_backup", { backupPath });
    setBackup(result); setNotice("备份完整性校验通过。");
  });
  const restoreBackup = () => run(async () => {
    const result = await invoke<{ destinationPath: string; restoredFiles: number }>("restore_project_backup", { backupPath, destinationPath: restoreDestination });
    setNotice("恢复完成：" + result.destinationPath + "（" + result.restoredFiles + " 个文件）。");
  });

  return <section className="wb-section">
    <header className="wb-header"><h2>跨模块业务工作台</h2><p>异常事项、SQL 版本、全文检索、成果草稿与备份恢复</p></header>
    <nav className="wb-tabs">
      {(["anomaly", "sql", "search", "deliverable", "backup"] as const).map((key, index) => <button key={key} className={tab === key ? "wb-button wb-tab-active" : "wb-button"} onClick={() => setTab(key)}>{["异常事项", "SQL 版本", "全文检索", "成果草稿", "备份恢复"][index]}</button>)}
    </nav>
    {tab === "anomaly" && <div className="wb-panel">
      <b>新增异常事项</b>
      <input className="wb-field" value={issueNumber} onChange={e => setIssueNumber(e.target.value)} placeholder="事项编号" />
      <input className="wb-field" value={anomalyTitle} onChange={e => setAnomalyTitle(e.target.value)} placeholder="事项标题" />
      <input className="wb-field" value={anomalyCategory} onChange={e => setAnomalyCategory(e.target.value)} placeholder="事项分类" />
      <input className="wb-field" type="date" value={anomalyDate} onChange={e => setAnomalyDate(e.target.value)} />
      <textarea className="wb-field" value={anomalyDescription} onChange={e => setAnomalyDescription(e.target.value)} placeholder="事项描述" rows={3} />
      <button className="wb-button" disabled={busy || !issueNumber.trim() || !anomalyTitle.trim()} onClick={createAnomaly}>登记异常事项</button>
      <b>状态流转</b>
      <select className="wb-field" value={selectedAnomaly} onChange={e => setSelectedAnomaly(e.target.value)}><option value="">选择异常事项</option>{anomalies.map(a => <option key={a.id} value={a.id}>{a.issueNumber} · {a.title}（{a.status}）</option>)}</select>
      <select className="wb-field" value={nextStatus} onChange={e => setNextStatus(e.target.value)}>{["待核实", "核实中", "待整改", "整改中", "待复核", "已关闭", "暂缓"].map(s => <option key={s}>{s}</option>)}</select>
      <input className="wb-field" value={actor} onChange={e => setActor(e.target.value)} placeholder="操作人" />
      <input className="wb-field" value={transitionNote} onChange={e => setTransitionNote(e.target.value)} placeholder="流转说明" />
      <button className="wb-button" disabled={busy || !selectedAnomaly} onClick={transitionAnomaly}>更新状态</button>
      <small className="wb-count">当前 {anomalies.length} 项</small>
    </div>}
    {tab === "sql" && <div className="wb-panel">
      <b>SQL 脚本版本差异（仅静态内容比较，不执行 SQL）</b>
      <select className="wb-field" value={scriptId} onChange={e => void loadVersions(e.target.value)}><option value="">选择脚本</option>{scripts.map(s => <option key={s.id} value={s.id}>{s.title}</option>)}</select>
      <select className="wb-field" value={fromVersion} onChange={e => setFromVersion(e.target.value)}><option value="">较旧版本</option>{versions.map(v => <option key={v.id} value={v.id}>v{v.versionNo} · {v.changeNote}</option>)}</select>
      <select className="wb-field" value={toVersion} onChange={e => setToVersion(e.target.value)}><option value="">较新版本</option>{versions.map(v => <option key={v.id} value={v.id}>v{v.versionNo} · {v.changeNote}</option>)}</select>
      <button className="wb-button" disabled={busy || !scriptId} onClick={compareVersions}>比较版本</button>
      {diff && <div><b>{diff.identical ? "内容相同" : "新增 " + diff.addedLines + " 行 · 删除 " + diff.removedLines + " 行"}</b>{diff.preview.map((line, i) => <pre key={i} className="wb-diff-line">{line}</pre>)}{diff.previewTruncated && <small>差异预览已截断。</small>}</div>}
    </div>}
    {tab === "search" && <div className="wb-panel">
      <b>项目全文检索</b>
      <input className="wb-field" value={searchQuery} onChange={e => setSearchQuery(e.target.value)} placeholder="输入资料、日志、异常或成果关键词" />
      <button className="wb-button" disabled={busy || !searchQuery.trim()} onClick={search}>重建索引并搜索</button>
      {hits.map(hit => <article key={hit.id} className="wb-hit"><b>{hit.title}</b><small>{hit.entityType} · {hit.relativePath}</small><p>{hit.snippet}</p></article>)}
    </div>}
    {tab === "deliverable" && <div className="wb-panel">
      <b>成果模板</b>
      <input className="wb-field" value={templateName} onChange={e => setTemplateName(e.target.value)} placeholder="新模板名称" />
      <textarea className="wb-field" value={templateContent} onChange={e => setTemplateContent(e.target.value)} rows={5} />
      <button className="wb-button" disabled={busy || !templateName.trim()} onClick={saveTemplate}>保存 Markdown 模板</button>
      <b>创建成果草稿</b>
      <select className="wb-field" value={templateId} onChange={e => setTemplateId(e.target.value)}><option value="">选择模板</option>{templates.map(t => <option key={t.id} value={t.id}>{t.name} · v{t.versionNo}</option>)}</select>
      <input className="wb-field" value={draftTitle} onChange={e => setDraftTitle(e.target.value)} placeholder="成果草稿标题" />
      <button className="wb-button" disabled={busy || !draftTitle.trim() || !templateId} onClick={createDraft}>创建草稿</button>
      <small className="wb-count">已有草稿：{drafts.length} 项</small>
      {drafts.map(d => <div key={d.id} className="wb-draft">{d.title} · {d.status} · 模板 v{d.templateVersion}</div>)}
    </div>}
    {tab === "backup" && <div className="wb-panel">
      <b>项目备份与恢复（恢复到新目录）</b>
      <input className="wb-field" value={backupDestination} onChange={e => setBackupDestination(e.target.value)} placeholder="新备份目录路径" />
      <button className="wb-button" disabled={busy || !backupDestination.trim()} onClick={createBackup}>创建备份</button>
      <input className="wb-field" value={backupPath} onChange={e => setBackupPath(e.target.value)} placeholder="备份目录路径" />
      <button className="wb-button" disabled={busy || !backupPath.trim()} onClick={verifyBackup}>校验备份</button>
      <input className="wb-field" value={restoreDestination} onChange={e => setRestoreDestination(e.target.value)} placeholder="恢复到新项目目录（必须不存在）" />
      <button className="wb-button" disabled={busy || !backupPath.trim() || !restoreDestination.trim()} onClick={restoreBackup}>校验并恢复</button>
      {backup && <small>备份 {backup.backupId} · {backup.fileCount} 个文件 · SHA-256 {backup.manifestSha256.slice(0, 16)}…</small>}
    </div>}
    {notice && <p role="status" className="wb-notice">{notice}</p>}
  </section>;
}
