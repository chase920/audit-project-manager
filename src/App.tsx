import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle, Archive, BookOpen, ChevronDown, Code2, Command, DatabaseBackup,
  FileSearch, FileText, FolderKanban, FolderOpen, Home, LayoutDashboard,
  Moon, Monitor, PanelLeft, Plus, Search, Settings2, ShieldCheck, SlidersHorizontal,
  Sun, UserRound, X,
} from "lucide-react";
import { AppProvider, useApp, type ModuleId, type Theme } from "./app/AppContext";
import { getStorage, setStoredValue } from "./lib/persistence.js";
import { saveCustomFont } from "./lib/fontStorage.js";
import OfficePreviewModal from "./OfficePreviewModal";
import OverviewView from "./views/OverviewView";
import MaterialsView from "./views/MaterialsView";
import SqlView from "./views/SqlView";
import LogsView from "./views/LogsView";
import AnomaliesView from "./views/AnomaliesView";
import DeliverablesView from "./views/DeliverablesView";
import MapView from "./views/MapView";
import KnowledgeView from "./views/KnowledgeView";

const NAV: { id: ModuleId; name: string; icon: typeof Home; group: 1 | 2 }[] = [
  { id: "overview", name: "总览", icon: LayoutDashboard, group: 1 },
  { id: "materials", name: "调阅资料", icon: FileText, group: 1 },
  { id: "sql", name: "SQL 工作台", icon: Code2, group: 1 },
  { id: "logs", name: "检查日志", icon: BookOpen, group: 1 },
  { id: "anomalies", name: "异常与证据", icon: AlertTriangle, group: 1 },
  { id: "deliverables", name: "项目成果", icon: Archive, group: 1 },
  { id: "map", name: "文件地图", icon: FileSearch, group: 2 },
  { id: "knowledge", name: "知识库与备份", icon: DatabaseBackup, group: 2 },
];

const THEME_OPTIONS: { id: Theme; label: string; icon: typeof Sun }[] = [
  { id: "light", label: "亮色", icon: Sun },
  { id: "dark", label: "暗色", icon: Moon },
  { id: "graphite", label: "石墨", icon: Monitor },
  { id: "system", label: "跟随系统", icon: Home },
];

