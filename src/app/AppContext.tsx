import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import { getStorage, loadActiveProjectId, loadProjects, loadTheme, removeStoredValue, setStoredValue } from "../lib/persistence.js";
import { downloadFactConfirmation } from "../lib/factConfirmation.js";
import { mergeRegistryProjects, resolveActiveProjectId } from "../lib/projectRegistry.js";

export type Theme = "light" | "dark" | "graphite" | "system";
export type EditorTheme = "follow" | "light" | "dark" | "sepia" | "high-contrast";
export type ModuleId = "overview" | "materials" | "sql" | "logs" | "anomalies" | "deliverables" | "map" | "knowledge";
export type TextScaleKey = "md" | "lg" | "xl";
export type QualityViewName = "孤立节点" | "断链" | "版本漂移" | "未决矛盾";
export type HealthIssue = {
  kind: string;
  linkId: string;
  sourceType: string;
  sourceId: string;
  targetType: string;
  targetId: string;
  targetVersionNo: number;
  targetSha256: string;
  currentVersionNo: number;
  currentSha256: string;
  detail: string;
};
export type ProjectHealth = {
  evidenceCompleteness: number;
  versionDriftCount: number;
  brokenOrphanCount: number;
  unresolvedContradictionCount: number;
  brokenLinkCount: number;
  orphanAssetCount: number;
  boundLinkCount: number;
  totalLinkCount: number;
  deliverableTotal: number;
  deliverableComplete: number;
  driftLinks: HealthIssue[];
  brokenLinks: HealthIssue[];
  orphanAssets: HealthIssue[];
  unresolvedContradictions: HealthIssue[];
};

export const ZOOM_LEVELS = [0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5] as const;
export const TEXT_SCALES: Record<TextScaleKey, number> = { md: 1, lg: 1.11, xl: 1.22 };

function nearestZoom(value: number): number {
  return ZOOM_LEVELS.reduce((best, level) => Math.abs(level - value) < Math.abs(best - value) ? level : best, 1);
}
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
export type SqlRunRecord = { id: string; scriptId: string; scriptVersionId: string; runAt: string; executor: string; environment: string; outcome: string; summary: string; note: string };
export type SqlDiagnostic = {
  code: string;
  severity: string;
  line: number;
  column: number;
  statementLine: number;
  snippet: string;
  message: string;
  suggestion: string;
};
type SqlValidationResult = { valid: boolean; checkedBytes: number; issues: string[]; diagnostics?: SqlDiagnostic[] };
type AuditLogRecord = { id: string; logDate: string; title: string; category: string; tags: string[]; bodyMarkdown: string; createdAt: string; updatedAt: string };
type AuditLogTemplateRecord = { id: string; name: string; versionNo: number; templateContent: string; updatedAt: string };
type LogLinkRecord = { sourceType: string; sourceId: string; targetType: string; targetId: string; relationType: string; createdAt: string };
type ReportTemplateRecord = { id: string; name: string; category: string; description: string; bodyMarkdown: string; version: number; builtin: boolean };
type ReportDraftRecord = { id: string; templateId: string; templateVersion: number; title: string; contentMarkdown: string; sourcesJson: string; status: string; preparedBy: string; submittedBy: string; reviewedBy: string; reviewNote: string; sha256: string; createdAt: string; updatedAt: string };
type ReportDraftEvent = { id: string; draftId: string; eventType: string; actor: string; note: string; createdAt: string };
type ExportReceipt = { draftId: string; docxPath: string; xlsxPath: string; markdownPath: string; packagePath: string; manifestSha256: string; fileCount: number };
export type SidecarExportResult = { directory: string; fileCount: number; objectCount: number; linkCount: number; warnings: string[] };
export type EvidencePackResult = { outputDir: string; nodeCount: number; linkCount: number; copiedFiles: number; manifestSha256: string; warnings: string[] };
export type ContradictionParty = { entityType: string; entityId: string; label: string; versionNo: number; sha256: string };
export type ContradictionCard = {
  id: string; linkId: string; conflictType: string; status: string; conclusion: string; owner: string;
  resolvedAt: string | null; createdAt: string; updatedAt: string;
  source: ContradictionParty; target: ContradictionParty; affectedDeliverableIds: string[];
};
export type ContradictionCardInput = { linkId: string; conflictType: string; status: string; conclusion: string; owner: string };
export type DeliverableContradictionGate = { deliverableId: string; canIssue: boolean; unresolvedCount: number; cards: ContradictionCard[] };
export type PromoteLogInput = { logId: string; target: string; title: string; summary: string; actor: string; reason: string };
export type PromoteResult = { targetType: string; targetId: string; targetLabel: string; deriveLinkId: string; backLinkId: string; changeSeq: number | null };
export type CompiledPage = { id: string; kind: string; title: string; summary: string; bodyMarkdown: string; sourceLogId: string; status: string; createdAt: string; updatedAt: string };
export type KnowledgeChange = { seq: number; eventType: string; entityType: string; entityId: string; summary: string; actor: string; reason: string; createdAt: string };
export type SummaryField = { label: string; value: string; pageRef: string };
export type MaterialSummaryInput = { assetId: string; title: string; documentType: string; keyFields: SummaryField[]; entities: string[]; period: string; amount: string; pageRefs: string[]; bodyMarkdown: string; actor: string; reason: string };
export type SummaryConfirmInput = { decision: string; actor: string; reason: string };
export type MaterialSummary = { id: string; assetId: string; title: string; sourceSha256: string; sourcePath: string; documentType: string; keyFields: SummaryField[]; entities: string[]; period: string; amount: string; pageRefs: string[]; bodyMarkdown: string; status: string; confirmedBy: string; confirmedAt: string | null; createdAt: string; updatedAt: string };
export type SummaryCreateResult = { summary: MaterialSummary; deriveLinkId: string; backLinkId: string; changeSeq: number | null };
export type SuspicionInput = { title: string; description: string; sourceRunId: string; raisedBy: string; reason: string };
export type SuspicionRecord = { id: string; suspicionNo: string; title: string; description: string; sourceRunId: string; sourceScriptId: string; sourceVersionId: string; sourceVersionNo: number; sourceSha256: string; status: string; raisedBy: string; anomalyId: string; createdAt: string; updatedAt: string };
export type SuspicionCreateResult = { suspicion: SuspicionRecord; deriveLinkId: string; backLinkId: string; changeSeq: number | null };
export type PromoteSuspicionInput = { title: string; category: string; description: string; occurrenceDate: string; assignedTo: string; actor: string; reason: string };
export type PromoteSuspicionResult = { suspicionId: string; anomalyId: string; issueNumber: string; deriveLinkId: string; backLinkId: string; changeSeq: number | null };
export type TimelineEvent = { id: string; occurredAt: string; eventType: string; entityType: string; entityId: string; title: string; summary: string; actor: string };
export type SqlSnippet = { id: string; title: string; dialect: string; category: string; body: string; createdAt: string; updatedAt: string };
export type SqlSnippetInput = { title: string; dialect: string; category: string; body: string };
export const SUSPICION_STATUSES = ["待核实", "已转异常", "已排除"];
export const TIMELINE_ENTITY_TYPES = ["script", "sql_run", "suspicion", "anomaly", "log", "asset", "deliverable", "compiled", "summary"] as const;
type FontResolution = { requested: string; resolved: string; available: boolean; fallbackHint: string | null };
export const SQL_DIALECTS = ["标准 SQL", "MySQL", "PostgreSQL", "Microsoft SQL Server (T-SQL)", "Oracle SQL / PL/SQL", "SQLite", "达梦 DM SQL", "人大金仓 KingbaseES", "GaussDB SQL", "Hive SQL", "Spark SQL", "ClickHouse SQL", "Snowflake SQL", "BigQuery SQL"];


