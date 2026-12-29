import { lazy, Suspense, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, CheckCircle2, FileSearch, GitFork, Link2, RefreshCw, Search, Unlink2 } from "lucide-react";
import { useApp } from "../app/AppContext";
import type { ContradictionCard, ContradictionCardInput, HealthIssue, ProjectHealth } from "../app/AppContext";
import Dropdown, { toOptions } from "../components/Dropdown";
import type { GraphEdge, GraphNode } from "../components/RelationGraph";

const CONFLICT_TYPES = ["金额", "口径", "时点", "主体"] as const;
const CONTRADICTION_STATUSES = ["待核实", "已解释", "已定性", "已关闭"] as const;

const RelationGraph = lazy(() => import("../components/RelationGraph"));

type SearchHit = { id: string; entityType: string; title: string; snippet: string; relativePath: string };
type AnomalyRow = { id: string; issueNumber: string; title: string; category?: string };
type LogLink = { sourceId?: string; targetId: string; relationType: string };
type AnomalyEvidence = { id: string; anomalyId: string; targetId: string; relationType: string };
type DeliverableSource = { id: string; draftId: string; sourceId: string; sourceType: string };
type ProjectLink = { sourceId: string; targetId: string; relationType: string };
const QUALITY_VIEWS = ["全部对象", "孤立节点", "断链", "版本漂移", "未决矛盾"] as const;
type QualityView = (typeof QUALITY_VIEWS)[number];
const VIEW_TABS = ["关系图谱", "质检视图", "全文检索"] as const;