function AppShell() {
  const app = useApp();
  const [projectMenuOpen, setProjectMenuOpen] = useState(false);
  const [commandQuery, setCommandQuery] = useState("");
  const [commandIndex, setCommandIndex] = useState(0);
  const commandInputRef = useRef<HTMLInputElement>(null);
  const [fontName, setFontName] = useState(() => getStorage()?.getItem("apm-font-name") || "");

  useEffect(() => {
    if (app.commandOpen) {
      setCommandQuery("");
      setCommandIndex(0);
      setTimeout(() => commandInputRef.current?.focus(), 0);
    }
  }, [app.commandOpen]);

  const counts: Record<ModuleId, string | undefined> = {
    overview: undefined,
    materials: app.assets.length ? String(app.assets.length) : undefined,
    sql: app.sqlScripts.length ? String(app.sqlScripts.length) : undefined,
    logs: app.auditLogs.length ? String(app.auditLogs.length) : undefined,
    anomalies: undefined,
    deliverables: app.reportDrafts.length ? String(app.reportDrafts.length) : undefined,
    map: undefined,
    knowledge: undefined,
  };

  const commands = useMemo(() => [
    ...NAV.map(item => ({ id: "nav:" + item.id, label: "前往 " + item.name, hint: "模块", run: () => app.setActiveModule(item.id) })),
    ...app.projects.map(p => ({ id: "project:" + p.id, label: "切换项目：" + p.name, hint: "项目", run: () => { app.setActiveId(p.id); app.setActiveModule("overview"); } })),
    { id: "action:new-project", label: "新建审计项目", hint: "操作", run: () => app.setShowCreate(true) },
    { id: "action:open-project", label: "打开本地项目文件夹", hint: "操作", run: () => { void app.openProject(); } },
    { id: "action:settings", label: "打开界面显示设置", hint: "操作", run: () => app.setShowSettings(true) },
    { id: "action:profile", label: "维护审计员资料", hint: "操作", run: () => { app.setProfileDraft(app.profile); app.setShowProfile(true); } },
    ...THEME_OPTIONS.map(t => ({ id: "theme:" + t.id, label: "切换主题：" + t.label, hint: "外观", run: () => app.setTheme(t.id) })),
  ].filter(item => !commandQuery.trim() || item.label.toLowerCase().includes(commandQuery.trim().toLowerCase())), [app, commandQuery]);

  const runCommand = (index: number) => {
    const item = commands[index];
    if (!item) return;
    app.setCommandOpen(false);
    item.run();
  };

  const activeNav = NAV.find(item => item.id === app.activeModule) || NAV[0];
  const view = (() => {
    switch (app.activeModule) {
      case "materials": return <MaterialsView />;
      case "sql": return <SqlView />;
      case "logs": return <LogsView />;
      case "anomalies": return <AnomaliesView />;
      case "deliverables": return <DeliverablesView />;
      case "map": return <MapView />;
      case "knowledge": return <KnowledgeView />;
      default: return <OverviewView />;
    }
  })();

  return <div className="app">
    <div className="body-row">
      <aside className="sidebar" aria-label="主导航">
        <div className="brand">
          <div className="brand-mark"><ShieldCheck size={18} /></div>
          <div><strong>AuditLink</strong><small>审计项目管理器</small></div>
        </div>
        <button type="button" className="project-picker" title="切换项目" onClick={() => setProjectMenuOpen(v => !v)}>
          <span>{app.active?.name || "选择项目"}</span><ChevronDown size={14} />
        </button>
        {projectMenuOpen && <div className="project-menu" role="menu">
          {app.projects.length === 0 ? <div className="caption" style={{ padding: "8px 10px" }}>暂无项目</div> :
            app.projects.map(p => <button type="button" key={p.id} role="menuitem" className={p.id === app.activeId ? "active" : ""}
              onClick={() => { app.setActiveId(p.id); app.setActiveModule("overview"); setProjectMenuOpen(false); }}>
              <FolderKanban size={14} />{p.name}
            </button>)}
          <div className="menu-sep" />
          <button type="button" role="menuitem" onClick={() => { setProjectMenuOpen(false); app.setShowCreate(true); }}><Plus size={14} />新建项目</button>
          <button type="button" role="menuitem" onClick={() => { setProjectMenuOpen(false); void app.openProject(); }}><FolderOpen size={14} />打开项目</button>
        </div>}

        <div className="nav-label">工作空间</div>
        {NAV.filter(item => item.group === 1).map(item => <button type="button" key={item.id}
          className={"nav-item " + (app.activeModule === item.id ? "active" : "")} onClick={() => app.setActiveModule(item.id)}>
          <item.icon size={16} /><span>{item.name}</span>{counts[item.id] && <span className="nav-count">{counts[item.id]}</span>}
        </button>)}
        <div className="nav-sep" />
        <div className="nav-label">地图与知识</div>
        {NAV.filter(item => item.group === 2).map(item => <button type="button" key={item.id}
          className={"nav-item " + (app.activeModule === item.id ? "active" : "")} onClick={() => app.setActiveModule(item.id)}>
          <item.icon size={16} /><span>{item.name}</span>{counts[item.id] && <span className="nav-count">{counts[item.id]}</span>}
        </button>)}

        <div className="sidebar-foot">
          <div className="local-pill" title="本地优先 · 未联网"><span className="dot" /><span>本地优先 · 未联网</span></div>
          <button type="button" className="nav-item" style={{ marginTop: 8 }} onClick={() => app.setShowSettings(true)}><Settings2 size={16} /><span>设置</span></button>
        </div>
      </aside>

      <div className="main-col">
        <header className="topbar">
          <button type="button" className="btn btn-ghost" title="折叠 / 展开列表栏" onClick={() => app.setListPaneCollapsed(v => !v)}><PanelLeft size={16} /></button>
          <div className="crumb"><span>{app.active?.name || "工作空间"}</span><span className="sep">/</span><strong>{activeNav.name}</strong></div>
          <div className="topbar-right">
            <button type="button" className="search-trigger" onClick={() => app.setCommandOpen(true)}>
              <Search size={14} />搜索或跳转<kbd><Command size={11} /> K</kbd>
            </button>
            <div className="theme-group" aria-label="切换主题">
              {THEME_OPTIONS.map(t => <button type="button" key={t.id} title={t.label} aria-label={t.label}
                className={"theme-btn " + (app.theme === t.id ? "active" : "")} onClick={() => app.setTheme(t.id)}>
                <t.icon size={14} />
              </button>)}
            </div>
            <button type="button" className="avatar" title="个人资料" onClick={() => { app.setProfileDraft(app.profile); app.setShowProfile(true); }}>
              {app.profile.name ? app.profile.name.slice(0, 1) : <UserRound size={16} />}
            </button>
            <button type="button" className="btn btn-primary" onClick={() => app.setShowCreate(true)}><Plus size={14} />新建项目</button>
          </div>
        </header>

        <div className="workspace" data-list-collapsed={app.listPaneCollapsed ? "true" : "false"}>
          {view}
          <aside className={"drawer " + (app.drawer ? "" : "hidden")} aria-label="详情抽屉" aria-hidden={!app.drawer}>
            {app.drawer}
          </aside>
        </div>
      </div>

      <div className={"overlay " + (app.commandOpen ? "open" : "")} onMouseDown={e => { if (e.target === e.currentTarget) app.setCommandOpen(false); }}>
        <div className="cmd" role="dialog" aria-label="命令面板">
          <input ref={commandInputRef} value={commandQuery} onChange={e => { setCommandQuery(e.target.value); setCommandIndex(0); }}
            onKeyDown={e => {
              if (e.key === "ArrowDown") { e.preventDefault(); setCommandIndex(i => Math.min(commands.length - 1, i + 1)); }
              else if (e.key === "ArrowUp") { e.preventDefault(); setCommandIndex(i => Math.max(0, i - 1)); }
              else if (e.key === "Enter") { e.preventDefault(); runCommand(commandIndex); }
            }} placeholder="输入模块、项目或操作名…" />
          <div className="cmd-list" role="listbox">
            {commands.length === 0 ? <div className="caption" style={{ padding: "12px" }}>无匹配命令</div> :
              commands.map((item, index) => <button type="button" key={item.id}
                className={"cmd-item " + (index === commandIndex ? "sel" : "")} onMouseEnter={() => setCommandIndex(index)} onClick={() => runCommand(index)}>
                {item.label}<small>{item.hint}</small>
              </button>)}
          </div>
          <div className="cmd-foot"><span>↑↓ 选择</span><span>Enter 执行</span><span>Esc 关闭</span></div>
        </div>
      </div>
    </div>

    <footer className="statusbar">
      <span className="ok"><span className="dot" />本地优先 · 未联网</span>
      {app.notice && <span className="notice-inline" role="status">{app.notice}</span>}
      <div className="right">
        <span>SHA-256 校验通过</span>
        <span>schema v8</span>
        <span>Audit Project Manager <b>0.2.0-2</b></span>
      </div>
    </footer>

    {app.previewAsset && app.active?.folderPath && <OfficePreviewModal
      projectPath={app.active.folderPath}
      relativePath={app.previewAsset.relativePath}
      title={app.previewAsset.originalName}
      onClose={() => app.setPreviewAsset(null)}
    />}

    {app.showProfile && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) app.setShowProfile(false); }}>
      <form className="modal" onSubmit={async e => {
        e.preventDefault();
        const next = { name: app.profileDraft.name.trim(), employeeNo: app.profileDraft.employeeNo.trim(), nextFactNumber: app.profileDraft.employeeNo.trim() === app.profile.employeeNo ? (app.profile.nextFactNumber || 1) : 1 };
        try { const saved = await invoke<typeof app.profile>("save_profile", { profile: next }); app.setProfile(saved); app.setProfileDraft(saved); setStoredValue(getStorage(), "apm-profile", JSON.stringify(saved)); app.setShowProfile(false); }
        catch (error) { app.setNotice("保存审计员资料失败：" + String(error)); }
      }}>
        <div className="modal-top"><div className="modal-icon"><UserRound size={20} /></div><button type="button" className="btn btn-ghost" onClick={() => app.setShowProfile(false)}><X size={18} /></button></div>
        <h2>个人资料</h2><p>用于自动代入项目成果和事实确认书的审计员信息。</p>
        <label className="field-label">姓名</label><input value={app.profileDraft.name} onChange={e => app.setProfileDraft(p => ({ ...p, name: e.target.value }))} placeholder="请输入姓名" />
        <label className="field-label">员工号</label><input value={app.profileDraft.employeeNo} onChange={e => app.setProfileDraft(p => ({ ...p, employeeNo: e.target.value }))} placeholder="请输入员工号" />
        <div className="modal-actions"><button type="button" className="btn btn-secondary" onClick={() => app.setShowProfile(false)}>取消</button><button type="submit" className="btn btn-primary">保存资料</button></div>
      </form>
    </div>}

    {app.showSettings && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) app.setShowSettings(false); }}>
      <div className="modal">
        <div className="modal-top"><div className="modal-icon"><SlidersHorizontal size={20} /></div><button type="button" className="btn btn-ghost" onClick={() => app.setShowSettings(false)}><X size={18} /></button></div>
        <h2>界面显示设置</h2><p>UI 主题与编辑器主题独立保存，调节即时生效。</p>
        <label className="field-label">外观主题</label>
        <select value={app.theme} onChange={e => app.setTheme(e.target.value as Theme)}>
          {THEME_OPTIONS.map(t => <option key={t.id} value={t.id}>{t.label}</option>)}
        </select>
        <label className="field-label">编辑器独立主题</label>
        <select value={app.editorTheme} onChange={e => app.setEditorTheme(e.target.value as typeof app.editorTheme)}>
          <option value="follow">跟随 UI 主题</option><option value="light">亮色</option><option value="dark">暗色</option><option value="sepia">护眼</option><option value="high-contrast">高对比</option>
        </select>
        <label className="field-label">编辑器字号：{app.editorFontSize} px</label>
        <input type="range" min="12" max="18" step="0.5" value={app.editorFontSize} onChange={e => app.setEditorFontSize(Number(e.target.value))} />
        <label className="field-label">编辑器行高：{app.editorLineHeight}</label>
        <input type="range" min="1.4" max="2.0" step="0.1" value={app.editorLineHeight} onChange={e => app.setEditorLineHeight(Number(e.target.value))} />
        <label className="field-label">界面缩放：{app.fontScale}%</label>
        <input type="range" min="85" max="150" step="5" value={app.fontScale} onChange={e => app.setFontScale(Number(e.target.value))} />
        <label className="field-label">导入自定义字体（WOFF / WOFF2 / TTF / OTF）</label>
        <input type="file" accept=".woff,.woff2,.ttf,.otf" onChange={async e => {
          const file = e.target.files?.[0];
          if (!file) return;
          try {
            const buffer = await file.arrayBuffer();
            const face = await new FontFace("AuditCustomFont", buffer).load();
            document.fonts.add(face);
            document.documentElement.style.setProperty("--user-font", "AuditCustomFont");
            setFontName("AuditCustomFont");
            await saveCustomFont(buffer);
            setStoredValue(getStorage(), "apm-font-name", "AuditCustomFont");
            app.setNotice("已载入并保存字体：" + file.name);
          } catch { app.setNotice("字体载入或保存失败，请检查字体文件后重试。"); }
        }} />
        <p className="font-help">支持 WOFF、WOFF2、TTF、OTF。字体文件保存在本机应用 IndexedDB 中。{fontName ? " 当前：" + fontName : ""}</p>
        <div className="modal-actions"><button type="button" className="btn btn-primary" onClick={() => app.setShowSettings(false)}>完成</button></div>
      </div>
    </div>}

    {app.showCreate && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) app.setShowCreate(false); }}>
      <form className="modal" onSubmit={app.createProject}>
        <div className="modal-top"><div className="modal-icon"><FolderKanban size={20} /></div><button type="button" className="btn btn-ghost" onClick={() => app.setShowCreate(false)}><X size={18} /></button></div>
        <h2>新建审计项目</h2><p>为本次审计建立独立的工作空间。</p>
        <label className="field-label" htmlFor="project-name">项目名称</label>
        <input id="project-name" autoFocus value={app.projectName} onChange={e => app.setProjectName(e.target.value)} placeholder="例如：2026 年度专项审计" maxLength={80} />
        <label className="field-label">项目文件夹</label>
        <div className="folder-picker"><input readOnly value={app.folderPath} placeholder="请选择项目文件夹" /><button type="button" className="btn btn-secondary" onClick={() => void app.chooseFolder()}><FolderOpen size={15} />选择文件夹</button></div>
        <label className="field-label">审计期间</label>
        <input value={app.auditPeriod} onChange={e => app.setAuditPeriod(e.target.value)} placeholder="例如：2026-01-01 至 2026-12-31" />
        <label className="field-label">SQL 脚本方言</label>
        <select value={app.dialect} onChange={e => app.setDialect(e.target.value)}>{app.SQL_DIALECTS.map(d => <option key={d}>{d}</option>)}</select>
        <label className="field-label">项目标签（逗号分隔）</label>
        <input value={app.tagsText} onChange={e => app.setTagsText(e.target.value)} placeholder="收入审计, 重点关注, 待复核" />
        <div className="tag-cloud">{app.tagsText.split(/[，,]/).map(t => t.trim()).filter(Boolean).map((t, i) => <span className={"tag tag-" + (i % 6)} key={t}>{t}</span>)}</div>
        <div className="modal-actions"><button type="button" className="btn btn-secondary" onClick={() => app.setShowCreate(false)}>取消</button><button type="submit" className="btn btn-primary" disabled={!app.projectName.trim() || !app.folderPath}><Plus size={16} />创建项目</button></div>
      </form>
    </div>}
  </div>;
}

export default function App() {
  return <AppProvider><AppShell /></AppProvider>;
}
