import { useState } from "react";
import { BookOpen, Link2, Plus } from "lucide-react";
import { useApp } from "../app/AppContext";

type CompletionItem = { insert: string; label: string; kind: string };

export default function LogsView() {
  const app = useApp();
  const [completionOpen, setCompletionOpen] = useState(false);
  const [completionQuery, setCompletionQuery] = useState("");

  const completions: CompletionItem[] = [
    ...app.assets.map(a => ({ insert: `[[asset:${a.id}|${a.originalName}]]`, label: a.originalName, kind: "资料" })),
    ...app.sqlScripts.map(s => ({ insert: `[[sql:${s.id}|${s.title}]]`, label: s.title, kind: "脚本" })),
    ...app.auditLogs.map(l => ({ insert: `[[log:${l.id}|${l.title}]]`, label: l.title, kind: "日志" })),
  ].filter(item => !completionQuery || item.label.toLowerCase().includes(completionQuery.toLowerCase()));

  const onBodyChange = (value: string) => {
    app.setLogBody(value);
    const match = value.match(/\[\[([^\]]*)$/);
    if (match) { setCompletionQuery(match[1]); setCompletionOpen(true); }
    else setCompletionOpen(false);
  };

  const insertCompletion = (item: CompletionItem) => {
    const next = app.logBody.replace(/\[\[[^\]]*$/, "") + item.insert;
    app.setLogBody(next);
    setCompletionOpen(false);
    setCompletionQuery("");
  };

  return <>
    <section className="list-pane" aria-label="检查日志列表">
      <div className="list-head">
        <h2>检查日志</h2>
        <div className="filter-row">
          <input value={app.logSearch} onChange={e => app.setLogSearch(e.target.value)} placeholder="搜索标题、正文或标签" style={{ width: "100%" }} />
        </div>
        <div className="filter-row">
          <button type="button" className="btn btn-primary" onClick={app.resetAuditLogDraft}><Plus size={14} />新建日志</button>
        </div>
      </div>
      <div className="list-scroll">
        {app.auditLogs.length === 0 ? <p className="list-empty">暂无匹配日志。</p> :
          <div className="wb-list">{app.auditLogs.map(record => <button type="button" key={record.id}
            className={"list-item " + (app.selectedLogId === record.id ? "active" : "")}
            onClick={() => void app.selectAuditLog(record)}>
            <span className="li-icon entry"><BookOpen size={16} /></span>
            <span><span className="li-title">{record.title}</span><span className="li-meta">{record.logDate} · {record.category}</span>
              <span className="li-sub">{record.tags.map(t => <span className="tag" key={t}>{t}</span>)}</span>
            </span>
          </button>)}</div>}
      </div>
    </section>

    <main className="content" aria-label="检查日志内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>每日检查日志</h1><p>日记式记录运行脚本、生成疑点与核实过程。输入 <code>[[</code> 可插入对象双向链接，保存时校验目标并维护反向引用。</p></div>
        </div>

        <section className="panel">
          <div className="panel-title"><h3>检查模板</h3><span>可复用结构化日志</span></div>
          <div className="inline-row">
            <select value={app.selectedLogTemplateId} onChange={e => app.setSelectedLogTemplateId(e.target.value)}>
              <option value="">选择检查模板</option>
              {app.logTemplates.map(t => <option key={t.id} value={t.id}>{t.name} · v{t.versionNo}</option>)}
            </select>
            <button type="button" className="btn btn-secondary" onClick={() => void app.applyLogTemplate()} disabled={!app.selectedLogTemplateId}>插入模板</button>
            <input value={app.logTemplateName} onChange={e => app.setLogTemplateName(e.target.value)} placeholder="将当前正文另存为模板" maxLength={60} />
            <button type="button" className="btn btn-secondary" onClick={() => void app.saveCurrentLogAsTemplate()} disabled={!app.logTemplateName.trim() || !app.logBody.trim()}>保存为自定义模板</button>
          </div>
        </section>

        <h3 className="section-title">{app.selectedLogId ? "编辑日志" : "新建日志"} <span className="caption">正文以安全纯文本显示，不执行 HTML 或脚本</span></h3>
        <section className="panel">
          <div className="form-grid">
            <label>检查日期<input type="date" value={app.logDate} onChange={e => app.setLogDate(e.target.value)} /></label>
            <label>日志分类<select value={app.logCategory} onChange={e => app.setLogCategory(e.target.value)}>
              <option>日常检查</option><option>资金检查</option><option>收入检查</option><option>往来检查</option><option>现场访谈</option><option>其他</option>
            </select></label>
            <label>日志标题<input value={app.logTitle} onChange={e => app.setLogTitle(e.target.value)} maxLength={120} placeholder="例如：银行存款余额核对" /></label>
            <label>标签<input value={app.logTagsText} onChange={e => app.setLogTagsText(e.target.value)} placeholder="银行、重点、待复核" /></label>
          </div>
          <label className="field-label">日志正文（Markdown + 双向链接）</label>
          <div style={{ position: "relative" }}>
            <textarea className="log-markdown-editor" value={app.logBody} onChange={e => onBodyChange(e.target.value)}
              rows={12} maxLength={262144} placeholder={"## 检查目标\n记录检查过程、发现和后续安排。\n\n关联资料：[[asset:资料ID|银行对账单]]"} />
            {completionOpen && <div className="project-menu" style={{ left: 0, top: "auto", width: "100%", maxHeight: 220 }}>
              <div className="caption" style={{ padding: "4px 10px" }}>插入对象链接 · 按名称筛选</div>
              {completions.length === 0 ? <div className="caption" style={{ padding: "8px 10px" }}>暂无匹配对象</div> :
                completions.slice(0, 12).map(item => <button type="button" key={item.insert} onClick={() => insertCompletion(item)}>
                  <span className="badge badge-info">{item.kind}</span>{item.label}
                </button>)}
              <button type="button" className="btn btn-ghost" onClick={() => setCompletionOpen(false)}>关闭补全</button>
            </div>}
          </div>
          <div className="editor-toolbar">
            <button type="button" className="btn btn-primary" onClick={() => void app.saveAuditLog()} disabled={app.logBusy || !app.logTitle.trim()}>
              {app.logBusy ? "正在保存…" : app.selectedLogId ? "保存日志修改" : "创建检查日志"}
            </button>
            <span className="editor-hint">链接格式：<code>[[asset:资料ID|显示文字]]</code>、<code>[[sql:脚本ID]]</code>、<code>[[log:日志ID]]</code></span>
          </div>
        </section>

        {app.selectedLogId && <section className="panel">
          <div className="panel-title"><h3><Link2 size={16} /> 双向链接</h3><span>本篇引用 {app.logLinks.length} · 反链 {app.logBacklinks.length}</span></div>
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
        {app.logBody && <details className="panel"><summary className="caption" style={{ cursor: "pointer" }}>安全文本预览</summary><pre className="code" style={{ marginTop: 12, whiteSpace: "pre-wrap" }}>{app.logBody}</pre></details>}
      </div>
    </main>
  </>;
}
