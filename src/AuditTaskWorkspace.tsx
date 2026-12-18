import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save as saveFile } from "@tauri-apps/plugin-dialog";
import { ClipboardList, Plus, Save, History, Paperclip, FileDown } from "lucide-react";

type Task = { id:string; code:string; title:string; category:string; owner:string; priority:string; status:string; planned_start:string|null; planned_end:string|null; description:string; conclusion:string; created_at:string; updated_at:string; evidence_count:number };
type Asset = { id:string; name:string; relative_path:string; sha256:string };
type Event = { id:string; task_id:string; event_type:string; old_status:string|null; new_status:string|null; note:string; created_at:string };
type Evidence = { asset_id:string; name:string; relative_path:string; sha256:string; linked_at:string };
type ProjectStats = { audit_task_count:number; active_task_count:number; blocked_task_count:number; completed_task_count:number; overdue_task_count:number; due_soon_task_count:number; unassigned_task_count:number; tasks_without_evidence_count:number };
type Draft = { id:string|null; code:string; title:string; category:string; owner:string; priority:string; planned_start:string; planned_end:string; description:string; conclusion:string };
const emptyDraft=():Draft=>({id:null,code:"",title:"",category:"综合核查",owner:"",priority:"normal",planned_start:"",planned_end:"",description:"",conclusion:""});
const statusLabels:Record<string,string>={planned:"待开展",in_progress:"进行中",blocked:"受阻",completed:"已完成",cancelled:"已取消"};
const priorityLabels:Record<string,string>={low:"低",normal:"普通",high:"高",urgent:"紧急"};

