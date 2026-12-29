import { useCallback, useEffect, useState } from "react";
import { History, Search } from "lucide-react";
import { TIMELINE_ENTITY_TYPES, useApp, type SuspicionRecord, type TimelineEvent } from "../app/AppContext";
import Dropdown from "../components/Dropdown";

const TYPE_LABELS: Record<string, string> = {
  script: "SQL 脚本",
  sql_run: "SQL 运行记录",
  suspicion: "疑点数据",
  anomaly: "异常事项",
  log: "检查日志",
  asset: "调阅资料",
  deliverable: "项目成果",
  compiled: "编译知识页",
  summary: "资料摘要页",
};

export default function ObjectTimelineWorkbench() {
  const app = useApp();
  const projectPath = app.active?.folderPath || "";
  const [entityType, setEntityType] = useState<string>("script");
  const [entityId, setEntityId] = useState("");
  const [suspicions, setSuspicions] = useState<SuspicionRecord[]>([]);
  const [events, setEvents] = useState<TimelineEvent[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (projectPath) void app.listSuspicionItems().then(setSuspicions);
  }, [projectPath, app.listSuspicionItems]);

  const options = (() => {
    switch (entityType) {
      case "script": return app.sqlScripts.map(item => ({ value: item.id, label: `${item.title} · v${item.currentVersionNo}` }));
      case "suspicion": return suspicions.map(item => ({ value: item.id, label: `${item.suspicionNo} · ${item.title}（${item.status}）` }));
      case "log": return app.auditLogs.map(item => ({ value: item.id, label: `${item.logDate} · ${item.title}` }));
      case "asset": return app.assets.map(item => ({ value: item.id, label: item.originalName }));
      default: return [];
    }
  })();

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setEvents(await app.getObjectTimeline(entityType, entityId.trim()));
    } finally { setBusy(false); }
  }, [app.getObjectTimeline, entityType, entityId]);

  useEffect(() => {
    if (entityId.trim() && projectPath) void load();
    else setEvents([]);
  }, [entityId, entityType, projectPath, load]);

  return <section className="panel">
    <div className="panel-title"><h3>对象时间轴回溯（FR-3.4）</h3><span>按脚本 / 疑点 / 异常聚合全链路记录</span></div>
    <p className="caption">以选定对象为中心，聚合一跳关联对象的运行记录、疑点、日志、异常状态流转、证据链接与知识变更日志，按时间倒序呈现，供交接与复核回放。</p>
    <div className="form-grid">
      <label>对象类型<Dropdown value={entityType} ariaLabel="时间轴对象类型"
        options={TIMELINE_ENTITY_TYPES.map(kind => ({ value: kind, label: TYPE_LABELS[kind] || kind }))}
        onChange={kind => { setEntityType(kind); setEntityId(""); }} /></label>
      <label>对象 ID<input value={entityId} onChange={e => setEntityId(e.target.value)} maxLength={120} placeholder="可从下方快捷选择或直接输入 ID" /></label>
    </div>
    {options.length > 0 && <div className="filter-row">
      {options.slice(0, 12).map(item => <button type="button" key={item.value}
        className={"chip " + (entityId === item.value ? "active" : "")}
        onClick={() => setEntityId(item.value)}>{item.label}</button>)}
    </div>}
    <div className="inline-row">
      <button type="button" className="btn btn-primary" disabled={busy || !entityId.trim() || !projectPath} onClick={() => void load()}>
        <Search size={16} strokeWidth={1.75} />加载时间轴
      </button>
      <span className="caption">{events.length} 条事件</span>
    </div>
    {events.length === 0 ? <p className="list-empty">选择对象后加载其时间轴；无事件时表示当前对象尚无关联记录。</p> :
      <div className="row-list">{events.map(event => <article key={event.id} className="tl-item">
        <History size={16} strokeWidth={1.75} />
        <div className="tl-body">
          <strong>{event.occurredAt} · {event.eventType}</strong>
          <div className="caption">{event.title} · {TYPE_LABELS[event.entityType] || event.entityType}:{event.entityId}{event.actor ? ` · ${event.actor}` : ""}</div>
          {event.summary && <p>{event.summary}</p>}
        </div>
      </article>)}</div>}
  </section>;
}
