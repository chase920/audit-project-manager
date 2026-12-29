import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight, BookOpen, Eye, Link2, Pencil, Plus } from "lucide-react";
import { useApp } from "../app/AppContext";
import type { PromoteResult } from "../app/AppContext";
import Dropdown, { toOptions } from "../components/Dropdown";
import CodeEditor from "../components/CodeEditor";
import type { WikiTarget } from "../components/CodeEditor";

type AnomalyRow = { id: string; issueNumber: string; title: string };
const PROMOTE_TARGETS = ["异常", "问题卡片", "稳定知识页"];

function renderSafeMarkdown(body: string) {
  return body.split("\n").map((line, index) => {
    const heading = line.match(/^(#{1,3})\s+(.*)$/);
    if (heading) {
      const Tag = heading[1].length === 1 ? "h2" : heading[1].length === 2 ? "h3" : "h4";
      return <Tag key={index} className="md-heading">{heading[2]}</Tag>;
    }
    const parts = line.split(/(\[\[[^\]]+\]\])/g);
    return <p key={index} className="md-line">{parts.map((part, i) => {
      const link = part.match(/^\[\[([^\]|]+)(?:\|([^\]]+))?\]\]$/);
      if (link) return <span key={i} className="badge badge-info">{link[2] || link[1]}</span>;
      return <span key={i}>{part}</span>;
    })}</p>;
  });
}