export default function MapView() {
  const app = useApp();
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [anomalies, setAnomalies] = useState<AnomalyRow[]>([]);
  const [projectLinks, setProjectLinks] = useState<ProjectLink[]>([]);
  const [quality, setQuality] = useState<QualityView>("全部对象");
  const [tab, setTab] = useState<(typeof VIEW_TABS)[number]>("关系图谱");
  const [busy, setBusy] = useState(false);
  const [searched, setSearched] = useState(false);
  const [health, setHealth] = useState<ProjectHealth | null>(null);
  const [cards, setCards] = useState<ContradictionCard[]>([]);
  const [cardForm, setCardForm] = useState<ContradictionCardInput | null>(null);
  const [cardSaving, setCardSaving] = useState(false);

  useEffect(() => {
    const focus = app.qualityFocus;
    if (!focus) return;
    setQuality(focus);
    setTab("质检视图");
    app.setQualityFocus(null);
  }, [app.qualityFocus, app.setQualityFocus]);

  useEffect(() => {
    const projectPath = app.active?.folderPath;
    if (!projectPath) { setHealth(null); setCards([]); return; }
    let cancelled = false;
    void (async () => {
      try {
        const [value, rows] = await Promise.all([
          invoke<ProjectHealth>("get_project_health", { projectPath }),
          invoke<ContradictionCard[]>("get_contradiction_cards", { projectPath }),
        ]);
        if (!cancelled) { setHealth(value); setCards(rows || []); }
      } catch {
        if (!cancelled) { setHealth(null); setCards([]); }
      }
    })();
    return () => { cancelled = true; };
  }, [app.active?.folderPath, app.activeModule]);

  const reloadHealth = async () => {
    const projectPath = app.active?.folderPath;
    if (!projectPath) return;
    try {
      const [value, rows] = await Promise.all([
        invoke<ProjectHealth>("get_project_health", { projectPath }),
        invoke<ContradictionCard[]>("get_contradiction_cards", { projectPath }),
      ]);
      setHealth(value);
      setCards(rows || []);
    } catch (error) { app.setNotice("读取证据链健康度失败：" + String(error)); }
  };

  const rebinding = async (issue: HealthIssue) => {
    const projectPath = app.active?.folderPath;
    if (!projectPath || !issue.currentSha256 || issue.currentVersionNo <= 0) return;
    try {
      await invoke("bind_evidence_link_version", {
        projectPath,
        linkId: issue.linkId,
        targetVersionNo: issue.currentVersionNo,
        targetSha256: issue.currentSha256,
      });
      app.setNotice("已重新绑定目标当前版本，版本漂移已消除。");
      await reloadHealth();
    } catch (error) { app.setNotice("重新绑定版本失败：" + String(error)); }
  };

  const resolveContradiction = async (issue: HealthIssue, status: "已解释" | "已定性") => {
    const projectPath = app.active?.folderPath;
    if (!projectPath || !issue.linkId) return;
    const card = cards.find(item => item.linkId === issue.linkId);
    try {
      if (card) {
        await invoke("upsert_contradiction_card", {
          projectPath,
          input: {
            linkId: card.linkId,
            conflictType: card.conflictType,
            status,
            conclusion: card.conclusion || `复核标记为「${status}」，待补充书面结论。`,
            owner: card.owner || app.reportReviewActor || app.reportActor || "复核人",
          },
        });
      } else {
        await invoke("update_evidence_link_status", { projectPath, linkId: issue.linkId, status });
      }
      app.setNotice(`矛盾边已标记为「${status}」，登记卡已同步。`);
      await reloadHealth();
    } catch (error) { app.setNotice("更新矛盾状态失败：" + String(error)); }
  };

  const openCardEditor = (card: ContradictionCard) => {
    const partyText = (p: ContradictionCard["source"]) =>
      `${p.entityType}:${p.label}${p.versionNo > 0 ? ` · v${p.versionNo}/${p.sha256.slice(0, 8)}` : ""}`;
    setCardForm({
      linkId: card.linkId,
      conflictType: card.conflictType,
      status: card.status,
      conclusion: card.conclusion,
      owner: card.owner,
    });
    app.setDrawer(<>
      <div className="drawer-head"><h3>矛盾登记卡</h3></div>
      <div className="drawer-body">
        <dl className="kv">
          <dt>冲突类型</dt><dd>{card.conflictType}</dd>
          <dt>冲突双方</dt><dd>{partyText(card.source)} ↯ {partyText(card.target)}</dd>
          {card.affectedDeliverableIds.length > 0 && <>
            <dt>相关成果</dt><dd className="mono">{card.affectedDeliverableIds.join(", ")}</dd>
          </>}
          <dt>当前状态</dt><dd>{card.status}</dd>
        </dl>
        <div className="drawer-sec">登记与闭环</div>
        <div className="form-grid">
          <label>冲突类型
            <Dropdown ariaLabel="冲突类型" value={cardForm?.conflictType || "口径"}
              options={toOptions(CONFLICT_TYPES)} onChange={value => setCardForm(prev => prev && { ...prev, conflictType: value })} />
          </label>
          <label>处理状态
            <Dropdown ariaLabel="处理状态" value={cardForm?.status || "待核实"}
              options={toOptions(CONTRADICTION_STATUSES)} onChange={value => setCardForm(prev => prev && { ...prev, status: value })} />
          </label>
        </div>
        <label className="field-label">结论与处理依据</label>
        <textarea value={cardForm?.conclusion || ""} rows={5} placeholder="填写核对过程、差异原因与定性结论"
          onChange={e => setCardForm(prev => prev && { ...prev, conclusion: e.target.value })} />
        <label className="field-label">责任人</label>
        <input type="text" value={cardForm?.owner || ""} placeholder="填写闭环责任人"
          onChange={e => setCardForm(prev => prev && { ...prev, owner: e.target.value })} />
        <p className="caption" style={{ marginTop: 12 }}>状态改为「已解释 / 已定性 / 已关闭」时须填写结论与责任人；未关闭矛盾将阻止相关成果通过复核与导出。</p>
        <div className="filter-row" style={{ marginTop: 16 }}>
          <button type="button" className="btn btn-primary" disabled={cardSaving}
            onClick={() => void saveCard()}>{cardSaving ? "保存中…" : "保存矛盾登记卡"}</button>
        </div>
      </div>
    </>);
  };

  const saveCard = async () => {
    const projectPath = app.active?.folderPath;
    if (!projectPath || !cardForm) return;
    setCardSaving(true);
    try {
      await invoke("upsert_contradiction_card", { projectPath, input: cardForm });
      app.setNotice("矛盾登记卡已保存，证据链健康度与成果门禁已同步。");
      await reloadHealth();
      app.setDrawer(null);
    } catch (error) { app.setNotice("保存矛盾登记卡失败：" + String(error)); }
    finally { setCardSaving(false); }
  };

  useEffect(() => {
    const projectPath = app.active?.folderPath;
    if (!projectPath) { setAnomalies([]); setProjectLinks([]); return; }
    let cancelled = false;
    void (async () => {
      try {
        const [rows, logLinkGroups, sourceGroups] = await Promise.all([
          invoke<AnomalyRow[]>("list_anomalies", { projectPath }),
          Promise.all(app.auditLogs.map(log => invoke<LogLink[]>("list_log_links", { projectPath, logId: log.id }))),
          Promise.all(app.reportDrafts.map(draft => invoke<DeliverableSource[]>("list_deliverable_sources", { projectPath, draftId: draft.id }))),
        ]);
        if (cancelled) return;
        setAnomalies(rows || []);
        const anomalyEvidence = await Promise.all((rows || []).map(a =>
          invoke<AnomalyEvidence[]>("list_anomaly_evidence", { projectPath, anomalyId: a.id })));
        if (cancelled) return;
        const links: ProjectLink[] = [
          ...logLinkGroups.flatMap((group, i) => (group || []).map(l => ({ sourceId: app.auditLogs[i]?.id || l.sourceId || "", targetId: l.targetId, relationType: l.relationType }))),
          ...anomalyEvidence.flatMap((group, i) => (group || []).map(e => ({ sourceId: rows[i]?.id || e.anomalyId, targetId: e.targetId, relationType: e.relationType }))),
          ...sourceGroups.flatMap((group, i) => (group || []).map(s => ({ sourceId: app.reportDrafts[i]?.id || s.draftId, targetId: s.sourceId, relationType: "derive" }))),
        ];
        setProjectLinks(links);
      } catch { if (!cancelled) { setAnomalies([]); setProjectLinks([]); } }
    })();
    return () => { cancelled = true; };
  }, [app.active?.folderPath, app.auditLogs, app.reportDrafts]);

  const driftIds = useMemo(() => new Set((health?.driftLinks || []).map(item => item.targetId)), [health]);
  const brokenIds = useMemo(() => new Set((health?.brokenLinks || []).map(item => item.targetId)), [health]);
  const isolatedIds = useMemo(() => new Set((health?.orphanAssets || []).map(item => item.sourceId)), [health]);
  const flagOf = (id: string): GraphNode["flag"] => driftIds.has(id) ? "drift" : brokenIds.has(id) ? "broken" : undefined;

  const nodes = useMemo<GraphNode[]>(() => [
    ...app.assets.map(a => ({ id: a.id, kind: "资料", label: a.originalName, meta: `${a.category} · SHA ${a.sha256.slice(0, 8)}${isolatedIds.has(a.id) ? " · 孤立资料" : ""}`, flag: flagOf(a.id) })),
    ...app.sqlScripts.map(s => ({ id: s.id, kind: "脚本", label: s.title, meta: `${s.dialect} · v${s.currentVersionNo}`, flag: flagOf(s.id) })),
    ...app.auditLogs.map(l => ({ id: l.id, kind: "记录", label: l.title, meta: `${l.logDate} · ${l.category}`, flag: flagOf(l.id) })),
    ...anomalies.map(a => ({ id: a.id, kind: "异常", label: `${a.issueNumber} ${a.title}`, meta: a.category || "异常事项", flag: flagOf(a.id) })),
    ...app.reportDrafts.map(d => ({ id: d.id, kind: "成果", label: d.title, meta: d.status || "成果草稿", flag: flagOf(d.id) })),
  ], [app.assets, app.sqlScripts, app.auditLogs, app.reportDrafts, anomalies, driftIds, brokenIds, isolatedIds]);

  const allLinks = useMemo<ProjectLink[]>(() => projectLinks.length > 0 ? projectLinks
    : app.auditLogs.flatMap(log => app.logLinks.map(l => ({ sourceId: log.id, targetId: l.targetId, relationType: l.relationType }))),
  [projectLinks, app.auditLogs, app.logLinks]);
  const knownIds = useMemo(() => new Set(nodes.map(n => n.id)), [nodes]);
  const brokenLinks = useMemo(() => allLinks.filter(l => !knownIds.has(l.targetId)), [allLinks, knownIds]);
  const edges = useMemo<GraphEdge[]>(() => allLinks
    .filter(l => knownIds.has(l.sourceId) && knownIds.has(l.targetId))
    .map((l, i) => ({ id: `e${i}`, source: l.sourceId, target: l.targetId, relation: l.relationType || "reference" })),
  [allLinks, knownIds]);

  const linkedIds = useMemo(() => new Set([...edges.map(e => e.source), ...edges.map(e => e.target)]), [edges]);
  const isolatedNodes = useMemo(() => nodes.filter(n => !linkedIds.has(n.id)), [nodes, linkedIds]);

  const objects = [
    { kind: "资料", count: app.assets.length, icon: "file" },
    { kind: "脚本", count: app.sqlScripts.length, icon: "script" },
    { kind: "记录", count: app.auditLogs.length, icon: "entry" },
    { kind: "异常", count: anomalies.length, icon: "anomaly" },
    { kind: "成果", count: app.reportDrafts.length, icon: "deliverable" },
    { kind: "编译页", count: 0, icon: "compiled" },
  ];

  const openNode = (node: GraphNode) => app.setDrawer(<>
    <div className="drawer-head"><h3>{node.label}</h3></div>
    <div className="drawer-body"><dl className="kv"><dt>对象类型</dt><dd>{node.kind}</dd><dt>对象 ID</dt><dd className="mono">{node.id}</dd>{node.meta && <><dt>摘要</dt><dd>{node.meta}</dd></>}</dl></div>
  </>);

  const search = () => {
    const projectPath = app.active?.folderPath;
    if (!projectPath || !query.trim()) return;
    setBusy(true);
    setSearched(true);
    setTab("全文检索");
    (async () => {
      try {
        await invoke<number>("rebuild_project_search_index", { projectPath });
        const rows = await invoke<SearchHit[]>("search_project", { projectPath, query, limit: 50 });
        setHits(rows);
        app.setNotice("索引已更新，显示匹配结果。");
      } catch (error) { app.setNotice("全文检索失败：" + String(error)); }
      finally { setBusy(false); }
    })();
  };

  const qualityList = ((): Array<{ title: string; meta: string; issue?: HealthIssue }> => {
    switch (quality) {
      case "孤立节点": return health
        ? health.orphanAssets.map(item => ({ title: item.detail, meta: `资料 ID ${item.sourceId} · 既无入链也无出链`, issue: item }))
        : isolatedNodes.map(n => ({ title: n.label, meta: `${n.kind} · ${n.meta || n.id}` }));
      case "断链": return health
        ? health.brokenLinks.map(item => ({ title: `目标 ${item.targetId} 不存在`, meta: `来源 ${item.sourceType}:${item.sourceId} · ${item.detail}`, issue: item }))
        : brokenLinks.map(l => ({ title: l.targetId, meta: `断链 · 来源 ${l.sourceId} · 关系 ${l.relationType}` }));
      case "版本漂移": return (health?.driftLinks || []).map(item => ({
        title: `${item.sourceType}:${item.sourceId} → ${item.targetType}:${item.targetId}`,
        meta: `引用 v${item.targetVersionNo} / ${item.targetSha256.slice(0, 8)} · 当前 v${item.currentVersionNo} / ${item.currentSha256.slice(0, 8)}`,
        issue: item,
      }));
      case "未决矛盾": return (health?.unresolvedContradictions || []).map(item => ({
        title: `${item.sourceType}:${item.sourceId} ↯ ${item.targetType}:${item.targetId}`,
        meta: item.detail,
        issue: item,
      }));
      default: return objects.map(o => ({ title: o.kind, meta: `${o.count} 个对象` }));
    }
  })();

  return <>
    <section className="list-pane" aria-label="文件地图筛选栏">
      <div className="list-head">
        <h2>文件地图</h2>
        <p className="caption" style={{ margin: "4px 0 0" }}>全局检索 · 对象关系 · 质检视图</p>
        <div className="filter-row">
          <input value={query} onChange={e => setQuery(e.target.value)} onKeyDown={e => { if (e.key === "Enter") search(); }}
            placeholder="输入资料、日志、异常或成果关键词" style={{ width: "100%" }} />
        </div>
        <div className="filter-row">
          <button type="button" className="btn btn-primary" onClick={search} disabled={busy || !query.trim() || !app.active?.folderPath}><Search size={16} strokeWidth={1.75} />{busy ? "检索中…" : "重建索引并搜索"}</button>
        </div>
      </div>
      <div className="list-scroll">
        <div className="nav-label">四种质检视图</div>
        <div className="wb-list">{QUALITY_VIEWS.map(view => <button type="button" key={view}
          className={"nav-item nav-item--sub " + (quality === view && tab === "质检视图" ? "active" : "")}
          onClick={() => { setQuality(view); setTab("质检视图"); }}>
          {view === "孤立节点" ? <Unlink2 size={16} strokeWidth={1.75} /> : view === "断链" ? <Link2 size={16} strokeWidth={1.75} /> : view === "未决矛盾" ? <AlertTriangle size={16} strokeWidth={1.75} /> : <GitFork size={16} strokeWidth={1.75} />}
          <span>{view}</span>
        </button>)}</div>
        <p className="list-empty" style={{ marginTop: 16 }}>按六类对象着色、七类链接语义区分线型；点击任意对象在详情抽屉查看，不离开当前上下文。</p>
      </div>
    </section>

    <main className="content" aria-label="文件地图内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>文件地图</h1><p>全局检索与 Cytoscape.js 关系图谱，联动四种质检视图；版本漂移基于 v9 链接版本绑定，未决矛盾由 v10 矛盾登记卡闭环管理。</p></div>
          {health && <div className="page-actions">
            <span className="caption">完整率 {health.evidenceCompleteness.toFixed(1)}% · 漂移 {health.versionDriftCount} · 断链/孤立 {health.brokenOrphanCount} · 未决矛盾 {health.unresolvedContradictionCount}</span>
            <button type="button" className="btn btn-ghost" onClick={() => void reloadHealth()}><RefreshCw size={16} strokeWidth={1.75} />刷新健康度</button>
          </div>}
        </div>

        <div className="filter-row" role="tablist" aria-label="文件地图视图">
          {VIEW_TABS.map(t => <button type="button" key={t} role="tab" aria-selected={tab === t}
            className={"chip " + (tab === t ? "active" : "")} onClick={() => setTab(t)}>{t}</button>)}
        </div>

        <h3 className="section-title">六类对象分布 <span className="caption">资料 / 脚本 / 记录 / 异常 / 成果 / 编译页</span></h3>
        <div className="grid-4">
          {objects.map((obj, index) => <button type="button" key={obj.kind} className="metric" onClick={() => app.setDrawer(<>
            <div className="drawer-head"><h3>{obj.kind}</h3></div>
            <div className="drawer-body"><dl className="kv"><dt>对象数量</dt><dd>{obj.count}</dd><dt>色标</dt><dd>{obj.icon}</dd></dl></div>
          </>)}>
            <div className="label"><span className={"li-icon " + obj.icon} style={{ width: 24, height: 24, borderRadius: "var(--r-inset-sm)" }}><GitFork size={16} strokeWidth={1.75} /></span>{obj.kind}</div>
            <div className="value">{obj.count}</div>
            <div className="hint">点击查看详情 · {index < 5 ? "已落地" : "v9 模型预留"}</div>
          </button>)}
        </div>

        {tab === "关系图谱" && <>
          <h3 className="section-title">对象关系图谱 <span className="caption">{nodes.length} 节点 · {edges.length} 条边</span></h3>
          <section className="card">
            {nodes.length === 0 ? <p className="caption">当前项目尚无对象。导入资料、创建脚本或日志后，图谱将自动生成。</p> :
              <Suspense fallback={<p className="caption">正在加载关系图谱…</p>}>
                <RelationGraph nodes={nodes} edges={edges} onSelectNode={openNode}
                  onSelectEdge={edge => app.setDrawer(<>
                    <div className="drawer-head"><h3>链接关系</h3></div>
                    <div className="drawer-body"><dl className="kv"><dt>语义</dt><dd>{edge.relation}</dd><dt>起点</dt><dd className="mono">{edge.source}</dd><dt>终点</dt><dd className="mono">{edge.target}</dd></dl></div>
                  </>)} />
              </Suspense>}
          </section>
        </>}

        {tab === "质检视图" && <>
          <h3 className="section-title">质检视图 · {quality} <span className="caption">{qualityList.length} 项</span></h3>
          <section className="card">
            {qualityList.length === 0 ? <p className="caption">当前视图无异常条目。</p> :
              <div className="row-list">{qualityList.map((item, i) => <div className="row-item" key={i}>
                <span className={"badge " + (quality === "版本漂移" || quality === "未决矛盾" ? "badge-warn" : "badge-muted")}>{quality}</span>
                <div><div className="row-name">{item.title}</div><div className="row-meta">{item.meta}</div></div>
                {item.issue?.kind === "drift" && item.issue.currentSha256 && <button type="button"
                  className="btn btn-secondary quality-action" onClick={() => void rebinding(item.issue!)}>
                  <RefreshCw size={16} strokeWidth={1.75} />重新绑定当前版本
                </button>}
                {item.issue?.kind === "contradiction" && <div className="quality-actions">
                  {cards.find(card => card.linkId === item.issue?.linkId) && <button type="button"
                    className="btn btn-secondary quality-action"
                    onClick={() => openCardEditor(cards.find(card => card.linkId === item.issue?.linkId)!)}>
                    <AlertTriangle size={16} strokeWidth={1.75} />登记卡
                  </button>}
                  <button type="button" className="btn btn-secondary quality-action" onClick={() => void resolveContradiction(item.issue!, "已解释")}>
                    <CheckCircle2 size={16} strokeWidth={1.75} />标记已解释
                  </button>
                  <button type="button" className="btn btn-secondary quality-action" onClick={() => void resolveContradiction(item.issue!, "已定性")}>
                    <CheckCircle2 size={16} strokeWidth={1.75} />标记已定性
                  </button>
                </div>}
              </div>)}</div>}
          </section>
          {quality === "未决矛盾" && <>
            <h3 className="section-title">矛盾登记卡 <span className="caption">{cards.length} 张 · 未决 {(health?.unresolvedContradictionCount || 0)} 项</span></h3>
            <section className="card">
              {cards.length === 0 ? <p className="caption">尚无矛盾登记卡。建立 contradicts 语义边后自动生成，可补充冲突类型、结论与责任人。</p> :
                <div className="row-list">{cards.map(card => {
                  const party = (p: ContradictionCard["source"]) =>
                    `${p.entityType}:${p.label}${p.versionNo > 0 ? ` · v${p.versionNo}/${p.sha256.slice(0, 8)}` : ""}`;
                  const unresolved = !["已解释", "已定性", "已关闭"].includes(card.status);
                  return <div className="row-item" key={card.id}>
                    <span className={"badge " + (unresolved ? "badge-warn" : "badge-muted")}>{card.conflictType}</span>
                    <div>
                      <div className="row-name">{party(card.source)} ↯ {party(card.target)}</div>
                      <div className="row-meta">状态 {card.status} · 责任人 {card.owner || "未指定"}{card.conclusion ? ` · 结论：${card.conclusion}` : " · 尚无结论"}</div>
                      {card.affectedDeliverableIds.length > 0 && <div className="row-meta">相关成果：{card.affectedDeliverableIds.join("、")}</div>}
                    </div>
                    <div className="quality-actions">
                      <button type="button" className="btn btn-secondary quality-action" onClick={() => openCardEditor(card)}>
                        <AlertTriangle size={16} strokeWidth={1.75} />登记 / 修订
                      </button>
                    </div>
                  </div>;
                })}</div>}
            </section>
          </>}
        </>}

        {tab === "全文检索" && <>
          <h3 className="section-title">全文检索结果 <span className="caption">{searched ? `${hits.length} 条命中` : "输入关键词后检索"}</span></h3>
          <section className="card">
            {!searched ? <p className="caption"><FileSearch size={16} strokeWidth={1.75} /> 支持按资料、日志、异常或成果关键词检索；结果按对象类型分组。</p> :
              hits.length === 0 ? <p className="caption">无匹配结果。</p> :
                <div className="wb-list">{hits.map(hit => <article className="wb-hit" key={hit.id} onClick={() => app.setDrawer(<>
                  <div className="drawer-head"><h3>{hit.title}</h3></div>
                  <div className="drawer-body"><dl className="kv"><dt>类型</dt><dd>{hit.entityType}</dd><dt>路径</dt><dd>{hit.relativePath}</dd></dl><p className="caption">{hit.snippet}</p></div>
                </>)}>
                  <b>{hit.title}</b><small>{hit.entityType} · {hit.relativePath}</small><p>{hit.snippet}</p>
                </article>)}</div>}
          </section>
        </>}
      </div>
    </main>
  </>;
}
