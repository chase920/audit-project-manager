import { useEffect, useState } from "react";
import { Download, Eye, FileText, Layers, Plus, ShieldCheck } from "lucide-react";
import { useApp, type MaterialSummary, type SummaryField } from "../app/AppContext";
import Dropdown from "../components/Dropdown";

const CATEGORY_OPTIONS = [
  { value: "未分类", label: "未分类" },
  { value: "公共", label: "公共资料" },
  { value: "公共资料", label: "公共资料" },
  { value: "专门", label: "专门资料" },
  { value: "专门资料", label: "专门资料" },
];
const SUMMARY_TYPES = ["合同", "报表", "事实确认书", "其他"];

function parseKeyFields(text: string): { fields: SummaryField[]; error: string } {
  const fields: SummaryField[] = [];
  for (const line of text.split(/\r?\n/).map(item => item.trim()).filter(Boolean)) {
    const [main, pagePart] = line.split(/\s*@\s*/);
    const splitAt = main.indexOf(":");
    const fullColonAt = main.indexOf("：");
    const index = splitAt >= 0 ? splitAt : fullColonAt;
    if (index <= 0) {
      return { fields: [], error: `关键字段「${line}」格式应为「字段名: 值 @ 页码」。` };
    }
    const label = main.slice(0, index).trim();
    const value = main.slice(index + 1).trim();
    if (!label || !value) {
      return { fields: [], error: `关键字段「${line}」缺少字段名或值。` };
    }
    fields.push({ label, value, pageRef: (pagePart || "").trim() });
  }
  return { fields, error: "" };
}

