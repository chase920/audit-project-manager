import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Archive, ArrowDownToLine, BookOpen, Braces, ChevronDown, CircleHelp, Command, FileSearch, FolderKanban, FolderOpen, LayoutDashboard, Plus, Search, Settings2, ShieldCheck, Sun, Moon, Monitor, X } from "lucide-react";
import { getStorage, loadActiveProjectId, loadProjects, loadTheme, removeStoredValue, setStoredValue } from "./lib/persistence.js";

type Theme = "light" | "dark" | "graphite";
type Project = { id: string; name: string; updated: string };

export default function App() {
  const [theme, setTheme] = useState<Theme>(() => loadTheme(getStorage()));
  const [projects, setProjects] = useState<Project[]>(() => loadProjects(getStorage()));
  const [activeId, setActiveId] = useState<string | null>(() => loadActiveProjectId(getStorage(), projects));
  const [showCreate, setShowCreate] = useState(false);
  const [projectName, setProjectName] = useState("");
  const [folderPath, setFolderPath] = useState("");
  const [notice, setNotice] = useState("");
  const [query, setQuery] = useState("");
  const active = projects.find((p) => p.id === activeId);

  useEffect(() => { document.documentElement.dataset.theme = theme; setStoredValue(getStorage(), "apm-theme", theme); }, [theme]);
  useEffect(() => { setStoredValue(getStorage(), "apm-projects", JSON.stringify(projects)); }, [projects]);
  useEffect(() => { if (activeId) setStoredValue(getStorage(), "apm-active-project", activeId); else removeStoredValue(getStorage(), "apm-active-project"); }, [activeId]);

  async function chooseFolder() {
    try { const selected = await open({ directory: true, multiple: false, title: "选择审计项目文件夹" }); if (typeof selected === "string") setFolderPath(selected); }
    catch (error) { setNotice("文件夹选择失败：" + String(error)); }
  }
  async function openProject() {
    try { const selected = await open({ directory: true, multiple: false, title: "打开审计项目文件夹" }); if (typeof selected !== "string") return; const existing = projects.find(p => (p as Project & {folderPath?:string}).folderPath?.toLowerCase() === selected.toLowerCase()); if (existing) { setActiveId(existing.id); return; } const name = selected.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || "未命名项目"; const project = { id: crypto.randomUUID(), name, updated: new Date().toLocaleDateString("zh-CN"), folderPath: selected }; setProjects(items => [project, ...items]); setActiveId(project.id); }
    catch (error) { setNotice("打开项目失败：" + String(error)); }
  }
  function createProject(event: React.FormEvent) {
    event.preventDefault();
    const name = projectName.trim();
    if (!name || !folderPath) { setNotice("请填写项目名称并选择文件夹。"); return; }
    const project = { id: crypto.randomUUID(), name, updated: new Date().toLocaleDateString("zh-CN"), folderPath };
    setProjects((items) => [project, ...items]); setActiveId(project.id); setProjectName(""); setShowCreate(false);
  }

  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><div className="brand-mark"><ShieldCheck size={19} /></div><div><strong>审计项目管理器</strong><small>AUDIT WORKSPACE</small></div></div>
      <div className="sidebar-label">工作空间</div>
      <button className="nav-item selected"><LayoutDashboard size={17} />总览</button>
      <button className="nav-item" onClick={() => setShowCreate(true)}><FolderKanban size={17} />项目管理 <Plus className="nav-end" size={15} /></button>
      <button className="nav-item" onClick={openProject}><FolderOpen size={17} />打开项目</button>
      <div className="sidebar-label project-label">最近项目</div>
      {projects.length === 0 ? <p className="empty-side">还没有项目</p> : projects.map((p) => <button key={p.id} className={`project-link ${p.id === activeId ? "active" : ""}`} onClick={() => setActiveId(p.id)}><span className="project-dot" />{p.name}</button>)}
      <div className="sidebar-bottom"><button className="nav-item"><Settings2 size={17} />设置</button><button className="nav-item"><CircleHelp size={17} />帮助与反馈</button><div className="privacy-note"><ShieldCheck size={15} /><span>本地优先<br />项目资料默认仅保存在本机</span></div></div>
    </aside>
    <main className="main-area">
      <header className="topbar"><div className="breadcrumb">工作空间 <span>/</span> <b>{active?.name || "总览"}</b></div><div className="top-actions"><label className="search-box"><Search size={16} /><input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="搜索项目与资料…" /><kbd><Command size={10} /> K</kbd></label><div className="theme-switch" aria-label="切换主题">{(["light", "dark", "graphite"] as Theme[]).map((t) => <button key={t} title={`${t} theme`} className={theme === t ? "theme-active" : ""} onClick={() => setTheme(t)}>{t === "light" ? <Sun size={15} /> : t === "dark" ? <Moon size={15} /> : <Monitor size={15} />}</button>)}</div><button className="avatar" title="审计工作区">审</button></div></header>
      <div className="content">
        {notice && <div className="notice-banner" role="status">{notice}<button onClick={() => setNotice("")}>关闭</button></div>}
        <div className="welcome-row"><div><div className="eyebrow">AUDIT PROJECTS · 个人工作台</div><h1>{active ? active.name : "让审计工作，有序可循。"}</h1><p>{active ? "项目工作空间已选中。后续将在这里组织资料、检查记录与证据链。" : "集中管理项目资料、检查过程与审计证据，建立清晰、可追溯的工作脉络。"}</p></div><button className="primary-button" onClick={() => setShowCreate(true)}><Plus size={17} />新建项目</button></div>
        {active ? <section className="active-project-panel"><div className="panel-icon"><FolderOpen size={22} /></div><div><strong>{active.name}</strong><p>项目空间已创建 · {active.updated}</p></div><button className="subtle-button" onClick={() => setActiveId(null)}>返回总览</button></section> : <>
          <div className="section-heading"><h2>项目概况</h2><span>当前设备 · 本地工作空间</span></div>
          <div className="stat-grid"><article className="stat-card"><div className="stat-icon blue"><FolderKanban size={18} /></div><span>项目总数</span><strong>{projects.length}</strong><small>已创建的审计项目</small></article><article className="stat-card"><div className="stat-icon violet"><Archive size={18} /></div><span>资料文件</span><strong>—</strong><small>等待接入资料管理</small></article><article className="stat-card"><div className="stat-icon amber"><FileSearch size={18} /></div><span>待跟进疑点</span><strong>—</strong><small>等待接入异常数据管理</small></article><article className="stat-card"><div className="stat-icon green"><BookOpen size={18} /></div><span>检查日志</span><strong>—</strong><small>等待接入每日检查记录</small></article></div>
          <div className="section-heading recent-heading"><h2>最近项目</h2><button className="text-button" onClick={() => setShowCreate(true)}>创建第一个项目 <ArrowDownToLine size={14} /></button></div>
          {projects.length === 0 ? <div className="empty-state"><div className="empty-illustration"><FolderKanban size={29} /><span><Plus size={13} /></span></div><h3>从一个审计项目开始</h3><p>创建项目后，即可逐步建立调阅资料、SQL 脚本、检查日志和证据链。</p><button className="outline-button" onClick={() => setShowCreate(true)}><Plus size={16} />新建项目</button></div> : <div className="project-list">{projects.filter(p => p.name.toLowerCase().includes(query.toLowerCase())).map(p => <button key={p.id} className="project-row" onClick={() => setActiveId(p.id)}><div className="project-row-icon"><FolderKanban size={19} /></div><span><b>{p.name}</b><small>本地项目 · 创建于 {p.updated}</small></span><ChevronDown size={16} /></button>)}</div>}
        </>}
        <div className="coming-soon"><div><Braces size={17} /><b>正在搭建审计工作流</b></div><span>资料管理 · SQL 库 · 每日检查 · 异常数据 · 文件地图 · 项目成果</span></div>
      </div>
      <footer className="statusbar"><span><i />本地工作空间</span><span>Audit Project Manager <b>0.1.0</b></span></footer>
    </main>
    {showCreate && <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) setShowCreate(false); }}><form className="modal" onSubmit={createProject}><div className="modal-top"><div className="modal-icon"><FolderKanban size={20} /></div><button type="button" className="icon-button" onClick={() => setShowCreate(false)}><X size={18} /></button></div><h2>新建审计项目</h2><p>为本次审计建立独立的工作空间。</p><label className="field-label" htmlFor="project-name">项目名称</label><input id="project-name" autoFocus value={projectName} onChange={(e) => setProjectName(e.target.value)} placeholder="例如：2026 年度专项审计" maxLength={80} /><label className="field-label">项目文件夹</label><div className="folder-picker"><input readOnly value={folderPath} placeholder="请选择项目文件夹" /><button type="button" className="outline-button" onClick={chooseFolder}><FolderOpen size={15}/>选择文件夹</button></div><div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setShowCreate(false)}>取消</button><button type="submit" className="primary-button" disabled={!projectName.trim() || !folderPath}><Plus size={16} />创建项目</button></div></form></div>}
  </div>;
}
