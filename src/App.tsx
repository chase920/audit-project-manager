import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Archive, ArrowDownToLine, BookOpen, Braces, ChevronDown, CircleHelp, Command, FileSearch, FolderKanban, FolderOpen, LayoutDashboard, Plus, Search, Settings2, ShieldCheck, Sun, Moon, Monitor, X, UserRound, SlidersHorizontal } from "lucide-react";
import { getStorage, loadActiveProjectId, loadProjects, loadTheme, removeStoredValue, setStoredValue } from "./lib/persistence.js";
import { loadCustomFont, saveCustomFont } from "./lib/fontStorage.js";
import { downloadFactConfirmation } from "./lib/factConfirmation.js";

type Theme = "light" | "dark" | "graphite";
type Project = { id: string; name: string; updated: string; folderPath?: string; auditPeriod?: string; dialect?: string; tags?: string[]; nextFactNumber?: number };
type Profile = { name: string; employeeNo: string; nextFactNumber?: number };
const SQL_DIALECTS = ["标准 SQL", "MySQL", "PostgreSQL", "Microsoft SQL Server (T-SQL)", "Oracle SQL / PL/SQL", "SQLite", "达梦 DM SQL", "人大金仓 KingbaseES", "GaussDB SQL", "Hive SQL", "Spark SQL", "ClickHouse SQL", "Snowflake SQL", "BigQuery SQL"];