export default function MaterialsView() {
  const app = useApp();
  const [categoryFilter, setCategoryFilter] = useState("全部");
  const [summaryAssetId, setSummaryAssetId] = useState("");
  const [summaryTitle, setSummaryTitle] = useState("");
  const [summaryDocType, setSummaryDocType] = useState("合同");
  const [summaryPeriod, setSummaryPeriod] = useState("");
  const [summaryAmount, setSummaryAmount] = useState("");
  const [summaryEntities, setSummaryEntities] = useState("");
  const [summaryPageRefs, setSummaryPageRefs] = useState("");
  const [summaryFieldsText, setSummaryFieldsText] = useState("");
  const [summaryBody, setSummaryBody] = useState("");
  const [summaryActor, setSummaryActor] = useState("");
  const [summaryReason, setSummaryReason] = useState("");
  const [confirmActor, setConfirmActor] = useState("");
  const [confirmReason, setConfirmReason] = useState("");
  const [summaries, setSummaries] = useState<MaterialSummary[]>([]);
  const [summaryBusy, setSummaryBusy] = useState(false);
  const [confirmingId, setConfirmingId] = useState("");
  const [summaryError, setSummaryError] = useState("");

  const effectiveSummaryAssetId = summaryAssetId || app.selectedAssetId || app.assets[0]?.id || "";
  const assets = app.assets.filter(item => categoryFilter === "全部" || item.category === categoryFilter || (categoryFilter === "公共资料" && item.category === "公共"));

  async function loadSummaries(assetId: string) {
    setSummaries(await app.listMaterialSummaries(assetId));
  }

  useEffect(() => {
    if (effectiveSummaryAssetId && app.active?.folderPath) {
      void loadSummaries(effectiveSummaryAssetId);
    }
  }, [effectiveSummaryAssetId, app.active?.folderPath]);

  async function createSummary() {
    if (!effectiveSummaryAssetId) return;
    const parsed = parseKeyFields(summaryFieldsText);
    if (parsed.error) { setSummaryError(parsed.error); return; }
    setSummaryError("");
    setSummaryBusy(true);
    try {
      const result = await app.createMaterialSummary({
        assetId: effectiveSummaryAssetId,
        title: summaryTitle,
        documentType: summaryDocType,
        keyFields: parsed.fields,
        entities: summaryEntities.split(/[，,;；]/).map(item => item.trim()).filter(Boolean),
        period: summaryPeriod,
        amount: summaryAmount,
        pageRefs: summaryPageRefs.split(/[，,;；]/).map(item => item.trim()).filter(Boolean),
        bodyMarkdown: summaryBody,
        actor: summaryActor,
        reason: summaryReason,
      });
      if (result) {
        setSummaryTitle("");
        setSummaryFieldsText("");
        setSummaryEntities("");
        setSummaryPeriod("");
        setSummaryAmount("");
        setSummaryPageRefs("");
        setSummaryBody("");
        setSummaryReason("");
        await loadSummaries(effectiveSummaryAssetId);
      }
    } finally { setSummaryBusy(false); }
  }

  async function confirmSummary(summary: MaterialSummary, decision: string) {
    if (!confirmActor.trim()) { setSummaryError("请填写人工确认人。"); return; }
    setSummaryError("");
    setConfirmingId(summary.id);
    try {
      const result = await app.confirmMaterialSummary(summary.id, { decision, actor: confirmActor, reason: confirmReason });
      if (result) await loadSummaries(effectiveSummaryAssetId);
    } finally { setConfirmingId(""); }
  }

  const openDrawer = (asset: typeof app.assets[number]) => {
    app.setDrawer(<>
      <div className="drawer-head"><h3>{asset.originalName}</h3></div>
      <div className="drawer-body">
        <dl className="kv">
          <dt>分类</dt><dd>{asset.category}</dd>
          <dt>类型</dt><dd>{asset.mediaType || "未知类型"}</dd>
          <dt>大小</dt><dd>{(asset.sizeBytes / 1024).toFixed(1)} KB</dd>
          <dt>版本</dt><dd>{asset.versionCount} 个</dd>
          <dt>来源引用</dt><dd>{asset.duplicateReferenceCount} 条</dd>
          <dt>导入时间</dt><dd>{asset.importedAt}</dd>
          <dt>SHA-256</dt><dd className="mono">{asset.sha256}</dd>
        </dl>
        <div className="drawer-sec">可用操作</div>
        <div className="wb-actions">
          <button type="button" className="btn btn-secondary" onClick={() => void app.openAssetVersions(asset)}>查看版本历史</button>
          <button type="button" className="btn btn-secondary" onClick={() => void app.openAssetMetadata(asset)}>维护元数据</button>
          {/\.(docx|xlsx|pptx|pdf|ofd|7z|zip|txt|md|csv|json|sql)$/i.test(asset.originalName) && <button type="button" className="btn btn-secondary" onClick={() => app.setPreviewAsset(asset)}>在线预览</button>}
        </div>
        <div className="drawer-sec">双向链接语法</div>
        <p className="caption">在检查日志中写入 <code>{"[[asset:" + asset.id + "|" + asset.originalName + "]]"}</code> 即可建立双向引用。</p>
      </div>
    </>);
  };

  return <>
    <section className="list-pane" aria-label="资料列表">
      <div className="list-head">
        <h2>调阅资料</h2>
        <div className="filter-row">
          {["全部", "公共", "专门", "未分类"].map(c => <button type="button" key={c} className={"chip " + (categoryFilter === c ? "active" : "")} onClick={() => setCategoryFilter(c)}>{c}</button>)}
        </div>
        <div className="filter-row">
          <input value={app.assetQuery} onChange={e => app.setAssetQuery(e.target.value)} placeholder="检索资料（2 字起）" aria-label="检索资料" style={{ width: "100%" }} />
        </div>
        <div className="filter-row">
          <button type="button" className="btn btn-primary" onClick={() => void app.importAssets()} disabled={app.importingAssets || !app.active?.folderPath}><Plus size={16} strokeWidth={1.75} />{app.importingAssets ? "导入中…" : "导入文件"}</button>
          <button type="button" className="btn btn-secondary" onClick={() => void app.importAssetDirectory()} disabled={app.importingAssets || !app.active?.folderPath}>导入目录</button>
        </div>
      </div>
      <div className="list-scroll">
        {assets.length === 0 ? <p className="list-empty">{app.loadingAssets ? "正在加载资料…" : "尚无资料，可导入 Word / Excel / PDF / OFD / ZIP / 7Z 等文件。"}</p> :
          <div className="wb-list">{assets.map(asset => <div key={asset.id} className={"list-item " + (app.selectedAssetId === asset.id ? "active" : "")}>
            <input type="checkbox" aria-label={"选择资料 " + asset.originalName} checked={app.selectedAssetIds.includes(asset.id)} onChange={e => app.toggleAssetSelection(asset.id, e.target.checked)} />
            <button type="button" style={{ flex: 1, minWidth: 0, textAlign: "left" }} onClick={() => void app.openAssetVersions(asset)}>
              <span className="li-title"><FileText size={16} strokeWidth={1.75} />{asset.originalName}</span>
              <span className="li-meta">{asset.category} · {(asset.sizeBytes / 1024).toFixed(1)} KB · {asset.versionCount} 个版本</span>
              <span className="li-sub"><span className="badge badge-muted">SHA {asset.sha256.slice(0, 8)}</span></span>
            </button>
            <button type="button" className="btn btn-ghost" title="查看资料详情" onClick={() => openDrawer(asset)}><Eye size={16} strokeWidth={1.75} /></button>
          </div>)}</div>}
      </div>
    </section>

    <main className="content" aria-label="调阅资料内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>调阅资料</h1><p>原始文件按 SHA-256 保存；相同内容识别为重复资料，不重复复制。支持公共 / 专门归类与版本追溯。</p></div>
          <div className="page-actions">
            <button type="button" className="btn btn-secondary" onClick={() => void app.rebuildSearchIndex()} disabled={app.rebuildingIndex || !app.active?.folderPath}>{app.rebuildingIndex ? "正在重建…" : "重建检索索引"}</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.exportAssetCatalog()} disabled={app.assets.length === 0}><Download size={16} strokeWidth={1.75} />导出资料清单</button>
          </div>
        </div>

        <section className="panel">
          <div className="panel-title"><h3>导入设置</h3><span>本地只读入库 · 不上传</span></div>
          <div className="form-grid">
            <label>资料分类
              <Dropdown value={app.assetCategory} ariaLabel="资料分类"
                options={[{ value: "未分类", label: "未分类" }, { value: "公共", label: "公共资料" }, { value: "专门", label: "专门资料" }]}
                onChange={app.setAssetCategory} />
            </label>
            <label>重复资料处理
              <Dropdown value={app.duplicatePolicy} ariaLabel="重复资料处理"
                options={[{ value: "skip", label: "跳过重复资料" }, { value: "reference", label: "建立来源引用（不复制文件）" }]}
                onChange={value => app.setDuplicatePolicy(value as "skip" | "reference")} />
            </label>
          </div>
          {app.assetImportSummary && <p className="caption" role="status">{app.assetImportSummary}</p>}
        </section>

        <h3 className="section-title">资料清单 <span className="caption">共 {app.assets.length} 份</span></h3>
        <section className="panel">
          <div className="inline-row">
            <span className="caption">已选 {app.selectedAssetIds.length} 份</span>
            <Dropdown value={app.bulkAssetCategory} ariaLabel="批量资料分类"
              options={[{ value: "未分类", label: "未分类" }, { value: "公共", label: "公共资料" }, { value: "专门", label: "专门资料" }]}
              onChange={app.setBulkAssetCategory} />
            <input value={app.bulkAssetTags} onChange={e => app.setBulkAssetTags(e.target.value)} placeholder="批量标签，逗号分隔" />
            <button type="button" className="btn btn-secondary" onClick={() => void app.applyBulkAssetMetadata()} disabled={app.bulkAssetBusy || app.selectedAssetIds.length === 0}>批量应用分类和标签</button>
          </div>
          {app.assets.length === 0 ? <p className="caption">尚无导入资料。导入后将在此显示原件信息和版本数量。</p> :
            <div className="row-list">{app.assets.map(asset => <div className="row-item" key={asset.id}>
              <input type="checkbox" aria-label={"选择资料 " + asset.originalName} checked={app.selectedAssetIds.includes(asset.id)} onChange={e => app.toggleAssetSelection(asset.id, e.target.checked)} />
              <div>
                <div className="row-name">{asset.originalName}</div>
                <div className="row-meta">{asset.mediaType || "未知类型"} · {(asset.sizeBytes / 1024).toFixed(1)} KB · {asset.category} · {asset.versionCount} 个版本 · {asset.duplicateReferenceCount} 条来源引用 · <span className="mono">SHA-256 {asset.sha256.slice(0, 12)}…</span></div>
              </div>
              <div className="row-actions">
                <button type="button" className="btn btn-secondary" onClick={() => app.setPreviewAsset(asset)} disabled={!/\.(docx|xlsx|pptx|pdf|ofd|7z|zip|txt|md|csv|json|sql)$/i.test(asset.originalName)}>预览</button>
                <button type="button" className="btn btn-secondary" onClick={() => void app.openAssetMetadata(asset)}>维护信息</button>
                <button type="button" className="btn btn-secondary" onClick={() => void app.openAssetVersions(asset)}>版本管理</button>
              </div>
            </div>)}</div>}
        </section>

        {app.selectedAssetId && <section className="panel">
          <div className="panel-title"><h3><Layers size={16} strokeWidth={1.75} /> 版本历史：{app.assets.find(item => item.id === app.selectedAssetId)?.originalName || ""}</h3>
            <button type="button" className="btn btn-ghost" onClick={() => { app.setSelectedAssetId(""); app.setAssetVersions([]); app.setAssetReferences([]); }}>收起</button>
          </div>
          {app.loadingAssetVersions ? <p className="caption">正在读取版本历史…</p> : app.assetVersions.length === 0 ? <p className="caption">尚无版本记录。</p> :
            <div className="row-list">{app.assetVersions.map(version => <div className="row-item" key={version.id}>
              <span className="badge badge-info">v{version.versionNo}</span>
              <div><div className="row-name">{version.note || "无备注"}</div><div className="row-meta">{(version.sizeBytes / 1024).toFixed(1)} KB · <span className="mono">SHA-256 {version.sha256.slice(0, 16)}…</span></div></div>
              {version.versionNo !== app.assetVersions[0]?.versionNo && <div className="row-actions">
                <button type="button" className="btn btn-secondary" onClick={() => void app.compareAssetVersion(version)}>与最新版本比较</button>
                <button type="button" className="btn btn-secondary" onClick={() => void app.restoreAssetVersion(version)}>恢复为新版本</button>
              </div>}
            </div>)}</div>}
          {app.assetVersionComparison && <div className="card-sub" style={{ marginTop: 12 }}>
            <div className="panel-title"><b>v{app.assetVersionComparison.fromVersionNo} 与 v{app.assetVersionComparison.toVersionNo} 比较</b>
              <button type="button" className="btn btn-ghost" onClick={() => app.setAssetVersionComparison(null)}>关闭</button>
            </div>
            <p className="caption">{app.assetVersionComparison.sameContent ? "文件内容相同" : "旧版本 " + (app.assetVersionComparison.fromSizeBytes / 1024).toFixed(1) + " KB · 新版本 " + (app.assetVersionComparison.toSizeBytes / 1024).toFixed(1) + " KB"}</p>
            {app.assetVersionComparison.textComparable ? <>
              <p className="caption">新增 {app.assetVersionComparison.addedLines} 行 · 删除 {app.assetVersionComparison.removedLines} 行</p>
              {app.assetVersionComparison.diffPreview.map((line, index) => <pre className="wb-diff-line" key={index}>{line}</pre>)}
            </> : <p className="caption">文件为二进制或超过 1 MiB，仅提供 SHA-256 和文件大小比较。</p>}
          </div>}
          {app.assetReferences.length > 0 && <div className="card-sub" style={{ marginTop: 12 }}>
            <b>重复来源引用（不重复存储文件）</b>
            {app.assetReferences.map(ref => <div key={ref.id} className="tl-item"><div className="tl-body"><strong>{ref.sourceName}</strong><div className="caption">{ref.sourcePath}</div></div></div>)}
          </div>}
          <div className="inline-row" style={{ marginTop: 12 }}>
            <input value={app.assetVersionNote} onChange={e => app.setAssetVersionNote(e.target.value)} placeholder="版本说明（例如：补充银行流水）" maxLength={200} />
            <button type="button" className="btn btn-secondary" onClick={() => void app.addAssetVersion()} disabled={app.addingAssetVersion}>{app.addingAssetVersion ? "正在保存…" : "选择文件并新增版本"}</button>
          </div>
        </section>}

        {app.assetMetadataId && <section className="panel">
          <div className="panel-title"><h3>资料元数据维护</h3><button type="button" className="btn btn-ghost" onClick={() => app.setAssetMetadataId("")}>收起</button></div>
          <div className="form-grid">
            <label>资料分类<Dropdown value={app.assetMetadataDraft.category} ariaLabel="资料分类"
              options={CATEGORY_OPTIONS}
              onChange={value => app.setAssetMetadataDraft(v => ({ ...v, category: value }))} /></label>
            <label>标签（逗号分隔）<input value={app.assetMetadataDraft.tags.join(", ")} onChange={e => app.setAssetMetadataDraft(v => ({ ...v, tags: e.target.value.split(/[，,]/).map(t => t.trim()).filter(Boolean) }))} placeholder="重点、资金、合同" /></label>
            <label>资料来源<input value={app.assetMetadataDraft.source} onChange={e => app.setAssetMetadataDraft(v => ({ ...v, source: e.target.value }))} maxLength={160} placeholder="例如：被审计单位提供" /></label>
            <label>来源日期<input value={app.assetMetadataDraft.sourceDate} onChange={e => app.setAssetMetadataDraft(v => ({ ...v, sourceDate: e.target.value }))} maxLength={40} placeholder="例如：2026-12-20" /></label>
            <label>责任人<input value={app.assetMetadataDraft.responsible} onChange={e => app.setAssetMetadataDraft(v => ({ ...v, responsible: e.target.value }))} maxLength={120} /></label>
          </div>
          <label className="field-label">备注<textarea value={app.assetMetadataDraft.note} onChange={e => app.setAssetMetadataDraft(v => ({ ...v, note: e.target.value }))} rows={3} maxLength={2000} /></label>
          <button type="button" className="btn btn-secondary" onClick={() => void app.saveAssetMetadata()} disabled={app.savingAssetMetadata}>{app.savingAssetMetadata ? "正在保存…" : "保存资料元数据"}</button>
        </section>}
        <section className="panel">
          <div className="panel-title"><h3>资料摘要页（FR-1.7）</h3><span>AI 生成 · 待人工确认 · 仅事实提取与结构化</span></div>
          <p className="caption">对高频资料（合同、报表、事实确认书）生成编译摘要页：记录来源指纹、关键字段、涉及主体/期间/金额与原文页码定位；<strong>不下审计结论，须人工确认后生效</strong>；摘要页与原件双向互链。</p>
          <div className="inline-row">
            <Dropdown value={effectiveSummaryAssetId} ariaLabel="选择摘要来源资料"
              options={[{ value: "", label: "选择来源资料" }, ...app.assets.map(asset => ({ value: asset.id, label: `${asset.originalName}（SHA ${asset.sha256.slice(0, 8)}）` }))]}
              onChange={value => { setSummaryAssetId(value); app.setSelectedAssetId(value); }} />
            <button type="button" className="btn btn-secondary" disabled={!effectiveSummaryAssetId} onClick={() => void loadSummaries(effectiveSummaryAssetId)}>刷新摘要页</button>
          </div>
          <div className="form-grid">
            <label>摘要页标题<input value={summaryTitle} onChange={e => setSummaryTitle(e.target.value)} maxLength={120} placeholder="例如：采购合同事实摘要" /></label>
            <label>资料类型<Dropdown value={summaryDocType} ariaLabel="资料摘要类型"
              options={SUMMARY_TYPES.map(type => ({ value: type, label: type }))}
              onChange={setSummaryDocType} /></label>
            <label>涉及期间<input value={summaryPeriod} onChange={e => setSummaryPeriod(e.target.value)} maxLength={100} placeholder="例如：2026 年度" /></label>
            <label>涉及金额<input value={summaryAmount} onChange={e => setSummaryAmount(e.target.value)} maxLength={100} placeholder="例如：100 万元" /></label>
            <label>涉及主体（逗号分隔）<input value={summaryEntities} onChange={e => setSummaryEntities(e.target.value)} placeholder="甲方公司，乙方公司" /></label>
            <label>原文页码定位（逗号分隔）<input value={summaryPageRefs} onChange={e => setSummaryPageRefs(e.target.value)} placeholder="第1页，附件二第3页" /></label>
            <label>录入人<input value={summaryActor} onChange={e => setSummaryActor(e.target.value)} maxLength={60} placeholder="操作人" /></label>
            <label>录入理由<input value={summaryReason} onChange={e => setSummaryReason(e.target.value)} maxLength={500} placeholder="事实结构化来源说明" /></label>
          </div>
          <label className="field-label">关键字段（每行一条：字段名: 值 @ 页码）</label>
          <textarea className="wb-field" rows={3} value={summaryFieldsText} onChange={e => setSummaryFieldsText(e.target.value)} placeholder={"合同金额: 100万元 @ 第2页\n签署日期: 2026-03-01 @ 第5页"} />
          <label className="field-label">事实摘要正文（Markdown，仅记录事实与页码定位）</label>
          <textarea className="wb-field" rows={5} value={summaryBody} onChange={e => setSummaryBody(e.target.value)} maxLength={8000} placeholder="仅记录可核对的事实字段与原文页码，不写审计判断或结论。" />
          {summaryError && <p className="caption" role="alert">{summaryError}</p>}
          <button type="button" className="btn btn-primary" disabled={summaryBusy || !effectiveSummaryAssetId || !summaryTitle.trim()} onClick={() => void createSummary()}>{summaryBusy ? "正在生成…" : "生成事实摘要页"}</button>
          <div className="inline-row" style={{ marginTop: 12 }}>
            <input value={confirmActor} onChange={e => setConfirmActor(e.target.value)} maxLength={60} placeholder="人工确认人" />
            <input value={confirmReason} onChange={e => setConfirmReason(e.target.value)} maxLength={500} placeholder="确认或驳回理由" />
          </div>
          {summaries.length === 0 ? <p className="caption">该资料尚无摘要页。</p> :
            <div className="row-list">{summaries.map(summary => <div className="row-item" key={summary.id}>
              <div>
                <div className="row-name">{summary.title} <span className="badge badge-muted">{summary.status}</span>{summary.status === "待人工确认" && <span className="badge badge-info">AI 生成 · 待人工确认</span>}</div>
                <div className="row-meta">{summary.documentType} · 关键字段 {summary.keyFields.length} 项 · 主体 {summary.entities.join("、") || "无"} · 期间 {summary.period || "无"} · 金额 {summary.amount || "无"} · 页码 {summary.pageRefs.join("、") || "无"}</div>
                <div className="row-meta">来源指纹 <span className="mono">{summary.sourceSha256}</span></div>
                {summary.bodyMarkdown && <pre className="wb-diff-line" style={{ whiteSpace: "pre-wrap" }}>{summary.bodyMarkdown}</pre>}
                {summary.confirmedAt && <div className="row-meta">人工{summary.status}：{summary.confirmedBy} · {summary.confirmedAt}</div>}
              </div>
              {summary.status === "待人工确认" && <div className="row-actions">
                <button type="button" className="btn btn-primary" disabled={confirmingId === summary.id} onClick={() => void confirmSummary(summary, "已确认")}>确认事实准确</button>
                <button type="button" className="btn btn-secondary" disabled={confirmingId === summary.id} onClick={() => void confirmSummary(summary, "已驳回")}>驳回</button>
              </div>}
            </div>)}</div>}
        </section>
        <p className="caption" style={{ display: "flex", alignItems: "center", gap: 6, marginTop: 16 }}><ShieldCheck size={16} strokeWidth={1.75} /> 预览为本地只读，支持 Office / PDF / OFD / 7Z / ZIP / 文本；不支持的旧版 OLE/WPS 格式请另存为 DOCX/XLSX/PPTX，不会静默降级。</p>
      </div>
    </main>
  </>;
}
