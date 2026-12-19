import React, { Suspense, useEffect, useRef, useState } from "react";
import SqlWorkspace from "./SqlWorkspace";
import AnomalyWorkspace from "./AnomalyWorkspace";
import DeliverableWorkspace from "./DeliverableWorkspace";
import ProjectInsightsWorkspace from "./ProjectInsightsWorkspace";
import EvidenceWorkspace from "./EvidenceWorkspace";
import ProjectBackupWorkspace from "./ProjectBackupWorkspace";
import AuditTaskWorkspace from "./AuditTaskWorkspace";
import MarkdownPreview, { extractWikiLinks } from "./MarkdownPreview";
import ProjectFileCatalogWorkspace from "./ProjectFileCatalogWorkspace";
const PdfPreviewModal = React.lazy(() => import("./PdfPreviewModal"));
const OfficePreviewModal = React.lazy(() => import("./OfficePreviewModal"));
const FileMapWorkspace = React.lazy(() => import("./FileMapWorkspace"));
import { applyAppearance, DEFAULT_APPEARANCE, FONT_SCALE_OPTIONS, loadAppearance, RECOMMENDED_APPEARANCE, saveAppearance, SPACE_SCALE_OPTIONS, UI_SCALE_OPTIONS, type Appearance } from "./appearance";
import { invoke } from "@tauri-apps/api/core";
import { clearCustomFont, loadCustomFont, saveCustomFont } from "./customFont";
import { open } from "@tauri-apps/plugin-dialog";
import { UserRound, Archive, ArrowDownToLine, BookOpen, Braces, ChevronDown, CircleHelp, Command, FileSearch, FolderKanban, FolderOpen, FilePlus, LayoutDashboard, Plus, Search, Settings2, ShieldCheck, Sun, Moon, Monitor, X, Link2, ClipboardList, Activity, HardDriveDownload, Map as MapIcon } from "lucide-react";

type Theme = "light" | "dark" | "graphite";
type Project = { id: string; name: string; updated: string; path: string };
type ProjectRegistry = { version: number; active_project_id: string | null; projects: Project[] };
type CreatedProject = { id: string; name: string; path: string; database_path: string };
type AssetItem = { id: string; name: string; relative_path: string; sha256: string; size_bytes: number; version_number: number };
type AssetVersion = { id: string; asset_id: string; version_number: number; sha256: string; snapshot_path: string; size_bytes: number; change_note: string | null; created_at: string };
type DailyLog = { id: string; log_date: string; title: string; content: string; created_at: string; updated_at: string };

function previewLabel(relativePath: string): string {
  const lower = relativePath.toLowerCase();
  if (lower.endsWith(".pdf")) return "预览 PDF";
  if (lower.endsWith(".docx")) return "预览文档";
  if (lower.endsWith(".xlsx")) return "预览表格";
  return "";
}