export default function App() {
  const [theme, setTheme] = useState<Theme>(() => loadTheme(getStorage()));
  const [projects, setProjects] = useState<Project[]>(() => loadProjects(getStorage()));
  const [activeId, setActiveId] = useState<string | null>(() => loadActiveProjectId(getStorage(), projects));
  const [showCreate, setShowCreate] = useState(false);
  const [projectName, setProjectName] = useState("");
  const [folderPath, setFolderPath] = useState("");
  const [notice, setNotice] = useState("");
  const [query, setQuery] = useState("");
  const [profile, setProfile] = useState<Profile>(() => { try { const raw = JSON.parse(getStorage()?.getItem("apm-profile") || "{}"); return { name: typeof raw.name === "string" ? raw.name : "", employeeNo: typeof raw.employeeNo === "string" ? raw.employeeNo : "", nextFactNumber: Number.isInteger(raw.nextFactNumber) && raw.nextFactNumber > 0 ? raw.nextFactNumber : 1 }; } catch { return { name: "", employeeNo: "" }; } });
  const [profileDraft, setProfileDraft] = useState<Profile>(profile);
  const [showProfile, setShowProfile] = useState(false);
  const [exportingFact, setExportingFact] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [fontScale, setFontScale] = useState(() => { const stored = Number(getStorage()?.getItem("apm-font-scale") || "100"); return Number.isFinite(stored) ? Math.min(150, Math.max(85, stored)) : 100; });
  const [fontName, setFontName] = useState(() => getStorage()?.getItem("apm-font-name") || "");
  const [auditPeriod, setAuditPeriod] = useState("");
  const [dialect, setDialect] = useState("标准 SQL");
  const [tagsText, setTagsText] = useState("");
  const active = projects.find((p) => p.id === activeId);

  useEffect(() => { document.documentElement.dataset.theme = theme; setStoredValue(getStorage(), "apm-theme", theme); }, [theme]);
  useEffect(() => { setStoredValue(getStorage(), "apm-projects", JSON.stringify(projects)); }, [projects]);
  useEffect(() => { if (activeId) setStoredValue(getStorage(), "apm-active-project", activeId); else removeStoredValue(getStorage(), "apm-active-project"); }, [activeId]);
  useEffect(() => { if (fontName) document.documentElement.style.setProperty("--user-font", '"' + fontName.replace(/[";]/g, "") + '"'); }, [fontName]);
  useEffect(() => { const scale = Math.min(150, Math.max(85, Number.isFinite(fontScale) ? fontScale : 100)); document.documentElement.style.zoom = String(scale / 100); setStoredValue(getStorage(), "apm-font-scale", String(scale)); }, [fontScale]);
  useEffect(() => { let cancelled = false; loadCustomFont().then(async (buffer) => { if (!buffer || cancelled) return; try { const face = await new FontFace("AuditCustomFont", buffer).load(); if (!cancelled) { document.fonts.add(face); setFontName("AuditCustomFont"); } } catch { setNotice("已保存的自定义字体无法载入，请重新导入字体文件。"); } }).catch(() => { if (!cancelled) setNotice("读取自定义字体失败，可在设置中重新导入。"); }); return () => { cancelled = true; }; }, []);

  async function chooseFolder() {
    try { const selected = await open({ directory: true, multiple: false, title: "选择审计项目文件夹" }); if (typeof selected === "string") setFolderPath(selected); }
    catch (error) { setNotice("文件夹选择失败：" + String(error)); }
  }
  async function openProject() {
    try { const selected = await open({ directory: true, multiple: false, title: "打开审计项目文件夹" }); if (typeof selected !== "string") return; const existing = projects.find(p => (p as Project & {folderPath?:string}).folderPath?.toLowerCase() === selected.toLowerCase()); if (existing) { setActiveId(existing.id); return; } const name = selected.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || "未命名项目"; const project = { id: crypto.randomUUID(), name, updated: new Date().toLocaleDateString("zh-CN"), folderPath: selected }; setProjects(items => [project, ...items]); setActiveId(project.id); }
    catch (error) { setNotice("打开项目失败：" + String(error)); }
  }
  async function exportFactConfirmation() {
    if (!active) return;
    if (!profile.name.trim() || !profile.employeeNo.trim()) {
      setNotice("请先在个人资料中填写审计员姓名和员工号。");
      setProfileDraft(profile);
      setShowProfile(true);
      return;
    }
    if (exportingFact) return;
    setExportingFact(true);
    const number = profile.nextFactNumber || 1;
    const code = "WE-" + profile.employeeNo.trim() + "-" + String(number).padStart(4, "0");
    try {
      await downloadFactConfirmation(active, profile, code);
      const updatedProfile = { ...profile, nextFactNumber: number + 1 };
      setProfile(updatedProfile);
      setStoredValue(getStorage(), "apm-profile", JSON.stringify(updatedProfile));
      setNotice("已导出事实确认书：" + code);
    } catch (error) {
      setNotice("事实确认书导出失败：" + String(error));
    } finally {
      setExportingFact(false);
    }
  }

  function createProject(event: React.FormEvent) {
    event.preventDefault();
    const name = projectName.trim();
    if (!name || !folderPath) { setNotice("请填写项目名称并选择文件夹。"); return; }
    const project: Project = { id: crypto.randomUUID(), name, updated: new Date().toLocaleDateString("zh-CN"), folderPath, auditPeriod, dialect, tags: tagsText.split(/[，,]/).map(t => t.trim()).filter(Boolean), nextFactNumber: profile.nextFactNumber || 1 };
    setProjects((items) => [project, ...items]); setActiveId(project.id); setProjectName(""); setFolderPath(""); setAuditPeriod(""); setTagsText(""); setShowCreate(false);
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
      <div className="sidebar-bottom"><button className="nav-item" onClick={() => setShowSettings(true)}><Settings2 size={17} />设置</button><button className="nav-item"><CircleHelp size={17} />帮助与反馈</button><div className="privacy-note"><ShieldCheck size={15} /><span>本地优先<br />项目资料默认仅保存在本机</span></div></div>
    </aside>
    <main className="main-area">
      <header className="topbar"><div className="breadcrumb">工作空间 <span>/</span> <b>{active?.name || "总览"}</b></div><div className="top-actions"><label className="search-box"><Search size={16} /><input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="搜索项目与资料…" /><kbd><Command size={10} /> K</kbd></label><div className="theme-switch" aria-label="切换主题">{(["light", "dark", "graphite"] as Theme[]).map((t) => <button key={t} title={`${t} theme`} className={theme === t ? "theme-active" : ""} onClick={() => setTheme(t)}>{t === "light" ? <Sun size={15} /> : t === "dark" ? <Moon size={15} /> : <Monitor size={15} />}</button>)}</div><button className="avatar" title="个人资料" onClick={() => { setProfileDraft(profile); setShowProfile(true); }}>{profile.name ? profile.name.slice(0, 1) : <UserRound size={16} />}</button></div></header>
      <div className="content">
        {notice && <div className="notice-banner" role="status">{notice}<button onClick={() => setNotice("")}>关闭</button></div>}
        <div className="welcome-row"><div><div className="eyebrow">AUDIT PROJECTS · 个人工作台</div><h1>{active ? active.name : "让审计工作，有序可循。"}</h1><p>{active ? "项目工作空间已选中。后续将在这里组织资料、检查记录与证据链。" : "集中管理项目资料、检查过程与审计证据，建立清晰、可追溯的工作脉络。"}</p></div><button className="primary-button" onClick={() => setShowCreate(true)}><Plus size={17} />新建项目</button></div>
        {active ? <><section className="active-project-panel"><div className="panel-icon"><FolderOpen size={22} /></div><div><strong>{active.name}</strong><p>项目空间 · {active.updated}</p><p className="project-path">{active.folderPath || "尚未关联本地文件夹"}{active.auditPeriod ? " · 审计期间：" + active.auditPeriod : ""}</p></div><button className="subtle-button" disabled={exportingFact} onClick={exportFactConfirmation}>{exportingFact ? "正在生成…" : "导出事实确认书（Word）"}</button><button className="subtle-button" onClick={() => setActiveId(null)}>返回总览</button></section><section className="workspace-settings"><label>SQL 脚本方言<select value={active.dialect || "标准 SQL"} onChange={e => setProjects(items => items.map(p => p.id === active.id ? { ...p, dialect: e.target.value } : p))}>{SQL_DIALECTS.map(d => <option key={d}>{d}</option>)}</select></label><label>项目标签（逗号分隔）<input value={(active.tags || []).join(", ")} placeholder="收入审计, 重点关注, 待复核" onChange={e => setProjects(items => items.map(p => p.id === active.id ? { ...p, tags: e.target.value.split(/[，,]/).map(t => t.trim()).filter(Boolean) } : p))} /></label><div className="tag-cloud">{(active.tags || []).map((tag, i) => <span className={"tag-chip tag-" + (i % 6)} key={tag}>{tag}</span>)}</div></section></> : <>
          <div className="section-heading"><h2>项目概况</h2><span>当前设备 · 本地工作空间</span></div>
          <div className="stat-grid"><article className="stat-card"><div className="stat-icon blue"><FolderKanban size={18} /></div><span>项目总数</span><strong>{projects.length}</strong><small>已创建的审计项目</small></article><article className="stat-card"><div className="stat-icon violet"><Archive size={18} /></div><span>资料文件</span><strong>—</strong><small>等待接入资料管理</small></article><article className="stat-card"><div className="stat-icon amber"><FileSearch size={18} /></div><span>待跟进疑点</span><strong>—</strong><small>等待接入异常数据管理</small></article><article className="stat-card"><div className="stat-icon green"><BookOpen size={18} /></div><span>检查日志</span><strong>—</strong><small>等待接入每日检查记录</small></article></div>
          <div className="section-heading recent-heading"><h2>最近项目</h2><button className="text-button" onClick={() => setShowCreate(true)}>创建第一个项目 <ArrowDownToLine size={14} /></button></div>
          {projects.length === 0 ? <div className="empty-state"><div className="empty-illustration"><FolderKanban size={29} /><span><Plus size={13} /></span></div><h3>从一个审计项目开始</h3><p>创建项目后，即可逐步建立调阅资料、SQL 脚本、检查日志和证据链。</p><button className="outline-button" onClick={() => setShowCreate(true)}><Plus size={16} />新建项目</button></div> : <div className="project-list">{projects.filter(p => p.name.toLowerCase().includes(query.toLowerCase())).map(p => <button key={p.id} className="project-row" onClick={() => setActiveId(p.id)}><div className="project-row-icon"><FolderKanban size={19} /></div><span><b>{p.name}</b><small>本地项目 · 创建于 {p.updated}</small></span><ChevronDown size={16} /></button>)}</div>}
        </>}
        <div className="coming-soon"><div><Braces size={17} /><b>正在搭建审计工作流</b></div><span>资料管理 · SQL 库 · 每日检查 · 异常数据 · 文件地图 · 项目成果</span></div>
      </div>
      <footer className="statusbar"><span><i />本地工作空间</span><span>Audit Project Manager <b>0.1.0</b></span></footer>
    </main>
    {showProfile && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) setShowProfile(false); }}><form className="modal" onSubmit={e => { e.preventDefault(); const next = { name: profileDraft.name.trim(), employeeNo: profileDraft.employeeNo.trim(), nextFactNumber: profileDraft.employeeNo.trim() === profile.employeeNo ? (profile.nextFactNumber || 1) : 1 }; setProfile(next); setStoredValue(getStorage(), "apm-profile", JSON.stringify(next)); setShowProfile(false); }}><div className="modal-top"><div className="modal-icon"><UserRound size={20}/></div><button type="button" className="icon-button" onClick={() => setShowProfile(false)}><X size={18}/></button></div><h2>个人资料</h2><p>用于自动代入项目成果和事实确认书的审计员信息。</p><label className="field-label">姓名</label><input value={profileDraft.name} onChange={e => setProfileDraft(p => ({ ...p, name: e.target.value }))} placeholder="请输入姓名"/><label className="field-label">员工号</label><input value={profileDraft.employeeNo} onChange={e => setProfileDraft(p => ({ ...p, employeeNo: e.target.value }))} placeholder="请输入员工号"/><div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setShowProfile(false)}>取消</button><button type="submit" className="primary-button">保存资料</button></div></form></div>}
    {showSettings && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) setShowSettings(false); }}><div className="modal"><div className="modal-top"><div className="modal-icon"><SlidersHorizontal size={20}/></div><button className="icon-button" onClick={() => setShowSettings(false)}><X size={18}/></button></div><h2>界面显示设置</h2><label className="field-label">界面缩放：{fontScale}%</label><input type="range" min="85" max="150" step="5" value={fontScale} onChange={e => setFontScale(Number(e.target.value))}/><label className="field-label">导入自定义字体（WOFF / WOFF2 / TTF / OTF）</label><input type="file" accept=".woff,.woff2,.ttf,.otf" onChange={async e => { const file = e.target.files?.[0]; if (!file) return; try { const buffer = await file.arrayBuffer(); const face = await new FontFace("AuditCustomFont", buffer).load(); document.fonts.add(face); document.documentElement.style.setProperty("--user-font", "AuditCustomFont"); setFontName("AuditCustomFont"); await saveCustomFont(buffer); setStoredValue(getStorage(), "apm-font-name", "AuditCustomFont"); setNotice("已载入并保存字体：" + file.name); } catch { setNotice("字体载入或保存失败，请检查字体文件后重试。"); } }} /><p className="font-help">支持 WOFF、WOFF2、TTF、OTF。字体文件保存在本机应用 IndexedDB 中。</p><div className="modal-actions"><button className="primary-button" onClick={() => setShowSettings(false)}>完成</button></div></div></div>}
    {showCreate && <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) setShowCreate(false); }}><form className="modal" onSubmit={createProject}><div className="modal-top"><div className="modal-icon"><FolderKanban size={20} /></div><button type="button" className="icon-button" onClick={() => setShowCreate(false)}><X size={18} /></button></div><h2>新建审计项目</h2><p>为本次审计建立独立的工作空间。</p><label className="field-label" htmlFor="project-name">项目名称</label><input id="project-name" autoFocus value={projectName} onChange={(e) => setProjectName(e.target.value)} placeholder="例如：2026 年度专项审计" maxLength={80} /><label className="field-label">项目文件夹</label><div className="folder-picker"><input readOnly value={folderPath} placeholder="请选择项目文件夹" /><button type="button" className="outline-button" onClick={chooseFolder}><FolderOpen size={15}/>选择文件夹</button></div><label className="field-label">审计期间</label><input value={auditPeriod} onChange={e => setAuditPeriod(e.target.value)} placeholder="例如：2026-01-01 至 2026-12-31" /><label className="field-label">SQL 脚本方言</label><select value={dialect} onChange={e => setDialect(e.target.value)}>{SQL_DIALECTS.map(d => <option key={d}>{d}</option>)}</select><label className="field-label">项目标签（逗号分隔）</label><input value={tagsText} onChange={e => setTagsText(e.target.value)} placeholder="收入审计, 重点关注, 待复核" /><div className="tag-cloud">{tagsText.split(/[，,]/).map(t => t.trim()).filter(Boolean).map((t, i) => <span className={"tag-chip tag-" + (i % 6)} key={t}>{t}</span>)}</div><div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setShowCreate(false)}>取消</button><button type="submit" className="primary-button" disabled={!projectName.trim() || !folderPath}><Plus size={16} />创建项目</button></div></form></div>}
  </div>;
}
