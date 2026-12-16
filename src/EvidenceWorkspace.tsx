import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link2, Plus, RefreshCw, Trash2, ShieldCheck, ArrowLeftRight } from "lucide-react";

type Entity = { id: string; entity_type: string; entity_label: string; title: string };
type EvidenceLink = {
  id: string; source_type: string; source_id: string; source_label: string; source_title: string;
  target_type: string; target_id: string; target_label: string; target_title: string;
  relation: string; created_at: string;
};
const relationLabels: Record<string,string> = {
  evidence: "审计证据", supports: "支持/佐证", derived_from: "来源于",
  references: "引用", reviewed_by: "复核依据", related: "相关",
};
const entityKey = (e: Entity) => `${e.entity_type}:${e.id}`;

export default function EvidenceWorkspace({ projectPath }: { projectPath: string }) {
  const [entities,setEntities] = useState<Entity[]>([]);
  const [links,setLinks] = useState<EvidenceLink[]>([]);
  const [sourceKey,setSourceKey] = useState("");
  const [targetKey,setTargetKey] = useState("");
  const [relation,setRelation] = useState("evidence");
  const [loading,setLoading] = useState(true);
  const [busy,setBusy] = useState(false);
  const [error,setError] = useState("");
  const [message,setMessage] = useState("");

  async function refresh() {
    setLoading(true);
    setError("");
    try {
      const entityRows = await invoke<Entity[]>("list_evidence_entities",{projectPath});
      const linkRows = await invoke<EvidenceLink[]>("list_evidence_links",{projectPath});
      setEntities(entityRows);
      setLinks(linkRows);
      setSourceKey(current => entityRows.some(e=>entityKey(e)===current) ? current : "");
      setTargetKey(current => entityRows.some(e=>entityKey(e)===current) ? current : "");
    } catch(e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    let cancelled=false;
    setLoading(true);setError("");setMessage("");setEntities([]);setLinks([]);setSourceKey("");setTargetKey("");
    (async()=>{
      try {
        const entityRows=await invoke<Entity[]>("list_evidence_entities",{projectPath});
        const linkRows=await invoke<EvidenceLink[]>("list_evidence_links",{projectPath});
        if(cancelled)return;
        setEntities(entityRows);setLinks(linkRows);
      } catch(e) {
        if(!cancelled)setError(String(e));
      } finally {
        if(!cancelled)setLoading(false);
      }
    })();
    return ()=>{cancelled=true;};
  },[projectPath]);

  const source=entities.find(e=>entityKey(e)===sourceKey);
  const target=entities.find(e=>entityKey(e)===targetKey);

  async function addLink() {
    if(!source||!target||busy||sourceKey===targetKey)return;
    setBusy(true);setError("");setMessage("");
    try {
      const created=await invoke<EvidenceLink>("create_evidence_link",{
        projectPath,sourceType:source.entity_type,sourceId:source.id,
        targetType:target.entity_type,targetId:target.id,relation,
      });
      setMessage(`已建立关联：${created.source_title} → ${created.target_title}`);
      await refresh();
    } catch(e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeLink(link: EvidenceLink) {
    if(busy)return;
    if(!window.confirm(`确定解除“${link.source_title} → ${link.target_title}”这条关联吗？只解除关系，不删除任何资料。`))return;
    setBusy(true);setError("");setMessage("");
    try {
      await invoke("delete_evidence_link",{projectPath,linkId:link.id});
      setMessage("已解除证据关联，相关资料和历史版本均未删除。");
      await refresh();
    } catch(e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return <section className="evidence-workspace">
    <div className="evidence-heading">
      <div><h2>统一证据关联</h2><p>把项目资料、检查日志、异常疑点、审计任务、SQL 脚本/运行记录和项目成果串联成可追溯关系。</p></div>
      <button className="outline-button" onClick={()=>void refresh()} disabled={loading||busy}><RefreshCw size={14}/>{loading?"刷新中…":"刷新关联"}</button>
    </div>
    {error&&<div className="insights-error" role="alert">{error}</div>}
    {message&&<div className="evidence-message" role="status"><ShieldCheck size={14}/>{message}</div>}
    <div className="evidence-create-panel">
      <div className="evidence-panel-title"><Link2 size={16}/><h3>建立新的证据关系</h3></div>
      <div className="evidence-form-grid">
        <label><span>关联起点</span><select value={sourceKey} onChange={e=>setSourceKey(e.target.value)}>
          <option value="">选择一条项目记录</option>
          {entities.map(e=><option key={entityKey(e)} value={entityKey(e)}>[{e.entity_label}] {e.title}</option>)}
        </select></label>
        <div className="evidence-direction"><ArrowLeftRight size={18}/></div>
        <label><span>关联目标</span><select value={targetKey} onChange={e=>setTargetKey(e.target.value)}>
          <option value="">选择另一条项目记录</option>
          {entities.map(e=><option key={entityKey(e)} value={entityKey(e)} disabled={entityKey(e)===sourceKey}>[{e.entity_label}] {e.title}</option>)}
        </select></label>
        <label><span>关系类型</span><select value={relation} onChange={e=>setRelation(e.target.value)}>
          {Object.entries(relationLabels).map(([value,label])=><option key={value} value={value}>{label}</option>)}
        </select></label>
        <button className="primary-button evidence-add-button" onClick={()=>void addLink()} disabled={!source||!target||sourceKey===targetKey||busy}><Plus size={15}/>{busy?"处理中…":"建立关联"}</button>
      </div>
      <p className="evidence-hint">建立关系只写入关联记录，不会修改原始资料、SQL 脚本、外部运行结果或项目成果。</p>
    </div>

    <div className="evidence-list-panel">
      <div className="evidence-list-heading"><div><h3>现有证据关系</h3><span>{links.length} 条关系 · 最多显示 2,000 条</span></div></div>
      {loading?<div className="evidence-empty">正在读取项目关系…</div>:links.length===0?<div className="evidence-empty">当前项目尚无跨模块证据关系。可从上方选择两条记录建立关联。</div>:
        <div className="evidence-link-list">{links.map(link=><article className="evidence-link-row" key={link.id}>
          <div className="evidence-link-side"><span>{link.source_label}</span><b>{link.source_title}</b><small>{link.source_id}</small></div>
          <div className="evidence-link-middle"><span>{relationLabels[link.relation]||link.relation}</span><ArrowLeftRight size={15}/></div>
          <div className="evidence-link-side"><span>{link.target_label}</span><b>{link.target_title}</b><small>{link.target_id}</small></div>
          <button className="text-button evidence-remove" onClick={()=>void removeLink(link)} disabled={busy} title="解除关联"><Trash2 size={14}/>解除</button>
        </article>)}</div>}
    </div>
  </section>;
}
