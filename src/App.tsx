import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Archive, ArrowDownToLine, BookOpen, Braces, ChevronDown, CircleHelp, Command, FileSearch, FolderKanban, FolderOpen, LayoutDashboard, Plus, Search, Settings2, ShieldCheck, Sun, Moon, Monitor, X, UserRound, SlidersHorizontal } from "lucide-react";
import { getStorage, loadActiveProjectId, loadProjects, loadTheme, removeStoredValue, setStoredValue } from "./lib/persistence.js";
import { loadCustomFont, saveCustomFont } from "./lib/fontStorage.js";
import { downloadFactConfirmation } from "./lib/factConfirmation.js";
import { getProjectProgress, getProjectStage, PROJECT_TASKS } from "./lib/projectCockpit.js";
import { mergeRegistryProjects, resolveActiveProjectId } from "./lib/projectRegistry.js";
import OfficePreviewModal from "./OfficePreviewModal";

type Theme = "light" | "dark" | "graphite";
type Project = { id: string; name: string; updated: string; folderPath?: string; auditPeriod?: string; dialect?: string; tags?: string[]; nextFactNumber?: number; checklist?: Record<string, boolean> };
type Profile = { name: string; employeeNo: string; nextFactNumber?: number };
type ProjectRecord = { id: string; name: string; folderPath: string; auditPeriod?: string | null; dialect: string; tags: string[]; createdAt: string; updatedAt: string; checklist?: Record<string, boolean> };
type AssetImportResult = { status: "imported" | "duplicate"; assetId: string | null; originalName: string; relativePath: string | null; sizeBytes: number; sha256: string; mediaType: string; category: string; duplicateAssetId: string | null };
type AssetRecord = { id: string; originalName: string; relativePath: string; mediaType: string | null; sizeBytes: number; sha256: string; category: string; importedAt: string; versionCount: number; duplicateReferenceCount: number };
type AssetMetadataRecord = { category: string; tags: string[]; source: string; sourceDate: string; responsible: string; note: string };
type AssetVersionRecord = { id: string; versionNo: number; relativePath: string; sizeBytes: number; sha256: string; note: string; createdAt: string };
type AssetVersionComparison = { assetId: string; fromVersionNo: number; toVersionNo: number; sameContent: boolean; fromSha256: string; toSha256: string; fromSizeBytes: number; toSizeBytes: number; addedLines: number; removedLines: number; textComparable: boolean; diffPreview: string[]; previewTruncated: boolean };
type AssetDuplicateReference = { id: string; assetId: string; sourceName: string; sourcePath: string; sha256: string; createdAt: string };
type AssetBatchResult = { total: number; imported: number; duplicates: number; referenced: number; failed: number; items: { sourcePath: string; error: string | null }[] };
type SqlScriptRecord = { id: string; title: string; dialect: string; category: string; currentVersionId: string | null; updatedAt: string; currentVersionNo: number };
type SqlScriptVersionRecord = { id: string; scriptId: string; versionNo: number; content: string; contentSha256: string; changeNote: string; createdAt: string };
type SqlRunRecord = { id: string; scriptId: string; scriptVersionId: string; runAt: string; executor: string; environment: string; outcome: string; summary: string; note: string };
type SqlValidationResult = { valid: boolean; checkedBytes: number; issues: string[] };
type SqlVersionDiff = { scriptId: string; fromVersionId: string; toVersionId: string; identical: boolean; addedLines: number; removedLines: number; preview: string[]; previewTruncated: boolean };
type AuditLogRecord = { id: string; logDate: string; title: string; category: string; tags: string[]; bodyMarkdown: string; createdAt: string; updatedAt: string };
type AuditLogTemplateRecord = { id: string; name: string; versionNo: number; templateContent: string; updatedAt: string };
type LogLinkRecord = { sourceType: string; sourceId: string; targetType: string; targetId: string; relationType: string; createdAt: string };
type AnomalyRecord = { id: string; issueNumber: string; title: string; category: string; status: string; description: string; occurrenceDate: string; assignedTo: string; resolution: string; reviewNote: string; createdAt: string; updatedAt: string; closedAt: string | null };
type AnomalyHistoryRecord = { id: string; anomalyId: string; fromStatus: string; toStatus: string; actor: string; note: string; changedAt: string };
type AnomalyEvidenceRecord = { id: string; anomalyId: string; targetType: string; targetId: string; relationType: string; createdAt: string; sourceVersion: string; sourceSha256: string; sourceSnapshotJson: string };
type AnomalyDashboard = { total: number; evidenceCount: number; statusCounts: { status: string; count: number }[] };
type SearchHit = { id: string; entityType: string; title: string; snippet: string; relativePath: string; updatedAt: string };
type DeliverableTemplate = { id: string; name: string; outputFormat: string; versionNo: number; templateContent: string; createdAt: string; updatedAt: string };
type DeliverableDraft = { id: string; templateId: string; templateVersion: number; title: string; status: string; bodyMarkdown: string; createdAt: string; updatedAt: string; reviewedAt: string | null; confirmedAt: string | null };
type DeliverableSource = { id: string; draftId: string; sourceType: string; sourceId: string; sourceVersion: string; sourceSha256: string; fieldPath: string; snapshotJson: string; createdAt: string };
type BackupResult = { backupId: string; backupPath: string; manifestSha256: string; fileCount: number; totalBytes: number };
type RestoreReport = { projectId: string; destinationPath: string; restoredFiles: number; totalBytes: number; sourceSchemaVersion: number; resultingSchemaVersion: number };


const SQL_DIALECTS = ["标准 SQL", "MySQL", "PostgreSQL", "Microsoft SQL Server (T-SQL)", "Oracle SQL / PL/SQL", "SQLite", "达梦 DM SQL", "人大金仓 KingbaseES", "GaussDB SQL", "Hive SQL", "Spark SQL", "ClickHouse SQL", "Snowflake SQL", "BigQuery SQL"];