export default function AuditTaskWorkspace({projectPath,focusId}:{projectPath:string;focusId?:string}) {
 const [tasks,setTasks]=useState<Task[]>([]),[assets,setAssets]=useState<Asset[]>([]),[events,setEvents]=useState<Event[]>([]),[evidence,setEvidence]=useState<Evidence[]>([]),[stats,setStats]=useState<ProjectStats|null>(null);
 const [selected,setSelected]=useState<string|null>(null),[draft,setDraft]=useState<Draft>(emptyDraft()),[editing,setEditing]=useState(false),[evidenceAssetId,setEvidenceAssetId]=useState("");
 const [filter,setFilter]=useState("all"),[query,setQuery]=useState(""),[busy,setBusy]=useState(false),[loading,setLoading]=useState(true),[error,setError]=useState(""),[notice,setNotice]=useState("");
 const loadSequence=useRef(0);
 const detailSequence=useRef(0);
 const load=useCallback(async()=>{
  const request=++loadSequence.current;
  if(!projectPath){setTasks([]);setAssets([]);setStats(null);setLoading(false);return;}
  setLoading(true);
  try{
   const result=await Promise.all([
    invoke<Task[]>("list_audit_tasks",{projectPath,status:filter==="all"?null:filter,query:query.trim()||null}),
    invoke<Asset[]>("list_assets",{projectPath}),
    invoke<ProjectStats>("get_project_stats",{projectPath})
   ]);
   if(request!==loadSequence.current)return;
   setTasks(result[0]);setAssets(result[1]);setStats(result[2]);
  }finally{if(request===loadSequence.current)setLoading(false);}
 },[projectPath,filter,query]);
 useEffect(()=>{load().catch(e=>setError(String(e)));return()=>{loadSequence.current+=1;};},[load]);
 useEffect(()=>{detailSequence.current+=1;setSelected(null);setEvents([]);setEvidence([]);setEditing(false);return()=>{detailSequence.current+=1;};},[projectPath]);
 useEffect(()=>{if(!focusId)return;const target=tasks.find(t=>t.id===focusId);if(target)chooseTask(target);},[focusId,tasks]);
 const current=useMemo(()=>tasks.find(t=>t.id===selected)||null,[tasks,selected]);
 useEffect(()=>{
  if(selected&&!tasks.some(task=>task.id===selected)){
   detailSequence.current+=1;setSelected(null);setEvents([]);setEvidence([]);
  }
 },[tasks,selected]);
 const counts=useMemo(()=>({total:stats?.audit_task_count??0,active:stats?.active_task_count??0,blocked:stats?.blocked_task_count??0,done:stats?.completed_task_count??0,overdue:stats?.overdue_task_count??0,dueSoon:stats?.due_soon_task_count??0,unassigned:stats?.unassigned_task_count??0,withoutEvidence:stats?.tasks_without_evidence_count??0}),[stats,tasks.length]);
 async function refreshTaskDetails(taskId:string){
  const sequence=++detailSequence.current;
  try{
   const [history,files]=await Promise.all([
    invoke<Event[]>("list_audit_task_events",{projectPath,taskId}),
    invoke<Evidence[]>("list_audit_task_evidence",{projectPath,taskId})
   ]);
   if(sequence!==detailSequence.current)return;
   setEvents(history);setEvidence(files);
  }catch(e){if(sequence===detailSequence.current)setError(String(e));}
 }
 async function chooseTask(task:Task){
  setSelected(task.id);setEditing(false);setError("");setNotice("");setEvents([]);setEvidence([]);
  await refreshTaskDetails(task.id);
 }
 function editTask(task?:Task){
  setDraft(task?{id:task.id,code:task.code,title:task.title,category:task.category,owner:task.owner,priority:task.priority,planned_start:task.planned_start||"",planned_end:task.planned_end||"",description:task.description,conclusion:task.conclusion}:emptyDraft());
  setEditing(true);setError("");setNotice("");
 }
 async function saveTask(){
  setBusy(true);setError("");setNotice("");
  try{
   const saved=await invoke<Task>("save_audit_task",{projectPath,id:draft.id,code:draft.code,title:draft.title,category:draft.category,owner:draft.owner,priority:draft.priority,plannedStart:draft.planned_start||null,plannedEnd:draft.planned_end||null,description:draft.description,conclusion:draft.conclusion});
   setSelected(saved.id);setEditing(false);await load();await refreshTaskDetails(saved.id);setNotice("任务已保存，变更已记录。");
  }catch(e){setError(String(e));}finally{setBusy(false);}
 }
 async function setStatus(status:string){
  if(!current)return;
  const note=window.prompt("填写本次状态变更说明：",status==="completed"?"复核完成":"");
  if(note===null)return;
  setBusy(true);setError("");setNotice("");
  try{
   await invoke("change_audit_task_status",{projectPath,taskId:current.id,status,note});
   await load();await refreshTaskDetails(current.id);setNotice("状态已更新并记录历史。");
  }catch(e){setError(String(e));}finally{setBusy(false);}
 }
 async function detachEvidence(assetId:string){
  if(!current||!window.confirm("确定解除该任务与资料的关联吗？不会删除资料文件。"))return;
  try{await invoke("unlink_audit_task_evidence",{projectPath,taskId:current.id,assetId});await refreshTaskDetails(current.id);await load();setNotice("已解除证据关联。");}
  catch(e){setError(String(e));}
 }

 async function exportRegister(){
  if(!projectPath||busy)return;
  setBusy(true);setError("");setNotice("");
  try{
   const outputPath=await saveFile({defaultPath:"审计任务清单.csv",filters:[{name:"CSV 文件",extensions:["csv"]}]});
   if(!outputPath)return;
   const result=await invoke<string>("export_audit_task_register",{projectPath,outputPath});
   setNotice(result);
  }catch(e){setError(String(e));}
  finally{setBusy(false);}
 }
 async function attachEvidence(){
  if(!current||!evidenceAssetId)return;
  const asset=assets.find(a=>a.id===evidenceAssetId);if(!asset)return;
  try{await invoke("link_audit_task_evidence",{projectPath,taskId:current.id,assetId:asset.id});setEvidenceAssetId("");await refreshTaskDetails(current.id);await load();setNotice("已关联证据："+asset.name);}
  catch(e){setError(String(e));}
 }
 return <section className="asset-section">
  <div className="section-heading"><h2><ClipboardList size={18} style={{verticalAlign:"-3px",marginRight:"var(--sp-8)"}}/>审计计划与任务</h2><span>责任分工 · 时间安排 · 执行状态 · 证据闭环</span></div>
  <div style={{display:"grid",gridTemplateColumns:"repeat(auto-fit,minmax(105px,1fr))",gap:"var(--sp-8)",marginBottom:"var(--sp-14)"}}>
   {[["任务总数",counts.total],["进行中",counts.active],["受阻",counts.blocked],["已完成",counts.done],["已逾期",counts.overdue],["7日内到期",counts.dueSoon],["未分配负责人",counts.unassigned],["未关联证据",counts.withoutEvidence]].map(([label,value])=><div key={String(label)} style={{padding:"var(--sp-10)",border:"1px solid var(--border)",borderRadius:9,minWidth:0}}><div style={{fontSize:"var(--fs-11)",color:"var(--muted)"}}>{label}</div><strong style={{fontSize:"var(--fs-20)",fontVariantNumeric:"tabular-nums"}}>{value}</strong></div>)}
  </div>
  <p style={{fontSize:"var(--fs-11)",color:"var(--muted)",marginTop:-5,marginBottom:"var(--sp-12)"}}>统计覆盖当前项目全部任务，不受下方搜索和状态筛选影响；逾期及7日内到期按本机日期计算，已完成和已取消任务不计入期限预警。</p>
  <div data-fg="8" style={{display:"flex",gap:"var(--sp-8)",flexWrap:"wrap",marginBottom:"var(--sp-12)"}}>
   <input value={query} onChange={e=>setQuery(e.target.value)} placeholder="搜索任务编号、名称或负责人" style={{flex:"1 1 220px",minWidth:0}}/>
   <select value={filter} onChange={e=>setFilter(e.target.value)}><option value="all">全部状态</option>{Object.entries(statusLabels).map(([v,l])=><option key={v} value={v}>{l}</option>)}</select>
   <button className="subtle-button" onClick={exportRegister} disabled={busy}><FileDown size={15}/>导出任务清单</button><button className="subtle-button" onClick={()=>editTask()}><Plus size={15}/>新增任务</button>
  </div>
  {editing&&<div style={{border:"1px solid var(--border)",borderRadius:10,padding:"var(--sp-14)",marginBottom:"var(--sp-14)"}}>
   <h3 style={{marginTop:0}}>{draft.id?"编辑审计任务":"新增审计任务"}</h3>
   <div style={{display:"grid",gridTemplateColumns:"repeat(auto-fit,minmax(180px,1fr))",gap:"var(--sp-10)"}}>
    <label>任务编号<input value={draft.code} onChange={e=>setDraft({...draft,code:e.target.value})} placeholder="AUD-001"/></label>
    <label>任务名称<input value={draft.title} onChange={e=>setDraft({...draft,title:e.target.value})} placeholder="核查事项"/></label>
    <label>任务类别<input value={draft.category} onChange={e=>setDraft({...draft,category:e.target.value})}/></label>
    <label>责任人<input value={draft.owner} onChange={e=>setDraft({...draft,owner:e.target.value})}/></label>
    <label>优先级<select value={draft.priority} onChange={e=>setDraft({...draft,priority:e.target.value})}>{Object.entries(priorityLabels).map(([v,l])=><option key={v} value={v}>{l}</option>)}</select></label>
    <label>计划开始<input type="date" value={draft.planned_start} onChange={e=>setDraft({...draft,planned_start:e.target.value})}/></label>
    <label>计划完成<input type="date" value={draft.planned_end} onChange={e=>setDraft({...draft,planned_end:e.target.value})}/></label>
   </div>
   <label style={{display:"block",marginTop:"var(--sp-10)"}}>工作内容<textarea value={draft.description} onChange={e=>setDraft({...draft,description:e.target.value})} rows={3}/></label>
   <label style={{display:"block",marginTop:"var(--sp-10)"}}>检查结论<textarea value={draft.conclusion} onChange={e=>setDraft({...draft,conclusion:e.target.value})} rows={3}/></label>
   <div data-fg="8" style={{display:"flex",gap:"var(--sp-8)",marginTop:"var(--sp-12)"}}><button className="subtle-button" disabled={busy} onClick={saveTask}><Save size={14}/>保存任务</button><button className="subtle-button" onClick={()=>setEditing(false)}>取消</button></div>
  </div>}
  <div style={{display:"grid",gridTemplateColumns:"minmax(0,1.1fr) minmax(0,1fr)",gap:"var(--sp-12)"}}>
   <div style={{minWidth:0}}>
    {loading?<p style={{color:"var(--muted)",fontSize:"var(--fs-13)"}}>正在读取审计任务…</p>:tasks.length===0?<p style={{color:"var(--muted)",fontSize:"var(--fs-13)"}}>暂无任务，可新增审计任务建立计划。</p>:tasks.map(task=><button key={task.id} data-task-id={task.id} onClick={()=>chooseTask(task)} style={{display:"block",width:"100%",textAlign:"left",padding:"var(--sp-11)",marginBottom:"var(--sp-7)",border:"1px solid var(--border)",borderRadius:9,background:selected===task.id?"var(--surface-hover)":"transparent",color:"inherit"}}>
     <div data-fg="8" style={{display:"flex",justifyContent:"space-between",gap:"var(--sp-8)"}}><strong>{task.code} · {task.title}</strong><span style={{fontSize:"var(--fs-11)",color:"var(--muted)",whiteSpace:"nowrap"}}>{statusLabels[task.status]}</span></div>
     <div style={{fontSize:"var(--fs-11)",color:"var(--muted)",marginTop:"var(--sp-5)"}}>{task.owner||"未分配"} · {priorityLabels[task.priority]}优先级 · {task.planned_end||"未设期限"} · {task.evidence_count}项证据</div>
    </button>)}
   </div>
   <div style={{minWidth:0,border:"1px solid var(--border)",borderRadius:10,padding:"var(--sp-12)"}}>
    {!current?<p style={{fontSize:"var(--fs-12)",color:"var(--muted)"}}>选择任务查看详情、变更状态及历史。</p>:<>
     <div data-fg="8" style={{display:"flex",justifyContent:"space-between",gap:"var(--sp-8)"}}><div><strong>{current.code} · {current.title}</strong><div style={{fontSize:"var(--fs-11)",color:"var(--muted)",marginTop:"var(--sp-4)"}}>{current.category} · {current.owner||"未分配"}</div></div><button className="subtle-button" onClick={()=>editTask(current)}>编辑</button></div>
     <p style={{fontSize:"var(--fs-12)",whiteSpace:"pre-wrap"}}>{current.description||"未填写工作内容"}</p><div style={{fontSize:"var(--fs-12)",marginBottom:"var(--sp-10)"}}>检查结论：{current.conclusion||"尚未形成"}</div>
     <div data-fg="6" style={{display:"flex",flexWrap:"wrap",gap:"var(--sp-6)"}}>{Object.entries(statusLabels).map(([v,l])=><button key={v} className="subtle-button" disabled={busy||current.status===v} onClick={()=>setStatus(v)}>{l}</button>)}<select aria-label="选择要关联的项目资料" value={evidenceAssetId} onChange={e=>setEvidenceAssetId(e.target.value)}><option value="">选择项目资料…</option>{assets.filter(a=>!evidence.some(item=>item.asset_id===a.id)).map(a=><option key={a.id} value={a.id}>{a.name}</option>)}</select><button className="subtle-button" disabled={!evidenceAssetId} onClick={attachEvidence}><Paperclip size={13}/>关联资料</button></div>
     <div style={{marginTop:"var(--sp-14)",fontSize:"var(--fs-12)",fontWeight:600}}><Paperclip size={13} style={{verticalAlign:"-2px",marginRight:"var(--sp-5)"}}/>关联证据（{evidence.length}）</div>
     {evidence.map(item=><div key={item.asset_id} data-fg="8" style={{display:"flex",justifyContent:"space-between",gap:"var(--sp-8)",padding:"var(--sp-6) 0",fontSize:"var(--fs-11)",borderBottom:"1px solid var(--border)"}}><span>{item.name}<small style={{display:"block",color:"var(--muted)"}}>{item.relative_path}</small></span><button className="text-button" onClick={()=>detachEvidence(item.asset_id)}>解除关联</button></div>)}
     <div style={{marginTop:"var(--sp-14)",fontSize:"var(--fs-12)",fontWeight:600}}><History size={13} style={{verticalAlign:"-2px",marginRight:"var(--sp-5)"}}/>任务变更历史</div>
     {events.map(ev=><div key={ev.id} style={{padding:"var(--sp-7) 0",borderBottom:"1px solid var(--border)",fontSize:"var(--fs-11)"}}><div>{ev.event_type==="status_changed"?(statusLabels[ev.old_status||""]||ev.old_status)+" → "+(statusLabels[ev.new_status||""]||ev.new_status):ev.event_type==="created"?"创建任务":ev.event_type==="evidence_linked"?"关联证据":ev.event_type==="evidence_unlinked"?"解除证据关联":"更新任务信息"}</div><div style={{color:"var(--muted)"}}>{ev.created_at} · {ev.note}</div></div>)}
    </>}
   </div>
  </div>
  {error&&<p role="alert" style={{color:"var(--danger,#b42318)",fontSize:"var(--fs-12)"}}>{error}</p>}{notice&&<p role="status" style={{color:"var(--muted)",fontSize:"var(--fs-12)"}}>{notice}</p>}
 </section>;
}
