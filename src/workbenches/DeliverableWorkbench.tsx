import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Dropdown, { toOptions } from "../components/Dropdown";
import type {
  DeliverableDraft,
  DeliverableSource,
  DeliverableStatusEvent,
  DeliverableTemplate,
  Notify,
  RunTask,
} from "./types";

const DRAFT_STATUS_FLOW = ["draft", "reviewed", "confirmed"];

export default function DeliverableWorkbench({
  projectPath,
  busy,
  run,
  notify,
}: {
  projectPath: string;
  busy: boolean;
  run: RunTask;
  notify: Notify;
}) {
  const [templates, setTemplates] = useState<DeliverableTemplate[]>([]);
  const [drafts, setDrafts] = useState<DeliverableDraft[]>([]);
  const [templateName, setTemplateName] = useState("");
  const [templateContent, setTemplateContent] = useState("# 审计成果\n\n## 主要发现\n\n## 审计结论\n");
  const [templateId, setTemplateId] = useState("");
  const [draftTitle, setDraftTitle] = useState("");
  const [selectedDraftId, setSelectedDraftId] = useState("");
  const [detail, setDetail] = useState<DeliverableDraft | null>(null);
  const [editTitle, setEditTitle] = useState("");
  const [editBody, setEditBody] = useState("");
  const [sources, setSources] = useState<DeliverableSource[]>([]);
  const [statusHistory, setStatusHistory] = useState<DeliverableStatusEvent[]>([]);
  const [toStatus, setToStatus] = useState("reviewed");
  const [actor, setActor] = useState("");
  const [note, setNote] = useState("");
  const [manifest, setManifest] = useState("");
  const [packagePath, setPackagePath] = useState("");
  const [verifyResults, setVerifyResults] = useState<string[]>([]);

  const refresh = async () => {
    const [nextTemplates, nextDrafts] = await Promise.all([
      invoke<DeliverableTemplate[]>("list_deliverable_templates", { projectPath }),
      invoke<DeliverableDraft[]>("list_deliverable_drafts", { projectPath }),
    ]);
    setTemplates(nextTemplates);
    setDrafts(nextDrafts);
    if (!templateId && nextTemplates[0]) setTemplateId(nextTemplates[0].id);
  };

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      invoke<DeliverableTemplate[]>("list_deliverable_templates", { projectPath }),
      invoke<DeliverableDraft[]>("list_deliverable_drafts", { projectPath }),
    ]).then(([nextTemplates, nextDrafts]) => {
      if (cancelled) return;
      setTemplates(nextTemplates);
      setDrafts(nextDrafts);
      if (nextTemplates[0]) setTemplateId(nextTemplates[0].id);
    }).catch(error => { if (!cancelled) notify("读取成果数据失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [projectPath, notify]);

  const selectDraft = (id: string) => run(async () => {
    setSelectedDraftId(id);
    setManifest("");
    if (!id) { setDetail(null); setSources([]); setStatusHistory([]); return; }
    const [record, draftSources, events] = await Promise.all([
      invoke<DeliverableDraft>("get_deliverable_draft", { projectPath, draftId: id }),
      invoke<DeliverableSource[]>("list_deliverable_sources", { projectPath, draftId: id }),
      invoke<DeliverableStatusEvent[]>("list_deliverable_status_history", { projectPath, draftId: id }),
    ]);
    setDetail(record);
    setEditTitle(record.title);
    setEditBody(record.bodyMarkdown);
    setSources(draftSources);
    setStatusHistory(events);
  });

  const saveTemplate = () => run(async () => {
    const created = await invoke<DeliverableTemplate>("save_deliverable_template", {
      projectPath,
      input: { id: null, name: templateName, outputFormat: "markdown", templateContent },
    });
    setTemplateName("");
    await refresh();
    setTemplateId(created.id);
    notify("成果模板已保存为新版本。");
  });

  const createDraft = () => run(async () => {
    if (!templateId) throw new Error("请先选择成果模板。");
    const created = await invoke<DeliverableDraft>("create_deliverable_draft", {
      projectPath,
      input: { templateId, title: draftTitle, bodyMarkdown: "", sources: [] },
    });
    setDraftTitle("");
    await refresh();
    await selectDraft(created.id);
    notify("成果草稿已创建。");
  });

  const updateDraft = () => run(async () => {
    if (!selectedDraftId) throw new Error("请先选择成果草稿。");
    const updated = await invoke<DeliverableDraft>("update_deliverable_draft", {
      projectPath, draftId: selectedDraftId, title: editTitle, body: editBody,
    });
    setDetail(updated);
    await refresh();
    notify("成果草稿已保存。");
  });

  const transitionDraft = () => run(async () => {
    if (!selectedDraftId) throw new Error("请先选择成果草稿。");
    const updated = await invoke<DeliverableDraft>("transition_deliverable_draft", {
      projectPath, draftId: selectedDraftId, toStatus, actor, note,
    });
    setNote("");
    setDetail(updated);
    setStatusHistory(await invoke<DeliverableStatusEvent[]>("list_deliverable_status_history", {
      projectPath, draftId: selectedDraftId,
    }));
    await refresh();
    notify(`成果草稿状态已流转为 ${updated.status}。`);
  });

  const exportManifest = () => run(async () => {
    if (!selectedDraftId) throw new Error("请先选择成果草稿。");
    setManifest(await invoke<string>("export_deliverable_draft_manifest", { projectPath, draftId: selectedDraftId }));
    notify("成果草稿清单已生成。");
  });

  const verifyPackage = () => run(async () => {
    if (!packagePath.trim()) throw new Error("请填写成果包路径。");
    setVerifyResults(await invoke<string[]>("verify_report_package", { packagePath: packagePath.trim() }));
    notify("成果包完整性校验通过。");
  });

  return <div className="wb-panel">
    <b>成果模板</b>
    <input className="wb-field" value={templateName} onChange={e => setTemplateName(e.target.value)} placeholder="新模板名称" />
    <textarea className="wb-field" value={templateContent} onChange={e => setTemplateContent(e.target.value)} rows={5} />
    <button className="wb-button" disabled={busy || !templateName.trim()} onClick={saveTemplate}>保存 Markdown 模板</button>

    <b>创建成果草稿</b>
    <Dropdown className="wb-field" value={templateId} ariaLabel="选择模板"
      options={[{ value: "", label: "选择模板" }, ...templates.map(t => ({ value: t.id, label: `${t.name} · v${t.versionNo}` }))]}
      onChange={setTemplateId} />
    <input className="wb-field" value={draftTitle} onChange={e => setDraftTitle(e.target.value)} placeholder="成果草稿标题" />
    <button className="wb-button" disabled={busy || !draftTitle.trim() || !templateId} onClick={createDraft}>创建草稿</button>
    <small className="wb-count">已有草稿：{drafts.length} 项</small>

    <b>草稿详情、来源与状态</b>
    <Dropdown className="wb-field" value={selectedDraftId} ariaLabel="选择成果草稿"
      options={[{ value: "", label: "选择成果草稿" }, ...drafts.map(d => ({ value: d.id, label: `${d.title} · ${d.status} · 模板 v${d.templateVersion}` }))]}
      onChange={value => void selectDraft(value)} />
    {detail && <div className="wb-panel">
      <small className="wb-count">状态 {detail.status} · 更新于 {detail.updatedAt}</small>
      <input className="wb-field" value={editTitle} onChange={e => setEditTitle(e.target.value)} placeholder="草稿标题" />
      <textarea className="wb-field" value={editBody} onChange={e => setEditBody(e.target.value)} rows={6} placeholder="成果正文" />
      <button className="wb-button" disabled={busy} onClick={updateDraft}>保存草稿</button>
      <button className="wb-button" disabled={busy} onClick={exportManifest}>导出草稿清单</button>
      {manifest && <pre className="wb-diff-line">{manifest.length > 4000 ? manifest.slice(0, 4000) + "\n…（清单已截断）" : manifest}</pre>}
    </div>}

    <b>状态流转（draft → reviewed → confirmed）</b>
    <Dropdown className="wb-field" value={toStatus} options={toOptions(DRAFT_STATUS_FLOW)}
      onChange={setToStatus} ariaLabel="目标状态" />
    <input className="wb-field" value={actor} onChange={e => setActor(e.target.value)} placeholder="操作人" />
    <input className="wb-field" value={note} onChange={e => setNote(e.target.value)} placeholder="说明" />
    <button className="wb-button" disabled={busy || !selectedDraftId} onClick={transitionDraft}>流转状态</button>

    <b>来源快照（{sources.length}）</b>
    {sources.map(item => <article key={item.id} className="wb-hit">
      <b>{item.sourceType}:{item.sourceId} · {item.fieldPath}</b>
      <small>版本 {item.sourceVersion} · SHA-256 {item.sourceSha256.slice(0, 16)}…</small>
    </article>)}

    <b>状态历史（{statusHistory.length}）</b>
    {statusHistory.map(item => <div key={item.id} className="wb-draft">
      {item.fromStatus} → {item.toStatus} · {item.actor} · {item.changedAt}{item.note ? " · " + item.note : ""}
    </div>)}

    <b>成果包完整性校验</b>
    <input className="wb-field" value={packagePath} onChange={e => setPackagePath(e.target.value)} placeholder="成果包 ZIP 路径" />
    <button className="wb-button" disabled={busy || !packagePath.trim()} onClick={verifyPackage}>校验成果包</button>
    {verifyResults.map((line, i) => <div key={i} className="wb-draft">{line}</div>)}
  </div>;
}