export type AppState = ReturnType<typeof useAppState>;
const AppContext = createContext<AppState | null>(null);

export function useApp(): AppState {
  const value = useContext(AppContext);
  if (!value) throw new Error("useApp must be used within AppProvider");
  return value;
}

export function AppProvider({ children }: { children: ReactNode }) {
  return <AppContext.Provider value={useAppState()}>{children}</AppContext.Provider>;
}
function useAppState() {
  const [theme, setTheme] = useState<Theme>(() => {
    const saved = loadTheme(getStorage());
    return saved === "light" || saved === "dark" || saved === "graphite" || saved === "system" ? saved : "light";
  });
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
  const [loadingAssets, setLoadingAssets] = useState(false);
  const [selectedAssetId, setSelectedAssetId] = useState("");
  const [assetVersions, setAssetVersions] = useState<AssetVersionRecord[]>([]);
  const [assetVersionComparison, setAssetVersionComparison] = useState<AssetVersionComparison | null>(null);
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
  const [logBusy, setLogBusy] = useState(false);
  const [validatingSql, setValidatingSql] = useState(false);
  const [query, setQuery] = useState("");
  const [assetQuery, setAssetQuery] = useState("");
  const [rebuildingIndex, setRebuildingIndex] = useState(false);
  const [reportTemplates, setReportTemplates] = useState<ReportTemplateRecord[]>([]);
  const [reportTemplateName, setReportTemplateName] = useState("");
  const [reportTemplateVersions, setReportTemplateVersions] = useState<string[]>([]);
  const [reportDrafts, setReportDrafts] = useState<ReportDraftRecord[]>([]);
  const [selectedReportDraftId, setSelectedReportDraftId] = useState("");
  const [reportDraftTitle, setReportDraftTitle] = useState("");
  const [reportTemplateId, setReportTemplateId] = useState("");
  const [reportDraftContent, setReportDraftContent] = useState("");
  const [reportActor, setReportActor] = useState("");
  const [reportReviewActor, setReportReviewActor] = useState("");
  const [reportReviewNote, setReportReviewNote] = useState("");
  const [reportEvents, setReportEvents] = useState<ReportDraftEvent[]>([]);
  const [reportBusy, setReportBusy] = useState(false);
  const [fontResolutions, setFontResolutions] = useState<FontResolution[]>([]);
  const [exportReceipt, setExportReceipt] = useState<ExportReceipt | null>(null);
  const [evidencePackReceipt, setEvidencePackReceipt] = useState<EvidencePackResult | null>(null);
  const [sidecarReceipt, setSidecarReceipt] = useState<SidecarExportResult | null>(null);
  const [profile, setProfile] = useState<Profile>(() => { try { const raw = JSON.parse(getStorage()?.getItem("apm-profile") || "{}"); return { name: typeof raw.name === "string" ? raw.name : "", employeeNo: typeof raw.employeeNo === "string" ? raw.employeeNo : "", nextFactNumber: Number.isInteger(raw.nextFactNumber) && raw.nextFactNumber > 0 ? raw.nextFactNumber : 1 }; } catch { return { name: "", employeeNo: "" }; } });
  const [profileDraft, setProfileDraft] = useState<Profile>(profile);
  const [showProfile, setShowProfile] = useState(false);
  const [exportingFact, setExportingFact] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [pageZoom, setPageZoom] = useState(() => {
    const stored = getStorage()?.getItem("boc-ui-zoom");
    if (stored && Number.isFinite(Number(stored))) {
      const parsed = Number(stored);
      if (parsed >= 0.75 && parsed <= 1.5) return nearestZoom(parsed);
    }
    const legacy = Number(getStorage()?.getItem("apm-font-scale") || "100");
    return nearestZoom(Number.isFinite(legacy) ? legacy / 100 : 1);
  });
  const [textScaleKey, setTextScaleKey] = useState<TextScaleKey>(() => {
    const saved = getStorage()?.getItem("boc-ui-fontsize");
    return saved === "lg" || saved === "xl" ? saved : "md";
  });
  const [visitCount, setVisitCount] = useState(() => {
    const saved = Number(getStorage()?.getItem("boc-ui-visit-count") || "0");
    return Number.isFinite(saved) && saved >= 0 ? Math.floor(saved) : 0;
  });
  const [helpOpen, setHelpOpen] = useState(false);
  const [tourStep, setTourStep] = useState<number | null>(null);
  const [tourDismissed, setTourDismissed] = useState(false);
  const fontScale = Math.round(pageZoom * 100);
  const setFontScale = (percent: number) => setPageZoom(nearestZoom(percent / 100));
  const [auditPeriod, setAuditPeriod] = useState("");
  const [dialect, setDialect] = useState("标准 SQL");
  const [tagsText, setTagsText] = useState("");
  const active = projects.find((p) => p.id === activeId);

  useEffect(() => {
    const resolved = theme === "system"
      ? (window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light")
      : theme;
    document.documentElement.dataset.theme = resolved;
    setStoredValue(getStorage(), "apm-theme", theme);
  }, [theme]);
  useEffect(() => {
    if (theme !== "system") return;
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => { document.documentElement.dataset.theme = media.matches ? "dark" : "light"; };
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, [theme]);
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

  useEffect(() => {
    document.documentElement.style.removeProperty("zoom");
    document.documentElement.style.setProperty("--page-zoom", String(pageZoom));
    setStoredValue(getStorage(), "boc-ui-zoom", String(pageZoom));
    setStoredValue(getStorage(), "apm-font-scale", String(Math.round(pageZoom * 100)));
  }, [pageZoom]);
  useEffect(() => {
    document.documentElement.dataset.fontsize = textScaleKey;
    setStoredValue(getStorage(), "boc-ui-fontsize", textScaleKey);
  }, [textScaleKey]);
  useEffect(() => {
    const next = visitCount + 1;
    setVisitCount(next);
    setStoredValue(getStorage(), "boc-ui-visit-count", String(next));
    if (next === 1 && !tourDismissed) setTourStep(0);
    // 仅记录本次启动的使用次数，不随引导状态重复递增
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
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
    const keyword = assetQuery.trim();
    const request = keyword.length >= 2
      ? invoke<AssetRecord[]>("search_assets", { projectPath: active.folderPath, query: keyword })
      : invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath });
    request
      .then(items => { if (!cancelled) setAssets(items); })
      .catch(error => { if (!cancelled) setNotice("读取资料清单失败：" + String(error)); })
      .finally(() => { if (!cancelled) setLoadingAssets(false); });
    return () => { cancelled = true; };
  }, [active?.folderPath, assetQuery]);

  async function rebuildSearchIndex() {
    if (!active?.folderPath || rebuildingIndex) return;
    if (!window.confirm("将扫描当前项目资料并重建全文检索索引，是否继续？")) return;
    setRebuildingIndex(true);
    try {
      const count = await invoke<number>("rebuild_search_index", { projectPath: active.folderPath });
      setNotice(`检索索引已重建，共索引 ${count} 份资料。`);
    } catch (error) {
      setNotice("重建检索索引失败：" + String(error));
    } finally {
      setRebuildingIndex(false);
    }
  }

  useEffect(() => {
    setSelectedReportDraftId("");
    setReportDraftContent("");
    setReportEvents([]);
    setExportReceipt(null);
    if (!active?.folderPath) { setReportTemplates([]); setReportDrafts([]); return; }
    let cancelled = false;
    (async () => {
      await invoke<number>("ensure_report_builtin_templates", { projectPath: active.folderPath });
      const [templates, drafts] = await Promise.all([
        invoke<ReportTemplateRecord[]>("list_report_templates", { projectPath: active.folderPath }),
        invoke<ReportDraftRecord[]>("list_report_drafts", { projectPath: active.folderPath }),
      ]);
      if (cancelled) return;
      setReportTemplates(templates);
      setReportDrafts(drafts);
      setReportTemplateId(current => current && templates.some(template => template.id === current) ? current : (templates.find(template => template.builtin)?.id || ""));
    })()
      .catch(error => { if (!cancelled) setNotice("读取成果模板与草稿失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [active?.folderPath]);

  useEffect(() => {
    setFontResolutions([]);
    if (!active?.folderPath) return;
    let cancelled = false;
    invoke<FontResolution[]>("report_font_compatibility")
      .then(items => { if (!cancelled) setFontResolutions(items); })
      .catch(() => { /* 字体探测失败不阻断成果编辑 */ });
    return () => { cancelled = true; };
  }, [active?.folderPath]);

  async function refreshReportDrafts(selectId?: string) {
    if (!active?.folderPath) return;
    const drafts = await invoke<ReportDraftRecord[]>("list_report_drafts", { projectPath: active.folderPath });
    setReportDrafts(drafts);
    if (selectId) {
      setSelectedReportDraftId(selectId);
      const selected = drafts.find(draft => draft.id === selectId);
      setReportDraftContent(selected?.contentMarkdown || "");
    }
  }

  async function selectReportDraft(draft: ReportDraftRecord) {
    setSelectedReportDraftId(draft.id);
    setReportDraftContent(draft.contentMarkdown);
    setReportReviewNote(draft.reviewNote || "");
    setExportReceipt(null);
    if (!active?.folderPath) return;
    try {
      setReportEvents(await invoke<ReportDraftEvent[]>("list_report_draft_events", { projectPath: active.folderPath, draftId: draft.id }));
    } catch (error) { setNotice("读取复核记录失败：" + String(error)); }
  }

  async function createReportDraftFromTemplate() {
    if (!active?.folderPath || reportBusy) return;
    const preparedBy = reportActor.trim();
    if (!reportTemplateId || !reportDraftTitle.trim() || !preparedBy) {
      setNotice("请填写成果标题、编制人并选择模板。");
      return;
    }
    setReportBusy(true);
    try {
      const draft = await invoke<ReportDraftRecord>("create_report_draft", {
        projectPath: active.folderPath,
        templateId: reportTemplateId,
        title: reportDraftTitle.trim(),
        preparedBy,
      });
      setReportDraftTitle("");
      await refreshReportDrafts(draft.id);
      setReportReviewNote("");
      setReportEvents(await invoke<ReportDraftEvent[]>("list_report_draft_events", { projectPath: active.folderPath, draftId: draft.id }));
      setNotice("已从模板与真实项目数据生成草稿；结论/金额/意见需人工填写，占位清空前不得确认。");
    } catch (error) { setNotice("生成成果草稿失败：" + String(error)); }
    finally { setReportBusy(false); }
  }

  async function saveReportTemplate() {
    if (!active?.folderPath || reportBusy) return;
    const name = reportTemplateName.trim();
    if (!name) { setNotice("请填写新成果模板名称。"); return; }
    setReportBusy(true);
    try {
      await invoke<ReportTemplateRecord>("save_report_template", {
        projectPath: active.folderPath,
        id: null,
        name,
        category: "自定义",
        description: "",
        bodyMarkdown: reportDraftContent.trim() || "# 审计成果\n\n## 主要发现\n\n## 审计结论\n",
        changeNote: "由当前草稿正文另存",
      });
      setReportTemplateName("");
      setReportTemplates(await invoke<ReportTemplateRecord[]>("list_report_templates", { projectPath: active.folderPath }));
      setNotice("已保存为新的成果模板版本。");
    } catch (error) { setNotice("保存成果模板失败：" + String(error)); }
    finally { setReportBusy(false); }
  }

  async function loadReportTemplateVersions(templateId: string) {
    if (!active?.folderPath || !templateId) { setReportTemplateVersions([]); return; }
    try {
      setReportTemplateVersions(await invoke<string[]>("list_report_template_versions", {
        projectPath: active.folderPath,
        templateId,
      }));
    } catch (error) { setNotice("读取成果模板版本历史失败：" + String(error)); }
  }

  async function runReportAction(action: "update_report_draft" | "confirm_report_draft" | "submit_report_draft" | "reopen_report_draft") {
    if (!active?.folderPath || !selectedReportDraftId || reportBusy) return;
    const actor = reportActor.trim();
    if (!actor) { setNotice("请先填写操作人（编制人）。"); return; }
    setReportBusy(true);
    try {
      if (action === "update_report_draft") {
        await invoke<ReportDraftRecord>(action, { projectPath: active.folderPath, draftId: selectedReportDraftId, contentMarkdown: reportDraftContent, editor: actor });
        setNotice("草稿正文已保存并记录编辑事件。");
      } else {
        if (!window.confirm("确认执行该复核链操作？操作会写入只追加的复核记录。")) return;
        await invoke<ReportDraftRecord>(action, { projectPath: active.folderPath, draftId: selectedReportDraftId, actor });
        setNotice(action === "confirm_report_draft" ? "已确认并冻结草稿正文。" : action === "submit_report_draft" ? "已提交独立复核。" : "已退回草稿状态，可重新修订。");
      }
      await refreshReportDrafts(selectedReportDraftId);
      setReportEvents(await invoke<ReportDraftEvent[]>("list_report_draft_events", { projectPath: active.folderPath, draftId: selectedReportDraftId }));
    } catch (error) { setNotice("操作失败：" + String(error)); }
    finally { setReportBusy(false); }
  }

  async function reviewReportDraft(approve: boolean) {
    if (!active?.folderPath || !selectedReportDraftId || reportBusy) return;
    const reviewer = reportReviewActor.trim();
    if (!reviewer) { setNotice("请填写复核人（不得与编制人/提交人相同）。"); return; }
    if (!window.confirm(approve ? "确认复核通过？通过后方可导出成果包。" : "确认复核驳回？驳回后退回草稿，可修订后重新提交。")) return;
    setReportBusy(true);
    try {
      await invoke<ReportDraftRecord>("review_report_draft", {
        projectPath: active.folderPath,
        draftId: selectedReportDraftId,
        reviewer,
        approve,
        note: reportReviewNote.trim(),
      });
      await refreshReportDrafts(selectedReportDraftId);
      setReportEvents(await invoke<ReportDraftEvent[]>("list_report_draft_events", { projectPath: active.folderPath, draftId: selectedReportDraftId }));
      setNotice(approve ? "复核通过，成果包可导出。" : "已驳回，请退回草稿修订。");
    } catch (error) { setNotice("复核失败：" + String(error)); }
    finally { setReportBusy(false); }
  }

  async function exportReportPackage() {
    if (!active?.folderPath || !selectedReportDraftId || reportBusy) return;
    try {
      const selected = await open({ directory: true, multiple: false, title: "选择成果包导出目录（项目目录之外）" });
      if (typeof selected !== "string" || !selected) return;
      const draft = reportDrafts.find(item => item.id === selectedReportDraftId);
      const stem = (draft?.title || "report").replace(/[\\/:*?"<>|]/g, "_").trim() || "report";
      const outputPath = selected.endsWith("/") ? selected + stem + ".zip" : selected + "/" + stem + ".zip";
      setReportBusy(true);
      const receipt = await invoke<ExportReceipt>("export_report_package", {
        projectPath: active.folderPath,
        draftId: selectedReportDraftId,
        outputPath,
      });
      setExportReceipt(receipt);
      setNotice("成果包已导出，共 " + receipt.fileCount + " 个文件，含逐文件 SHA-256 清单。");
    } catch (error) { setNotice("导出成果包失败：" + String(error)); }
    finally { setReportBusy(false); }
  }

  async function exportSidecars() {
    if (!active?.folderPath) return;
    try {
      const result = await invoke<SidecarExportResult>("export_sidecar_metadata", { projectPath: active.folderPath });
      setSidecarReceipt(result);
      setNotice(`侧车元数据已导出：${result.objectCount} 个对象、${result.linkCount} 条链接、${result.fileCount} 个文件。`);
    } catch (error) { setNotice("导出侧车元数据失败：" + String(error)); }
  }

  async function promoteLogEntry(input: PromoteLogInput) {
    if (!active?.folderPath) return null;
    try {
      const result = await invoke<PromoteResult>("promote_log_entry", { projectPath: active.folderPath, input });
      setNotice(`已提升为${result.targetLabel}（${result.targetId}），建立派生与反向链接；知识变更日志 #${result.changeSeq ?? "-"}。`);
      return result;
    } catch (error) { setNotice("提升日志失败：" + String(error)); return null; }
  }

  async function createMaterialSummary(input: MaterialSummaryInput) {
    if (!active?.folderPath) return null;
    try {
      const result = await invoke<SummaryCreateResult>("create_material_summary", { projectPath: active.folderPath, input });
      setNotice(`已生成资料摘要页「${result.summary.title}」（待人工确认），并与原件建立双向互链；知识变更日志 #${result.changeSeq ?? "-"}。`);
      return result;
    } catch (error) { setNotice("生成资料摘要页失败：" + String(error)); return null; }
  }

  async function listMaterialSummaries(assetId = "") {
    if (!active?.folderPath) return [];
    try {
      return await invoke<MaterialSummary[]>("list_material_summaries", { projectPath: active.folderPath, assetId });
    } catch (error) { setNotice("读取资料摘要页失败：" + String(error)); return []; }
  }

  async function confirmMaterialSummary(summaryId: string, input: SummaryConfirmInput) {
    if (!active?.folderPath) return null;
    try {
      const result = await invoke<MaterialSummary>("confirm_material_summary", { projectPath: active.folderPath, summaryId, input });
      setNotice(`资料摘要页「${result.title}」已人工${result.status}（${result.confirmedBy}）。`);
      return result;
    } catch (error) { setNotice("人工确认资料摘要页失败：" + String(error)); return null; }
  }

  async function createSuspicionItem(input: SuspicionInput) {
    if (!active?.folderPath) return null;
    try {
      const result = await invoke<SuspicionCreateResult>("create_suspicion_item", { projectPath: active.folderPath, input });
      setNotice(`已登记疑点 ${result.suspicion.suspicionNo}「${result.suspicion.title}」，绑定来源 SQL 版本 v${result.suspicion.sourceVersionNo}；知识变更日志 #${result.changeSeq ?? "-"}。`);
      return result;
    } catch (error) { setNotice("登记疑点失败：" + String(error)); return null; }
  }

  async function listSuspicionItems(statusFilter = "") {
    if (!active?.folderPath) return [];
    try {
      return await invoke<SuspicionRecord[]>("list_suspicion_items", { projectPath: active.folderPath, statusFilter });
    } catch (error) { setNotice("读取疑点列表失败：" + String(error)); return []; }
  }

  async function promoteSuspicionToAnomaly(suspicionId: string, input: PromoteSuspicionInput) {
    if (!active?.folderPath) return null;
    try {
      const result = await invoke<PromoteSuspicionResult>("promote_suspicion_to_anomaly", { projectPath: active.folderPath, suspicionId, input });
      setNotice(`疑点已升级为异常 ${result.issueNumber}，自动建立 derive/reference 双向链接；知识变更日志 #${result.changeSeq ?? "-"}。`);
      return result;
    } catch (error) { setNotice("疑点升级为异常失败：" + String(error)); return null; }
  }

  async function getObjectTimeline(entityType: string, entityId: string) {
    if (!active?.folderPath) return [];
    try {
      return await invoke<TimelineEvent[]>("get_object_timeline", { projectPath: active.folderPath, entityType, entityId });
    } catch (error) { setNotice("读取对象时间轴失败：" + String(error)); return []; }
  }

  async function saveSqlSnippet(input: SqlSnippetInput) {
    if (!active?.folderPath) return null;
    try {
      const result = await invoke<SqlSnippet>("save_sql_snippet", { projectPath: active.folderPath, input });
      setNotice(`SQL 片段「${result.title}」已保存。`);
      return result;
    } catch (error) { setNotice("保存 SQL 片段失败：" + String(error)); return null; }
  }

  async function listSqlSnippets(categoryFilter = "") {
    if (!active?.folderPath) return [];
    try {
      return await invoke<SqlSnippet[]>("list_sql_snippets", { projectPath: active.folderPath, categoryFilter });
    } catch (error) { setNotice("读取 SQL 片段库失败：" + String(error)); return []; }
  }

  async function deleteSqlSnippet(snippetId: string) {
    if (!active?.folderPath) return false;
    try {
      return await invoke<boolean>("delete_sql_snippet", { projectPath: active.folderPath, snippetId });
    } catch (error) { setNotice("删除 SQL 片段失败：" + String(error)); return false; }
  }

  async function exportEvidencePack(deliverableId: string, title: string) {
    if (!active?.folderPath || !deliverableId) return;
    try {
      const selected = await open({ directory: true, multiple: false, title: "选择只读证据包父目录（项目目录之外）" });
      if (typeof selected !== "string" || !selected) return;
      const stamp = new Date().toISOString().replace(/[-:T]/g, "").slice(0, 14);
      const stem = ("证据包-" + (title || "成果")).replace(/[\\/:*?"<>|]/g, "_").trim() + "-" + stamp;
      const separator = selected.includes("\\") ? "\\" : "/";
      const tail = selected.endsWith("/") || selected.endsWith("\\") ? "" : separator;
      const outputDir = selected + tail + stem;
      const result = await invoke<EvidencePackResult>("export_evidence_pack", {
        projectPath: active.folderPath,
        deliverableId,
        outputDir,
      });
      setEvidencePackReceipt(result);
      setNotice(`只读证据包已导出：${result.nodeCount} 个节点、${result.linkCount} 条链接、${result.copiedFiles} 份证据副本，含 SHA256SUMS.txt。`);
    } catch (error) { setNotice("导出只读证据包失败：" + String(error)); }
  }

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
    setSelectedAssetIds(current => checked
      ? (current.includes(assetId) ? current : [...current, assetId])
      : current.filter(id => id !== assetId));
  }

  async function applyBulkAssetMetadata() {
    if (!active?.folderPath || selectedAssetIds.length === 0 || bulkAssetBusy) return;
    setBulkAssetBusy(true);
    try {
      const updated = await invoke<number>("bulk_update_asset_metadata", {
        projectPath: active.folderPath,
        assetIds: selectedAssetIds,
        category: bulkAssetCategory,
        tags: bulkAssetTags.split(/[，,]/).map(tag => tag.trim()).filter(Boolean),
      });
      const catalog = await invoke<AssetRecord[]>("list_assets", { projectPath: active.folderPath });
      setAssets(catalog);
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
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = "audit-assets-manifest.json";
      document.body.appendChild(anchor);
      anchor.click();
      anchor.remove();
      URL.revokeObjectURL(url);
      setNotice("资料清单、元数据、版本、重复引用及 SHA-256 manifest 已导出。");
    } catch (error) { setNotice("导出资料清单失败：" + String(error)); }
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
    try {
      const [fresh, links, backlinks] = await Promise.all([
        invoke<AuditLogRecord>("get_audit_log", { projectPath: active.folderPath, logId: record.id }),
        invoke<LogLinkRecord[]>("list_log_links", { projectPath: active.folderPath, logId: record.id }),
        invoke<LogLinkRecord[]>("list_log_backlinks", { projectPath: active.folderPath, targetType: "log", targetId: record.id }),
      ]);
      setLogDate(fresh.logDate);
      setLogTitle(fresh.title);
      setLogCategory(fresh.category);
      setLogTagsText(fresh.tags.join(", "));
      setLogBody(fresh.bodyMarkdown);
      setLogLinks(links);
      setLogBacklinks(backlinks);
    } catch (error) { setNotice("读取日志详情与关联关系失败：" + String(error)); }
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

  async function createSqlScript(dialectOverride?: string) {
    if (!active?.folderPath || sqlBusy) return;
    setSqlBusy(true);
    try {
      const record = await invoke<SqlScriptRecord>("create_sql_script", {
        projectPath: active.folderPath,
        title: sqlTitle,
        dialect: dialectOverride || active.dialect || "标准 SQL",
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

  async function compareAssetVersion(version: AssetVersionRecord) {
    if (!active?.folderPath || !selectedAssetId || !assetVersions[0] || version.versionNo === assetVersions[0].versionNo) return;
    try {
      const comparison = await invoke<AssetVersionComparison>("compare_asset_versions", {
        projectPath: active.folderPath,
        assetId: selectedAssetId,
        fromVersionNo: version.versionNo,
        toVersionNo: assetVersions[0].versionNo,
      });
      setAssetVersionComparison(comparison);
    } catch (error) { setNotice("比较资料版本失败：" + String(error)); }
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

  const [activeModule, setActiveModule] = useState<ModuleId>("overview");
  const [qualityFocus, setQualityFocus] = useState<QualityViewName | null>(null);
  const [editorTheme, setEditorTheme] = useState<EditorTheme>(() => {
    const saved = getStorage()?.getItem("apm-editor-theme");
    return saved === "light" || saved === "dark" || saved === "sepia" || saved === "high-contrast" || saved === "follow" ? saved : "follow";
  });
  const [editorFontSize, setEditorFontSize] = useState(() => {
    const saved = Number(getStorage()?.getItem("apm-editor-font-size") || "14");
    return Number.isFinite(saved) ? Math.min(20, Math.max(14, saved)) : 14;
  });
  const [editorLineHeight, setEditorLineHeight] = useState(() => {
    const saved = Number(getStorage()?.getItem("apm-editor-line-height") || "1.6");
    return Number.isFinite(saved) ? Math.min(2.0, Math.max(1.4, saved)) : 1.6;
  });
  const [drawer, setDrawer] = useState<ReactNode>(null);
  const [commandOpen, setCommandOpen] = useState(false);
  const [listPaneCollapsed, setListPaneCollapsed] = useState(false);
  const [editorThemeResolved, setEditorThemeResolved] = useState<"light" | "dark" | "sepia" | "high-contrast">("light");

  useEffect(() => {
    const resolved = editorTheme === "follow"
      ? (document.documentElement.dataset.theme === "light" ? "light" : "dark")
      : editorTheme;
    setEditorThemeResolved(resolved);
    document.documentElement.dataset.editorTheme = resolved;
    document.documentElement.style.setProperty("--editor-font-size", `calc(${editorFontSize}px * var(--text-scale))`);
    document.documentElement.style.setProperty("--editor-line-height", String(editorLineHeight));
    document.documentElement.style.setProperty("--editor-line-height-px", Math.round(editorFontSize * TEXT_SCALES[textScaleKey] * editorLineHeight) + "px");
    setStoredValue(getStorage(), "apm-editor-theme", editorTheme);
    setStoredValue(getStorage(), "apm-editor-font-size", String(editorFontSize));
    setStoredValue(getStorage(), "apm-editor-line-height", String(editorLineHeight));
  }, [editorTheme, editorFontSize, editorLineHeight, theme, textScaleKey]);

  useEffect(() => {
    let wheelAcc = 0;
    let wheelTimer: ReturnType<typeof setTimeout> | null = null;
    const stepZoom = (dir: 1 | -1) => {
      setPageZoom(prev => {
        const idx = ZOOM_LEVELS.indexOf(prev as typeof ZOOM_LEVELS[number]);
        const next = Math.min(ZOOM_LEVELS.length - 1, Math.max(0, (idx < 0 ? 3 : idx) + dir));
        return ZOOM_LEVELS[next];
      });
    };
    const onWheel = (event: WheelEvent) => {
      if (!event.ctrlKey && !event.metaKey) return;
      event.preventDefault();
      wheelAcc += event.deltaY;
      if (wheelTimer) clearTimeout(wheelTimer);
      wheelTimer = setTimeout(() => { wheelAcc = 0; }, 120);
      if (Math.abs(wheelAcc) < 12) return;
      stepZoom(wheelAcc < 0 ? 1 : -1);
      wheelAcc = 0;
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.ctrlKey && !event.metaKey) return;
      const key = event.key;
      if (key === "=" || key === "+") { event.preventDefault(); stepZoom(1); }
      else if (key === "-" || key === "_") { event.preventDefault(); stepZoom(-1); }
      else if (key === "0") { event.preventDefault(); setPageZoom(1); }
    };
    window.addEventListener("wheel", onWheel, { passive: false });
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("wheel", onWheel);
      window.removeEventListener("keydown", onKeyDown);
      if (wheelTimer) clearTimeout(wheelTimer);
    };
  }, []);

  useEffect(() => {
    if (!drawer) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setDrawer(null);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [drawer]);

  useEffect(() => {
    setDrawer(null);
  }, [activeModule]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setCommandOpen(current => !current);
      } else if (event.key === "Escape") {
        setCommandOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return {
    active,
    SQL_DIALECTS,
    theme,
    setTheme,
    projects,
    setProjects,
    activeId,
    setActiveId,
    registryLoaded,
    setRegistryLoaded,
    registeredProjectIds,
    setRegisteredProjectIds,
    showCreate,
    setShowCreate,
    projectName,
    setProjectName,
    folderPath,
    setFolderPath,
    notice,
    setNotice,
    assetCategory,
    setAssetCategory,
    duplicatePolicy,
    setDuplicatePolicy,
    importingAssets,
    setImportingAssets,
    assetImportSummary,
    setAssetImportSummary,
    assets,
    setAssets,
    previewAsset,
    setPreviewAsset,
    selectedAssetIds,
    setSelectedAssetIds,
    bulkAssetCategory,
    setBulkAssetCategory,
    bulkAssetTags,
    setBulkAssetTags,
    bulkAssetBusy,
    setBulkAssetBusy,
    loadingAssets,
    setLoadingAssets,
    selectedAssetId,
    setSelectedAssetId,
    assetVersions,
    setAssetVersions,
    assetVersionComparison,
    setAssetVersionComparison,
    assetReferences,
    setAssetReferences,
    loadingAssetVersions,
    setLoadingAssetVersions,
    addingAssetVersion,
    setAddingAssetVersion,
    assetVersionNote,
    setAssetVersionNote,
    assetMetadataId,
    setAssetMetadataId,
    assetMetadataDraft,
    setAssetMetadataDraft,
    savingAssetMetadata,
    setSavingAssetMetadata,
    sqlScripts,
    setSqlScripts,
    selectedSqlScriptId,
    setSelectedSqlScriptId,
    sqlVersions,
    setSqlVersions,
    selectedSqlVersionId,
    setSelectedSqlVersionId,
    sqlRuns,
    setSqlRuns,
    sqlTitle,
    setSqlTitle,
    sqlCategory,
    setSqlCategory,
    sqlContent,
    setSqlContent,
    sqlChangeNote,
    setSqlChangeNote,
    sqlRunAt,
    setSqlRunAt,
    sqlExecutor,
    setSqlExecutor,
    sqlEnvironment,
    setSqlEnvironment,
    sqlOutcome,
    setSqlOutcome,
    sqlRunSummary,
    setSqlRunSummary,
    sqlRunNote,
    setSqlRunNote,
    sqlBusy,
    setSqlBusy,
    sqlValidation,
    setSqlValidation,
    auditLogs,
    setAuditLogs,
    logTemplates,
    setLogTemplates,
    selectedLogTemplateId,
    setSelectedLogTemplateId,
    logTemplateName,
    setLogTemplateName,
    selectedLogId,
    setSelectedLogId,
    logDate,
    setLogDate,
    logTitle,
    setLogTitle,
    logCategory,
    setLogCategory,
    logTagsText,
    setLogTagsText,
    logBody,
    setLogBody,
    logSearch,
    setLogSearch,
    logLinks,
    setLogLinks,
    logBacklinks,
    setLogBacklinks,
    logBusy,
    setLogBusy,
    validatingSql,
    setValidatingSql,
    query,
    setQuery,
    assetQuery,
    setAssetQuery,
    rebuildingIndex,
    setRebuildingIndex,
    reportTemplates,
    setReportTemplates,
    reportTemplateName,
    setReportTemplateName,
    reportTemplateVersions,
    setReportTemplateVersions,
    reportDrafts,
    setReportDrafts,
    selectedReportDraftId,
    setSelectedReportDraftId,
    reportDraftTitle,
    setReportDraftTitle,
    reportTemplateId,
    setReportTemplateId,
    reportDraftContent,
    setReportDraftContent,
    reportActor,
    setReportActor,
    reportReviewActor,
    setReportReviewActor,
    reportReviewNote,
    setReportReviewNote,
    reportEvents,
    setReportEvents,
    reportBusy,
    setReportBusy,
    fontResolutions,
    setFontResolutions,
    exportReceipt,
    setExportReceipt,
    evidencePackReceipt,
    setEvidencePackReceipt,
    sidecarReceipt,
    setSidecarReceipt,
    profile,
    setProfile,
    profileDraft,
    setProfileDraft,
    showProfile,
    setShowProfile,
    exportingFact,
    setExportingFact,
    showSettings,
    setShowSettings,
    fontScale,
    setFontScale,
    pageZoom,
    setPageZoom,
    textScaleKey,
    setTextScaleKey,
    visitCount,
    setVisitCount,
    helpOpen,
    setHelpOpen,
    tourStep,
    setTourStep,
    tourDismissed,
    setTourDismissed,
    auditPeriod,
    setAuditPeriod,
    dialect,
    setDialect,
    tagsText,
    setTagsText,
    rebuildSearchIndex,
    refreshReportDrafts,
    selectReportDraft,
    createReportDraftFromTemplate,
    saveReportTemplate,
    loadReportTemplateVersions,
    runReportAction,
    reviewReportDraft,
    exportReportPackage,
    exportSidecars,
    exportEvidencePack,
    promoteLogEntry,
    createMaterialSummary,
    listMaterialSummaries,
    confirmMaterialSummary,
    createSuspicionItem,
    listSuspicionItems,
    promoteSuspicionToAnomaly,
    getObjectTimeline,
    saveSqlSnippet,
    listSqlSnippets,
    deleteSqlSnippet,
    chooseFolder,
    openProject,
    toggleAssetSelection,
    applyBulkAssetMetadata,
    exportAssetCatalog,
    importAssets,
    validateSqlDraft,
    openAssetMetadata,
    saveAssetMetadata,
    selectAuditLog,
    resetAuditLogDraft,
    applyLogTemplate,
    saveCurrentLogAsTemplate,
    saveAuditLog,
    createSqlScript,
    saveSqlVersion,
    saveManualSqlRun,
    importAssetDirectory,
    openAssetVersions,
    addAssetVersion,
    compareAssetVersion,
    restoreAssetVersion,
    toggleStageTask,
    exportFactConfirmation,
    createProject,
    activeModule,
    setActiveModule,
    qualityFocus,
    setQualityFocus,
    editorTheme,
    setEditorTheme,
    editorThemeResolved,
    editorFontSize,
    setEditorFontSize,
    editorLineHeight,
    setEditorLineHeight,
    drawer,
    setDrawer,
    commandOpen,
    setCommandOpen,
    listPaneCollapsed,
    setListPaneCollapsed,
  };
}
