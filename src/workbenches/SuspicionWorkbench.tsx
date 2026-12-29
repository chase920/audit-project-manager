import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight, ListChecks } from "lucide-react";
import { SUSPICION_STATUSES, useApp, type PromoteSuspicionResult, type SqlRunRecord, type SuspicionRecord } from "../app/AppContext";
import Dropdown, { toOptions } from "../components/Dropdown";

export default function SuspicionWorkbench() {
  const app = useApp();
  const projectPath = app.active?.folderPath || "";
  const [statusFilter, setStatusFilter] = useState("");
  const [items, setItems] = useState<SuspicionRecord[]>([]);
  const [scriptId, setScriptId] = useState("");
  const [runs, setRuns] = useState<SqlRunRecord[]>([]);
  const [runId, setRunId] = useState("");
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [raisedBy, setRaisedBy] = useState("");
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [promoteId, setPromoteId] = useState("");
  const [anomalyTitle, setAnomalyTitle] = useState("");
  const [category, setCategory] = useState("待分类");
  const [occurrenceDate, setOccurrenceDate] = useState("");
  const [assignedTo, setAssignedTo] = useState("");
  const [actor, setActor] = useState("");
  const [promoteReason, setPromoteReason] = useState("");
  const [receipt, setReceipt] = useState<PromoteSuspicionResult | null>(null);

  const reload = useCallback(async () => {
    setItems(await app.listSuspicionItems(statusFilter));
  }, [app.listSuspicionItems, statusFilter]);

  useEffect(() => {
    if (projectPath) void reload();
  }, [projectPath, reload]);

  useEffect(() => {
    if (!scriptId || !projectPath) { setRuns([]); setRunId(""); return; }
    let cancelled = false;
    void invoke<SqlRunRecord[]>("list_manual_sql_runs", { projectPath, scriptId })
      .then(rows => {
        if (cancelled) return;
        setRuns(rows || []);
        setRunId(rows?.[0]?.id || "");
      })
      .catch(error => app.setNotice("读取 SQL 运行记录失败：" + String(error)));
    return () => { cancelled = true; };
  }, [scriptId, projectPath, app.setNotice]);

  const createSuspicion = async () => {
    setBusy(true);
    try {
      const result = await app.createSuspicionItem({
        title: title.trim(),
        description: description.trim(),
        sourceRunId: runId,
        raisedBy: raisedBy.trim(),
        reason: reason.trim(),
      });
      if (result) {
        setTitle("");
        setDescription("");
        setReason("");
        await reload();
      }
    } finally { setBusy(false); }
  };

  const promote = async (suspicion: SuspicionRecord) => {
    setBusy(true);
    try {
      const result = await app.promoteSuspicionToAnomaly(suspicion.id, {
        title: anomalyTitle.trim() || suspicion.title,
        category: category.trim() || "待分类",
        description: "",
        occurrenceDate: occurrenceDate.trim(),
        assignedTo: assignedTo.trim(),
        actor: actor.trim(),
        reason: promoteReason.trim(),
      });
      if (result) {
        setReceipt(result);
        setPromoteId("");
        setAnomalyTitle("");
        setPromoteReason("");
        await reload();
      }
    } finally { setBusy(false); }
  };

  return <section className="panel">
    <div className="panel-title"><h3>疑点数据与升级（FR-4.3）</h3><span>SQL 运行 → 疑点 → 异常 · 自动派生链接</span></div>
    <p className="caption">疑点由 SQL 人工运行记录派生，绑定来源脚本版本与 SHA-256；升级为异常时自动分配 APM 编号、建立双向链接并写入知识变更日志。</p>
    <div className="form-grid">
      <label>来源 SQL 脚本<Dropdown value={scriptId} ariaLabel="来源 SQL 脚本"
        options={[{ value: "", label: "不绑定运行记录" }, ...app.sqlScripts.map(script => ({ value: script.id, label: `${script.title} · v${script.currentVersionNo}` }))]}
        onChange={setScriptId} /></label>
      <label>来源人工运行记录<Dropdown value={runId} ariaLabel="来源人工运行记录"
        options={[{ value: "", label: "选择运行记录" }, ...runs.map(run => ({ value: run.id, label: `${run.runAt} · ${run.outcome}${run.summary ? " · " + run.summary.slice(0, 28) : ""}` }))]}
        onChange={setRunId} /></label>
      <label>疑点标题<input value={title} onChange={e => setTitle(e.target.value)} maxLength={120} placeholder="例如：应收账款差异" /></label>
      <label>提出人<input value={raisedBy} onChange={e => setRaisedBy(e.target.value)} maxLength={60} placeholder="审计人员" /></label>
    </div>
    <label className="field-label">疑点描述</label>
    <textarea value={description} onChange={e => setDescription(e.target.value)} rows={2} maxLength={4000} placeholder="描述发现的现象与涉及范围" />
    <div className="inline-row">
      <input value={reason} onChange={e => setReason(e.target.value)} maxLength={500} placeholder="登记理由（写入变更日志）" />
      <button type="button" className="btn btn-primary" disabled={busy || !title.trim() || !projectPath} onClick={() => void createSuspicion()}>
        <ListChecks size={16} strokeWidth={1.75} />登记疑点
      </button>
    </div>

    <div className="inline-row" style={{ marginTop: 16 }}>
      <span className="caption">状态筛选</span>
      <Dropdown value={statusFilter} ariaLabel="疑点状态筛选"
        options={[{ value: "", label: "全部状态" }, ...toOptions(SUSPICION_STATUSES)]}
        onChange={setStatusFilter} />
      <button type="button" className="btn btn-ghost" onClick={() => void reload()}>刷新</button>
    </div>
    {items.length === 0 ? <p className="list-empty">尚无疑点数据。选择 SQL 人工运行记录后登记首个疑点。</p> :
      <div className="row-list">{items.map(item => <article key={item.id} className="tl-item">
        <div className="tl-body">
          <strong>{item.suspicionNo} · {item.title} <span className="badge badge-muted">{item.status}</span></strong>
          <div className="caption">
            {item.sourceVersionNo > 0 ? `来源版本 v${item.sourceVersionNo} · SHA-256 ${item.sourceSha256.slice(0, 8)}… · ` : "未绑定运行记录 · "}
            提出人 {item.raisedBy || "未填写"} · {item.createdAt}
            {item.anomalyId ? ` · 已转异常 ${item.anomalyId}` : ""}
          </div>
          {item.description && <p>{item.description}</p>}
          {item.status === "待核实" && <div className="inline-row" style={{ marginTop: 8 }}>
            <button type="button" className="btn btn-secondary" onClick={() => {
              setPromoteId(item.id === promoteId ? "" : item.id);
              setAnomalyTitle(item.title);
            }}><ArrowUpRight size={16} strokeWidth={1.75} />{item.id === promoteId ? "收起升级表单" : "升级为异常"}</button>
          </div>}
          {item.status === "待核实" && promoteId === item.id && <div className="form-grid" style={{ marginTop: 10 }}>
            <label>异常标题<input value={anomalyTitle} onChange={e => setAnomalyTitle(e.target.value)} maxLength={120} /></label>
            <label>异常分类<input value={category} onChange={e => setCategory(e.target.value)} maxLength={60} /></label>
            <label>发生日期<input value={occurrenceDate} onChange={e => setOccurrenceDate(e.target.value)} placeholder="YYYY-MM-DD" /></label>
            <label>责任人<input value={assignedTo} onChange={e => setAssignedTo(e.target.value)} maxLength={120} /></label>
            <label>操作人<input value={actor} onChange={e => setActor(e.target.value)} maxLength={60} /></label>
            <label>升级理由<input value={promoteReason} onChange={e => setPromoteReason(e.target.value)} maxLength={500} /></label>
            <button type="button" className="btn btn-primary" disabled={busy || !anomalyTitle.trim()} onClick={() => void promote(item)}>确认升级为异常</button>
          </div>}
        </div>
      </article>)}</div>}
    {receipt && <div className="report-export-receipt"><b>疑点升级回执：{receipt.issueNumber}</b>
      <small>异常 ID：{receipt.anomalyId}</small>
      <small>派生链接：{receipt.deriveLinkId} · 反向链接：{receipt.backLinkId}</small>
      <small>知识变更日志：#{receipt.changeSeq ?? "-"}</small>
    </div>}
  </section>;
}