export default function App() {
  const [theme, setTheme] = useState<Theme>(() => (localStorage.getItem("apm-theme") as Theme) || "light");
  const [appearance, setAppearance] = useState<Appearance>(() => loadAppearance());
  const [showAppearance, setShowAppearance] = useState(false);
  const [showProfile, setShowProfile] = useState(false);
  const [customFontName, setCustomFontName] = useState("");
  const [profile, setProfile] = useState<{ name: string; employeeId: string }>(() => { try { const value = JSON.parse(localStorage.getItem("apm-auditor-profile") || "{}") as Record<string, unknown>; return { name: typeof value.name === "string" ? value.name : "", employeeId: typeof value.employeeId === "string" ? value.employeeId : "" }; } catch { return { name: "", employeeId: "" }; } });
  const [projects, setProjects] = useState<Project[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [registryReady, setRegistryReady] = useState(false);
  const [registryWritable, setRegistryWritable] = useState(false);
  const registrySaveQueue = useRef<Promise<void>>(Promise.resolve());
  const [activeView, setActiveView] = useState<"overview" | "sql" | "anomalies" | "deliverables" | "evidence" | "tasks" | "backup" | "insights" | "catalog" | "files">("overview");
  const [showCreate, setShowCreate] = useState(false);
  const [projectName, setProjectName] = useState("");
  const [projectPath, setProjectPath] = useState("");
  const [createError, setCreateError] = useState("");
  const [creating, setCreating] = useState(false);
  const [query, setQuery] = useState("");
  const [assets, setAssets] = useState<AssetItem[]>([]);
  const [assetBusy, setAssetBusy] = useState(false);
  const [expandedAssetId, setExpandedAssetId] = useState<string | null>(null);
  const [assetVersions, setAssetVersions] = useState<AssetVersion[]>([]);
  const [versionsBusy, setVersionsBusy] = useState(false);
  const [dailyLogs, setDailyLogs] = useState<DailyLog[]>([]);
  const [logEditorOpen, setLogEditorOpen] = useState(false);
  const [editingLogId, setEditingLogId] = useState<string | null>(null);
  const [logDate, setLogDate] = useState(new Date().toISOString().slice(0, 10));
  const [logTitle, setLogTitle] = useState("");
  const [logContent, setLogContent] = useState("");
  const [logPreview, setLogPreview] = useState(false);
  const [logBusy, setLogBusy] = useState(false);
  const [previewAsset, setPreviewAsset] = useState<AssetItem | null>(null);
  const [focus, setFocus] = useState<{ entityType: string; id: string; nonce: number } | null>(null);
  const [deepLinkInfo, setDeepLinkInfo] = useState("");
  const active = projects.find((p) => p.id === activeId);
  const logIdByTitle = new Map<string, string>();
  dailyLogs.forEach((log) => {
    const key = log.title.trim().toLocaleLowerCase();
    if (!logIdByTitle.has(key)) logIdByTitle.set(key, log.id);
  });
  const backlinkCounts = new Map<string, number>();
  dailyLogs.forEach((source) => extractWikiLinks(source.content).forEach((link) => {
    const targetId = logIdByTitle.get(link.trim().toLocaleLowerCase());
    if (targetId && targetId !== source.id) {
      backlinkCounts.set(targetId, (backlinkCounts.get(targetId) || 0) + 1);
    }
  }));
  useEffect(() => {
    let cancelled = false;
    let objectUrl: string | undefined;
    void loadCustomFont().then(async (stored) => {
      if (!stored || cancelled) return;
      objectUrl = URL.createObjectURL(stored.blob);
      const face = new FontFace("APMCustom", `url("${objectUrl}")`);
      await face.load();
      URL.revokeObjectURL(objectUrl);
      objectUrl = undefined;
      if (cancelled) return;
      document.fonts.add(face);
      document.documentElement.style.setProperty("--app-font-family", '"APMCustom", system-ui, sans-serif');
      setCustomFontName(stored.name);
    }).catch((error) => { if (!cancelled) window.alert(`读取自定义字体失败：${String(error)}`); });
    return () => { cancelled = true; if (objectUrl) URL.revokeObjectURL(objectUrl); };
  }, []);
  useEffect(() => { setPreviewAsset(null); }, [active?.id]);

  useEffect(() => { document.documentElement.dataset.theme = theme; localStorage.setItem("apm-theme", theme); }, [theme]);
  useEffect(() => { applyAppearance(appearance); saveAppearance(appearance); }, [appearance]);
  useEffect(() => {
    let cancelled = false;
    async function restoreProjectRegistry() {
      try {
        const registry = await invoke<ProjectRegistry>("load_project_registry");
        if (cancelled) return;
        setRegistryWritable(true);
        if (registry.projects.length > 0) {
          setProjects(registry.projects);
          setActiveId(registry.active_project_id);
        } else {
          // One-time migration from the browser-local registry used by earlier builds.
          let legacyProjects: Project[] = [];
          try {
            const parsed = JSON.parse(localStorage.getItem("apm-projects") || "[]");
            if (Array.isArray(parsed)) legacyProjects = parsed.filter((item): item is Project =>
              !!item && typeof item.id === "string" && typeof item.name === "string"
              && typeof item.path === "string" && item.path.length > 0,
            );
          } catch { legacyProjects = []; }
          const legacyActive = localStorage.getItem("apm-active-project");
          const migrated: ProjectRegistry = {
            version: 1,
            active_project_id: legacyProjects.some((item) => item.id === legacyActive) ? legacyActive : null,
            projects: legacyProjects.slice(0, 100),
          };
          setProjects(migrated.projects);
          setActiveId(migrated.active_project_id);
         }
      } catch (error) {
        if (!cancelled) {
          window.alert(`读取本机项目列表失败：${String(error)}。本次会话仍可手动打开项目。`);
        }
      } finally {
        if (!cancelled) setRegistryReady(true);
      }
    }
    void restoreProjectRegistry();
    return () => { cancelled = true; };
  }, []);
  useEffect(() => {
    if (!registryReady || !registryWritable) return;
    const registry: ProjectRegistry = { version: 1, active_project_id: activeId, projects };
    registrySaveQueue.current = registrySaveQueue.current
      .catch(() => undefined)
      .then(() => invoke<void>("save_project_registry", { registry }))
      .catch((error) => { window.alert(`保存本机项目列表失败：${String(error)}`); });
  }, [projects, activeId, registryReady, registryWritable]);
  useEffect(() => {
    if (!active?.path) { setAssets([]); return; }
    let cancelled = false;
    const trimmedQuery = query.trim();
    const command = trimmedQuery.length >= 3
      ? invoke<AssetItem[]>("search_assets", { projectPath: active.path, query: trimmedQuery })
      : invoke<AssetItem[]>("list_assets", { projectPath: active.path });
    command.then((items) => { if (!cancelled) setAssets(items); })
      .catch((error) => { if (!cancelled) window.alert(`读取资料列表失败：${String(error)}`); });
    return () => { cancelled = true; };
  }, [active?.id, active?.path, query]);

  useEffect(() => {
    if (!active?.path) { setDailyLogs([]); return; }
    let cancelled = false;
    invoke<DailyLog[]>("list_daily_logs", { projectPath: active.path })
      .then((items) => { if (!cancelled) setDailyLogs(items); })
      .catch((error) => { if (!cancelled) window.alert(`读取检查日志失败：${String(error)}`); });
    return () => { cancelled = true; };
  }, [active?.id, active?.path]);

  function resolveWikiLink(title: string) {
    const target = title.trim().toLocaleLowerCase();
    const log = dailyLogs.find((item) => item.title.trim().toLocaleLowerCase() === target);
    if (log) {
      openLogEditor(log);
      setDeepLinkInfo(`已定位检查日志：${log.title}`);
      return;
    }
    const asset = assets.find((item) => {
      const name = item.name.trim().toLocaleLowerCase();
      return name === target || name.replace(/\.[^.]+$/, "") === target;
    });
    if (asset) {
      if (!previewLabel(asset.relative_path)) {
        setDeepLinkInfo(`已找到项目资料“${asset.name}”，但该格式暂不支持内置预览。`);
        return;
      }
      setPreviewAsset(asset);
      setDeepLinkInfo(`已定位项目资料：${asset.name}`);
      return;
    }
    setDeepLinkInfo(`未找到“${title}”对应的检查日志或项目资料。请检查文档名称是否一致。`);
  }

  function openLogEditor(log?: DailyLog) {
    setEditingLogId(log?.id || null);
    setLogDate(log?.log_date || new Date().toISOString().slice(0, 10));
    setLogTitle(log?.title || "");
    setLogContent(log?.content || "");
    setLogPreview(false);
    setLogEditorOpen(true);
  }

  async function viewLogEvidence(log: DailyLog) {
    if (!active?.path) return;
    try {
      const linked = await invoke<Array<{ id: string; name: string; relative_path: string; sha256: string }>>(
        "list_log_assets", { projectPath: active.path, logId: log.id },
      );
      window.alert(linked.length ? linked.map((item) => item.name).join("\\n") : "该日志尚未关联资料。");
    } catch (error) {
      window.alert(`读取日志关联资料失败：${String(error)}`);
    }
  }

  async function viewAssetLogs(asset: AssetItem) {
    if (!active?.path) return;
    try {
      const linked = await invoke<DailyLog[]>("list_asset_logs", {
        projectPath: active.path, assetId: asset.id,
      });
      window.alert(linked.length ? linked.map((item) => `${item.log_date} · ${item.title}`).join("\\n") : "该资料尚未关联检查日志。");
    } catch (error) {
      window.alert(`读取资料关联日志失败：${String(error)}`);
    }
  }

  async function linkEvidenceToLog(log: DailyLog) {
    if (!active?.path || assets.length === 0) {
      window.alert("请先导入项目资料，再建立日志关联。");
      return;
    }
    const choices = assets.map((asset, index) => `${index + 1}. ${asset.name}`).join("\\n");
    const answer = window.prompt(`输入要关联的资料序号：\\n${choices}`);
    if (answer === null) return;
    const index = Number(answer) - 1;
    if (!Number.isInteger(index) || index < 0 || index >= assets.length) {
      window.alert("资料序号无效。");
      return;
    }
    try {
      await invoke("link_asset_to_log", {
        projectPath: active.path, logId: log.id, assetId: assets[index].id,
      });
      window.alert(`已将“${assets[index].name}”关联到该检查日志。`);
    } catch (error) {
      window.alert(`关联资料失败：${String(error)}`);
    }
  }

  async function saveLog(event: React.FormEvent) {
    event.preventDefault();
    if (!active?.path || logBusy) return;
    setLogBusy(true);
    try {
      const saved = await invoke<DailyLog>("save_daily_log", {
        projectPath: active.path, id: editingLogId, logDate, title: logTitle, content: logContent,
      });
      setDailyLogs((items) => [saved, ...items.filter((item) => item.id !== saved.id)]
        .sort((a, b) => b.log_date.localeCompare(a.log_date)));
      setLogEditorOpen(false);
    } catch (error) {
      window.alert(`保存检查日志失败：${String(error)}`);
    } finally { setLogBusy(false); }
  }

  async function chooseProjectPath() {
    setCreateError("");
    try {
      const selected = await open({ directory: true, multiple: false, title: "选择项目存放文件夹" });
      if (typeof selected === "string") setProjectPath(selected);
    } catch (error) {
      setCreateError(`无法打开系统文件夹选择器：${String(error)}`);
    }
  }

  async function openExistingProject() {
    try {
      const selected = await open({ directory: true, multiple: false, title: "选择已有审计项目文件夹" });
      if (typeof selected !== "string") return;
      const opened = await invoke<CreatedProject>("open_project", { projectPath: selected });
      const project = { id: opened.id, name: opened.name, path: opened.path, updated: new Date().toLocaleDateString("zh-CN") };
      setProjects((items) => [project, ...items.filter((item) => item.id !== project.id)]);
      setActiveId(project.id);
    } catch (error) {
      window.alert(`打开项目失败：${String(error)}`);
    }
  }

  async function importEvidence(category: "public" | "specialized") {
    if (!active?.path || assetBusy) return;
    try {
      const selected = await open({ multiple: false, title: "选择要导入的审计资料" });
      if (typeof selected !== "string") return;
      setAssetBusy(true);
      const imported = await invoke<AssetItem>("import_asset", {
        projectPath: active.path,
        sourcePath: selected,
        category,
        changeNote: "首次导入",
      });
      setAssets((items) => [imported, ...items.filter((item) => item.id !== imported.id)]);
    } catch (error) {
      window.alert(`资料导入失败：${String(error)}`);
    } finally {
      setAssetBusy(false);
    }
  }

  async function updateEvidence(asset: AssetItem) {
    if (!active?.path || assetBusy) return;
    const changeNote = window.prompt("请填写本次资料更新说明：", "资料更新");
    if (changeNote === null) return;
    try {
      const selected = await open({ multiple: false, title: "选择用于替换当前资料的新文件" });
      if (typeof selected !== "string") return;
      setAssetBusy(true);
      const updated = await invoke<AssetItem>("update_asset", {
        projectPath: active.path,
        assetId: asset.id,
        sourcePath: selected,
        changeNote: changeNote.trim() || "资料更新",
      });
      setAssets((items) => items.map((item) => item.id === updated.id ? updated : item));
      if (expandedAssetId === asset.id) {
        setVersionsBusy(true);
        const versions = await invoke<AssetVersion[]>("list_asset_versions", {
          projectPath: active.path,
          assetId: asset.id,
        });
        setAssetVersions(versions);
        setVersionsBusy(false);
      }
      window.alert(`资料已更新，当前版本为 V${updated.version_number}。`);
    } catch (error) {
      setVersionsBusy(false);
      window.alert(`资料更新失败：${String(error)}`);
    } finally {
      setAssetBusy(false);
    }
  }

  async function restoreEvidenceVersion(asset: AssetItem, version: AssetVersion) {
    if (!active?.path || assetBusy || version.version_number === asset.version_number) return;
    if (!window.confirm(`确定将资料恢复为 V${version.version_number} 的内容吗？系统会保留现有版本，并新建一个版本记录。`)) return;
    setAssetBusy(true);
    try {
      const restored = await invoke<AssetItem>("restore_asset_version", {
        projectPath: active.path,
        assetId: asset.id,
        versionId: version.id,
      });
      setAssets((items) => items.map((item) => item.id === restored.id ? restored : item));
      const versions = await invoke<AssetVersion[]>("list_asset_versions", {
        projectPath: active.path,
        assetId: asset.id,
      });
      setAssetVersions(versions);
      window.alert(`已恢复历史内容，并生成新版本 V${restored.version_number}。`);
    } catch (error) {
      window.alert(`恢复历史版本失败：${String(error)}`);
    } finally {
      setAssetBusy(false);
    }
  }

  async function toggleAssetVersions(assetId: string) {
    if (!active?.path) return;
    if (expandedAssetId === assetId) { setExpandedAssetId(null); return; }
    setExpandedAssetId(assetId);
    setVersionsBusy(true);
    setAssetVersions([]);
    try {
      const versions = await invoke<AssetVersion[]>("list_asset_versions", {
        projectPath: active.path,
        assetId,
      });
      setAssetVersions(versions);
    } catch (error) {
      window.alert(`读取资料版本历史失败：${String(error)}`);
      setExpandedAssetId(null);
    } finally {
      setVersionsBusy(false);
    }
  }

  async function createProject(event: React.FormEvent) {
    event.preventDefault();
    const name = projectName.trim();
    if (!name || !projectPath.trim() || creating) return;
    setCreating(true);
    setCreateError("");
    try {
      const created = await invoke<CreatedProject>("create_project", { name, projectPath });
      const project = { id: created.id, name: created.name, path: created.path, updated: new Date().toLocaleDateString("zh-CN") };
      setProjects((items) => [project, ...items.filter((item) => item.id !== project.id)]);
      setActiveId(project.id);
      setProjectName("");
      setProjectPath("");
      setShowCreate(false);
    } catch (error) {
      setCreateError(String(error));
    } finally {
      setCreating(false);
    }
  }

  function jumpToEntity(entityType: string, id: string) {
    setDeepLinkInfo("");
    if (entityType === "asset") {
      setActiveView("overview");
      setQuery("");
      invoke<AssetItem[]>("list_assets", { projectPath: active?.path })
        .then((items) => {
          setAssets(items);
          const target = items.find((item) => item.id === id);
          if (!target) { setDeepLinkInfo("该资料已不存在，可能已被移除。"); return; }
          window.setTimeout(() => {
            const node = document.querySelector(`[data-asset-id="${id}"]`);
            node?.scrollIntoView({ block: "center", behavior: "smooth" });
          }, 60);
        })
        .catch((error) => setDeepLinkInfo(`读取资料失败：${String(error)}`));
      return;
    }
    const view = entityType === "daily_log" ? "overview"
      : entityType === "anomaly" ? "anomalies"
      : entityType === "deliverable" ? "deliverables"
      : entityType === "audit_task" ? "overview"
      : entityType === "sql_script" || entityType === "sql_run" ? "sql"
      : "overview";
    setFocus({ entityType, id, nonce: Date.now() });
    setActiveView(view as typeof activeView);
    if (entityType === "daily_log" && active?.path) {
      invoke<DailyLog[]>("list_daily_logs", { projectPath: active.path })
        .then((items) => {
          setDailyLogs(items);
          window.setTimeout(() => {
            const node = document.querySelector(`[data-log-id="${id}"]`);
            node?.scrollIntoView({ block: "center", behavior: "smooth" });
          }, 60);
        })
        .catch(() => undefined);
    }
    if (entityType === "audit_task" && active?.path) {
      let attempts = 0;
      const timer = window.setInterval(() => {
        attempts += 1;
        const node = document.querySelector(`[data-task-id="${id}"]`);
        if (node) {
          node.scrollIntoView({ block: "center", behavior: "smooth" });
          window.clearInterval(timer);
        } else if (attempts > 20) {
          window.clearInterval(timer);
        }
      }, 150);
    }
  }

  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><div className="brand-mark"><ShieldCheck size={19} /></div><div><strong>审计项目管理器</strong><small>AUDIT WORKSPACE</small></div></div>
      <div className="sidebar-label">工作空间</div>
      <button className={`nav-item ${activeView === "overview" ? "selected" : ""}`} onClick={() => setActiveView("overview")}><LayoutDashboard size={17} />总览</button>
      <button className="nav-item" onClick={() => setShowCreate(true)}><FolderKanban size={17} />项目管理 <Plus className="nav-end" size={15} /></button>
      <button className={`nav-item ${activeView === "sql" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("sql")}><Braces size={17} />SQL 脚本库</button>
      <button className={`nav-item ${activeView === "anomalies" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("anomalies")}><FileSearch size={17} />异常数据与疑点</button>
      <button className={`nav-item ${activeView === "deliverables" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("deliverables")}><Archive size={17} />项目成果</button>
      <button className={`nav-item ${activeView === "evidence" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("evidence")}><Link2 size={17} />证据关联</button>
      <button className={`nav-item ${activeView === "tasks" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("tasks")}><ClipboardList size={17} />审计任务</button>
      <button className={`nav-item ${activeView === "insights" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("insights")}><Activity size={17} />项目驾驶舱</button>
      <button className={`nav-item ${activeView === "backup" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("backup")}><HardDriveDownload size={17} />备份与恢复</button>
      <button className={`nav-item ${activeView === "catalog" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("catalog")}><FileSearch size={17} />项目文件地图</button>

      <button className={`nav-item ${activeView === "files" ? "selected" : ""}`} disabled={!active?.path} onClick={() => setActiveView("files")}><MapIcon size={17} />文件地图</button>      <div className="sidebar-label project-label">最近项目</div>
      {projects.length === 0 ? <p className="empty-side">还没有项目</p> : projects.map((p) => <button key={p.id} className={`project-link ${p.id === activeId ? "active" : ""}`} onClick={() => { setActiveId(p.id); setActiveView("overview"); }}><span className="project-dot" />{p.name}</button>)}
      <div className="sidebar-bottom"><button className="nav-item" onClick={() => setShowAppearance(true)}><Settings2 size={17} />设置</button><button className="nav-item"><CircleHelp size={17} />帮助与反馈</button><div className="privacy-note"><ShieldCheck size={15} /><span>本地优先<br />项目资料默认仅保存在本机</span></div></div>
    </aside>
    <main className="main-area">
      <header className="topbar"><div className="breadcrumb">工作空间 <span>/</span> <b>{activeView === "sql" ? "SQL 脚本库" : activeView === "anomalies" ? "异常数据与疑点" : activeView === "deliverables" ? "项目成果" : activeView === "evidence" ? "证据关联" : activeView === "tasks" ? "审计任务" : activeView === "insights" ? "项目驾驶舱" : activeView === "backup" ? "备份与恢复" : activeView === "catalog" ? "项目文件地图" : activeView === "files" ? "文件地图" : active?.name || "总览"}</b></div><div className="top-actions"><label className="search-box"><Search size={16} /><input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="搜索项目与资料…" /><kbd><Command size={10} /> K</kbd></label><div className="theme-switch" aria-label="切换主题">{(["light", "dark", "graphite"] as Theme[]).map((t) => <button key={t} title={`${t} theme`} className={theme === t ? "theme-active" : ""} onClick={() => setTheme(t)}>{t === "light" ? <Sun size={15} /> : t === "dark" ? <Moon size={15} /> : <Monitor size={15} />}</button>)}</div><button className="avatar" title="个人信息" aria-label="个人信息设置" onClick={() => setShowProfile(true)}>{profile.name.trim().slice(0,1) || "审"}</button></div></header>
      <div className="content">
        <div className="welcome-row"><div><div className="eyebrow">AUDIT PROJECTS · 个人工作台</div><h1>{active ? active.name : "让审计工作，有序可循。"}</h1><p>{active ? "项目工作空间已选中。后续将在这里组织资料、检查记录与证据链。" : "集中管理项目资料、检查过程与审计证据，建立清晰、可追溯的工作脉络。"}</p></div><div className="welcome-actions"><button className="outline-button" onClick={openExistingProject}><FolderOpen size={16} />打开项目</button><button className="primary-button" onClick={() => { setCreateError(""); setShowCreate(true); }}><Plus size={17} />新建项目</button></div></div>
        {active ? (activeView === "sql" ? <SqlWorkspace projectPath={active.path || ""} focusId={focus && (focus.entityType === "sql_script" || focus.entityType === "sql_run") ? focus.id : undefined} /> : activeView === "anomalies" ? <AnomalyWorkspace projectPath={active.path || ""} focusId={focus?.entityType === "anomaly" ? focus.id : undefined} /> : activeView === "deliverables" ? <DeliverableWorkspace projectPath={active.path || ""} focusId={focus?.entityType === "deliverable" ? focus.id : undefined} /> : activeView === "evidence" ? <EvidenceWorkspace projectPath={active.path || ""} /> : activeView === "tasks" ? <AuditTaskWorkspace projectPath={active.path || ""} focusId={focus?.entityType === "audit_task" ? focus.id : undefined} /> : activeView === "insights" ? <ProjectInsightsWorkspace projectPath={active.path || ""} /> : activeView === "backup" ? <ProjectBackupWorkspace projectPath={active.path || ""} /> : activeView === "catalog" ? <ProjectFileCatalogWorkspace projectPath={active.path || ""} /> : activeView === "files" ? <Suspense fallback={<div className="insights-hint">正在加载文件地图视图…</div>}><FileMapWorkspace projectPath={active.path || ""} /></Suspense> : <><ProjectInsightsWorkspace projectPath={active.path || ""} onOpenResult={jumpToEntity} /><AuditTaskWorkspace projectPath={active.path || ""} focusId={focus?.entityType === "audit_task" ? focus.id : undefined} /><ProjectBackupWorkspace projectPath={active.path || ""} /><section className="active-project-panel"><div className="panel-icon"><FolderOpen size={22} /></div><div><strong>{active.name}</strong><p>项目空间已打开 · {active.updated}</p></div><div className="asset-actions"><button className="subtle-button" disabled={assetBusy} onClick={() => importEvidence("public")}><FilePlus size={14} />{assetBusy ? "处理中…" : "导入公共资料"}</button><button className="subtle-button" disabled={assetBusy} onClick={() => importEvidence("specialized")}><FilePlus size={14} />导入专门资料</button><button className="subtle-button" onClick={() => { setActiveId(null); setActiveView("overview"); }}>返回总览</button></div></section><section className="asset-section"><div className="section-heading"><h2>项目资料</h2><span>{assets.length} 个结果 · {query.trim().length >= 3 ? "全文检索" : "全部资料"} · 自动保存 SHA-256 和版本快照</span></div>{assets.length === 0 ? <div className="asset-empty">{query.trim().length >= 3 ? "没有找到匹配资料。" : "尚未导入资料。可将公共资料和专门调阅资料分别归档。"}</div> : <div className="asset-list">{assets.map((asset) => <React.Fragment key={asset.id}><div className="asset-row" data-asset-id={asset.id} key={asset.id}><div className="asset-file-icon"><Archive size={16} /></div><div className="asset-file-main"><strong>{asset.name}</strong><small>{asset.relative_path}</small></div><div className="asset-file-meta"><b>V{asset.version_number}</b><small>{(asset.size_bytes / 1024).toFixed(1)} KB</small>{asset.relative_path.toLowerCase().endsWith(".pdf") && <button className="text-button" onClick={() => setPreviewAsset(asset)}>预览 PDF</button>}<button className="text-button" onClick={() => viewAssetLogs(asset)}>关联日志</button><button className="text-button" disabled={assetBusy} onClick={() => updateEvidence(asset)}>更新资料</button><button className="text-button" onClick={() => toggleAssetVersions(asset.id)}>{expandedAssetId === asset.id ? "收起历史" : "版本历史"}</button></div></div>{expandedAssetId === asset.id && <div style={{ margin: "0 0 var(--sp-12) var(--sp-44)", padding: "var(--sp-12) var(--sp-14)", border: "1px solid var(--border, #e5e7eb)", borderRadius: 10, background: "var(--surface, #fff)" }}>{versionsBusy ? <small>正在读取版本记录…</small> : assetVersions.length === 0 ? <small>暂无版本记录</small> : assetVersions.map((version) => <div key={version.id} data-fg="12" style={{ display: "flex", justifyContent: "space-between", gap: "var(--sp-12)", padding: "var(--sp-7) 0", borderBottom: "1px solid var(--border, #eee)" }}><span><b>V{version.version_number}</b> · {version.change_note || "无变更说明"}<small style={{ display: "block", opacity: .7, overflowWrap: "anywhere" }}>{version.sha256}</small></span><span data-fg="8" style={{ display: "flex", alignItems: "center", gap: "var(--sp-8)" }}><small>{(version.size_bytes / 1024).toFixed(1)} KB</small><button className="text-button" disabled={assetBusy || version.version_number === asset.version_number} onClick={() => restoreEvidenceVersion(asset, version)}>恢复此版本</button></span></div>)}</div>}</React.Fragment>)}</div>}</section><section className="asset-section"><div className="section-heading"><h2>每日检查日志</h2><button className="text-button" onClick={() => openLogEditor()}>+ 新建日志</button></div>{dailyLogs.length === 0 ? <div className="asset-empty">尚无检查日志。可记录每日检查事项、过程和结论。</div> : <div className="asset-list">{dailyLogs.map((log) => <div className="asset-row" data-log-id={log.id} key={log.id}><div className="asset-file-icon"><BookOpen size={16} /></div><div className="asset-file-main"><strong>{log.title}</strong><small>{log.log_date} · {log.content.slice(0, 100)}</small><small className="wiki-backlink-summary">{backlinkCounts.get(log.id) || 0} 次反向引用</small></div><button className="text-button" onClick={() => linkEvidenceToLog(log)}>关联资料</button><button className="text-button" onClick={() => viewLogEvidence(log)}>查看资料</button><button className="text-button" onClick={() => openLogEditor(log)}>编辑</button></div>)}</div>}</section></>) : <>
          <div className="section-heading"><h2>项目概况</h2><span>当前设备 · 本地工作空间</span></div>
          <div className="stat-grid"><article className="stat-card"><div className="stat-icon blue"><FolderKanban size={18} /></div><span>项目总数</span><strong>{projects.length}</strong><small>已创建的审计项目</small></article><article className="stat-card"><div className="stat-icon violet"><Archive size={18} /></div><span>资料文件</span><strong>—</strong><small>等待接入资料管理</small></article><article className="stat-card"><div className="stat-icon amber"><FileSearch size={18} /></div><span>待跟进疑点</span><strong>—</strong><small>等待接入异常数据管理</small></article><article className="stat-card"><div className="stat-icon green"><BookOpen size={18} /></div><span>检查日志</span><strong>—</strong><small>等待接入每日检查记录</small></article></div>
          <div className="section-heading recent-heading"><h2>最近项目</h2><button className="text-button" onClick={() => setShowCreate(true)}>创建第一个项目 <ArrowDownToLine size={14} /></button></div>
          {projects.length === 0 ? <div className="empty-state"><div className="empty-illustration"><FolderKanban size={29} /><span><Plus size={13} /></span></div><h3>从一个审计项目开始</h3><p>创建项目后，即可逐步建立调阅资料、SQL 脚本、检查日志和证据链。</p><button className="outline-button" onClick={() => setShowCreate(true)}><Plus size={16} />新建项目</button></div> : <div className="project-list">{projects.filter(p => p.name.toLowerCase().includes(query.toLowerCase())).map(p => <button key={p.id} className="project-row" onClick={() => setActiveId(p.id)}><div className="project-row-icon"><FolderKanban size={19} /></div><span><b>{p.name}</b><small>本地项目 · 创建于 {p.updated}</small></span><ChevronDown size={16} /></button>)}</div>}
        </>}
        <div className="coming-soon"><div><Braces size={17} /><b>正在搭建审计工作流</b></div><span>资料管理 · SQL 库 · 每日检查 · 异常数据 · 文件地图 · 项目成果</span></div>
      </div>
      <footer className="statusbar"><span><i />本地工作空间</span><span>Audit Project Manager <b>0.1.0</b></span></footer>
    </main>
    {logEditorOpen && <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) setLogEditorOpen(false); }}><form className="modal" onSubmit={saveLog}><div className="modal-top"><div className="modal-icon"><BookOpen size={20} /></div><button type="button" className="icon-button" onClick={() => setLogEditorOpen(false)}><X size={18} /></button></div><h2>{editingLogId ? "编辑检查日志" : "新建检查日志"}</h2><label className="field-label" htmlFor="log-date">检查日期</label><input id="log-date" type="date" value={logDate} onChange={(e) => setLogDate(e.target.value)} required /><label className="field-label path-label" htmlFor="log-title">日志标题</label><input id="log-title" value={logTitle} onChange={(e) => setLogTitle(e.target.value)} placeholder="例如：核查跨境业务数据" maxLength={120} required /><div className="field-label path-label" style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}><span>检查过程与结论（Markdown）</span><span style={{ display: "flex", gap: 6 }}><button type="button" className={logPreview ? "subtle-button" : "primary-button"} onClick={() => setLogPreview(false)}>编辑</button><button type="button" className={logPreview ? "primary-button" : "subtle-button"} onClick={() => setLogPreview(true)}>预览</button></span></div>{logPreview ? <div style={{ minHeight: 190, maxHeight: 360, overflowY: "auto", border: "1px solid var(--line)", borderRadius: 7, background: "var(--surface-2)", color: "var(--text)", padding: 14, fontSize: 12 }}><MarkdownPreview content={logContent} onWikiLink={resolveWikiLink} /></div> : <textarea id="log-content" value={logContent} onChange={(e) => setLogContent(e.target.value)} placeholder={"# 检查事项\n\n记录检查过程、发现和结论…\n\n- 已完成事项\n- 后续安排\n\n关联文档可写作 [[审计方案]]"} rows={9} style={{ width: "100%", resize: "vertical", border: "1px solid var(--line)", borderRadius: 7, background: "var(--surface-2)", color: "var(--text)", padding: 11, font: "inherit", fontSize: 11 }} />}<small style={{ display: "block", color: "var(--muted)", marginTop: 6 }}>支持标题、列表、引用、代码块、粗体、行内代码和 [[文档名]] 关联标记；点击链接可定位同名日志或打开同名项目资料，日志列表显示反向引用次数。</small><div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setLogEditorOpen(false)}>取消</button><button type="submit" className="primary-button" disabled={!logDate || !logTitle.trim() || logBusy}>{logBusy ? "保存中…" : "保存日志"}</button></div></form></div>}
    {deepLinkInfo && <div className="insights-export-message" role="status">{deepLinkInfo}</div>}
    {previewAsset && active?.path && (previewLabel(previewAsset.relative_path) === "预览 PDF" ? <Suspense fallback={<div className="modal-backdrop"><div className="modal">正在加载 PDF 预览组件…</div></div>}><PdfPreviewModal projectPath={active.path} relativePath={previewAsset.relative_path} title={previewAsset.name} onClose={() => setPreviewAsset(null)} /></Suspense> : <Suspense fallback={<div className="modal-backdrop"><div className="modal">正在加载 Office 预览组件…</div></div>}><OfficePreviewModal projectPath={active.path} relativePath={previewAsset.relative_path} title={previewAsset.name} onClose={() => setPreviewAsset(null)} /></Suspense>)}
    {showCreate && <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) setShowCreate(false); }}><form className="modal" onSubmit={createProject}><div className="modal-top"><div className="modal-icon"><FolderKanban size={20} /></div><button type="button" className="icon-button" onClick={() => setShowCreate(false)}><X size={18} /></button></div><h2>新建审计项目</h2><p>为本次审计建立独立的工作空间。</p><label className="field-label" htmlFor="project-name">项目名称</label><input id="project-name" autoFocus value={projectName} onChange={(e) => setProjectName(e.target.value)} placeholder="例如：2026 年度专项审计" maxLength={80} />
          <label className="field-label path-label" htmlFor="project-path">项目存放位置</label>
          <div className="path-picker"><input id="project-path" value={projectPath} onChange={(e) => setProjectPath(e.target.value)} placeholder="请选择一个空文件夹" /><button type="button" className="subtle-button" onClick={chooseProjectPath}>选择文件夹</button></div>
          {createError && <p className="form-error" role="alert">{createError}</p>}
          <div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setShowCreate(false)}>取消</button><button type="submit" className="primary-button" disabled={!projectName.trim() || !projectPath.trim() || creating}><Plus size={16} />{creating ? "正在创建…" : "创建项目"}</button></div></form></div>}
    {showProfile && <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) setShowProfile(false); }}>
      <form className="modal profile-modal" role="dialog" aria-modal="true" aria-label="个人信息" onSubmit={(e) => { e.preventDefault(); const next = { name: profile.name.trim(), employeeId: profile.employeeId.trim() }; setProfile(next); localStorage.setItem("apm-auditor-profile", JSON.stringify(next)); setShowProfile(false); }}>
        <div className="modal-top"><div className="modal-icon"><UserRound size={20} /></div><button type="button" className="icon-button" onClick={() => setShowProfile(false)} aria-label="关闭"><X size={18} /></button></div>
        <h2>个人信息</h2><p>信息仅保存在本机，用于后续成果文档的审计员信息代入。</p>
        <label className="field-label" htmlFor="auditor-name">姓名</label><input id="auditor-name" value={profile.name} onChange={(e) => setProfile({ ...profile, name: e.target.value })} maxLength={60} placeholder="请输入审计员姓名" />
        <label className="field-label" htmlFor="auditor-employee-id">员工号</label><input id="auditor-employee-id" value={profile.employeeId} onChange={(e) => setProfile({ ...profile, employeeId: e.target.value })} maxLength={32} placeholder="请输入员工号" />
        <div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setShowProfile(false)}>取消</button><button type="submit" className="primary-button">保存信息</button></div>
      </form>
    </div>}
    {showAppearance && <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) setShowAppearance(false); }}>
      <div className="modal appearance-modal" role="dialog" aria-modal="true" aria-label="界面与字号设置">
        <div className="modal-top"><div className="modal-icon"><Settings2 size={20} /></div><button type="button" className="icon-button" onClick={() => setShowAppearance(false)} aria-label="关闭"><X size={18} /></button></div>
        <h2>界面与字号</h2>
        <p>字体大小和间距可分别调节；界面大小会整体缩放（文字、间距和控件一起放大）。</p>
        <div className="setting-row"><div className="setting-head"><strong>字体大小</strong><small>{Math.round(appearance.fontScale * 100)}%</small></div><div className="segmented" role="group" aria-label="字体大小">{FONT_SCALE_OPTIONS.map((opt) => <button key={opt.value} type="button" className={appearance.fontScale === opt.value ? "segmented-active" : ""} onClick={() => setAppearance({ ...appearance, fontScale: opt.value })}>{opt.label}</button>)}</div></div>
        <div className="setting-row"><div className="setting-head"><strong>界面大小</strong><small>{Math.round(appearance.uiScale * 100)}%</small></div><div className="segmented" role="group" aria-label="界面大小">{UI_SCALE_OPTIONS.map((opt) => <button key={opt.value} type="button" className={appearance.uiScale === opt.value ? "segmented-active" : ""} onClick={() => setAppearance({ ...appearance, uiScale: opt.value })}>{opt.label}</button>)}</div></div>
        <div className="setting-row"><div className="setting-head"><strong>间距</strong><small>{Math.round(appearance.spaceScale * 100)}%</small></div><div className="segmented" role="group" aria-label="间距">{SPACE_SCALE_OPTIONS.map((opt) => <button key={opt.value} type="button" className={appearance.spaceScale === opt.value ? "segmented-active" : ""} onClick={() => setAppearance({ ...appearance, spaceScale: opt.value })}>{opt.label}</button>)}</div></div>
        <div className="setting-row"><div className="setting-head"><strong>自定义字体</strong><small>{customFontName || "使用系统默认字体"}</small></div><div className="font-actions"><label className="subtle-button font-upload-label" htmlFor="custom-font-file">导入字体</label><input id="custom-font-file" className="font-file-input" type="file" accept=".ttf,.otf,.woff,.woff2,font/ttf,font/otf,font/woff,font/woff2" onChange={async (event) => { const file = event.target.files?.[0]; event.target.value = ""; if (!file) return; if (!/\.(ttf|otf|woff2?)$/i.test(file.name) || file.size > 12 * 1024 * 1024) { window.alert("请选择 TTF、OTF、WOFF 或 WOFF2 字体文件，且文件不超过 12 MB。"); return; } try { const url = URL.createObjectURL(file); const face = new FontFace("APMCustom", `url("${url}")`); await face.load(); URL.revokeObjectURL(url); await saveCustomFont(file); document.fonts.add(face); document.documentElement.style.setProperty("--app-font-family", '"APMCustom", system-ui, sans-serif'); setCustomFontName(file.name); } catch (error) { window.alert(`导入字体失败：${String(error)}`); } }} />{customFontName && <button type="button" className="subtle-button" onClick={async () => { try { await clearCustomFont(); document.documentElement.style.removeProperty("--app-font-family"); setCustomFontName(""); } catch (error) { window.alert(`移除字体失败：${String(error)}`); } }}>恢复默认</button>}</div></div>
        <div className="appearance-preview"><b>审计项目管理器</b><span>正文示例：项目资料、检查日志与证据链</span></div>
        <div className="modal-actions"><button type="button" className="subtle-button" title="字体较大、间距紧凑（适合小字体的 UOS 20 环境）" onClick={() => setAppearance(RECOMMENDED_APPEARANCE)}>推荐设置</button><button type="button" className="subtle-button" onClick={() => setAppearance(DEFAULT_APPEARANCE)}>恢复默认</button><button type="button" className="primary-button" onClick={() => setShowAppearance(false)}>完成</button></div>
      </div>
    </div>}
  </div>;
}
