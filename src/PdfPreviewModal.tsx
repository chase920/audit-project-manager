import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import * as pdfjsLib from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Copy, Grid2X2, ListTree, Maximize2, RotateCw, Search, X, ZoomIn, ZoomOut } from "lucide-react";

pdfjsLib.GlobalWorkerOptions.workerSrc = workerUrl;

type DocumentBytes = { format: string; media_type: string; size_bytes: number; sha256: string; base64: string };
type HighlightBox = { left: number; top: number; width: number; height: number };
type OutlineItem = { title: string; dest?: string | unknown[]; url?: string; items?: OutlineItem[] };
type FlatOutline = { level: number; title: string; page: number | null; key: string; url?: string };
type FitMode = "manual" | "width" | "actual";

const SCALES = [0.5, 0.75, 1, 1.25, 1.5, 2];
const MAX_SEARCH_PAGES = 200;
const THUMB_WIDTH = 108;
const THUMB_CACHE_LIMIT = 80;
const ICON = 16;
const STROKE = 1.75;

function decodeBase64(base64: string): Uint8Array {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function textFromContent(content: Awaited<ReturnType<pdfjsLib.PDFPageProxy["getTextContent"]>>): string {
  return content.items
    .map((item) => {
      if (!("str" in item)) return "";
      return String(item.str) + ("hasEOL" in item && item.hasEOL ? "\n" : "");
    })
    .join("");
}

async function resolveOutlinePage(
  doc: pdfjsLib.PDFDocumentProxy,
  dest: string | unknown[] | null | undefined,
  url?: string
): Promise<number | null> {
  const urlPage = url ? /#page=(\d+)/i.exec(url) : null;
  if (urlPage) {
    const parsed = Number.parseInt(urlPage[1], 10);
    if (parsed >= 1 && parsed <= doc.numPages) return parsed;
  }
  if (!dest) return null;
  try {
    const resolved = typeof dest === "string" ? await doc.getDestination(dest) : dest;
    if (!resolved || !resolved.length) return null;
    const ref = resolved[0];
    if (typeof ref === "number") return Math.min(doc.numPages, Math.max(1, ref + 1));
    if (typeof ref !== "object" || ref === null || !("num" in ref)) return null;
    return (await doc.getPageIndex(ref as { num: number; gen: number })) + 1;
  } catch {
    return null;
  }
}

export default function PdfPreviewModal({
  projectPath,
  relativePath,
  title,
  dataBase64,
  onClose,
}: {
  projectPath?: string;
  relativePath?: string;
  title: string;
  dataBase64?: string;
  onClose: () => void;
}) {
  const [bytes, setBytes] = useState<Uint8Array | null>(null);
  const [meta, setMeta] = useState<DocumentBytes | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [doc, setDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [pageNumber, setPageNumber] = useState(1);
  const [pageInput, setPageInput] = useState("1");
  const [scaleIndex, setScaleIndex] = useState(2);
  const [fitMode, setFitMode] = useState<FitMode | "manual">("actual");
  const [fitScale, setFitScale] = useState(1);
  const [rotation, setRotation] = useState(0);
  const [query, setQuery] = useState("");
  const [searchPending, setSearchPending] = useState(false);
  const [copied, setCopied] = useState(false);
  const [matches, setMatches] = useState<number[]>([]);
  const [highlights, setHighlights] = useState<HighlightBox[]>([]);
  const [outline, setOutline] = useState<FlatOutline[]>([]);
  const [showOutline, setShowOutline] = useState(false);
  const [sidebarMode, setSidebarMode] = useState<"outline" | "thumbs">("outline");
  const [thumbnails, setThumbnails] = useState<Map<number, string>>(new Map());
  const [searchProgress, setSearchProgress] = useState<{ done: number; total: number } | null>(null);
  const [pageSize, setPageSize] = useState<{ width: number; height: number } | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const textLayerRef = useRef<HTMLDivElement | null>(null);
  const bodyRef = useRef<HTMLDivElement | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const renderTaskRef = useRef<pdfjsLib.RenderTask | null>(null);
  const textLayerTaskRef = useRef<pdfjsLib.TextLayer | null>(null);
  const textCacheRef = useRef<Map<number, string>>(new Map());
  const thumbCacheRef = useRef<Map<number, string>>(new Map());
  const thumbSeqRef = useRef(0);
  const searchTimerRef = useRef<number | null>(null);
  const searchSeqRef = useRef(0);
  const copyTimerRef = useRef<number | null>(null);

  const scale = fitMode === "width" ? fitScale : fitMode === "actual" ? 1 : SCALES[scaleIndex];
  const zoomPercent = Math.round(scale * 100);
  const thumbCount = doc ? Math.min(doc.numPages, 200) : 0;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError("");
    const load = async () => {
      if (dataBase64) {
        return { bytes: decodeBase64(dataBase64), meta: null };
      }
      if (!projectPath || !relativePath) throw new Error("缺少 PDF 文件路径");
      const result = await invoke<DocumentBytes>("read_project_document_bytes", { projectPath, relativePath });
      return { bytes: decodeBase64(result.base64), meta: result };
    };
    load()
      .then(({ bytes: buffer, meta: info }) => {
        if (!cancelled) { setBytes(buffer); setMeta(info); }
      })
      .catch((reason: unknown) => { if (!cancelled) setError(String(reason)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [projectPath, relativePath, dataBase64]);

  useEffect(() => {
    if (!bytes) return;
    let cancelled = false;
    let task: pdfjsLib.PDFDocumentLoadingTask | null = null;
    setError("");
    setLoading(true);
    task = pdfjsLib.getDocument({ data: bytes });
    task.promise
      .then(async (loaded) => {
        if (cancelled) { void loaded.destroy(); return; }
        textCacheRef.current.clear();
        thumbCacheRef.current.clear();
        thumbSeqRef.current += 1;
        setThumbnails(new Map());
        searchSeqRef.current += 1;
        setSearchPending(false);
        setSearchProgress(null);
        setDoc(loaded);
        setPageNumber(1);
        setPageInput("1");
        setMatches([]);
        setQuery("");
        setOutline([]);
        setFitMode("actual");
        setLoading(false);
        try {
          const items = await loaded.getOutline();
          if (cancelled || !items) return;
          const flat: Array<{ level: number; title: string; dest: string | unknown[] | null | undefined; url?: string; key: string }> = [];
          const visit = (nodes: OutlineItem[], level: number) => {
            for (const node of nodes) {
              if (flat.length >= 120) return;
              flat.push({ level, title: node.title, dest: node.dest ?? null, url: node.url, key: `${flat.length}` });
              if (node.items?.length) visit(node.items, level + 1);
            }
          };
          visit(items as OutlineItem[], 0);
          const resolved = await Promise.all(flat.map((item) => resolveOutlinePage(loaded, item.dest, item.url)));
          if (!cancelled) setOutline(flat.map((item, i) => ({ level: item.level, title: item.title, page: resolved[i], key: item.key, url: item.url })));
        } catch {
          // 目录为可选能力，解析失败不影响正文预览
        }
      })
      .catch((reason: unknown) => {
        if (!cancelled) { setError(`无法解析 PDF：${String(reason)}`); setLoading(false); }
      });
    return () => {
      cancelled = true;
      if (task) void task.destroy();
    };
  }, [bytes]);

  useEffect(() => {
    if (!doc) return;
    let cancelled = false;
    const computeFit = async () => {
      const container = bodyRef.current;
      if (!container) return;
      const page = await doc.getPage(pageNumber);
      const base = page.getViewport({ scale: 1, rotation });
      const available = Math.max(160, container.clientWidth - 48);
      const next = Math.min(3, Math.max(0.25, available / base.width));
      if (!cancelled) { setFitScale(next); setPageSize({ width: Math.round(base.width), height: Math.round(base.height) }); }
    };
    void computeFit();
    const onResize = () => void computeFit();
    window.addEventListener("resize", onResize);
    return () => { cancelled = true; window.removeEventListener("resize", onResize); };
  }, [doc, pageNumber, rotation, showOutline]);

  useEffect(() => {
    if (!doc || sidebarMode !== "thumbs") return;
    let cancelled = false;
    const seq = ++thumbSeqRef.current;
    const renderThumbs = async () => {
      const start = Math.max(1, pageNumber - 8);
      const end = Math.min(doc.numPages, pageNumber + 8);
      for (let page = start; page <= end; page += 1) {
        if (cancelled || seq !== thumbSeqRef.current) return;
        if (thumbCacheRef.current.has(page)) continue;
        try {
          const pdfPage = await doc.getPage(page);
          const base = pdfPage.getViewport({ scale: 1 });
          const viewport = pdfPage.getViewport({ scale: THUMB_WIDTH / base.width });
          const canvas = document.createElement("canvas");
          canvas.width = Math.max(1, Math.floor(viewport.width));
          canvas.height = Math.max(1, Math.floor(viewport.height));
          const context = canvas.getContext("2d");
          if (context) {
            await pdfPage.render({ canvasContext: context, viewport }).promise;
            if (cancelled || seq !== thumbSeqRef.current) return;
            thumbCacheRef.current.set(page, canvas.toDataURL("image/jpeg", 0.65));
            while (thumbCacheRef.current.size > THUMB_CACHE_LIMIT) {
              const oldest = thumbCacheRef.current.keys().next().value;
              if (oldest === undefined) break;
              thumbCacheRef.current.delete(oldest);
            }
            setThumbnails(new Map(thumbCacheRef.current));
          }
        } catch {
          // 单页缩略图失败不阻塞其余页面
        }
        await new Promise<void>((resolve) => window.setTimeout(resolve, 0));
      }
    };
    void renderThumbs();
    return () => { cancelled = true; thumbSeqRef.current += 1; };
  }, [doc, pageNumber, sidebarMode]);

  useEffect(() => {
    if (!doc) return;
    let cancelled = false;
    if (renderTaskRef.current) {
      renderTaskRef.current.cancel();
      renderTaskRef.current = null;
    }
    if (textLayerTaskRef.current) {
      textLayerTaskRef.current.cancel();
      textLayerTaskRef.current = null;
    }
    const render = async () => {
      const page = await doc.getPage(pageNumber);
      const viewport = page.getViewport({ scale, rotation });
      const canvas = canvasRef.current;
      const context = canvas?.getContext("2d");
      if (!canvas || !context) return;
      const ratio = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.floor(viewport.width * ratio);
      canvas.height = Math.floor(viewport.height * ratio);
      canvas.style.width = `${Math.floor(viewport.width)}px`;
      canvas.style.height = `${Math.floor(viewport.height)}px`;
      const scaledViewport = page.getViewport({ scale: scale * ratio, rotation });
      const task = page.render({ canvasContext: context, viewport: scaledViewport });
      renderTaskRef.current = task;
      try {
        await task.promise;
      } catch (reason) {
        if (!cancelled && !(reason instanceof Error && reason.name === "RenderingCancelledException")) {
          setError(`PDF 页面渲染失败：${String(reason)}`);
        }
      }
      if (cancelled) return;
      const content = await page.getTextContent();
      const layerContainer = textLayerRef.current;
      if (layerContainer) {
        layerContainer.textContent = "";
        const layer = new pdfjsLib.TextLayer({ textContentSource: content, container: layerContainer, viewport });
        textLayerTaskRef.current = layer;
        try { await layer.render(); } catch { /* 文本层失败不影响画布渲染 */ }
      }
      if (cancelled) return;
      const keyword = query.trim().toLowerCase();
      if (!keyword) { setHighlights([]); return; }
      const boxes: HighlightBox[] = [];
      for (const item of content.items) {
        if (!("str" in item) || !item.str.toLowerCase().includes(keyword)) continue;
        const transform = pdfjsLib.Util.transform(viewport.transform, item.transform);
        const fontHeight = Math.hypot(transform[2], transform[3]);
        boxes.push({
          left: transform[4],
          top: transform[5] - fontHeight,
          width: Math.abs(item.width) * scale,
          height: fontHeight,
        });
      }
      setHighlights(boxes);
      if (boxes.length > 0) {
        window.requestAnimationFrame(() => {
          if (cancelled) return;
          const first = textLayerRef.current?.parentElement?.querySelector<HTMLElement>(".pdf-highlight");
          first?.scrollIntoView({ block: "nearest", behavior: "smooth" });
        });
      }
    };
    render().catch((reason: unknown) => {
      if (!cancelled) setError(`PDF 页面读取失败：${String(reason)}`);
    });
    return () => {
      cancelled = true;
      if (renderTaskRef.current) {
        renderTaskRef.current.cancel();
        renderTaskRef.current = null;
      }
      if (textLayerTaskRef.current) {
        textLayerTaskRef.current.cancel();
        textLayerTaskRef.current = null;
      }
    };
  }, [doc, pageNumber, scale, rotation, query]);

  const goToPage = (target: number) => {
    if (!doc) return;
    const next = Math.min(doc.numPages, Math.max(1, target));
    setPageNumber(next);
    setPageInput(String(next));
  };

  const commitPageInput = () => {
    const parsed = Number.parseInt(pageInput, 10);
    if (Number.isFinite(parsed)) goToPage(parsed);
    else setPageInput(String(pageNumber));
  };

  const changeZoom = (delta: number) => {
    setFitMode("manual");
    setScaleIndex((index) => Math.min(SCALES.length - 1, Math.max(0, index + delta)));
  };

  const performSearch = async (keyword: string) => {
    if (!doc) return;
    const seq = ++searchSeqRef.current;
    const target = keyword.toLowerCase();
    const found: number[] = [];
    const maxPages = Math.min(doc.numPages, MAX_SEARCH_PAGES);
    setSearchProgress({ done: 0, total: maxPages });
    for (let page = 1; page <= maxPages; page += 1) {
      if (seq !== searchSeqRef.current) return;
      let text = textCacheRef.current.get(page);
      if (text === undefined) {
        const content = await (await doc.getPage(page)).getTextContent();
        if (seq !== searchSeqRef.current) return;
        text = textFromContent(content);
        textCacheRef.current.set(page, text);
      }
      if (text.toLowerCase().includes(target)) found.push(page);
      if (page % 8 === 0 || page === maxPages) {
        setSearchProgress({ done: page, total: maxPages });
        await new Promise<void>((resolve) => window.setTimeout(resolve, 0));
      }
    }
    if (seq !== searchSeqRef.current) return;
    setSearchProgress(null);
    setSearchPending(false);
    setMatches(found);
    if (found.length > 0 && !found.includes(pageNumber)) goToPage(found[0]);
  };

  const cancelSearch = () => {
    if (searchTimerRef.current !== null) window.clearTimeout(searchTimerRef.current);
    searchTimerRef.current = null;
    searchSeqRef.current += 1;
    setSearchPending(false);
    setSearchProgress(null);
  };

  const runSearch = (keyword: string) => {
    setQuery(keyword);
    setHighlights([]);
    if (searchTimerRef.current !== null) window.clearTimeout(searchTimerRef.current);
    searchTimerRef.current = null;
    if (!doc || !keyword.trim()) {
      cancelSearch();
      setMatches([]);
      return;
    }
    setSearchPending(true);
    searchTimerRef.current = window.setTimeout(() => {
      searchTimerRef.current = null;
      void performSearch(keyword.trim());
    }, 180);
  };

  const stepMatch = (delta: number) => {
    if (matches.length === 0) return;
    const current = matches.indexOf(pageNumber);
    const next = current === -1
      ? (delta > 0 ? 0 : matches.length - 1)
      : (current + delta + matches.length) % matches.length;
    goToPage(matches[next]);
  };

  const copyPageText = async () => {
    if (!doc) return;
    let text = textCacheRef.current.get(pageNumber);
    if (text === undefined) {
      const content = await (await doc.getPage(pageNumber)).getTextContent();
      text = textFromContent(content).trim();
      textCacheRef.current.set(pageNumber, text);
    }
    if (!text.trim()) return;
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const area = document.createElement("textarea");
      area.value = text;
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      document.execCommand("copy");
      document.body.removeChild(area);
    }
    setCopied(true);
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    copyTimerRef.current = window.setTimeout(() => setCopied(false), 1500);
  };

  useEffect(() => () => {
    if (searchTimerRef.current !== null) window.clearTimeout(searchTimerRef.current);
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    searchSeqRef.current += 1;
    thumbSeqRef.current += 1;
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        const target = event.target as HTMLElement | null;
        if (target?.closest(".preview-search")) { runSearch(""); return; }
        onClose();
        return;
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        searchRef.current?.focus();
        return;
      }
      const target = event.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
      if (event.key === "ArrowLeft" || event.key === "PageUp") { event.preventDefault(); goToPage(pageNumber - 1); }
      if (event.key === "ArrowRight" || event.key === "PageDown") { event.preventDefault(); goToPage(pageNumber + 1); }
      if (event.key === "+" || event.key === "=") { event.preventDefault(); changeZoom(1); }
      if (event.key === "-") { event.preventDefault(); changeZoom(-1); }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  return (
    <div className="overlay-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section className="preview-dialog" role="dialog" aria-modal="true" aria-label="PDF 文档预览">
        <header className="preview-header">
          <div className="preview-title-wrap">
            <strong className="preview-title">{title}</strong>
            <small className="preview-subtitle">本地只读 · PDF.js 渲染 · 文本可选择复制</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={ICON} strokeWidth={STROKE} /></button>
        </header>
        <div className="preview-toolbar">
          <button className="icon-button" aria-label="上一页" title="上一页（←）" disabled={!doc || pageNumber <= 1} onClick={() => goToPage(pageNumber - 1)}><ChevronLeft size={ICON} strokeWidth={STROKE} /></button>
          <input className="preview-page-input" type="number" min={1} max={doc?.numPages ?? 1} value={pageInput} aria-label="跳转页码"
            onChange={(event) => setPageInput(event.target.value)} onBlur={commitPageInput}
            onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); commitPageInput(); } }} />
          <span className="preview-status">/ {doc?.numPages ?? "–"} 页</span>
          <button className="icon-button" aria-label="下一页" title="下一页（→）" disabled={!doc || pageNumber >= (doc?.numPages ?? 1)} onClick={() => goToPage(pageNumber + 1)}><ChevronRight size={ICON} strokeWidth={STROKE} /></button>
          <span className="preview-tool-sep" />
          <button className="icon-button" aria-label="缩小" title="缩小（-）" disabled={scaleIndex <= 0 && fitMode !== "width"} onClick={() => changeZoom(-1)}><ZoomOut size={ICON} strokeWidth={STROKE} /></button>
          <div className="preview-segment" role="group" aria-label="缩放模式">
            <button type="button" className="btn" aria-pressed={fitMode === "actual"} onClick={() => setFitMode("actual")} title="实际大小 100%">100%</button>
            <button type="button" className="btn" aria-pressed={fitMode === "width"} onClick={() => setFitMode("width")} title="适配宽度"><Maximize2 size={ICON} strokeWidth={STROKE} />适宽</button>
          </div>
          <button className="icon-button" aria-label="放大" title="放大（+）" disabled={scaleIndex >= SCALES.length - 1 && fitMode !== "width"} onClick={() => changeZoom(1)}><ZoomIn size={ICON} strokeWidth={STROKE} /></button>
          <span className="preview-status">{zoomPercent}%</span>
          <button className="icon-button" aria-label="旋转 90 度" disabled={!doc} onClick={() => setRotation((r) => (r + 90) % 360)}><RotateCw size={ICON} strokeWidth={STROKE} /></button>
          <span className="preview-tool-sep" />
          <button className="icon-button" aria-label="切换目录与缩略图侧栏" aria-pressed={showOutline} disabled={!doc} title="目录与缩略图" onClick={() => setShowOutline((v) => !v)}>
            {sidebarMode === "outline" ? <ListTree size={ICON} strokeWidth={STROKE} /> : <Grid2X2 size={ICON} strokeWidth={STROKE} />}
          </button>
          <button className="icon-button" aria-label="复制本页文本" title={copied ? "已复制本页文本" : "复制本页文本"} disabled={!doc} onClick={() => void copyPageText()}><Copy size={ICON} strokeWidth={STROKE} /></button>
          {copied && <span className="preview-status">已复制</span>}
          <label className="preview-search">
            <Search size={ICON} strokeWidth={STROKE} />
            <input ref={searchRef} type="search" value={query} placeholder="搜索页面文本" aria-label="搜索 PDF 文本"
              onChange={(event) => void runSearch(event.target.value)}
              onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); stepMatch(1); } }} />
          </label>
          {matches.length > 0 && <span className="preview-status">命中 {matches.length} 页</span>}
          {matches.length > 0 && (
            <>
              <button className="icon-button" aria-label="上一命中页" title="上一命中页" onClick={() => stepMatch(-1)}><ChevronUp size={ICON} strokeWidth={STROKE} /></button>
              <button className="icon-button" aria-label="下一命中页" title="下一命中页（Enter）" onClick={() => stepMatch(1)}><ChevronDown size={ICON} strokeWidth={STROKE} /></button>
            </>
          )}
          {searchPending && <span className="preview-status">{searchProgress ? `搜索中 ${searchProgress.done}/${searchProgress.total} 页…` : "搜索中…"}</span>}
          {searchPending && <button type="button" className="btn" onClick={cancelSearch}>取消</button>}
          {!searchPending && query.trim() && matches.length === 0 && <span className="preview-status">无匹配</span>}
        </div>
        {matches.length > 0 && (
          <div className="preview-match-bar">
            {matches.slice(0, 30).map((page) => (
              <button key={page} type="button" className={`preview-match-chip ${page === pageNumber ? "active" : ""}`} onClick={() => goToPage(page)}>第 {page} 页</button>
            ))}
          </div>
        )}
        <div className="preview-readout">
          <div className="preview-meta">
            {meta && <span>大小：<strong>{formatSize(meta.size_bytes)}</strong></span>}
            {meta && <span>SHA-256：<strong className="mono">{meta.sha256.slice(0, 12)}…</strong></span>}
            {pageSize && <span>页面：<strong>{pageSize.width} × {pageSize.height} pt</strong></span>}
            {rotation > 0 && <span>旋转：<strong>{rotation}°</strong></span>}
            {doc && doc.numPages > MAX_SEARCH_PAGES && <span>文本搜索覆盖前 {MAX_SEARCH_PAGES} 页</span>}
          </div>
          <span className="preview-status" style={{ marginLeft: "auto" }}>←/→ 翻页 · +/- 缩放 · Ctrl+F 搜索</span>
        </div>
        <div className="preview-workspace">
          {showOutline && doc && (
            <aside className="preview-sidebar" aria-label="PDF 侧栏">
              <div className="preview-sidebar-head">
                <div className="preview-sidebar-tabs" role="tablist" aria-label="侧栏视图">
                  <button type="button" role="tab" className="btn" aria-selected={sidebarMode === "outline"}
                    disabled={outline.length === 0} title={outline.length ? `文档目录 · ${outline.length} 项` : "该 PDF 无书签目录"}
                    onClick={() => setSidebarMode("outline")}>
                    <ListTree size={ICON} strokeWidth={STROKE} />目录
                  </button>
                  <button type="button" role="tab" className="btn" aria-selected={sidebarMode === "thumbs"}
                    title="页面缩略图" onClick={() => setSidebarMode("thumbs")}>
                    <Grid2X2 size={ICON} strokeWidth={STROKE} />缩略图
                  </button>
                </div>
              </div>
              {sidebarMode === "outline" ? (
                <div className="preview-sidebar-body">
                  {outline.map((item) => (
                    <button key={item.key} type="button" className={`preview-outline-item ${item.page === pageNumber ? "active" : ""}`}
                      style={{ paddingLeft: `calc(var(--sp-3) + ${item.level} * var(--sp-3))` }}
                      disabled={item.page === null}
                      onClick={() => { if (item.page !== null) goToPage(item.page); }}>
                      {item.title}
                    </button>
                  ))}
                </div>
              ) : (
                <div className="preview-sidebar-body preview-thumb-grid">
                  {Array.from({ length: thumbCount }, (_, index) => index + 1).map((page) => (
                    <button key={page} type="button" className={`preview-thumb ${page === pageNumber ? "active" : ""}`}
                      aria-label={`跳转到第 ${page} 页`} onClick={() => goToPage(page)}>
                      {thumbnails.get(page) ? <img src={thumbnails.get(page)} alt="" />
                        : <span className="preview-thumb-placeholder">第 {page} 页</span>}
                      <span className="preview-thumb-label">{page}</span>
                    </button>
                  ))}
                  {doc.numPages > thumbCount && <p className="preview-thumb-note">缩略图仅展示前 {thumbCount} 页，可用页码框跳转其余页面。</p>}
                </div>
              )}
            </aside>
          )}
          <div className="preview-body pdf-body" ref={bodyRef}>
            {loading ? <p className="preview-hint">正在加载并渲染 PDF…</p>
              : error ? <p role="alert" className="preview-error">{error}</p>
              : doc ? (
                <div className="pdf-stage">
                  <div className="pdf-page-wrap">
                    <canvas ref={canvasRef} className="pdf-canvas" />
                    <div ref={textLayerRef} className="pdf-text-layer" aria-hidden="false" />
                    {highlights.map((box, index) => (
                      <span key={index} className="pdf-highlight" style={{ left: box.left, top: box.top, width: box.width, height: box.height }} />
                    ))}
                  </div>
                </div>
              ) : null}
          </div>
        </div>
      </section>
    </div>
  );
}
