import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, ArrowRight, FileCheck2, GitBranch, ShieldCheck } from "lucide-react";
import { useApp } from "../app/AppContext";
import type { DeliverableContradictionGate } from "../app/AppContext";
import Dropdown from "../components/Dropdown";
import DeliverableWorkbench from "../workbenches/DeliverableWorkbench";

const DRAFT_STATUS_LABELS: Record<string, string> = { draft: "草稿", confirmed: "已确认", submitted: "待复核", approved: "复核通过", rejected: "已驳回" };

export default function DeliverablesView() {
  const app = useApp();
  const [busy, setBusy] = useState(false);
  const [gate, setGate] = useState<DeliverableContradictionGate | null>(null);
  const selectedDraft = app.reportDrafts.find(d => d.id === app.selectedReportDraftId);

  useEffect(() => {
    const projectPath = app.active?.folderPath;
    const draftId = selectedDraft?.id;
    if (!projectPath || !draftId) { setGate(null); return; }
    let cancelled = false;
    invoke<DeliverableContradictionGate>("get_deliverable_contradiction_gate", { projectPath, deliverableId: draftId })
      .then(value => { if (!cancelled) setGate(value); })
      .catch(() => { if (!cancelled) setGate(null); });
    return () => { cancelled = true; };
  }, [app.active?.folderPath, selectedDraft?.id, app.activeModule]);

  const notify = useCallback((message: string) => app.setNotice(message), [app.setNotice]);
  const run = useCallback(async (task: () => Promise<void>) => {
    setBusy(true);
    app.setNotice("");
    try { await task(); } catch (error) { app.setNotice(String(error)); } finally { setBusy(false); }
  }, [app.setNotice]);

  const upstream = [
    ...app.assets.slice(0, 3).map(a => ({ title: a.originalName, meta: `调阅资料 · v${a.versionCount} · SHA ${a.sha256.slice(0, 8)}`, kind: "资料" })),
    ...app.sqlScripts.slice(0, 2).map(s => ({ title: s.title, meta: `SQL 脚本 · v${s.currentVersionNo}`, kind: "脚本" })),
    ...app.auditLogs.slice(0, 2).map(l => ({ title: l.title, meta: `检查日志 · ${l.logDate}`, kind: "日志" })),
  ];

  return <>
    <section className="list-pane" aria-label="成果草稿列表">
      <div className="list-head">
        <h2>项目成果</h2>
        <p className="caption" style={{ margin: "4px 0 0" }}>{app.reportDrafts.length} 份草稿 · {app.reportTemplates.length} 个模板</p>
      </div>
      <div className="list-scroll">
        {app.reportDrafts.length === 0 ? <p className="list-empty">暂无成果草稿，请在右侧选择模板并生成。</p> :
          <div className="wb-list">{app.reportDrafts.map(draft => <button type="button" key={draft.id}
            className={"list-item " + (app.selectedReportDraftId === draft.id ? "active" : "")}
            onClick={() => void app.selectReportDraft(draft)}>
            <span className="li-icon deliverable"><FileCheck2 size={16} strokeWidth={1.75} /></span>
            <span><span className="li-title">{draft.title}</span>
              <span className="li-meta">{DRAFT_STATUS_LABELS[draft.status] || draft.status} · 编制 {draft.preparedBy || "未填写"}</span>
              <span className="li-sub"><span className="badge badge-muted">SHA {draft.sha256.slice(0, 8)}</span></span>
            </span>
          </button>)}</div>}
      </div>
    </section>

    <main className="content" aria-label="项目成果内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>项目成果</h1><p>事实确认书与结论报告只引用真实项目数据；结论/金额/意见须人工填写，复核链只追加不可修改。</p></div>
        </div>

        {app.fontResolutions.length > 0 && <div className="banner banner-info">字体兼容性提示：{app.fontResolutions.filter(item => !item.available && item.fallbackHint).map(item => item.requested + " → " + item.resolved + "：" + item.fallbackHint).join("；")}</div>}

        <h3 className="section-title">证据链三段视图 <span className="caption">上游来源 → 当前对象 → 下游引用</span></h3>
        <section className="card">
          <div className="chain">
            <div className="chain-col">
              <h4>上游来源 <span>{upstream.length} 项</span></h4>
              {upstream.length === 0 ? <p className="caption">尚无资料、脚本或日志</p> : upstream.map((item, i) => <button type="button" key={i} className="chain-node"
                onClick={() => app.setDrawer(<><div className="drawer-head"><h3>{item.title}</h3></div><div className="drawer-body"><dl className="kv"><dt>类型</dt><dd>{item.kind}</dd><dt>摘要</dt><dd>{item.meta}</dd></dl></div></>)}>
                <span className="cn-title"><GitBranch size={16} strokeWidth={1.75} />{item.title}</span><span className="cn-meta mono">{item.meta}</span>
              </button>)}
            </div>
            <div className="chain-col current">
              <h4>当前对象 <span>{selectedDraft ? "已选成果" : "待选择"}</span></h4>
              {selectedDraft ? <div className="chain-node" style={{ cursor: "default" }}>
                <span className="cn-title"><FileCheck2 size={16} strokeWidth={1.75} />{selectedDraft.title}</span>
                <span className="cn-meta">{DRAFT_STATUS_LABELS[selectedDraft.status] || selectedDraft.status} · 编制 {selectedDraft.preparedBy || "未填写"}</span>
                <span className="cn-meta mono">SHA-256 {selectedDraft.sha256.slice(0, 8)}</span>
              </div> : <p className="caption">请在左侧选择一份成果草稿。</p>}
              <div className="chain-arrow">↓ 关联证据与来源</div>
            </div>
            <div className="chain-col">
              <h4>下游引用 <span>{app.reportEvents.length} 条事件</span></h4>
              {app.reportEvents.length === 0 ? <p className="caption">保存草稿并记录复核事件后将在此展示。</p> :
                app.reportEvents.slice(0, 6).map(event => <div className="chain-node" key={event.id} style={{ cursor: "default" }}>
                  <span className="cn-title"><ArrowRight size={16} strokeWidth={1.75} />{event.eventType}</span>
                  <span className="cn-meta">{event.actor || "未填写"} · {event.note || "无备注"}</span>
                </div>)}
            </div>
          </div>
        </section>

        <h3 className="section-title">模板与人工复核链 <span className="caption">编制确认 → 独立复核 → 导出成果包</span></h3>
        <section className="panel">
          <div className="inline-row">
            <Dropdown value={app.reportTemplateId} style={{ flex: 2 }} ariaLabel="成果模板"
              options={app.reportTemplates.map(t => ({ value: t.id, label: `${t.builtin ? "［内置］" : ""}${t.name} · ${t.category} · v${t.version}` }))}
              onChange={value => { app.setReportTemplateId(value); void app.loadReportTemplateVersions(value); }} />
            <input value={app.reportDraftTitle} onChange={e => app.setReportDraftTitle(e.target.value)} placeholder="例如：2026 年度审计结论报告" maxLength={120} />
            <input value={app.reportActor} onChange={e => app.setReportActor(e.target.value)} placeholder="编制人姓名" maxLength={60} />
            <button type="button" className="btn btn-primary" onClick={() => void app.createReportDraftFromTemplate()} disabled={app.reportBusy || !app.reportTemplateId || !app.reportDraftTitle.trim() || !app.reportActor.trim()}>从模板生成草稿</button>
          </div>
          <div className="inline-row">
            <input value={app.reportTemplateName} onChange={e => app.setReportTemplateName(e.target.value)} placeholder="将当前正文另存为新模板名称" maxLength={80} />
            <button type="button" className="btn btn-secondary" onClick={() => void app.saveReportTemplate()} disabled={app.reportBusy || !app.reportTemplateName.trim()}>保存模板新版本</button>
          </div>
          {app.reportTemplateVersions.length > 0 && <p className="caption">当前模板版本历史：{app.reportTemplateVersions.join(" · ")}</p>}
        </section>

        {selectedDraft && <section className="panel" style={{ marginTop: 16 }}>
          <div className="panel-title"><h3>{selectedDraft.title}</h3><span className="badge badge-info">{DRAFT_STATUS_LABELS[selectedDraft.status] || selectedDraft.status}</span></div>
          {gate && !gate.canIssue && <div className="banner banner-warning">
            <AlertTriangle size={16} strokeWidth={1.75} />该成果关联 {gate.unresolvedCount} 项未决矛盾，出具前必须清零。
            <button type="button" onClick={() => { app.setQualityFocus("未决矛盾"); app.setActiveModule("map"); }}>前往矛盾登记卡</button>
          </div>}
          <label className="field-label">草稿正文（仅草稿状态可编辑，提交后冻结）</label>
          <textarea className="log-markdown-editor" value={app.reportDraftContent} onChange={e => app.setReportDraftContent(e.target.value)}
            rows={10} maxLength={262144} disabled={selectedDraft.status !== "draft"} />
          <div className="editor-toolbar">
            <button type="button" className="btn btn-secondary" onClick={() => void app.runReportAction("update_report_draft")} disabled={app.reportBusy || selectedDraft.status !== "draft"}>保存草稿正文</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.runReportAction("confirm_report_draft")} disabled={app.reportBusy || selectedDraft.status !== "draft"}>确认并冻结（编制人）</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.runReportAction("submit_report_draft")} disabled={app.reportBusy || selectedDraft.status !== "confirmed"}>提交独立复核</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.runReportAction("reopen_report_draft")} disabled={app.reportBusy || selectedDraft.status !== "rejected"}>驳回后修改（退回草稿）</button>
          </div>
          <div className="inline-row">
            <input value={app.reportReviewActor} onChange={e => app.setReportReviewActor(e.target.value)} placeholder="复核人姓名（≠编制人/提交人）" maxLength={60} />
            <input value={app.reportReviewNote} onChange={e => app.setReportReviewNote(e.target.value)} placeholder="复核说明" maxLength={500} />
            <button type="button" className="btn btn-secondary" onClick={() => void app.reviewReportDraft(true)} disabled={app.reportBusy || selectedDraft.status !== "submitted" || !gate?.canIssue}>复核通过</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.reviewReportDraft(false)} disabled={app.reportBusy || selectedDraft.status !== "submitted"}>复核驳回</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.exportReportPackage()} disabled={app.reportBusy || selectedDraft.status !== "approved" || !gate?.canIssue}>导出成果包（DOCX + XLSX + Markdown + 清单）</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.exportEvidencePack(selectedDraft.id, selectedDraft.title)} disabled={app.reportBusy}>导出只读证据包（含证据链与 SHA256SUMS）</button>
          </div>
          {app.reportEvents.length > 0 && <div className="log-link-summary"><b>复核记录（只追加）</b>{app.reportEvents.map(event => <small key={event.id}>{event.eventType} · {event.actor || "未填写"} · {event.note || "无备注"}</small>)}</div>}
          {app.exportReceipt && <div className="report-export-receipt"><b>成果包已导出</b>
            <small>包：{app.exportReceipt.packagePath}</small><small>DOCX：{app.exportReceipt.docxPath}</small><small>XLSX：{app.exportReceipt.xlsxPath}</small>
            <small>Markdown：{app.exportReceipt.markdownPath}</small><small>manifest SHA-256：{app.exportReceipt.manifestSha256} · 文件数 {app.exportReceipt.fileCount}</small>
          </div>}
          {app.evidencePackReceipt && <div className="report-export-receipt"><b>只读证据包已导出</b>
            <small>目录：{app.evidencePackReceipt.outputDir}</small>
            <small>节点 {app.evidencePackReceipt.nodeCount} · 链接 {app.evidencePackReceipt.linkCount} · 证据副本 {app.evidencePackReceipt.copiedFiles}</small>
            <small>清单 SHA-256：{app.evidencePackReceipt.manifestSha256}</small>
            {app.evidencePackReceipt.warnings.length > 0 && <small>提示：{app.evidencePackReceipt.warnings.join("；")}</small>}
          </div>}
          <p className="caption" style={{ display: "flex", gap: 6, alignItems: "center" }}><ShieldCheck size={16} strokeWidth={1.75} />仅「复核通过」的草稿可导出成果包；只读证据包可用于任意草稿交接。导出目录必须在项目目录之外，且不得覆盖已有文件。</p>
        </section>}

        <h3 className="section-title">成果草稿与来源追溯 <span className="caption">外部标签式链接 · 不修改原 Word 内容</span></h3>
        {app.active?.folderPath
          ? <DeliverableWorkbench projectPath={app.active.folderPath} busy={busy} run={run} notify={notify} />
          : <div className="empty-state"><h3>请先选择或创建项目</h3><p>成果草稿数据保存在当前项目数据库中。</p></div>}
      </div>
    </main>
  </>;
}