export default function LogsView() {
  const app = useApp();
  const [anomalies, setAnomalies] = useState<AnomalyRow[]>([]);
  const [preview, setPreview] = useState(false);
  const [promoteTarget, setPromoteTarget] = useState("异常");
  const [promoteTitle, setPromoteTitle] = useState("");
  const [promoteSummary, setPromoteSummary] = useState("");
  const [promoteActor, setPromoteActor] = useState("");
  const [promoteReason, setPromoteReason] = useState("");
  const [promoteBusy, setPromoteBusy] = useState(false);
  const [promoteReceipt, setPromoteReceipt] = useState<PromoteResult | null>(null);

  useEffect(() => {
    const projectPath = app.active?.folderPath;
    if (!projectPath) { setAnomalies([]); return; }
    let cancelled = false;
    void invoke<AnomalyRow[]>("list_anomalies", { projectPath })
      .then(rows => { if (!cancelled) setAnomalies(rows || []); })
      .catch(() => { if (!cancelled) setAnomalies([]); });
    return () => { cancelled = true; };
  }, [app.active?.folderPath]);

  useEffect(() => {
    setPromoteTitle(app.logTitle);
    setPromoteReceipt(null);
  }, [app.selectedLogId]);

  const promoteCurrentLog = async () => {
    if (!app.selectedLogId || promoteBusy) return;
    setPromoteBusy(true);
    try {
      const result = await app.promoteLogEntry({
        logId: app.selectedLogId,
        target: promoteTarget,
        title: promoteTitle.trim() || app.logTitle,
        summary: promoteSummary.trim(),
        actor: promoteActor.trim(),
        reason: promoteReason.trim(),
      });
      if (result) {
        setPromoteReceipt(result);
        const projectPath = app.active?.folderPath;
        if (projectPath) {
          const rows = await invoke<AnomalyRow[]>("list_anomalies", { projectPath });
          setAnomalies(rows || []);
        }
        const current = app.auditLogs.find(item => item.id === app.selectedLogId);
        if (current) await app.selectAuditLog(current);
      }
    } finally { setPromoteBusy(false); }
  };

  const wikiTargets = useMemo<WikiTarget[]>(() => [
    ...app.assets.map(a => ({ id: a.id, label: a.originalName, kind: "资料", insert: `[[asset:${a.id}|${a.originalName}]]` })),
    ...app.sqlScripts.map(s => ({ id: s.id, label: s.title, kind: "脚本", insert: `[[sql:${s.id}|${s.title}]]` })),
    ...app.auditLogs.map(l => ({ id: l.id, label: l.title, kind: "日志", insert: `[[log:${l.id}|${l.title}]]` })),
    ...anomalies.map(a => ({ id: a.id, label: `${a.issueNumber} ${a.title}`, kind: "异常", insert: `[[anomaly:${a.id}|${a.issueNumber} ${a.title}]]` })),
    ...app.reportDrafts.map(d => ({ id: d.id, label: d.title, kind: "成果", insert: `[[deliverable:${d.id}|${d.title}]]` })),
  ], [app.assets, app.sqlScripts, app.auditLogs, app.reportDrafts, anomalies]);

  return <>
    <section className="list-pane" aria-label="检查日志列表">
      <div className="list-head">
        <h2>检查日志</h2>
        <div className="filter-row">
          <input value={app.logSearch} onChange={e => app.setLogSearch(e.target.value)} placeholder="搜索标题、正文或标签" style={{ width: "100%" }} />
        </div>
        <div className="filter-row">
          <button type="button" className="btn btn-secondary" onClick={app.resetAuditLogDraft}><Plus size={16} strokeWidth={1.75} />新建日志</button>
        </div>
      </div>
      <div className="list-scroll">
        {app.auditLogs.length === 0 ? <p className="list-empty">暂无匹配日志。</p> :
          <div className="wb-list">{app.auditLogs.map(record => <button type="button" key={record.id}
            className={"list-item " + (app.selectedLogId === record.id ? "active" : "")}
            onClick={() => void app.selectAuditLog(record)}>
            <span className="li-icon entry"><BookOpen size={16} strokeWidth={1.75} /></span>
            <span><span className="li-title">{record.title}</span><span className="li-meta">{record.logDate} · {record.category}</span>
              <span className="li-sub">{record.tags.map(t => <span className="tag" key={t}>{t}</span>)}</span>
            </span>
          </button>)}</div>}
      </div>
    </section>

    <main className="content" aria-label="检查日志内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>每日检查日志</h1><p>日记式记录运行脚本、生成疑点与核实过程。输入 <code>[[</code> 唤出五类对象补全，保存时校验目标并维护反向引用。</p></div>
        </div>

        <section className="panel">
          <div className="panel-title"><h3>检查模板</h3><span>可复用结构化日志</span></div>
          <div className="inline-row">
            <Dropdown value={app.selectedLogTemplateId} ariaLabel="选择检查模板"
              options={[{ value: "", label: "选择检查模板" }, ...app.logTemplates.map(t => ({ value: t.id, label: `${t.name} · v${t.versionNo}` }))]}
              onChange={app.setSelectedLogTemplateId} />
            <button type="button" className="btn btn-secondary" onClick={() => void app.applyLogTemplate()} disabled={!app.selectedLogTemplateId}>插入模板</button>
            <input value={app.logTemplateName} onChange={e => app.setLogTemplateName(e.target.value)} placeholder="将当前正文另存为模板" maxLength={60} />
            <button type="button" className="btn btn-secondary" onClick={() => void app.saveCurrentLogAsTemplate()} disabled={!app.logTemplateName.trim() || !app.logBody.trim()}>保存为自定义模板</button>
          </div>
        </section>

        <h3 className="section-title">{app.selectedLogId ? "编辑日志" : "新建日志"} <span className="caption">CodeMirror 6 · 安全纯文本渲染，不执行 HTML 或脚本</span></h3>
        <section className="panel">
          <div className="form-grid">
            <label>检查日期<input type="date" value={app.logDate} onChange={e => app.setLogDate(e.target.value)} /></label>
            <label>日志分类<Dropdown value={app.logCategory} ariaLabel="日志分类"
              options={toOptions(["日常检查", "资金检查", "收入检查", "往来检查", "现场访谈", "其他"])}
              onChange={app.setLogCategory} /></label>
            <label>日志标题<input value={app.logTitle} onChange={e => app.setLogTitle(e.target.value)} maxLength={120} placeholder="例如：银行存款余额核对" /></label>
            <label>标签<input value={app.logTagsText} onChange={e => app.setLogTagsText(e.target.value)} placeholder="银行、重点、待复核" /></label>
          </div>
          <div className="editor-head-row">
            <label className="field-label">日志正文（Markdown + 双向链接）</label>
            <button type="button" className="btn btn-ghost" onClick={() => setPreview(v => !v)}>
              {preview ? <><Pencil size={16} strokeWidth={1.75} />返回编辑</> : <><Eye size={16} strokeWidth={1.75} />安全预览</>}
            </button>
          </div>
          {preview ? <div className="editor-surface safe-preview" aria-label="日志安全预览">
            {app.logBody ? renderSafeMarkdown(app.logBody) : <p className="caption">暂无正文。</p>}
          </div> : <CodeEditor language="markdown" value={app.logBody} onChange={app.setLogBody}
            editorTheme={app.editorThemeResolved} wikiTargets={wikiTargets}
            placeholder={"## 检查目标\n记录检查过程、发现和后续安排。\n\n关联资料：[[asset:资料ID|银行对账单]]"}
            ariaLabel="日志正文 Markdown 编辑器" minHeight={220} maxHeight={560} />}
          <div className="editor-toolbar">
            <button type="button" className="btn btn-primary" onClick={() => void app.saveAuditLog()} disabled={app.logBusy || !app.logTitle.trim()}>
              {app.logBusy ? "正在保存…" : app.selectedLogId ? "保存日志修改" : "创建检查日志"}
            </button>
            <span className="editor-hint">输入 <code>[[</code> 补全五类对象 · 格式：<code>[[asset:资料ID|显示文字]]</code>、<code>[[sql:脚本ID]]</code>、<code>[[log:日志ID]]</code></span>
          </div>
        </section>

        {app.selectedLogId && <section className="panel">
          <div className="panel-title"><h3><Link2 size={16} strokeWidth={1.75} /> 双向链接</h3><span>本篇引用 {app.logLinks.length} · 反链 {app.logBacklinks.length}</span></div>
          <div className="log-link-summary">
            <div><b>本篇引用（{app.logLinks.length}）</b>{app.logLinks.map(link => <button type="button" key={link.targetType + link.targetId} className="link-row"
              onClick={() => app.setDrawer(<><div className="drawer-head"><h3>关联对象</h3></div><div className="drawer-body"><dl className="kv"><dt>类型</dt><dd>{link.targetType}</dd><dt>对象 ID</dt><dd className="mono">{link.targetId}</dd><dt>关系</dt><dd>{link.relationType}</dd></dl></div></>)}>
              <div className="lr-t">{link.targetType} · {link.relationType}</div><div className="lr-m mono">{link.targetId}</div>
            </button>)}</div>
            <div><b>引用本篇的日志（{app.logBacklinks.length}）</b>{app.logBacklinks.map(link => <div key={link.sourceId} className="link-row">
              <div className="lr-t">来源日志</div><div className="lr-m mono">{link.sourceId}</div>
            </div>)}</div>
          </div>
        </section>}

        {app.selectedLogId && <section className="panel">
          <div className="panel-title"><h3><ArrowUpRight size={16} strokeWidth={1.75} /> 日志条目提升</h3><span>derive 派生 · 反向引用 · append-only 变更日志</span></div>
          <p className="caption">将已保存日志提升为异常条目、问题卡片或稳定知识页；自动生成派生边与反向互指链接，并在知识库变更日志中留痕。</p>
          <div className="form-grid">
            <label>提升目标<Dropdown value={promoteTarget} ariaLabel="提升目标"
              options={toOptions(PROMOTE_TARGETS)} onChange={setPromoteTarget} /></label>
            <label>操作人<input value={promoteActor} onChange={e => setPromoteActor(e.target.value)} maxLength={60} placeholder="复核人姓名" /></label>
            <label>标题<input value={promoteTitle} onChange={e => setPromoteTitle(e.target.value)} maxLength={120} placeholder="提升后的对象标题" /></label>
            <label>摘要 / 结论<input value={promoteSummary} onChange={e => setPromoteSummary(e.target.value)} maxLength={1000} placeholder="一句话概括发现或口径" /></label>
          </div>
          <label className="field-label">提升理由</label>
          <input className="wb-field" value={promoteReason} onChange={e => setPromoteReason(e.target.value)} maxLength={500} placeholder="说明为何需要沉淀为稳定对象" />
          <div className="editor-toolbar">
            <button type="button" className="btn btn-primary" disabled={promoteBusy || !(promoteTitle.trim() || app.logTitle)}
              onClick={() => void promoteCurrentLog()}>
              <ArrowUpRight size={16} strokeWidth={1.75} />{promoteBusy ? "正在提升…" : `提升为${promoteTarget}`}
            </button>
            <span className="editor-hint">请先保存日志；提升仅新增对象，不改动原始日志正文。</span>
          </div>
          {promoteReceipt && <p className="caption">已生成 {promoteReceipt.targetLabel}（<code>{promoteReceipt.targetId}</code>） · 派生链接 <code>{promoteReceipt.deriveLinkId}</code> · 反向链接 <code>{promoteReceipt.backLinkId}</code> · 知识变更日志 #{promoteReceipt.changeSeq ?? "-"}</p>}
        </section>}
      </div>
    </main>
  </>;
}
