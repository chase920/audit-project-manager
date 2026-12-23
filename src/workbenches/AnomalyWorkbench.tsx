import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  Anomaly,
  AnomalyDashboard,
  AnomalyEvidence,
  AnomalyHistory,
  AnomalyUpdate,
  Notify,
  RunTask,
} from "./types";

const ANOMALY_STATUSES = ["待核实", "核实中", "待整改", "整改中", "待复核", "已关闭", "暂缓"];
const EVIDENCE_TARGET_TYPES = ["asset", "log", "sql", "sql_run"];
const EVIDENCE_RELATIONS = ["证明", "支持", "引用", "反证", "关联"];

export default function AnomalyWorkbench({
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
  const [anomalies, setAnomalies] = useState<Anomaly[]>([]);
  const [dashboard, setDashboard] = useState<AnomalyDashboard | null>(null);
  const [selectedAnomaly, setSelectedAnomaly] = useState("");
  const [detail, setDetail] = useState<Anomaly | null>(null);
  const [evidence, setEvidence] = useState<AnomalyEvidence[]>([]);
  const [history, setHistory] = useState<AnomalyHistory[]>([]);

  const [issueNumber, setIssueNumber] = useState("");
  const [anomalyTitle, setAnomalyTitle] = useState("");
  const [anomalyCategory, setAnomalyCategory] = useState("资金");
  const [anomalyDescription, setAnomalyDescription] = useState("");
  const [anomalyDate, setAnomalyDate] = useState(new Date().toISOString().slice(0, 10));

  const [editTitle, setEditTitle] = useState("");
  const [editCategory, setEditCategory] = useState("");
  const [editDescription, setEditDescription] = useState("");
  const [editDate, setEditDate] = useState("");
  const [editAssignedTo, setEditAssignedTo] = useState("");
  const [editResolution, setEditResolution] = useState("");
  const [editReviewNote, setEditReviewNote] = useState("");

  const [nextStatus, setNextStatus] = useState("核实中");
  const [actor, setActor] = useState("");
  const [transitionNote, setTransitionNote] = useState("");
  const [evidenceTargetType, setEvidenceTargetType] = useState("asset");
  const [evidenceTargetId, setEvidenceTargetId] = useState("");
  const [evidenceRelation, setEvidenceRelation] = useState("证明");

  const refresh = async () => {
    const [rows, stats] = await Promise.all([
      invoke<Anomaly[]>("list_anomalies", { projectPath, query: "", category: "", status: "" }),
      invoke<AnomalyDashboard>("get_anomaly_dashboard", { projectPath }),
    ]);
    setAnomalies(rows);
    setDashboard(stats);
    if (selectedAnomaly && !rows.some(row => row.id === selectedAnomaly)) {
      setSelectedAnomaly("");
      setDetail(null);
      setEvidence([]);
      setHistory([]);
    }
  };

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      invoke<Anomaly[]>("list_anomalies", { projectPath, query: "", category: "", status: "" }),
      invoke<AnomalyDashboard>("get_anomaly_dashboard", { projectPath }),
    ]).then(([rows, stats]) => {
      if (!cancelled) { setAnomalies(rows); setDashboard(stats); }
    }).catch(error => { if (!cancelled) notify("读取异常事项失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [projectPath, notify]);

  const selectAnomaly = (id: string) => run(async () => {
    setSelectedAnomaly(id);
    if (!id) { setDetail(null); setEvidence([]); setHistory([]); return; }
    const [record, links, events] = await Promise.all([
      invoke<Anomaly>("get_anomaly", { projectPath, anomalyId: id }),
      invoke<AnomalyEvidence[]>("list_anomaly_evidence", { projectPath, anomalyId: id }),
      invoke<AnomalyHistory[]>("list_anomaly_history", { projectPath, anomalyId: id }),
    ]);
    setDetail(record);
    setEvidence(links);
    setHistory(events);
    setEditTitle(record.title);
    setEditCategory(record.category);
    setEditDescription(record.description);
    setEditDate(record.occurrenceDate);
    setEditAssignedTo(record.assignedTo);
    setEditResolution(record.resolution);
    setEditReviewNote(record.reviewNote);
    setNextStatus(record.status);
  });

  const createAnomaly = () => run(async () => {
    await invoke("create_anomaly", {
      projectPath,
      input: {
        issueNumber,
        title: anomalyTitle,
        category: anomalyCategory,
        description: anomalyDescription,
        occurrenceDate: anomalyDate,
        assignedTo: "",
      },
    });
    setIssueNumber(""); setAnomalyTitle(""); setAnomalyDescription("");
    await refresh();
    notify("异常事项已登记。");
  });

  const updateAnomaly = () => run(async () => {
    if (!selectedAnomaly) throw new Error("请先选择异常事项。");
    const update: AnomalyUpdate = {
      title: editTitle,
      category: editCategory,
      description: editDescription,
      occurrenceDate: editDate,
      assignedTo: editAssignedTo,
      resolution: editResolution,
      reviewNote: editReviewNote,
    };
    const updated = await invoke<Anomaly>("update_anomaly", { projectPath, anomalyId: selectedAnomaly, update });
    setDetail(updated);
    await refresh();
    notify("异常事项内容已保存。");
  });

  const transitionAnomaly = () => run(async () => {
    if (!selectedAnomaly) throw new Error("请先选择异常事项。");
    await invoke("transition_anomaly_status", {
      projectPath,
      anomalyId: selectedAnomaly,
      input: { toStatus: nextStatus, actor, note: transitionNote },
    });
    setTransitionNote("");
    await refresh();
    await selectAnomaly(selectedAnomaly);
    notify("异常事项状态已更新。");
  });

  const linkEvidence = () => run(async () => {
    if (!selectedAnomaly) throw new Error("请先选择异常事项。");
    if (!evidenceTargetId.trim()) throw new Error("请填写证据目标 ID。");
    await invoke("link_anomaly_evidence", {
      projectPath,
      anomalyId: selectedAnomaly,
      targetType: evidenceTargetType,
      targetId: evidenceTargetId.trim(),
      relationType: evidenceRelation,
    });
    setEvidenceTargetId("");
    setEvidence(await invoke<AnomalyEvidence[]>("list_anomaly_evidence", { projectPath, anomalyId: selectedAnomaly }));
    await refresh();
    notify("证据关联已保存（含来源版本与 SHA-256 快照）。");
  });

  return <div className="wb-panel">
    <b>异常事项总览</b>
    <small className="wb-count">
      共 {dashboard?.total ?? anomalies.length} 项 · 关联证据 {dashboard?.evidenceCount ?? 0} 条
      {dashboard?.statusCounts.length ? " · " + dashboard.statusCounts.map(item => `${item.status} ${item.count}`).join(" / ") : ""}
    </small>

    <b>新增异常事项</b>
    <input className="wb-field" value={issueNumber} onChange={e => setIssueNumber(e.target.value)} placeholder="事项编号" />
    <input className="wb-field" value={anomalyTitle} onChange={e => setAnomalyTitle(e.target.value)} placeholder="事项标题" />
    <input className="wb-field" value={anomalyCategory} onChange={e => setAnomalyCategory(e.target.value)} placeholder="事项分类" />
    <input className="wb-field" type="date" value={anomalyDate} onChange={e => setAnomalyDate(e.target.value)} />
    <textarea className="wb-field" value={anomalyDescription} onChange={e => setAnomalyDescription(e.target.value)} placeholder="事项描述" rows={3} />
    <button className="wb-button" disabled={busy || !issueNumber.trim() || !anomalyTitle.trim()} onClick={createAnomaly}>登记异常事项</button>

    <b>异常详情与编辑</b>
    <select className="wb-field" value={selectedAnomaly} onChange={e => void selectAnomaly(e.target.value)}>
      <option value="">选择异常事项</option>
      {anomalies.map(a => <option key={a.id} value={a.id}>{a.issueNumber} · {a.title}（{a.status}）</option>)}
    </select>
    {detail && <div className="wb-panel">
      <input className="wb-field" value={editTitle} onChange={e => setEditTitle(e.target.value)} placeholder="标题" />
      <input className="wb-field" value={editCategory} onChange={e => setEditCategory(e.target.value)} placeholder="分类" />
      <input className="wb-field" type="date" value={editDate} onChange={e => setEditDate(e.target.value)} />
      <textarea className="wb-field" value={editDescription} onChange={e => setEditDescription(e.target.value)} placeholder="事项描述" rows={3} />
      <input className="wb-field" value={editAssignedTo} onChange={e => setEditAssignedTo(e.target.value)} placeholder="责任人" />
      <textarea className="wb-field" value={editResolution} onChange={e => setEditResolution(e.target.value)} placeholder="整改与处理结论" rows={2} />
      <textarea className="wb-field" value={editReviewNote} onChange={e => setEditReviewNote(e.target.value)} placeholder="复核意见" rows={2} />
      <button className="wb-button" disabled={busy} onClick={updateAnomaly}>保存事项内容</button>
    </div>}

    <b>状态流转</b>
    <select className="wb-field" value={nextStatus} onChange={e => setNextStatus(e.target.value)}>
      {ANOMALY_STATUSES.map(s => <option key={s}>{s}</option>)}
    </select>
    <input className="wb-field" value={actor} onChange={e => setActor(e.target.value)} placeholder="操作人" />
    <input className="wb-field" value={transitionNote} onChange={e => setTransitionNote(e.target.value)} placeholder="流转说明" />
    <button className="wb-button" disabled={busy || !selectedAnomaly} onClick={transitionAnomaly}>更新状态</button>

    <b>证据关联（记录来源版本与 SHA-256 快照）</b>
    <select className="wb-field" value={evidenceTargetType} onChange={e => setEvidenceTargetType(e.target.value)}>
      {EVIDENCE_TARGET_TYPES.map(t => <option key={t} value={t}>{t}</option>)}
    </select>
    <input className="wb-field" value={evidenceTargetId} onChange={e => setEvidenceTargetId(e.target.value)} placeholder="证据目标 ID" />
    <select className="wb-field" value={evidenceRelation} onChange={e => setEvidenceRelation(e.target.value)}>
      {EVIDENCE_RELATIONS.map(r => <option key={r}>{r}</option>)}
    </select>
    <button className="wb-button" disabled={busy || !selectedAnomaly || !evidenceTargetId.trim()} onClick={linkEvidence}>关联证据</button>
    {evidence.map(item => <article key={item.id} className="wb-hit">
      <b>{item.relationType} · {item.targetType}:{item.targetId}</b>
      <small>版本 {item.sourceVersion} · SHA-256 {item.sourceSha256.slice(0, 16)}…</small>
    </article>)}

    <b>状态历史</b>
    {history.map(item => <div key={item.id} className="wb-draft">
      {item.fromStatus} → {item.toStatus} · {item.actor} · {item.changedAt}{item.note ? " · " + item.note : ""}
    </div>)}
  </div>;
}