export default function App() {
  const [theme, setTheme] = useState<Theme>(() => loadTheme(getStorage()));
  const [projects, setProjects] = useState<Project[]>(() => loadProjects(getStorage()));
  const [activeId, setActiveId] = useState<string | null>(() => loadActiveProjectId(getStorage(), projects));
  const [registryLoaded, setRegistryLoaded] = useState(false);
  const [registeredProjectIds, setRegisteredProjectIds] = useState<string[]>([]);
  const [showCreate, setShowCreate] = useState(false);
  const [projectName, setProjectName] = useState("");
  const [folderPath, setFolderPath] = useState("");
  const [notice, setNotice] = useState("");
  const [assetCategory, setAssetCategory] = useState("未分类");
  const [duplicatePolicy, setDuplicatePolicy] = useState<"skip" | "reference">("skip");
  const [importingAssets, setImportingAssets] = useState(false);
  const [assetImportSummary, setAssetImportSummary] = useState("");
  const [assets, setAssets] = useState<AssetRecord[]>([]);
  const [previewAsset, setPreviewAsset] = useState<AssetRecord | null>(null);
  const [selectedAssetIds, setSelectedAssetIds] = useState<string[]>([]);
  const [bulkAssetCategory, setBulkAssetCategory] = useState("未分类");
  const [bulkAssetTags, setBulkAssetTags] = useState("");
  const [bulkAssetBusy, setBulkAssetBusy] = useState(false);
  const [assetVersionComparison, setAssetVersionComparison] = useState<AssetVersionComparison | null>(null);
  const [loadingAssets, setLoadingAssets] = useState(false);
  const [selectedAssetId, setSelectedAssetId] = useState("");
  const [assetVersions, setAssetVersions] = useState<AssetVersionRecord[]>([]);
  const [assetReferences, setAssetReferences] = useState<AssetDuplicateReference[]>([]);
  const [loadingAssetVersions, setLoadingAssetVersions] = useState(false);
  const [addingAssetVersion, setAddingAssetVersion] = useState(false);
  const [assetVersionNote, setAssetVersionNote] = useState("");
  const [assetMetadataId, setAssetMetadataId] = useState("");
  const [assetMetadataDraft, setAssetMetadataDraft] = useState<AssetMetadataRecord>({ category: "未分类", tags: [], source: "", sourceDate: "", responsible: "", note: "" });
  const [savingAssetMetadata, setSavingAssetMetadata] = useState(false);
  const [sqlScripts, setSqlScripts] = useState<SqlScriptRecord[]>([]);
  const [selectedSqlScriptId, setSelectedSqlScriptId] = useState("");
  const [sqlVersions, setSqlVersions] = useState<SqlScriptVersionRecord[]>([]);
  const [selectedSqlVersionId, setSelectedSqlVersionId] = useState("");
  const [sqlRuns, setSqlRuns] = useState<SqlRunRecord[]>([]);
  const [sqlTitle, setSqlTitle] = useState("");
  const [sqlCategory, setSqlCategory] = useState("未分类");
  const [sqlContent, setSqlContent] = useState("");
  const [sqlChangeNote, setSqlChangeNote] = useState("");
  const [sqlRunAt, setSqlRunAt] = useState(() => new Date().toISOString().slice(0, 16));
  const [sqlExecutor, setSqlExecutor] = useState("");
  const [sqlEnvironment, setSqlEnvironment] = useState("");
  const [sqlOutcome, setSqlOutcome] = useState("manual-success");
  const [sqlRunSummary, setSqlRunSummary] = useState("");
  const [sqlRunNote, setSqlRunNote] = useState("");
  const [sqlBusy, setSqlBusy] = useState(false);
  const [sqlValidation, setSqlValidation] = useState<SqlValidationResult | null>(null);
  const [sqlVersionDiff, setSqlVersionDiff] = useState<SqlVersionDiff | null>(null);
  const [auditLogs, setAuditLogs] = useState<AuditLogRecord[]>([]);
  const [logTemplates, setLogTemplates] = useState<AuditLogTemplateRecord[]>([]);
  const [selectedLogTemplateId, setSelectedLogTemplateId] = useState("");
  const [logTemplateName, setLogTemplateName] = useState("");
  const [selectedLogId, setSelectedLogId] = useState("");
  const [logDate, setLogDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [logTitle, setLogTitle] = useState("");
  const [logCategory, setLogCategory] = useState("日常检查");
  const [logTagsText, setLogTagsText] = useState("");
  const [logBody, setLogBody] = useState("");
  const [logSearch, setLogSearch] = useState("");
  const [logLinks, setLogLinks] = useState<LogLinkRecord[]>([]);
  const [logBacklinks, setLogBacklinks] = useState<LogLinkRecord[]>([]);
  const [anomalies, setAnomalies] = useState<AnomalyRecord[]>([]);
  const [selectedAnomalyId, setSelectedAnomalyId] = useState("");
  const [anomalyNumber, setAnomalyNumber] = useState("");
  const [anomalyTitle, setAnomalyTitle] = useState("");
  const [anomalyCategory, setAnomalyCategory] = useState("资金");
  const [anomalyDescription, setAnomalyDescription] = useState("");
  const [anomalyDate, setAnomalyDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [anomalyAssignee, setAnomalyAssignee] = useState("");
  const [anomalyResolution, setAnomalyResolution] = useState("");
  const [anomalyReviewNote, setAnomalyReviewNote] = useState("");
  const [anomalySearch, setAnomalySearch] = useState("");
  const [anomalyStatusFilter, setAnomalyStatusFilter] = useState("");
  const [anomalyNextStatus, setAnomalyNextStatus] = useState("核实中");
  const [anomalyTransitionNote, setAnomalyTransitionNote] = useState("");
  const [anomalyEvidenceType, setAnomalyEvidenceType] = useState("asset");
  const [anomalyEvidenceId, setAnomalyEvidenceId] = useState("");
  const [anomalyEvidenceRelation, setAnomalyEvidenceRelation] = useState("supports");
  const [anomalyHistory, setAnomalyHistory] = useState<AnomalyHistoryRecord[]>([]);
  const [anomalyEvidence, setAnomalyEvidence] = useState<AnomalyEvidenceRecord[]>([]);
  const [anomalyBusy, setAnomalyBusy] = useState(false);
  const [anomalyDashboard, setAnomalyDashboard] = useState<AnomalyDashboard>({ total: 0, evidenceCount: 0, statusCounts: [] });
  const [logBusy, setLogBusy] = useState(false);
  const [validatingSql, setValidatingSql] = useState(false);
  const [query, setQuery] = useState("");
  const [fullTextQuery, setFullTextQuery] = useState("");
  const [fullTextResults, setFullTextResults] = useState<SearchHit[]>([]);
  const [fullTextBusy, setFullTextBusy] = useState(false);
  const [deliverableTemplates, setDeliverableTemplates] = useState<DeliverableTemplate[]>([]);
  const [deliverableDrafts, setDeliverableDrafts] = useState<DeliverableDraft[]>([]);
  const [selectedDeliverableId, setSelectedDeliverableId] = useState("");
  const [deliverableTemplateId, setDeliverableTemplateId] = useState("");
  const [deliverableTitle, setDeliverableTitle] = useState("");
  const [deliverableBody, setDeliverableBody] = useState("");
  const [deliverableSourceType, setDeliverableSourceType] = useState("asset");
  const [deliverableSourceId, setDeliverableSourceId] = useState("");
  const [deliverableFieldPath, setDeliverableFieldPath] = useState("record");
  const [deliverableActor, setDeliverableActor] = useState("");
  const [deliverableNote, setDeliverableNote] = useState("");
  const [deliverableBusy, setDeliverableBusy] = useState(false);
  const [deliverableSources, setDeliverableSources] = useState<DeliverableSource[]>([]);
  const [backupDestination, setBackupDestination] = useState("");
  const [backupVerifyPath, setBackupVerifyPath] = useState("");
  const [restoreDestination, setRestoreDestination] = useState("");
  const [backupBusy, setBackupBusy] = useState(false);
  const [backupResult, setBackupResult] = useState<BackupResult | null>(null);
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
  const cockpitProgress = active ? getProjectProgress(active.checklist) : { total: PROJECT_TASKS.length, completed: 0, percent: 0 };
  const openTasks = projects.reduce((sum, project) => sum + getProjectProgress(project.checklist).total - getProjectProgress(project.checklist).completed, 0);
  const linkedFolders = projects.filter(project => Boolean(project.folderPath)).length;
  const scheduledProjects = projects.filter(project => Boolean(project.auditPeriod?.trim())).length;

  useEffect(() => { document.documentElement.dataset.theme = theme; setStoredValue(getStorage(), "apm-theme", theme); }, [theme]);
  useEffect(() => { setStoredValue(getStorage(), "apm-projects", JSON.stringify(projects)); }, [projects]);
  useEffect(() => { if (activeId) setStoredValue(getStorage(), "apm-active-project", activeId); else removeStoredValue(getStorage(), "apm-active-project"); }, [activeId]);
  useEffect(() => { setPreviewAsset(null); }, [activeId]);
  useEffect(() => {
    let cancelled = false;
    Promise.all([
      invoke<ProjectRecord[]>("list_projects"),
      invoke<string | null>("get_active_project"),
    ])
      .then(([records, persistedActiveId]) => {
        if (cancelled) return;
        const merged = mergeRegistryProjects(records, projects);
        const cachedById = new Map(projects.map(project => [project.id, project]));
        records.forEach(record => {
          const cached = cachedById.get(record.id);
          if (
            cached?.checklist
            && Object.keys(cached.checklist).length > 0
            && (!record.checklist || Object.keys(record.checklist).length === 0)
          ) {
            void invoke("save_project_checklist", {
              projectId: record.id,
              checklist: cached.checklist,
            }).catch(error => {
              if (!cancelled) setNotice("迁移旧版项目进度失败：" + String(error));
            });
          }
        });
        setProjects(merged);
        setRegisteredProjectIds(records.map(record => record.id));
        setActiveId(resolveActiveProjectId(persistedActiveId, activeId, records, merged));
        setRegistryLoaded(true);
      })
      .catch(error => {
        if (!cancelled) setNotice("读取本机项目注册表失败：" + String(error));
      });
    return () => { cancelled = true; };
  }, []);

  useEffect(() => {
    if (!registryLoaded) return;
    if (activeId && !registeredProjectIds.includes(activeId)) return;
    invoke("set_active_project", { projectId: activeId })
      .catch(error => setNotice("保存当前项目选择失败：" + String(error)));
  }, [activeId, registryLoaded, registeredProjectIds]);

  useEffect(() => {
    let cancelled = false;
    if (!active?.folderPath) {
      setSqlScripts([]);
      setSelectedSqlScriptId("");
      setSqlVersions([]);
      setSqlRuns([]);
      return;
    }
    invoke<SqlScriptRecord[]>("list_sql_scripts", { projectPath: active.folderPath })
      .then(records => {
        if (cancelled) return;
        setSqlScripts(records);
        setSelectedSqlScriptId(current => records.some(item => item.id === current) ? current : records[0]?.id || "");
      })
      .catch(error => { if (!cancelled) setNotice("读取 SQL 脚本库失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [active?.folderPath]);

  useEffect(() => {
    let cancelled = false;
    if (!active?.folderPath || !selectedSqlScriptId) {
      setSqlVersions([]);
      setSqlRuns([]);
      return;
    }
    Promise.all([
      invoke<SqlScriptVersionRecord[]>("list_sql_script_versions", { projectPath: active.folderPath, scriptId: selectedSqlScriptId }),
      invoke<SqlRunRecord[]>("list_manual_sql_runs", { projectPath: active.folderPath, scriptId: selectedSqlScriptId }),
    ]).then(([versions, runs]) => {
      if (cancelled) return;
      setSqlVersions(versions);
      setSqlRuns(runs);
      if (versions[0]) {
        setSelectedSqlVersionId(versions[0].id);
        setSqlContent(versions[0].content);
      }
    }).catch(error => { if (!cancelled) setNotice("读取 SQL 版本或运行记录失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [active?.folderPath, selectedSqlScriptId]);

  useEffect(() => {
    let cancelled = false;
    if (!active?.folderPath) { setLogTemplates([]); return; }
    invoke<AuditLogTemplateRecord[]>("list_audit_log_templates", { projectPath: active.folderPath })
      .then(templates => { if (!cancelled) { setLogTemplates(templates); if (!selectedLogTemplateId && templates[0]) setSelectedLogTemplateId(templates[0].id); } })
      .catch(error => { if (!cancelled) setNotice("读取日志模板失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [active?.folderPath]);

  useEffect(() => {
    let cancelled = false;
    if (!active?.folderPath) { setDeliverableTemplates([]); setDeliverableDrafts([]); return; }
    Promise.all([
      invoke<DeliverableTemplate[]>("list_deliverable_templates", { projectPath: active.folderPath }),
      invoke<DeliverableDraft[]>("list_deliverable_drafts", { projectPath: active.folderPath }),
    ]).then(([templates,drafts]) => {
      if (cancelled) return;
      setDeliverableTemplates(templates); setDeliverableDrafts(drafts);
      if (!deliverableTemplateId && templates[0]) setDeliverableTemplateId(templates[0].id);
    }).catch(error => { if (!cancelled) setNotice("读取成果模板失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [active?.folderPath]);
  useEffect(() => {
    let cancelled = false;
    if (!active?.folderPath) { setAnomalies([]); setSelectedAnomalyId(""); return; }
    invoke<AnomalyDashboard>("get_anomaly_dashboard", { projectPath: active.folderPath }).then(value => { if (!cancelled) setAnomalyDashboard(value); }).catch(error => { if (!cancelled) setNotice("读取异常事项统计失败：" + String(error)); });
    invoke<AnomalyRecord[]>("list_anomalies", { projectPath: active.folderPath, query: anomalySearch, category: "", status: anomalyStatusFilter })
      .then(records => {
        if (cancelled) return;
        setAnomalies(records);
        if (selectedAnomalyId && !records.some(record => record.id === selectedAnomalyId)) setSelectedAnomalyId("");
      })
      .catch(error => { if (!cancelled) setNotice("读取异常事项失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [active?.folderPath, anomalySearch, anomalyStatusFilter]);

  useEffect(() => {
    let cancelled = false;
    if (!active?.folderPath) { setAuditLogs([]); setSelectedLogId(""); return; }
    invoke<AuditLogRecord[]>("list_audit_logs", { projectPath: active.folderPath, query: logSearch, category: "" })
      .then(records => {
        if (cancelled) return;
        setAuditLogs(records);
        if (selectedLogId && !records.some(record => record.id === selectedLogId)) setSelectedLogId("");
      })
      .catch(error => { if (!cancelled) setNotice("读取检查日志失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [active?.folderPath, logSearch]);

  useEffect(() => { if (fontName) document.documentElement.style.setProperty("--user-font", '"' + fontName.replace(/[";]/g, "") + '"'); }, [fontName]);
  useEffect(() => { const scale = Math.min(150, Math.max(85, Number.isFinite(fontScale) ? fontScale : 100)); document.documentElement.style.zoom = String(scale / 100); setStoredValue(getStorage(), "apm-font-scale", String(scale)); }, [fontScale]);
  useEffect(() => { let cancelled = false; loadCustomFont().then(async (buffer) => { if (!buffer || cancelled) return; try { const face = await new FontFace("AuditCustomFont", buffer).load(); if (!cancelled) { document.fonts.add(face); setFontName("AuditCustomFont"); } } catch { setNotice("已保存的自定义字体无法载入，请重新导入字体文件。"); } }).catch(() => { if (!cancelled) setNotice("读取自定义字体失败，可在设置中重新导入。"); }); return () => { cancelled = true; }; }, []);
  useEffect(() => {
    let cancelled = false;
    invoke<Profile>("get_profile")
      .then(async saved => {
        let resolved = saved;
        if (!saved.name && !saved.employeeNo && (profile.name || profile.employeeNo)) {
          resolved = await invoke<Profile>("save_profile", { profile });
        }
        if (cancelled) return;
        setProfile(resolved);
        setProfileDraft(resolved);
        setStoredValue(getStorage(), "apm-profile", JSON.stringify(resolved));
      })
      .catch(error => {
        if (!cancelled) setNotice("读取审计员资料失败：" + String(error));
      });
    return () => { cancelled = true; };
  }, []);


  useEffect(() => {
    setSelectedAssetId("");
    setAssetVersions([]);
    setAssetReferences([]);
    if (!active?.folderPath) { setAssets([]); return; }
    let cancelled = false;
    setLoadingAssets(true);
    invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath })
      .then(items => { if (!cancelled) setAssets(items); })
      .catch(error => { if (!cancelled) setNotice("读取资料清单失败：" + String(error)); })
      .finally(() => { if (!cancelled) setLoadingAssets(false); });
    return () => { cancelled = true; };
  }, [active?.folderPath]);

  async function chooseFolder() {
    try { const selected = await open({ directory: true, multiple: false, title: "选择审计项目文件夹" }); if (typeof selected === "string") setFolderPath(selected); }
    catch (error) { setNotice("文件夹选择失败：" + String(error)); }
  }
  async function openProject() {
    try {
      const selected = await open({ directory: true, multiple: false, title: "打开审计项目文件夹" });
      if (typeof selected !== "string") return;
      const record = await invoke<ProjectRecord>("open_project", { path: selected });
      const project: Project = { id: record.id, name: record.name, updated: new Date(Number(record.updatedAt) * 1000).toLocaleDateString("zh-CN"), folderPath: record.folderPath, auditPeriod: record.auditPeriod || undefined, dialect: record.dialect, tags: record.tags, checklist: record.checklist };
      setProjects(items => [project, ...items.filter(item => item.id !== project.id)]);
      setRegisteredProjectIds(items => [project.id, ...items.filter(id => id !== project.id)]);
      setActiveId(project.id);
    } catch (error) { setNotice("打开项目失败：" + String(error)); }
  }
  function toggleAssetSelection(assetId: string, checked: boolean) {
    setSelectedAssetIds(current => checked ? (current.includes(assetId) ? current : [...current, assetId]) : current.filter(id => id !== assetId));
  }

  async function applyBulkAssetMetadata() {
    if (!active?.folderPath || selectedAssetIds.length === 0 || bulkAssetBusy) return;
    setBulkAssetBusy(true);
    try {
      const updated = await invoke<number>("bulk_update_asset_metadata", {
        projectPath: active.folderPath, assetIds: selectedAssetIds, category: bulkAssetCategory,
        tags: bulkAssetTags.split(/[，,]/).map(tag => tag.trim()).filter(Boolean),
      });
      setAssets(await invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath }));
      setSelectedAssetIds([]);
      setNotice("已批量更新 " + updated + " 份资料的分类和标签；其他元数据保持不变。");
    } catch (error) { setNotice("批量更新资料元数据失败：" + String(error)); }
    finally { setBulkAssetBusy(false); }
  }

  async function exportAssetCatalog() {
    if (!active?.folderPath) return;
    try {
      const manifest = await invoke<string>("export_asset_manifest", { projectPath: active.folderPath });
      const url = URL.createObjectURL(new Blob([manifest], { type: "application/json;charset=utf-8" }));
      const anchor = document.createElement("a"); anchor.href = url; anchor.download = "audit-assets-manifest.json";
      document.body.appendChild(anchor); anchor.click(); anchor.remove(); URL.revokeObjectURL(url);
      setNotice("资料清单、元数据、版本、重复引用及 SHA-256 manifest 已导出。");
    } catch (error) { setNotice("导出资料清单失败：" + String(error)); }
  }

  async function compareAssetVersion(version: AssetVersionRecord) {
    if (!active?.folderPath || !selectedAssetId || !assetVersions[0] || version.versionNo === assetVersions[0].versionNo) return;
    try {
      const comparison = await invoke<AssetVersionComparison>("compare_asset_versions", {
        projectPath: active.folderPath, assetId: selectedAssetId,
        fromVersionNo: version.versionNo, toVersionNo: assetVersions[0].versionNo,
      });
      setAssetVersionComparison(comparison);
    } catch (error) { setNotice("比较资料版本失败：" + String(error)); }
  }

  async function importAssets() {
    if (!active?.folderPath) {
      setNotice("当前项目尚未关联有效文件夹，无法导入资料。");
      return;
    }
    if (importingAssets) return;
    try {
      const selected = await open({
        multiple: true,
        directory: false,
        title: "选择需要导入的审计资料",
      });
      const paths = Array.isArray(selected) ? selected : selected ? [selected] : [];
      if (paths.length === 0) return;
      setImportingAssets(true);
      let imported = 0;
      let duplicates = 0;
      let referenced = 0;
      const failures: string[] = [];
      for (const sourcePath of paths) {
        try {
          const result = await invoke<AssetImportResult>("import_asset", {
            projectPath: active.folderPath,
            sourcePath,
            category: assetCategory,
          });
          if (result.status === "imported") imported += 1;
          else {
            duplicates += 1;
            if (duplicatePolicy === "reference" && result.duplicateAssetId) {
              await invoke("create_duplicate_reference", {
                projectPath: active.folderPath,
                assetId: result.duplicateAssetId,
                sourcePath,
                sha256: result.sha256,
              });
              referenced += 1;
            }
          }
        } catch (error) {
          failures.push(sourcePath.split(/[\\/]/).pop() + "：" + String(error));
        }
      }
      const summary = `导入完成：新增 ${imported} 份，重复 ${duplicates} 份，建立引用 ${referenced} 条，失败 ${failures.length} 份。`;
      setAssetImportSummary(failures.length ? summary + " " + failures.slice(0, 3).join("；") : summary);
      const catalog = await invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath });
      setAssets(catalog);
    } catch (error) {
      setNotice("选择或导入资料失败：" + String(error));
    } finally {
      setImportingAssets(false);
    }
  }

  async function validateSqlDraft() {
    if (validatingSql) return;
    setValidatingSql(true);
    try {
      const result = await invoke<SqlValidationResult>("validate_sql_text", { content: sqlContent });
      setSqlValidation(result);
    } catch (error) { setNotice("SQL 静态检查失败：" + String(error)); }
    finally { setValidatingSql(false); }
  }

  async function openAssetMetadata(asset: AssetRecord) {
    if (!active?.folderPath) return;
    try {
      const metadata = await invoke<AssetMetadataRecord>("get_asset_metadata", {
        projectPath: active.folderPath,
        assetId: asset.id,
      });
      setAssetMetadataId(asset.id);
      setAssetMetadataDraft(metadata);
    } catch (error) { setNotice("读取资料元数据失败：" + String(error)); }
  }

  async function saveAssetMetadata() {
    if (!active?.folderPath || !assetMetadataId || savingAssetMetadata) return;
    setSavingAssetMetadata(true);
    try {
      const saved = await invoke<AssetMetadataRecord>("update_asset_metadata", {
        projectPath: active.folderPath,
        assetId: assetMetadataId,
        metadata: assetMetadataDraft,
      });
      setAssetMetadataDraft(saved);
      setAssets(items => items.map(item => item.id === assetMetadataId ? { ...item, category: saved.category } : item));
      setNotice("资料分类、标签和来源信息已保存。");
    } catch (error) { setNotice("保存资料元数据失败：" + String(error)); }
    finally { setSavingAssetMetadata(false); }
  }

  async function selectAuditLog(record: AuditLogRecord) {
    if (!active?.folderPath) return;
    setSelectedLogId(record.id);
    setLogDate(record.logDate);
    setLogTitle(record.title);
    setLogCategory(record.category);
    setLogTagsText(record.tags.join(", "));
    setLogBody(record.bodyMarkdown);
    try {
      const [links, backlinks] = await Promise.all([
        invoke<LogLinkRecord[]>("list_log_links", { projectPath: active.folderPath, logId: record.id }),
        invoke<LogLinkRecord[]>("list_log_backlinks", { projectPath: active.folderPath, targetType: "log", targetId: record.id }),
      ]);
      setLogLinks(links);
      setLogBacklinks(backlinks);
    } catch (error) { setNotice("读取日志关联关系失败：" + String(error)); }
  }

  function resetAuditLogDraft() {
    setSelectedLogId("");
    setLogDate(new Date().toISOString().slice(0, 10));
    setLogTitle("");
    setLogCategory("日常检查");
    setLogTagsText("");
    setLogBody("");
    setLogLinks([]);
    setLogBacklinks([]);
  }

  async function applyLogTemplate() {
    if (!active?.folderPath || !selectedLogTemplateId) return;
    try {
      const content = await invoke<string>("render_audit_log_template", {
        projectPath: active.folderPath,
        templateId: selectedLogTemplateId,
        logDate,
      });
      setLogBody(content);
      setNotice("日志模板已插入正文，可继续编辑后保存。");
    } catch (error) { setNotice("应用日志模板失败：" + String(error)); }
  }

  async function saveCurrentLogAsTemplate() {
    if (!active?.folderPath || !logTemplateName.trim() || !logBody.trim()) return;
    try {
      const template = await invoke<AuditLogTemplateRecord>("save_audit_log_template", {
        projectPath: active.folderPath,
        input: { id: null, name: logTemplateName, templateContent: logBody },
      });
      const templates = await invoke<AuditLogTemplateRecord[]>("list_audit_log_templates", { projectPath: active.folderPath });
      setLogTemplates(templates);
      setSelectedLogTemplateId(template.id);
      setLogTemplateName("");
      setNotice("已将当前日志正文保存为自定义模板。");
    } catch (error) { setNotice("保存自定义日志模板失败：" + String(error)); }
  }

  async function saveAuditLog() {
    if (!active?.folderPath || logBusy) return;
    setLogBusy(true);
    try {
      const input = {
        logDate,
        title: logTitle,
        category: logCategory,
        tags: logTagsText.split(/[，,]/).map(tag => tag.trim()).filter(Boolean),
        bodyMarkdown: logBody,
      };
      const saved = selectedLogId
        ? await invoke<AuditLogRecord>("update_audit_log", { projectPath: active.folderPath, logId: selectedLogId, input })
        : await invoke<AuditLogRecord>("create_audit_log", { projectPath: active.folderPath, input });
      const records = await invoke<AuditLogRecord[]>("list_audit_logs", { projectPath: active.folderPath, query: logSearch, category: "" });
      setAuditLogs(records);
      await selectAuditLog(saved);
      setNotice("检查日志已保存，内部链接已校验并更新反向引用。");
    } catch (error) { setNotice("保存检查日志失败：" + String(error)); }
    finally { setLogBusy(false); }
  }

  async function compareSqlVersion(versionId: string) {
    if (!active?.folderPath || !selectedSqlScriptId) return;
    const current = sqlScripts.find(script => script.id === selectedSqlScriptId);
    if (!current?.currentVersionId) return;
    try {
      const diff = await invoke<SqlVersionDiff>("compare_sql_script_versions", {
        projectPath: active.folderPath, scriptId: selectedSqlScriptId,
        fromVersionId: versionId, toVersionId: current.currentVersionId,
      });
      setSqlVersionDiff(diff);
    } catch (error) { setNotice("比较 SQL 版本失败：" + String(error)); }
  }

  async function restoreSqlVersion(version: SqlScriptVersionRecord) {
    if (!active?.folderPath || !selectedSqlScriptId || sqlBusy) return;
    setSqlBusy(true);
    try {
      const restored = await invoke<SqlScriptVersionRecord>("restore_sql_script_version", {
        projectPath: active.folderPath, scriptId: selectedSqlScriptId, versionId: version.id,
        changeNote: "恢复自版本 " + version.versionNo,
      });
      const versions = await invoke<SqlScriptVersionRecord[]>("list_sql_script_versions", { projectPath: active.folderPath, scriptId: selectedSqlScriptId });
      setSqlVersions(versions); setSelectedSqlVersionId(restored.id); setSqlContent(restored.content);
      setSqlScripts(items => items.map(item => item.id === selectedSqlScriptId ? { ...item, currentVersionId: restored.id, currentVersionNo: restored.versionNo, updatedAt: restored.createdAt } : item));
      setSqlVersionDiff(null);
      setNotice("已将历史内容恢复为新的 SQL 版本，原版本及其运行记录未被覆盖。");
    } catch (error) { setNotice("恢复 SQL 历史版本失败：" + String(error)); }
    finally { setSqlBusy(false); }
  }

  async function exportSqlScript() {
    if (!active?.folderPath || !selectedSqlScriptId) return;
    try {
      const bundle = await invoke<string>("export_sql_script_bundle", { projectPath: active.folderPath, scriptId: selectedSqlScriptId });
      const script = sqlScripts.find(item => item.id === selectedSqlScriptId);
      const safeName = (script?.title || "sql-script").replace(/[\\/:*?"<>|]/g, "_");
      const url = URL.createObjectURL(new Blob([bundle], { type: "application/json;charset=utf-8" }));
      const anchor = document.createElement("a"); anchor.href = url; anchor.download = safeName + "-archive.json";
      document.body.appendChild(anchor); anchor.click(); anchor.remove(); URL.revokeObjectURL(url);
      setNotice("SQL 脚本、不可变版本、人工运行记录和 SHA-256 manifest 已导出。");
    } catch (error) { setNotice("导出 SQL 脚本归档失败：" + String(error)); }
  }

  async function selectAnomaly(item: AnomalyRecord) {
    if (!active?.folderPath) return;
    setSelectedAnomalyId(item.id); setAnomalyNumber(item.issueNumber); setAnomalyTitle(item.title);
    setAnomalyCategory(item.category); setAnomalyDescription(item.description); setAnomalyDate(item.occurrenceDate);
    setAnomalyAssignee(item.assignedTo); setAnomalyResolution(item.resolution); setAnomalyReviewNote(item.reviewNote);
    try {
      const [history, evidence] = await Promise.all([
        invoke<AnomalyHistoryRecord[]>("list_anomaly_history", { projectPath: active.folderPath, anomalyId: item.id }),
        invoke<AnomalyEvidenceRecord[]>("list_anomaly_evidence", { projectPath: active.folderPath, anomalyId: item.id }),
      ]);
      setAnomalyHistory(history); setAnomalyEvidence(evidence);
      setAnomalyNextStatus(item.status === "待核实" ? "核实中" : item.status === "核实中" ? "待整改" : item.status === "待整改" ? "整改中" : item.status === "整改中" ? "待复核" : item.status === "待复核" ? "已关闭" : "核实中");
    } catch (error) { setNotice("读取异常事项历史或证据失败：" + String(error)); }
  }

  function resetAnomalyDraft() {
    setSelectedAnomalyId(""); setAnomalyNumber(""); setAnomalyTitle(""); setAnomalyCategory("资金");
    setAnomalyDescription(""); setAnomalyDate(new Date().toISOString().slice(0, 10));
    setAnomalyAssignee(profile.name || ""); setAnomalyResolution(""); setAnomalyReviewNote("");
    setAnomalyHistory([]); setAnomalyEvidence([]);
  }

  async function saveAnomaly() {
    if (!active?.folderPath || anomalyBusy) return;
    setAnomalyBusy(true);
    try {
      const saved = selectedAnomalyId
        ? await invoke<AnomalyRecord>("update_anomaly", { projectPath: active.folderPath, anomalyId: selectedAnomalyId, update: { title: anomalyTitle, category: anomalyCategory, description: anomalyDescription, occurrenceDate: anomalyDate, assignedTo: anomalyAssignee, resolution: anomalyResolution, reviewNote: anomalyReviewNote } })
        : await invoke<AnomalyRecord>("create_anomaly", { projectPath: active.folderPath, input: { issueNumber: anomalyNumber, title: anomalyTitle, category: anomalyCategory, description: anomalyDescription, occurrenceDate: anomalyDate, assignedTo: anomalyAssignee } });
      const records = await invoke<AnomalyRecord[]>("list_anomalies", { projectPath: active.folderPath, query: anomalySearch, category: "", status: anomalyStatusFilter });
      setAnomalies(records); await selectAnomaly(saved); setNotice("异常事项已保存。状态变更将单独留痕。");
    } catch (error) { setNotice("保存异常事项失败：" + String(error)); }
    finally { setAnomalyBusy(false); }
  }

  async function transitionAnomaly() {
    if (!active?.folderPath || !selectedAnomalyId || anomalyBusy) return;
    setAnomalyBusy(true);
    try {
      const saved = await invoke<AnomalyRecord>("transition_anomaly_status", { projectPath: active.folderPath, anomalyId: selectedAnomalyId, input: { toStatus: anomalyNextStatus, actor: profile.name || anomalyAssignee, note: anomalyTransitionNote } });
      const records = await invoke<AnomalyRecord[]>("list_anomalies", { projectPath: active.folderPath, query: anomalySearch, category: "", status: anomalyStatusFilter });
      setAnomalies(records); await selectAnomaly(saved); setAnomalyTransitionNote("");
      setNotice("异常事项状态已流转，操作人、前后状态和说明已写入历史。");
    } catch (error) { setNotice("状态流转失败：" + String(error)); }
    finally { setAnomalyBusy(false); }
  }

  async function linkAnomalyEvidence() {
    if (!active?.folderPath || !selectedAnomalyId || !anomalyEvidenceId.trim() || anomalyBusy) return;
    setAnomalyBusy(true);
    try {
      await invoke("link_anomaly_evidence", { projectPath: active.folderPath, anomalyId: selectedAnomalyId, targetType: anomalyEvidenceType, targetId: anomalyEvidenceId.trim(), relationType: anomalyEvidenceRelation });
      setAnomalyEvidence(await invoke<AnomalyEvidenceRecord[]>("list_anomaly_evidence", { projectPath: active.folderPath, anomalyId: selectedAnomalyId }));
      setAnomalyEvidenceId(""); setNotice("证据关联已建立，系统已验证目标对象存在。");
    } catch (error) { setNotice("建立证据关联失败：" + String(error)); }
    finally { setAnomalyBusy(false); }
  }

  async function runFullTextSearch() {
    if (!active?.folderPath || !fullTextQuery.trim() || fullTextBusy) return;
    setFullTextBusy(true);
    try {
      await invoke<number>("rebuild_search_index", { projectPath: active.folderPath });
      const results = await invoke<SearchHit[]>("search_project", { projectPath: active.folderPath, query: fullTextQuery.trim(), limit: 50 });
      setFullTextResults(results);
      setNotice("本项目全文检索完成，共找到 " + results.length + " 条结果。");
    } catch (error) { setNotice("全文检索失败：" + String(error)); }
    finally { setFullTextBusy(false); }
  }

  async function initializeDeliverableTemplate() {
    if (!active?.folderPath || deliverableBusy) return;
    setDeliverableBusy(true);
    try {
      const saved = await invoke<DeliverableTemplate>("save_deliverable_template", { projectPath: active.folderPath, input: { name: "审计工作底稿", outputFormat: "markdown", templateContent: "# {{标题}}\n\n## 事项概述\n\n## 核查过程\n\n## 证据与来源\n\n## 人工结论\n" } });
      setDeliverableTemplates(items => [saved, ...items.filter(item => item.id !== saved.id)]);
      setDeliverableTemplateId(saved.id);
      setNotice("默认成果模板已建立。请根据实际审计证据编辑草稿，不会自动生成审计结论。");
    } catch (error) { setNotice("初始化成果模板失败：" + String(error)); }
    finally { setDeliverableBusy(false); }
  }

  async function createDeliverableDraft() {
    if (!active?.folderPath || !deliverableTemplateId || !deliverableTitle.trim() || deliverableBusy) return;
    setDeliverableBusy(true);
    try {
      const sources = deliverableSourceId.trim() ? [{ sourceType: deliverableSourceType, sourceId: deliverableSourceId.trim(), fieldPath: deliverableFieldPath.trim() || "record" }] : [];
      const draft = await invoke<DeliverableDraft>("create_deliverable_draft", { projectPath: active.folderPath, input: { templateId: deliverableTemplateId, title: deliverableTitle, bodyMarkdown: deliverableBody, sources } });
      setDeliverableDrafts(items => [draft, ...items]); setSelectedDeliverableId(draft.id);
      setDeliverableTitle(draft.title); setDeliverableBody(draft.bodyMarkdown);
      setDeliverableSources(await invoke<DeliverableSource[]>("list_deliverable_sources", { projectPath: active.folderPath, draftId: draft.id }));
      setNotice("成果草稿已保存，并固定来源版本与 SHA-256 快照。");
    } catch (error) { setNotice("创建成果草稿失败：" + String(error)); }
    finally { setDeliverableBusy(false); }
  }

  async function selectDeliverableDraft(draft: DeliverableDraft) {
    if (!active?.folderPath) return;
    setSelectedDeliverableId(draft.id); setDeliverableTitle(draft.title); setDeliverableBody(draft.bodyMarkdown);
    setDeliverableSources(await invoke<DeliverableSource[]>("list_deliverable_sources", { projectPath: active.folderPath, draftId: draft.id }));
  }

  async function saveDeliverableDraft() {
    if (!active?.folderPath || !selectedDeliverableId || deliverableBusy) return;
    setDeliverableBusy(true);
    try {
      const saved = await invoke<DeliverableDraft>("update_deliverable_draft", { projectPath: active.folderPath, draftId: selectedDeliverableId, title: deliverableTitle, body: deliverableBody });
      setDeliverableDrafts(items => items.map(item => item.id === saved.id ? saved : item));
      setNotice("草稿已保存；原复核状态已重置，需重新复核。");
    } catch (error) { setNotice("保存成果草稿失败：" + String(error)); }
    finally { setDeliverableBusy(false); }
  }

  async function transitionDeliverable(status: string) {
    if (!active?.folderPath || !selectedDeliverableId || deliverableBusy) return;
    setDeliverableBusy(true);
    try {
      const saved = await invoke<DeliverableDraft>("transition_deliverable_draft", { projectPath: active.folderPath, draftId: selectedDeliverableId, toStatus: status, actor: deliverableActor, note: deliverableNote });
      setDeliverableDrafts(items => items.map(item => item.id === saved.id ? saved : item));
      setNotice("成果草稿状态已更新并写入复核历史。");
    } catch (error) { setNotice("成果复核流转失败：" + String(error)); }
    finally { setDeliverableBusy(false); }
  }

  async function exportDeliverableDraft() {
    if (!active?.folderPath || !selectedDeliverableId) return;
    try {
      const payload = await invoke<string>("export_deliverable_draft_manifest", { projectPath: active.folderPath, draftId: selectedDeliverableId });
      const url = URL.createObjectURL(new Blob([payload], { type: "application/json;charset=utf-8" }));
      const anchor = document.createElement("a"); anchor.href = url; anchor.download = "deliverable-" + selectedDeliverableId + ".json";
      document.body.appendChild(anchor); anchor.click(); anchor.remove(); URL.revokeObjectURL(url);
      setNotice("成果草稿和来源快照 JSON manifest 已导出；DOCX/XLSX 渲染仍在开发。");
    } catch (error) { setNotice("导出成果草稿失败：" + String(error)); }
  }

  async function createProjectBackup() {
    if (!active?.folderPath || !backupDestination.trim() || backupBusy) return;
    setBackupBusy(true);
    try {
      const result = await invoke<BackupResult>("create_project_backup", { projectPath: active.folderPath, destinationPath: backupDestination.trim() });
      setBackupResult(result); setNotice("项目备份已完成，文件 " + result.fileCount + " 项，SHA-256 manifest " + result.manifestSha256.slice(0,12) + "…");
    } catch (error) { setNotice("创建项目备份失败：" + String(error)); }
    finally { setBackupBusy(false); }
  }

  async function verifyProjectBackup() {
    if (!backupVerifyPath.trim() || backupBusy) return;
    setBackupBusy(true);
    try {
      const result = await invoke<BackupResult>("verify_project_backup", { backupPath: backupVerifyPath.trim() });
      setBackupResult(result); setNotice("备份完整性校验通过，共 " + result.fileCount + " 个文件。");
    } catch (error) { setNotice("备份校验失败：" + String(error)); }
    finally { setBackupBusy(false); }
  }

  async function restoreProjectBackup() {
    if (!backupVerifyPath.trim() || !restoreDestination.trim() || backupBusy) return;
    setBackupBusy(true);
    try {
      const result = await invoke<RestoreReport>("restore_project_backup", { backupPath: backupVerifyPath.trim(), destinationPath: restoreDestination.trim() });
      setNotice("项目恢复完成：" + result.destinationPath + "；数据库 schema " + result.sourceSchemaVersion + " → " + result.resultingSchemaVersion);
    } catch (error) { setNotice("恢复项目失败（原项目不会被覆盖）：" + String(error)); }
    finally { setBackupBusy(false); }
  }

  async function createSqlScript() {
    if (!active?.folderPath || sqlBusy) return;
    setSqlBusy(true);
    try {
      const record = await invoke<SqlScriptRecord>("create_sql_script", {
        projectPath: active.folderPath,
        title: sqlTitle,
        dialect: active.dialect || "标准 SQL",
        category: sqlCategory,
        content: sqlContent,
      });
      setSqlScripts(items => [record, ...items]);
      setSelectedSqlScriptId(record.id);
      setSqlTitle("");
      setSqlChangeNote("");
      setNotice("SQL 脚本及首个不可变版本已保存。软件不会连接数据库或执行 SQL。");
    } catch (error) { setNotice("创建 SQL 脚本失败：" + String(error)); }
    finally { setSqlBusy(false); }
  }

  async function saveSqlVersion() {
    if (!active?.folderPath || !selectedSqlScriptId || sqlBusy) return;
    setSqlBusy(true);
    try {
      const version = await invoke<SqlScriptVersionRecord>("create_sql_script_version", {
        projectPath: active.folderPath,
        scriptId: selectedSqlScriptId,
        content: sqlContent,
        changeNote: sqlChangeNote,
      });
      setSqlVersions(items => [version, ...items]);
      setSelectedSqlVersionId(version.id);
      setSqlScripts(items => items.map(item => item.id === selectedSqlScriptId
        ? { ...item, currentVersionId: version.id, currentVersionNo: version.versionNo, updatedAt: version.createdAt }
        : item));
      setSqlChangeNote("");
      setNotice("已保存新的 SQL 脚本版本，历史版本保持不变。");
    } catch (error) { setNotice("保存 SQL 版本失败：" + String(error)); }
    finally { setSqlBusy(false); }
  }

  async function saveManualSqlRun() {
    if (!active?.folderPath || !selectedSqlScriptId || !selectedSqlVersionId || sqlBusy) return;
    setSqlBusy(true);
    try {
      const record = await invoke<SqlRunRecord>("record_manual_sql_run", {
        projectPath: active.folderPath,
        scriptId: selectedSqlScriptId,
        scriptVersionId: selectedSqlVersionId,
        input: {
          runAt: sqlRunAt,
          executor: sqlExecutor,
          environment: sqlEnvironment,
          outcome: sqlOutcome,
          summary: sqlRunSummary,
          note: sqlRunNote,
        },
      });
      setSqlRuns(items => [record, ...items]);
      setSqlRunSummary("");
      setSqlRunNote("");
      setNotice("已登记人工运行结果，并绑定到所选脚本版本。");
    } catch (error) { setNotice("登记 SQL 运行结果失败：" + String(error)); }
    finally { setSqlBusy(false); }
  }

  async function importAssetDirectory() {
    if (!active?.folderPath || importingAssets) return;
    try {
      const selected = await open({
        multiple: false,
        directory: true,
        title: "选择需要批量导入的审计资料目录",
      });
      if (!selected || Array.isArray(selected)) return;
      setImportingAssets(true);
      const report = await invoke<AssetBatchResult>("import_assets_from_directory", {
        projectPath: active.folderPath,
        sourceDirectory: selected,
        category: assetCategory,
        duplicatePolicy,
      });
      const failures = report.items.filter(item => item.error).slice(0, 3);
      setAssetImportSummary(
        `目录导入完成：扫描 ${report.total} 个文件，新增 ${report.imported} 份，重复 ${report.duplicates} 份，建立引用 ${report.referenced} 条，失败 ${report.failed} 份。` +
        (failures.length ? " 失败示例：" + failures.map(item => (item.sourcePath || "目录项") + "：" + item.error).join("；") : ""),
      );
      setAssets(await invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath }));
    } catch (error) {
      setNotice("目录批量导入失败：" + String(error));
    } finally {
      setImportingAssets(false);
    }
  }

  async function openAssetVersions(asset: AssetRecord) {
    if (!active?.folderPath) return;
    setSelectedAssetId(asset.id);
    setLoadingAssetVersions(true);
    try {
      const [versions, references] = await Promise.all([
        invoke<AssetVersionRecord[]>("list_asset_versions", {
          projectPath: active.folderPath,
          assetId: asset.id,
        }),
        invoke<AssetDuplicateReference[]>("list_duplicate_references", {
          projectPath: active.folderPath,
          assetId: asset.id,
        }),
      ]);
      setAssetVersions(versions);
      setAssetReferences(references);
    } catch (error) {
      setNotice("读取资料版本失败：" + String(error));
      setAssetVersions([]);
      setAssetReferences([]);
    } finally {
      setLoadingAssetVersions(false);
    }
  }

  async function addAssetVersion() {
    const asset = assets.find(item => item.id === selectedAssetId);
    if (!asset || !active?.folderPath || addingAssetVersion) return;
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        title: "选择该资料的新版本文件",
      });
      if (!selected || Array.isArray(selected)) return;
      setAddingAssetVersion(true);
      await invoke<AssetVersionRecord>("add_asset_version", {
        projectPath: active.folderPath,
        assetId: asset.id,
        sourcePath: selected,
        note: assetVersionNote,
      });
      setAssetVersionNote("");
      await openAssetVersions(asset);
      setAssets(await invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath }));
      setAssetImportSummary("资料新版本已保存，历史版本保持不变。");
    } catch (error) {
      setNotice("新增资料版本失败：" + String(error));
    } finally {
      setAddingAssetVersion(false);
    }
  }

  async function restoreAssetVersion(version: AssetVersionRecord) {
    const asset = assets.find(item => item.id === selectedAssetId);
    if (!asset || !active?.folderPath) return;
    if (!window.confirm(`将版本 ${version.versionNo} 恢复为当前版本？系统会新增一个版本记录，不会覆盖历史版本。`)) return;
    try {
      await invoke<AssetVersionRecord>("restore_asset_version", {
        projectPath: active.folderPath,
        assetId: asset.id,
        versionNo: version.versionNo,
      });
      await openAssetVersions(asset);
      setAssets(await invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath }));
      setAssetImportSummary(`已从版本 ${version.versionNo} 创建新的恢复版本。`);
    } catch (error) {
      setNotice("恢复资料版本失败：" + String(error));
    }
  }

  async function toggleStageTask(project: Project, taskId: string, done: boolean) {
    const checklist = { ...(project.checklist || {}), [taskId]: !done };
    const updated = new Date().toLocaleDateString("zh-CN");
    if (!project.folderPath) {
      setProjects(items => items.map(item => item.id === project.id ? { ...item, checklist, updated } : item));
      return;
    }
    try {
      const saved = await invoke<Record<string, boolean>>("save_project_checklist", {
        projectId: project.id,
        checklist,
      });
      setProjects(items => items.map(item =>
        item.id === project.id ? { ...item, checklist: saved, updated } : item,
      ));
    } catch (error) {
      setNotice("保存项目阶段任务失败：" + String(error));
    }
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
      try {
        const savedProfile = await invoke<Profile>("save_profile", { profile: updatedProfile });
        setProfile(savedProfile);
        setStoredValue(getStorage(), "apm-profile", JSON.stringify(savedProfile));
        setNotice("已导出事实确认书：" + code);
      } catch (error) {
        setStoredValue(getStorage(), "apm-profile", JSON.stringify(updatedProfile));
        setNotice("事实确认书已导出，但编号未能写入 SQLite。请勿重复导出，并先检查本机数据目录：" + String(error));
      }
    } catch (error) {
      setNotice("事实确认书导出失败：" + String(error));
    } finally {
      setExportingFact(false);
    }
  }

  async function createProject(event: React.FormEvent) {
    event.preventDefault();
    const name = projectName.trim();
    if (!name || !folderPath) { setNotice("请填写项目名称并选择文件夹。"); return; }
    const id = crypto.randomUUID();
    const tags = tagsText.split(/[，,]/).map(t => t.trim()).filter(Boolean);
    try {
      const record = await invoke<ProjectRecord>("initialize_project", { path: folderPath, id, name, auditPeriod: auditPeriod || null, dialect, tags });
      const project: Project = { id: record.id, name: record.name, updated: new Date(Number(record.updatedAt) * 1000).toLocaleDateString("zh-CN"), folderPath: record.folderPath, auditPeriod: record.auditPeriod || undefined, dialect: record.dialect, tags: record.tags, checklist: record.checklist, nextFactNumber: profile.nextFactNumber || 1 };
      setProjects(items => [project, ...items.filter(item => item.id !== project.id)]);
      setRegisteredProjectIds(items => [project.id, ...items.filter(id => id !== project.id)]);
      setActiveId(project.id); setProjectName(""); setFolderPath(""); setAuditPeriod(""); setTagsText(""); setShowCreate(false);
      setNotice("项目数据库已初始化，项目资料目录已建立。");
    } catch (error) { setNotice("创建项目失败，未登记项目：" + String(error)); }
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
        {active ? <><section className="active-project-panel"><div className="panel-icon"><FolderOpen size={22} /></div><div><strong>{active.name}</strong><p>项目空间 · {active.updated}</p><p className="project-path">{active.folderPath || "尚未关联本地文件夹"}{active.auditPeriod ? " · 审计期间：" + active.auditPeriod : ""}</p></div><button className="subtle-button" disabled={exportingFact} onClick={exportFactConfirmation}>{exportingFact ? "正在生成…" : "导出事实确认书（Word）"}</button><button className="subtle-button" onClick={() => setActiveId(null)}>返回总览</button></section><section className="project-cockpit">
            <div className="cockpit-heading"><div><span className="eyebrow">PROJECT CONTROL CENTER</span><h2>项目驾驶舱</h2><p>以项目阶段任务跟踪审计进度；勾选状态由项目成员手动维护。</p></div><span className={"stage-pill " + (cockpitProgress.percent === 100 ? "stage-done" : cockpitProgress.completed ? "stage-active" : "stage-idle")}>{getProjectStage(active.checklist)}</span></div>
            <div className="cockpit-kpis">
              <article className="cockpit-kpi"><span>阶段任务完成</span><strong>{cockpitProgress.completed}<small> / {cockpitProgress.total}</small></strong><div className="progress-track"><i style={{ width: cockpitProgress.percent + "%" }} /></div><em>{cockpitProgress.percent}% 完成</em></article>
              <article className="cockpit-kpi"><span>审计期间</span><strong className="kpi-text">{active.auditPeriod || "待设置"}</strong><em>项目基础信息</em></article>
              <article className="cockpit-kpi"><span>SQL 方言</span><strong className="kpi-text">{active.dialect || "标准 SQL"}</strong><em>数据分析环境</em></article>
              <article className="cockpit-kpi"><span>事实确认书编号</span><strong className="kpi-text">WE-{profile.employeeNo || "员工号"}-{String(profile.nextFactNumber || 1).padStart(4, "0")}</strong><em>下一份可用编号</em></article>
            </div>
            <div className="cockpit-body">
              <section className="cockpit-tasks"><div className="cockpit-section-title"><h3>审计阶段任务</h3><span>{cockpitProgress.completed} 项已完成</span></div>
                {PROJECT_TASKS.map(task => { const done = Boolean(active.checklist?.[task.id]); return <button type="button" key={task.id} className={"cockpit-task " + (done ? "task-complete" : "")} aria-pressed={done} onClick={() => { void toggleStageTask(active, task.id, done); }}><span className="task-check">{done ? "✓" : ""}</span><span className="task-copy"><b>{task.title}</b><small>{task.description}</small></span><span className="task-state">{done ? "已完成" : "待完成"}</span></button>; })}
              </section>
              <aside className="cockpit-details"><div className="cockpit-section-title"><h3>项目基本信息</h3></div><dl><dt>项目文件夹</dt><dd>{active.folderPath || "未关联"}</dd><dt>审计员</dt><dd>{profile.name || "尚未填写个人资料"}</dd><dt>员工号</dt><dd>{profile.employeeNo || "—"}</dd><dt>项目标签</dt><dd>{(active.tags || []).join("、") || "暂无标签"}</dd><dt>最近更新</dt><dd>{active.updated}</dd></dl><button type="button" className="outline-button cockpit-profile-action" onClick={() => { setProfileDraft(profile); setShowProfile(true); }}>维护审计员资料</button></aside>
            </div>
          </section><section className="workspace-settings asset-import-panel">
            <div><strong>审计资料导入</strong><p>原始文件按 SHA-256 保存；相同内容会识别为重复资料，不会重复复制。</p></div>
            <label>资料分类<select value={assetCategory} onChange={event => setAssetCategory(event.target.value)}><option value="未分类">未分类</option><option value="公共">公共资料</option><option value="专门">专门资料</option></select></label>
            <label>重复资料处理<select value={duplicatePolicy} onChange={event => setDuplicatePolicy(event.target.value as "skip" | "reference")}><option value="skip">跳过重复资料</option><option value="reference">建立来源引用（不复制文件）</option></select></label>
            <div className="asset-import-actions">
              <button type="button" className="outline-button" onClick={() => void importAssets()} disabled={importingAssets || !active.folderPath}>{importingAssets ? "正在导入…" : "选择文件导入"}</button>
              <button type="button" className="outline-button" onClick={() => void importAssetDirectory()} disabled={importingAssets || !active.folderPath}>{importingAssets ? "正在导入…" : "批量导入目录"}</button>
            </div>
            {assetImportSummary && <p className="asset-import-summary" role="status">{assetImportSummary}</p>}
          </section>
          <section className="workspace-settings fulltext-search">
            <div className="section-heading"><h3>项目全文检索</h3><span>仅搜索当前项目 · 本地索引</span></div>
            <div className="fulltext-search-controls">
              <input value={fullTextQuery} onChange={event => setFullTextQuery(event.target.value)} maxLength={256} placeholder="搜索资料、SQL、检查日志、异常事项或模板" onKeyDown={event => { if (event.key === "Enter") void runFullTextSearch(); }} />
              <button type="button" className="outline-button" onClick={() => void runFullTextSearch()} disabled={fullTextBusy || !fullTextQuery.trim()}>{fullTextBusy ? "正在建立索引并搜索…" : "建立索引并搜索"}</button>
            </div>
            {fullTextResults.map(hit => <article className="fulltext-hit" key={hit.entityType + ":" + hit.id}><div><b>{hit.title}</b><small>{hit.entityType} · {hit.relativePath || "项目记录"} · {hit.updatedAt}</small></div><p>{hit.snippet}</p></article>)}
            {fullTextResults.length === 0 && fullTextQuery.trim() && !fullTextBusy && <small className="asset-empty">暂无结果。点击搜索会先重建当前项目索引。</small>}
          </section>
          <section className="workspace-settings asset-catalog">
            <div className="section-heading"><h3>项目资料清单</h3><span>{loadingAssets ? "正在读取…" : `共 ${assets.length} 份资料`}</span></div>
            <div className="asset-bulk-toolbar">
              <span>已选 {selectedAssetIds.length} 份</span>
              <select value={bulkAssetCategory} onChange={event => setBulkAssetCategory(event.target.value)}><option value="未分类">未分类</option><option value="公共">公共资料</option><option value="专门">专门资料</option></select>
              <input value={bulkAssetTags} onChange={event => setBulkAssetTags(event.target.value)} placeholder="批量标签，逗号分隔" />
              <button type="button" className="outline-button" onClick={() => void applyBulkAssetMetadata()} disabled={bulkAssetBusy || selectedAssetIds.length === 0}>{bulkAssetBusy ? "正在更新…" : "批量应用分类和标签"}</button>
              <button type="button" className="outline-button" onClick={() => void exportAssetCatalog()} disabled={assets.length === 0}>导出资料清单 JSON</button>
            </div>
            {assets.length === 0 ? <p className="asset-empty">{loadingAssets ? "正在加载资料…" : "尚无导入资料。导入后将在此显示原件信息和版本数量。"}</p> :
              <div className="asset-list">{assets.map(asset => <article className="asset-row" key={asset.id}><input type="checkbox" aria-label={"选择资料 " + asset.originalName} checked={selectedAssetIds.includes(asset.id)} onChange={event => toggleAssetSelection(asset.id, event.target.checked)} />
                <div className="asset-file"><b>{asset.originalName}</b><small>{asset.mediaType || "未知类型"} · {(asset.sizeBytes / 1024).toFixed(1)} KB</small></div>
                <span className="asset-category">{asset.category}</span><span className="asset-versions">{asset.versionCount} 个版本 · {asset.duplicateReferenceCount} 条来源引用</span>
                <small className="asset-hash" title={asset.sha256}>SHA-256 {asset.sha256.slice(0, 12)}…</small>
                {/\.(doc|dot|docx|dotx|docm|dotm|xls|xlsx|xltx|xlsm|xltm|xlsb|ppt|pps|pptx|ppsx|potx|pptm|ppsm|potm|wps|wpt|et|ett|dps|dpt)$/i.test(asset.originalName) && <button type="button" className="outline-button asset-version-open" onClick={() => setPreviewAsset(asset)}>只读预览</button>}
                <button type="button" className="outline-button asset-version-open" onClick={() => void openAssetMetadata(asset)}>维护信息</button><button type="button" className="outline-button asset-version-open" onClick={() => void openAssetVersions(asset)}>版本管理</button>
              </article>)}</div>}
            {selectedAssetId && <div className="asset-version-panel">
              <div className="section-heading"><h4>版本历史：{assets.find(item => item.id === selectedAssetId)?.originalName || ""}</h4><button type="button" className="outline-button" onClick={() => { setSelectedAssetId(""); setAssetVersions([]); setAssetReferences([]); }}>收起</button></div>
              {loadingAssetVersions ? <p className="asset-empty">正在读取版本历史…</p> : assetVersions.length === 0 ? <p className="asset-empty">尚无版本记录。</p> :
                <div className="asset-version-list">{assetVersions.map(version => <article className="asset-version-row" key={version.id}>
                  <div><b>版本 {version.versionNo}</b><small>{version.note || "无备注"} · {(version.sizeBytes / 1024).toFixed(1)} KB</small><small title={version.sha256}>SHA-256 {version.sha256.slice(0, 16)}…</small></div>
                  {version.versionNo !== assetVersions[0]?.versionNo && <div className="asset-version-actions"><button type="button" className="outline-button" onClick={() => void compareAssetVersion(version)}>与最新版本比较</button><button type="button" className="outline-button" onClick={() => void restoreAssetVersion(version)}>恢复为新版本</button></div>}
                </article>)}</div>}
              {assetVersionComparison && <div className="asset-version-diff"><div className="section-heading"><b>v{assetVersionComparison.fromVersionNo} 与 v{assetVersionComparison.toVersionNo} 比较</b><button type="button" className="text-button" onClick={() => setAssetVersionComparison(null)}>关闭</button></div><small>{assetVersionComparison.sameContent ? "文件内容相同" : "旧版本 " + (assetVersionComparison.fromSizeBytes / 1024).toFixed(1) + " KB · 新版本 " + (assetVersionComparison.toSizeBytes / 1024).toFixed(1) + " KB"}</small>{assetVersionComparison.textComparable ? <><small>新增 {assetVersionComparison.addedLines} 行 · 删除 {assetVersionComparison.removedLines} 行</small>{assetVersionComparison.diffPreview.map((line, index) => <pre key={index}>{line}</pre>)}</> : <small>文件为二进制或超过 1 MiB，仅提供 SHA-256 和文件大小比较。</small>}</div>}
              {assetReferences.length > 0 && <div className="asset-reference-list">
                <b>重复来源引用（不重复存储文件）</b>
                {assetReferences.map(reference => <div key={reference.id}><span>{reference.sourceName}</span><small title={reference.sourcePath}>{reference.sourcePath}</small></div>)}
              </div>}
              <div className="asset-version-create"><input value={assetVersionNote} onChange={event => setAssetVersionNote(event.target.value)} placeholder="版本说明（例如：补充银行流水）" maxLength={200} /><button type="button" className="outline-button" onClick={() => void addAssetVersion()} disabled={addingAssetVersion}>{addingAssetVersion ? "正在保存…" : "选择文件并新增版本"}</button></div>
            </div>}
          </section>
          {assetMetadataId && <section className="workspace-settings asset-metadata-panel">
            <div className="section-heading"><h3>资料元数据维护</h3><button type="button" className="outline-button" onClick={() => setAssetMetadataId("")}>收起</button></div>
            <div className="sql-editor-grid">
              <label>资料分类<select value={assetMetadataDraft.category} onChange={event => setAssetMetadataDraft(value => ({ ...value, category: event.target.value }))}><option value="未分类">未分类</option><option value="公共资料">公共资料</option><option value="专门资料">专门资料</option></select></label>
              <label>标签（逗号分隔）<input value={assetMetadataDraft.tags.join(", ")} onChange={event => setAssetMetadataDraft(value => ({ ...value, tags: event.target.value.split(/[，,]/).map(tag => tag.trim()).filter(Boolean) }))} placeholder="重点、资金、合同" /></label>
              <label>资料来源<input value={assetMetadataDraft.source} onChange={event => setAssetMetadataDraft(value => ({ ...value, source: event.target.value }))} maxLength={160} placeholder="例如：被审计单位提供" /></label>
              <label>来源日期<input value={assetMetadataDraft.sourceDate} onChange={event => setAssetMetadataDraft(value => ({ ...value, sourceDate: event.target.value }))} maxLength={40} placeholder="例如：2026-12-20" /></label>
              <label>责任人<input value={assetMetadataDraft.responsible} onChange={event => setAssetMetadataDraft(value => ({ ...value, responsible: event.target.value }))} maxLength={120} /></label>
            </div>
            <label>备注<textarea value={assetMetadataDraft.note} onChange={event => setAssetMetadataDraft(value => ({ ...value, note: event.target.value }))} rows={3} maxLength={2000} /></label>
            <button type="button" className="outline-button" onClick={() => void saveAssetMetadata()} disabled={savingAssetMetadata}>{savingAssetMetadata ? "正在保存…" : "保存资料元数据"}</button>
          </section>}
          <section className="workspace-settings sql-workbench">
            <div className="section-heading"><h3>SQL 脚本工作台</h3><span>{sqlScripts.length} 份脚本 · 仅存储与追溯</span></div>
            <p>此工作台不建立数据库连接、不执行 SQL、不保存数据库凭据。运行结果由审计人员在外部环境完成后手工登记。</p>
            <div className="sql-editor-grid">
              <label>脚本名称<input value={sqlTitle} onChange={event => setSqlTitle(event.target.value)} placeholder="例如：收入完整性核查" maxLength={120} /></label>
              <label>脚本分类<input value={sqlCategory} onChange={event => setSqlCategory(event.target.value)} placeholder="例如：收入、往来、资金" maxLength={40} /></label>
            </div>
            <textarea className="sql-content-editor" value={sqlContent} onChange={event => setSqlContent(event.target.value)} placeholder="在此粘贴或编写 SQL 脚本。保存只会存储文本，不会执行。" rows={8} />
            <div className="asset-import-actions"><button type="button" className="outline-button" onClick={() => void validateSqlDraft()} disabled={validatingSql || !sqlContent.trim()}>{validatingSql ? "正在检查…" : "离线静态检查"}</button><span className="sql-validation-note">仅检查引号、注释和括号平衡，不连接数据库、不执行 SQL，也不替代数据库方言解析器。</span></div>
            {sqlValidation && <div className={"sql-validation-result " + (sqlValidation.valid ? "valid" : "invalid")} role="status">{sqlValidation.valid ? "基础词法检查通过" : "发现需要检查的问题"} · 已检查 {sqlValidation.checkedBytes} 字节{sqlValidation.issues.map((issue, index) => <p key={index}>{issue}</p>)}</div>}
            <div className="asset-import-actions">
              <button type="button" className="outline-button" onClick={() => void createSqlScript()} disabled={sqlBusy || !active.folderPath || !sqlTitle.trim() || !sqlContent.trim()}>保存为新脚本</button>
              <button type="button" className="outline-button" onClick={() => void saveSqlVersion()} disabled={sqlBusy || !selectedSqlScriptId || !sqlContent.trim()}>保存新版本</button>
              <input value={sqlChangeNote} onChange={event => setSqlChangeNote(event.target.value)} placeholder="版本说明" maxLength={500} />
            </div>
            <div className="asset-import-actions"><button type="button" className="outline-button" onClick={() => void exportSqlScript()} disabled={!selectedSqlScriptId}>导出脚本归档（JSON）</button><span className="sql-validation-note">包含脚本版本、人工运行记录和 SHA-256 manifest。</span></div><label>选择脚本<select value={selectedSqlScriptId} onChange={event => setSelectedSqlScriptId(event.target.value)}><option value="">请选择</option>{sqlScripts.map(script => <option key={script.id} value={script.id}>{script.title} · {script.dialect} · v{script.currentVersionNo}</option>)}</select></label>
            {sqlVersionDiff && <div className="sql-version-diff"><div className="section-heading"><b>版本差异</b><button type="button" className="text-button" onClick={() => setSqlVersionDiff(null)}>关闭</button></div><small>{sqlVersionDiff.identical ? "两个版本内容相同" : "新增 " + sqlVersionDiff.addedLines + " 行 · 删除 " + sqlVersionDiff.removedLines + " 行"}</small>{sqlVersionDiff.preview.map((line, index) => <pre key={index}>{line}</pre>)}{sqlVersionDiff.previewTruncated && <small>差异预览已截断，完整统计仍保留。</small>}</div>}
            {selectedSqlScriptId &&             <div className="sql-history">
              <div><b>版本历史</b>{sqlVersions.map(version => <div className="sql-version-actions" key={version.id}><button type="button" className="text-button" onClick={() => { setSelectedSqlVersionId(version.id); setSqlContent(version.content); }}>v{version.versionNo} · {version.changeNote || "无说明"} · {version.contentSha256.slice(0, 12)}…</button><button type="button" className="text-button" onClick={() => void compareSqlVersion(version.id)}>比较</button><button type="button" className="text-button" onClick={() => void restoreSqlVersion(version)} disabled={sqlBusy}>恢复为新版本</button></div>)}</div>
              <div className="sql-run-form"><b>人工运行结果登记（不执行 SQL）</b>
                <div className="sql-editor-grid">
                  <label>运行时间<input value={sqlRunAt} onChange={event => setSqlRunAt(event.target.value)} /></label>
                  <label>执行人<input value={sqlExecutor} onChange={event => setSqlExecutor(event.target.value)} placeholder="审计人员" /></label>
                  <label>外部环境<input value={sqlEnvironment} onChange={event => setSqlEnvironment(event.target.value)} placeholder="例如：只读审计环境" /></label>
                  <label>结果类型<select value={sqlOutcome} onChange={event => setSqlOutcome(event.target.value)}><option value="manual-success">人工确认成功</option><option value="manual-failure">人工确认失败</option><option value="partial">部分成功</option><option value="unknown">结果未知</option></select></label>
                </div>
                <input value={sqlRunSummary} onChange={event => setSqlRunSummary(event.target.value)} placeholder="结果摘要" maxLength={2000} />
                <textarea value={sqlRunNote} onChange={event => setSqlRunNote(event.target.value)} placeholder="运行备注" rows={2} maxLength={4000} />
                <button type="button" className="outline-button" onClick={() => void saveManualSqlRun()} disabled={sqlBusy || !selectedSqlVersionId || !sqlRunAt.trim()}>保存人工运行记录（绑定所选版本）</button>
                <div className="sql-run-list">{sqlRuns.map(run => <article key={run.id}><b>{run.runAt} · {run.outcome}</b><small>版本 {sqlVersions.find(version => version.id === run.scriptVersionId)?.versionNo ?? run.scriptVersionId} · {run.executor || "未填写执行人"} · {run.environment || "未填写环境"}</small><p>{run.summary || "无结果摘要"}</p></article>)}</div>
              </div>
            </div>}
          </section>
          <section className="workspace-settings log-workbench">
            <div className="section-heading"><h3>每日检查日志与知识链接</h3><span>{auditLogs.length} 篇日志</span></div>
            <p>日志保存在当前项目 SQLite 数据库中。正文支持 Markdown 文本；内部链接格式：<code>[[asset:资料ID|显示文字]]</code>、<code>[[sql:脚本ID]]</code>、<code>[[log:日志ID]]</code>。保存时校验目标存在，并自动维护反向引用。</p>
            <div className="log-template-toolbar">
              <select value={selectedLogTemplateId} onChange={event => setSelectedLogTemplateId(event.target.value)}><option value="">选择检查模板</option>{logTemplates.map(template => <option key={template.id} value={template.id}>{template.name} · v{template.versionNo}</option>)}</select>
              <button type="button" className="outline-button" onClick={() => void applyLogTemplate()} disabled={!selectedLogTemplateId}>插入模板</button>
              <input value={logTemplateName} onChange={event => setLogTemplateName(event.target.value)} placeholder="将当前正文另存为模板" maxLength={60} />
              <button type="button" className="outline-button" onClick={() => void saveCurrentLogAsTemplate()} disabled={!logTemplateName.trim() || !logBody.trim()}>保存为自定义模板</button>
            </div>
            <div className="log-layout">
              <aside className="log-index">
                <input value={logSearch} onChange={event => setLogSearch(event.target.value)} placeholder="搜索日志标题、正文或标签" />
                <button type="button" className="outline-button" onClick={resetAuditLogDraft}>新建日志</button>
                {auditLogs.map(record => <button type="button" key={record.id} className={"log-index-item " + (selectedLogId === record.id ? "active" : "")} onClick={() => void selectAuditLog(record)}>
                  <b>{record.title}</b><small>{record.logDate} · {record.category}</small><small>{record.tags.join(" · ")}</small>
                </button>)}
                {auditLogs.length === 0 && <small className="asset-empty">暂无匹配日志</small>}
              </aside>
              <div className="log-editor">
                <div className="sql-editor-grid">
                  <label>检查日期<input type="date" value={logDate} onChange={event => setLogDate(event.target.value)} /></label>
                  <label>日志分类<select value={logCategory} onChange={event => setLogCategory(event.target.value)}><option>日常检查</option><option>资金检查</option><option>收入检查</option><option>往来检查</option><option>现场访谈</option><option>其他</option></select></label>
                </div>
                <label>日志标题<input value={logTitle} onChange={event => setLogTitle(event.target.value)} maxLength={120} placeholder="例如：银行存款余额核对" /></label>
                <label>标签<input value={logTagsText} onChange={event => setLogTagsText(event.target.value)} placeholder="银行、重点、待复核" /></label>
                <label>日志正文（Markdown）<textarea className="log-markdown-editor" value={logBody} onChange={event => setLogBody(event.target.value)} rows={9} maxLength={262144} placeholder={"## 检查目标\n记录检查过程、发现和后续安排。\n\n关联资料：[[asset:资料ID|银行对账单]]"} /></label>
                <div className="asset-import-actions"><button type="button" className="outline-button" onClick={() => void saveAuditLog()} disabled={logBusy || !logTitle.trim()}>{logBusy ? "正在保存…" : selectedLogId ? "保存日志修改" : "创建检查日志"}</button><span className="sql-validation-note">正文以安全纯文本方式显示，不执行 HTML、脚本或嵌入内容。</span></div>
                {selectedLogId && <div className="log-link-summary">
                  <div><b>本篇引用（{logLinks.length}）</b>{logLinks.map(link => <small key={link.targetType + link.targetId}>{link.targetType} · {link.targetId}</small>)}</div>
                  <div><b>引用本篇的日志（{logBacklinks.length}）</b>{logBacklinks.map(link => <small key={link.sourceId}>{link.sourceId}</small>)}</div>
                </div>}
                {logBody && <details className="log-preview"><summary>安全文本预览</summary><pre>{logBody}</pre></details>}
              </div>
            </div>
          </section>
          <section className="workspace-settings anomaly-workbench">
            <div className="section-heading"><h3>异常事项与证据链</h3><span>项目共 {anomalyDashboard.total} 项 · 证据关联 {anomalyDashboard.evidenceCount} 条 · 当前列表 {anomalies.length} 项</span></div>
            <div className="anomaly-layout">
              <aside className="anomaly-index">
                <input value={anomalySearch} onChange={event => setAnomalySearch(event.target.value)} placeholder="搜索编号、标题、描述或责任人" />
                <select value={anomalyStatusFilter} onChange={event => setAnomalyStatusFilter(event.target.value)}><option value="">全部状态</option>{["待核实","核实中","待整改","整改中","待复核","已关闭","暂缓"].map(status => <option key={status}>{status}</option>)}</select>
                <button type="button" className="outline-button" onClick={resetAnomalyDraft}>登记新异常</button>
                {anomalies.map(item => <button type="button" key={item.id} className={"anomaly-index-item " + (selectedAnomalyId === item.id ? "active" : "")} onClick={() => void selectAnomaly(item)}><b>{item.issueNumber} · {item.title}</b><small>{item.status} · {item.assignedTo || "未分派"}</small><small>{item.occurrenceDate}</small></button>)}
                {anomalies.length === 0 && <small className="asset-empty">暂无匹配异常事项</small>}
              </aside>
              <div className="anomaly-editor">
                {!selectedAnomalyId && <label>事项编号<input value={anomalyNumber} onChange={event => setAnomalyNumber(event.target.value)} maxLength={40} placeholder="例如：YC-2026-001" /></label>}
                <div className="sql-editor-grid">
                  <label>事项标题<input value={anomalyTitle} onChange={event => setAnomalyTitle(event.target.value)} maxLength={160} /></label>
                  <label>事项分类<select value={anomalyCategory} onChange={event => setAnomalyCategory(event.target.value)}><option>资金</option><option>收入</option><option>成本费用</option><option>往来</option><option>资产</option><option>合规</option><option>其他</option></select></label>
                  <label>发生日期<input value={anomalyDate} onChange={event => setAnomalyDate(event.target.value)} maxLength={40} placeholder="YYYY-MM-DD" /></label>
                  <label>责任人<input value={anomalyAssignee} onChange={event => setAnomalyAssignee(event.target.value)} maxLength={120} /></label>
                </div>
                <label>异常描述<textarea value={anomalyDescription} onChange={event => setAnomalyDescription(event.target.value)} rows={3} maxLength={32768} /></label>
                {selectedAnomalyId && <>
                  <label>整改情况<textarea value={anomalyResolution} onChange={event => setAnomalyResolution(event.target.value)} rows={2} maxLength={16384} /></label>
                  <label>复核意见<textarea value={anomalyReviewNote} onChange={event => setAnomalyReviewNote(event.target.value)} rows={2} maxLength={16384} /></label>
                </>}
                <button type="button" className="outline-button" onClick={() => void saveAnomaly()} disabled={anomalyBusy || !anomalyTitle.trim() || (!selectedAnomalyId && !anomalyNumber.trim())}>{anomalyBusy ? "正在保存…" : selectedAnomalyId ? "保存事项信息" : "登记异常事项"}</button>
                {selectedAnomalyId && <>
                  <div className="anomaly-transition"><b>状态流转：当前 {anomalies.find(item => item.id === selectedAnomalyId)?.status}</b><div className="sql-editor-grid"><label>目标状态<select value={anomalyNextStatus} onChange={event => setAnomalyNextStatus(event.target.value)}>{["待核实","核实中","待整改","整改中","待复核","已关闭","暂缓"].map(status => <option key={status}>{status}</option>)}</select></label><label>流转说明<input value={anomalyTransitionNote} onChange={event => setAnomalyTransitionNote(event.target.value)} maxLength={2000} placeholder="核实依据、整改安排或复核意见" /></label></div><button type="button" className="outline-button" onClick={() => void transitionAnomaly()} disabled={anomalyBusy}>提交状态流转</button></div>
                  <div className="anomaly-evidence"><b>证据关联</b><div className="sql-editor-grid"><label>证据类型<select value={anomalyEvidenceType} onChange={event => setAnomalyEvidenceType(event.target.value)}><option value="asset">资料</option><option value="log">检查日志</option><option value="sql">SQL 脚本</option><option value="sql_run">SQL 人工运行记录</option></select></label><label>关系类型<select value={anomalyEvidenceRelation} onChange={event => setAnomalyEvidenceRelation(event.target.value)}><option value="supports">支持证据</option><option value="contradicts">反向证据</option><option value="context">背景资料</option><option value="remediation">整改材料</option></select></label></div><label>目标对象 ID<input value={anomalyEvidenceId} onChange={event => setAnomalyEvidenceId(event.target.value)} placeholder="粘贴资料、日志、SQL 或运行记录 ID" /></label><button type="button" className="outline-button" onClick={() => void linkAnomalyEvidence()} disabled={anomalyBusy || !anomalyEvidenceId.trim()}>验证并关联证据</button>{anomalyEvidence.map(item => <small key={item.id}>{item.targetType} · {item.targetId} · {item.relationType} · {item.sourceVersion || "快照"} · SHA-256 {item.sourceSha256.slice(0, 12)}…</small>)}</div>
                  <div className="anomaly-history"><b>状态历史（{anomalyHistory.length}）</b>{anomalyHistory.map(item => <small key={item.id}>{item.fromStatus || "新建"} → {item.toStatus} · {item.actor || "未填写操作人"} · {item.note || "无说明"}</small>)}</div>
                </>}
              </div>
            </div>
          </section>
          <section className="workspace-settings deliverable-workbench">
            <div className="section-heading"><h3>审计成果模板与报告草稿</h3><span>{deliverableDrafts.length} 份草稿</span></div>
            {deliverableTemplates.length === 0 ? <button type="button" className="outline-button" onClick={() => void initializeDeliverableTemplate()} disabled={deliverableBusy}>初始化审计成果模板</button> : <>
              <div className="sql-editor-grid">
                <label>成果模板<select value={deliverableTemplateId} onChange={event => setDeliverableTemplateId(event.target.value)}>{deliverableTemplates.map(item => <option key={item.id} value={item.id}>{item.name} · v{item.versionNo} · {item.outputFormat}</option>)}</select></label>
                <label>草稿标题<input value={deliverableTitle} onChange={event => setDeliverableTitle(event.target.value)} maxLength={200} placeholder="例如：银行存款审计工作底稿" /></label>
              </div>
              <label>草稿正文（Markdown）<textarea value={deliverableBody} onChange={event => setDeliverableBody(event.target.value)} rows={6} maxLength={2097152} placeholder="仅整理已核实的事实和证据，审计结论由人员填写并复核。" /></label>
              <div className="sql-editor-grid">
                <label>来源类型<select value={deliverableSourceType} onChange={event => setDeliverableSourceType(event.target.value)}><option value="asset">资料</option><option value="log">检查日志</option><option value="sql">SQL 脚本</option><option value="anomaly">异常事项</option></select></label>
                <label>来源对象 ID<input value={deliverableSourceId} onChange={event => setDeliverableSourceId(event.target.value)} placeholder="项目内记录 ID" /></label>
                <label>来源字段路径<input value={deliverableFieldPath} onChange={event => setDeliverableFieldPath(event.target.value)} maxLength={256} placeholder="例如：record.summary" /></label>
              </div>
              <div className="asset-import-actions"><button type="button" className="outline-button" onClick={() => void createDeliverableDraft()} disabled={deliverableBusy || !deliverableTitle.trim()}>新建可追溯草稿</button><button type="button" className="outline-button" onClick={() => void saveDeliverableDraft()} disabled={deliverableBusy || !selectedDeliverableId}>保存当前草稿</button><button type="button" className="outline-button" onClick={() => void exportDeliverableDraft()} disabled={!selectedDeliverableId}>导出 JSON manifest</button></div>
              <div className="deliverable-draft-list">{deliverableDrafts.map(draft => <button type="button" key={draft.id} className={"deliverable-draft-item " + (selectedDeliverableId === draft.id ? "active" : "")} onClick={() => void selectDeliverableDraft(draft)}><b>{draft.title}</b><small>{draft.status} · 模板版本 v{draft.templateVersion} · {draft.updatedAt}</small></button>)}</div>
              {selectedDeliverableId && <div className="deliverable-review"><b>人工复核流程：{deliverableDrafts.find(item => item.id === selectedDeliverableId)?.status}</b><div className="sql-editor-grid"><label>复核人<input value={deliverableActor} onChange={event => setDeliverableActor(event.target.value)} maxLength={120} /></label><label>复核说明<input value={deliverableNote} onChange={event => setDeliverableNote(event.target.value)} maxLength={2000} /></label></div><div className="asset-import-actions"><button type="button" className="outline-button" onClick={() => void transitionDeliverable("reviewed")} disabled={deliverableBusy}>提交复核</button><button type="button" className="outline-button" onClick={() => void transitionDeliverable("confirmed")} disabled={deliverableBusy}>确认成果</button></div><small>来源快照 {deliverableSources.length} 项</small>{deliverableSources.map(source => <small key={source.id}>{source.sourceType}:{source.sourceId} · {source.fieldPath} · {source.sourceVersion} · SHA-256 {source.sourceSha256.slice(0,12)}…</small>)}</div>}
            </>}
          </section>
          <section className="workspace-settings backup-workbench">
            <div className="section-heading"><h3>项目备份、校验与恢复</h3><span>本地完整性保护</span></div>
            <p>备份采用项目目录包：SQLite 使用一致性快照，项目文件逐项 SHA-256 校验。恢复默认写入新目录，不覆盖现有项目。</p>
            <label>新备份目录（必须不存在）<input value={backupDestination} onChange={event => setBackupDestination(event.target.value)} placeholder="例如：D:\\AuditBackups\\项目A-2026-12-21" /></label>
            <button type="button" className="outline-button" onClick={() => void createProjectBackup()} disabled={backupBusy || !active?.folderPath || !backupDestination.trim()}>{backupBusy ? "处理中…" : "创建完整项目备份"}</button>
            <label>备份目录路径<input value={backupVerifyPath} onChange={event => setBackupVerifyPath(event.target.value)} placeholder="选择或粘贴备份目录路径" /></label>
            <div className="asset-import-actions"><button type="button" className="outline-button" onClick={() => void verifyProjectBackup()} disabled={backupBusy || !backupVerifyPath.trim()}>校验备份完整性</button></div>
            <label>恢复到新项目目录（必须不存在）<input value={restoreDestination} onChange={event => setRestoreDestination(event.target.value)} placeholder="例如：D:\\AuditProjects\\项目A-恢复副本" /></label>
            <button type="button" className="outline-button" onClick={() => void restoreProjectBackup()} disabled={backupBusy || !backupVerifyPath.trim() || !restoreDestination.trim()}>校验并恢复到新目录</button>
            {backupResult && <small>最近备份：{backupResult.backupId} · {backupResult.fileCount} 个文件 · {backupResult.totalBytes.toLocaleString()} bytes · SHA-256 {backupResult.manifestSha256.slice(0,16)}…</small>}
          </section>
          <section className="workspace-settings"><label>SQL 脚本方言<select value={active.dialect || "标准 SQL"} onChange={e => setProjects(items => items.map(p => p.id === active.id ? { ...p, dialect: e.target.value } : p))}>{SQL_DIALECTS.map(d => <option key={d}>{d}</option>)}</select></label><label>项目标签（逗号分隔）<input value={(active.tags || []).join(", ")} placeholder="收入审计, 重点关注, 待复核" onChange={e => setProjects(items => items.map(p => p.id === active.id ? { ...p, tags: e.target.value.split(/[，,]/).map(t => t.trim()).filter(Boolean) } : p))} /></label><div className="tag-cloud">{(active.tags || []).map((tag, i) => <span className={"tag-chip tag-" + (i % 6)} key={tag}>{tag}</span>)}</div></section></> : <>
          <div className="section-heading"><h2>项目概况</h2><span>当前设备 · 本地工作空间</span></div>
          <div className="stat-grid"><article className="stat-card"><div className="stat-icon blue"><FolderKanban size={18} /></div><span>项目总数</span><strong>{projects.length}</strong><small>本机已登记项目</small></article><article className="stat-card"><div className="stat-icon violet"><Archive size={18} /></div><span>已关联项目文件夹</span><strong>{linkedFolders}</strong><small>已配置本地工作目录</small></article><article className="stat-card"><div className="stat-icon amber"><FileSearch size={18} /></div><span>待完成阶段任务</span><strong>{openTasks}</strong><small>按项目驾驶舱任务清单统计</small></article><article className="stat-card"><div className="stat-icon green"><BookOpen size={18} /></div><span>已设置审计期间</span><strong>{scheduledProjects}</strong><small>已填写审计时间范围的项目</small></article></div>
          <div className="section-heading recent-heading"><h2>最近项目</h2><button className="text-button" onClick={() => setShowCreate(true)}>创建第一个项目 <ArrowDownToLine size={14} /></button></div>
          {projects.length === 0 ? <div className="empty-state"><div className="empty-illustration"><FolderKanban size={29} /><span><Plus size={13} /></span></div><h3>从一个审计项目开始</h3><p>创建项目后，即可逐步建立调阅资料、SQL 脚本、检查日志和证据链。</p><button className="outline-button" onClick={() => setShowCreate(true)}><Plus size={16} />新建项目</button></div> : <div className="project-list">{projects.filter(p => p.name.toLowerCase().includes(query.toLowerCase())).map(p => <button key={p.id} className="project-row" onClick={() => setActiveId(p.id)}><div className="project-row-icon"><FolderKanban size={19} /></div><span><b>{p.name}</b><small>本地项目 · 创建于 {p.updated}</small></span><ChevronDown size={16} /></button>)}</div>}
        </>}
        <div className="coming-soon"><div><Braces size={17} /><b>正在搭建审计工作流</b></div><span>资料管理 · SQL 库 · 每日检查 · 异常数据 · 文件地图 · 项目成果</span></div>
      </div>
      <footer className="statusbar"><span><i />本地工作空间</span><span>Audit Project Manager <b>0.1.0</b></span></footer>
    </main>
    {showProfile && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) setShowProfile(false); }}><form className="modal" onSubmit={async e => { e.preventDefault(); const next = { name: profileDraft.name.trim(), employeeNo: profileDraft.employeeNo.trim(), nextFactNumber: profileDraft.employeeNo.trim() === profile.employeeNo ? (profile.nextFactNumber || 1) : 1 }; try { const saved = await invoke<Profile>("save_profile", { profile: next }); setProfile(saved); setProfileDraft(saved); setStoredValue(getStorage(), "apm-profile", JSON.stringify(saved)); setShowProfile(false); } catch (error) { setNotice("保存审计员资料失败：" + String(error)); } }}><div className="modal-top"><div className="modal-icon"><UserRound size={20}/></div><button type="button" className="icon-button" onClick={() => setShowProfile(false)}><X size={18}/></button></div><h2>个人资料</h2><p>用于自动代入项目成果和事实确认书的审计员信息。</p><label className="field-label">姓名</label><input value={profileDraft.name} onChange={e => setProfileDraft(p => ({ ...p, name: e.target.value }))} placeholder="请输入姓名"/><label className="field-label">员工号</label><input value={profileDraft.employeeNo} onChange={e => setProfileDraft(p => ({ ...p, employeeNo: e.target.value }))} placeholder="请输入员工号"/><div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setShowProfile(false)}>取消</button><button type="submit" className="primary-button">保存资料</button></div></form></div>}
    {showSettings && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) setShowSettings(false); }}><div className="modal"><div className="modal-top"><div className="modal-icon"><SlidersHorizontal size={20}/></div><button className="icon-button" onClick={() => setShowSettings(false)}><X size={18}/></button></div><h2>界面显示设置</h2><label className="field-label">界面缩放：{fontScale}%</label><input type="range" min="85" max="150" step="5" value={fontScale} onChange={e => setFontScale(Number(e.target.value))}/><label className="field-label">导入自定义字体（WOFF / WOFF2 / TTF / OTF）</label><input type="file" accept=".woff,.woff2,.ttf,.otf" onChange={async e => { const file = e.target.files?.[0]; if (!file) return; try { const buffer = await file.arrayBuffer(); const face = await new FontFace("AuditCustomFont", buffer).load(); document.fonts.add(face); document.documentElement.style.setProperty("--user-font", "AuditCustomFont"); setFontName("AuditCustomFont"); await saveCustomFont(buffer); setStoredValue(getStorage(), "apm-font-name", "AuditCustomFont"); setNotice("已载入并保存字体：" + file.name); } catch { setNotice("字体载入或保存失败，请检查字体文件后重试。"); } }} /><p className="font-help">支持 WOFF、WOFF2、TTF、OTF。字体文件保存在本机应用 IndexedDB 中。</p><div className="modal-actions"><button className="primary-button" onClick={() => setShowSettings(false)}>完成</button></div></div></div>}
    {previewAsset && active?.folderPath && <OfficePreviewModal projectPath={active.folderPath} relativePath={previewAsset.relativePath} title={previewAsset.originalName} onClose={() => setPreviewAsset(null)} />}
    {showCreate && <div className="modal-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) setShowCreate(false); }}><form className="modal" onSubmit={createProject}><div className="modal-top"><div className="modal-icon"><FolderKanban size={20} /></div><button type="button" className="icon-button" onClick={() => setShowCreate(false)}><X size={18} /></button></div><h2>新建审计项目</h2><p>为本次审计建立独立的工作空间。</p><label className="field-label" htmlFor="project-name">项目名称</label><input id="project-name" autoFocus value={projectName} onChange={(e) => setProjectName(e.target.value)} placeholder="例如：2026 年度专项审计" maxLength={80} /><label className="field-label">项目文件夹</label><div className="folder-picker"><input readOnly value={folderPath} placeholder="请选择项目文件夹" /><button type="button" className="outline-button" onClick={chooseFolder}><FolderOpen size={15}/>选择文件夹</button></div><label className="field-label">审计期间</label><input value={auditPeriod} onChange={e => setAuditPeriod(e.target.value)} placeholder="例如：2026-01-01 至 2026-12-31" /><label className="field-label">SQL 脚本方言</label><select value={dialect} onChange={e => setDialect(e.target.value)}>{SQL_DIALECTS.map(d => <option key={d}>{d}</option>)}</select><label className="field-label">项目标签（逗号分隔）</label><input value={tagsText} onChange={e => setTagsText(e.target.value)} placeholder="收入审计, 重点关注, 待复核" /><div className="tag-cloud">{tagsText.split(/[，,]/).map(t => t.trim()).filter(Boolean).map((t, i) => <span className={"tag-chip tag-" + (i % 6)} key={t}>{t}</span>)}</div><div className="modal-actions"><button type="button" className="subtle-button" onClick={() => setShowCreate(false)}>取消</button><button type="submit" className="primary-button" disabled={!projectName.trim() || !folderPath}><Plus size={16} />创建项目</button></div></form></div>}
  </div>;
}
