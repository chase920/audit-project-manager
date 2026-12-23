import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, FileSearch, GitFork, Link2, Search, Unlink2 } from "lucide-react";
import { useApp } from "../app/AppContext";

type SearchHit = { id: string; entityType: string; title: string; snippet: string; relativePath: string };
const QUALITY_VIEWS = ["全部对象", "孤立节点", "断链", "版本漂移", "未决矛盾"] as const;

export default function MapView() {
  const app = useApp();
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [quality, setQuality] = useState<(typeof QUALITY_VIEWS)[number]>("全部对象");
  const [busy, setBusy] = useState(false);
  const [searched, setSearched] = useState(false);

  const knownIds = new Set<string>([
    ...app.assets.map(a => a.id), ...app.sqlScripts.map(s => s.id),
    ...app.auditLogs.map(l => l.id), ...app.reportDrafts.map(d => d.id),
  ]);
  const allLinks = app.auditLogs.flatMap(log => app.logLinks.map(l => ({ ...l, sourceId: log.id })));
  const brokenLinks = allLinks.filter(l => !knownIds.has(l.targetId));
  const linkedTargets = new Set(allLinks.map(l => l.targetId));
  const isolatedAssets = app.assets.filter(a => !linkedTargets.has(a.id));

  const objects = [
    { kind: "资料", count: app.assets.length, icon: "file" },
    { kind: "脚本", count: app.sqlScripts.length, icon: "script" },
    { kind: "记录", count: app.auditLogs.length, icon: "entry" },
    { kind: "异常", count: 0, icon: "anomaly" },
    { kind: "成果", count: app.reportDrafts.length, icon: "deliverable" },
    { kind: "编译页", count: 0, icon: "compiled" },
  ];

  const search = () => {
    const projectPath = app.active?.folderPath;
    if (!projectPath || !query.trim()) return;
    setBusy(true);
    setSearched(true);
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

  const qualityList = (() => {
    switch (quality) {
      case "孤立节点": return isolatedAssets.map(a => ({ title: a.originalName, meta: `资料 · ${a.category} · SHA ${a.sha256.slice(0, 8)}` }));
      case "断链": return brokenLinks.map(l => ({ title: l.targetId, meta: `断链 · 来源 ${l.sourceId} · 关系 ${l.relationType}` }));
      case "版本漂移": return [{ title: "当前 schema v8 未持久化链接版本绑定", meta: "升级至 v9 后自动比对 links.target_sha256 与 target_version_no" }];
      case "未决矛盾": return [{ title: "当前 schema v8 未设矛盾登记卡实体", meta: "升级至 v9 后支持冲突双方证据登记与清零校验" }];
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
          <button type="button" className="btn btn-primary" onClick={search} disabled={busy || !query.trim() || !app.active?.folderPath}><Search size={14} />{busy ? "检索中…" : "重建索引并搜索"}</button>
        </div>
      </div>
      <div className="list-scroll">
        <div className="nav-label">四种质检视图</div>
        <div className="wb-list">{QUALITY_VIEWS.map(view => <button type="button" key={view} className={"nav-item " + (quality === view ? "active" : "")} onClick={() => setQuality(view)}>
          {view === "孤立节点" ? <Unlink2 size={15} /> : view === "断链" ? <Link2 size={15} /> : view === "未决矛盾" ? <AlertTriangle size={15} /> : <GitFork size={15} />}
          <span>{view}</span>
        </button>)}</div>
        <p className="list-empty" style={{ marginTop: 16 }}>按六类对象着色、七类链接语义区分线型；点击任意对象在详情抽屉查看，不离开当前上下文。</p>
      </div>
    </section>

    <main className="content" aria-label="文件地图内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>文件地图</h1><p>项目文档整体检索与可视化关系视图。当前为文本化关系视图，P2 将引入力导向图谱。</p></div>
        </div>

        <h3 className="section-title">六类对象分布 <span className="caption">资料 / 脚本 / 记录 / 异常 / 成果 / 编译页</span></h3>
        <div className="grid-4">
          {objects.map((obj, index) => <button type="button" key={obj.kind} className="metric" onClick={() => app.setDrawer(<>
            <div className="drawer-head"><h3>{obj.kind}</h3></div>
            <div className="drawer-body"><dl className="kv"><dt>对象数量</dt><dd>{obj.count}</dd><dt>色标</dt><dd>{obj.icon}</dd></dl></div>
          </>)}>
            <div className="label"><span className={"li-icon " + obj.icon} style={{ width: 20, height: 20, borderRadius: 5 }}><GitFork size={12} /></span>{obj.kind}</div>
            <div className="value">{obj.count}</div>
            <div className="hint">点击查看详情 · {index < 3 ? "已落地" : "v9 模型预留"}</div>
          </button>)}
        </div>

        <h3 className="section-title">质检视图 · {quality} <span className="caption">{qualityList.length} 项</span></h3>
        <section className="card">
          {qualityList.length === 0 ? <p className="caption">当前视图无异常条目。</p> :
            <div className="row-list">{qualityList.map((item, i) => <div className="row-item" key={i}>
              <span className="badge badge-muted">{quality}</span>
              <div><div className="row-name">{item.title}</div><div className="row-meta">{item.meta}</div></div>
            </div>)}</div>}
        </section>

        <h3 className="section-title">全文检索结果 <span className="caption">{searched ? `${hits.length} 条命中` : "输入关键词后检索"}</span></h3>
        <section className="card">
          {!searched ? <p className="caption"><FileSearch size={14} /> 支持按资料、日志、异常或成果关键词检索；结果按对象类型分组。</p> :
            hits.length === 0 ? <p className="caption">无匹配结果。</p> :
              <div className="wb-list">{hits.map(hit => <article className="wb-hit" key={hit.id} onClick={() => app.setDrawer(<>
                <div className="drawer-head"><h3>{hit.title}</h3></div>
                <div className="drawer-body"><dl className="kv"><dt>类型</dt><dd>{hit.entityType}</dd><dt>路径</dt><dd>{hit.relativePath}</dd></dl><p className="caption">{hit.snippet}</p></div>
              </>)}>
                <b>{hit.title}</b><small>{hit.entityType} · {hit.relativePath}</small><p>{hit.snippet}</p>
              </article>)}</div>}
        </section>
      </div>
    </main>
  </>;
}
