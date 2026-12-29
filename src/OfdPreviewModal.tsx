import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Maximize2, Search, X, ZoomIn, ZoomOut } from "lucide-react";

type OfdTextNode = { x_mm: number; y_mm: number; text: string };
type OfdPagePreview = {
  index: number;
  page_id: string;
  width_mm: number;
  height_mm: number;
  paragraphs: string[];
  text_nodes: OfdTextNode[];
  truncated: boolean;
};
type OfdPreview = {
  format: string;
  document_type: string;
  title: string;
  author: string;
  creation_date: string;
  page_count: number;
  pages: OfdPagePreview[];
  truncated: boolean;
};

const MM_TO_PX = 2.8;
const ZOOMS = [0.75, 1, 1.25, 1.5, 2];
const ICON = 16;
const STROKE = 1.75;

export default function OfdPreviewModal({
  projectPath,
  relativePath,
  title,
  onClose,
}: {
  projectPath: string;
  relativePath: string;
  title: string;
  onClose: () => void;
}) {
  const [preview, setPreview] = useState<OfdPreview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [pageIndex, setPageIndex] = useState(0);
  const [pageInput, setPageInput] = useState("1");
  const [viewMode, setViewMode] = useState<"layout" | "text">("layout");
  const [zoomIndex, setZoomIndex] = useState(1);
  const [fitWidth, setFitWidth] = useState(false);
  const [fitZoom, setFitZoom] = useState(1);
  const [query, setQuery] = useState("");
  const bodyRef = useRef<HTMLDivElement | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError("");
    invoke<OfdPreview>("read_project_ofd_preview", { projectPath, relativePath })
      .then((result) => {
        if (!cancelled) { setPreview(result); setPageIndex(0); setPageInput("1"); setQuery(""); }
      })
      .catch((reason: unknown) => { if (!cancelled) setError(String(reason)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [projectPath, relativePath]);

  const page = preview?.pages[pageIndex];
  const zoom = fitWidth ? fitZoom : ZOOMS[zoomIndex];
  const keyword = query.trim().toLowerCase();

  const matchPages = useMemo(() => {
    if (!preview || !keyword) return [];
    return preview.pages
      .filter((p) => p.paragraphs.some((line) => line.toLowerCase().includes(keyword))
        || p.text_nodes.some((node) => node.text.toLowerCase().includes(keyword)))
      .map((p) => p.index + 1);
  }, [preview, keyword]);

  const goToPage = (index: number) => {
    if (!preview) return;
    const next = Math.min(preview.pages.length - 1, Math.max(0, index));
    setPageIndex(next);
    setPageInput(String(next + 1));
  };

  const commitPageInput = () => {
    const parsed = Number.parseInt(pageInput, 10);
    if (Number.isFinite(parsed)) goToPage(parsed - 1);
    else setPageInput(String(pageIndex + 1));
  };

  const stepMatch = (delta: number) => {
    if (matchPages.length === 0) return;
    const current = matchPages.indexOf(pageIndex + 1);
    const next = current === -1
      ? (delta > 0 ? 0 : matchPages.length - 1)
      : (current + delta + matchPages.length) % matchPages.length;
    goToPage(matchPages[next] - 1);
  };

  useEffect(() => {
    if (!page || !fitWidth) return;
    const container = bodyRef.current;
    if (!container) return;
    const available = Math.max(160, container.clientWidth - 48);
    setFitZoom(Math.min(2.5, Math.max(0.5, available / (page.width_mm * MM_TO_PX))));
  }, [page, fitWidth, viewMode]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        const target = event.target as HTMLElement | null;
        if (target?.closest(".preview-search")) { setQuery(""); return; }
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
      if (event.key === "ArrowLeft" || event.key === "PageUp") { event.preventDefault(); goToPage(pageIndex - 1); }
      if (event.key === "ArrowRight" || event.key === "PageDown") { event.preventDefault(); goToPage(pageIndex + 1); }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const isHit = (text: string) => Boolean(keyword) && text.toLowerCase().includes(keyword);

  return (
    <div className="overlay-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section className="preview-dialog" role="dialog" aria-modal="true" aria-label="OFD 版式文件预览">
        <header className="preview-header">
          <div className="preview-title-wrap">
            <strong className="preview-title">{title}</strong>
            <small className="preview-subtitle">本地只读 · OFD 版式解析 · 不验证数字签名/印章法律效力</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={ICON} strokeWidth={STROKE} /></button>
        </header>
        <div className="preview-toolbar">
          <button className="icon-button" aria-label="上一页" disabled={pageIndex <= 0} onClick={() => goToPage(pageIndex - 1)}><ChevronLeft size={ICON} strokeWidth={STROKE} /></button>
          <input className="preview-page-input" type="number" min={1} max={preview?.pages.length ?? 1} value={pageInput} aria-label="跳转页码"
            onChange={(event) => setPageInput(event.target.value)} onBlur={commitPageInput}
            onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); commitPageInput(); } }} />
          <span className="preview-status">/ {preview?.page_count ?? "–"} 页</span>
          <button className="icon-button" aria-label="下一页" disabled={!preview || pageIndex >= preview.pages.length - 1} onClick={() => goToPage(pageIndex + 1)}><ChevronRight size={ICON} strokeWidth={STROKE} /></button>
          <span className="preview-tool-sep" />
          <div className="preview-segment" role="group" aria-label="视图模式">
            <button type="button" className="btn" aria-pressed={viewMode === "layout"} onClick={() => setViewMode("layout")}>版式视图</button>
            <button type="button" className="btn" aria-pressed={viewMode === "text"} onClick={() => setViewMode("text")}>文本视图</button>
          </div>
          <span className="preview-tool-sep" />
          <button className="icon-button" aria-label="缩小" disabled={zoomIndex <= 0 && !fitWidth} onClick={() => { setFitWidth(false); setZoomIndex((i) => Math.max(0, i - 1)); }}><ZoomOut size={ICON} strokeWidth={STROKE} /></button>
          <button type="button" className="btn" aria-pressed={fitWidth} onClick={() => setFitWidth((v) => !v)} title="适配宽度"><Maximize2 size={ICON} strokeWidth={STROKE} />适宽</button>
          <button className="icon-button" aria-label="放大" disabled={zoomIndex >= ZOOMS.length - 1 && !fitWidth} onClick={() => { setFitWidth(false); setZoomIndex((i) => Math.min(ZOOMS.length - 1, i + 1)); }}><ZoomIn size={ICON} strokeWidth={STROKE} /></button>
          <span className="preview-status">{Math.round(zoom * 100)}%</span>
          <span className="preview-tool-sep" />
          <label className="preview-search">
            <Search size={ICON} strokeWidth={STROKE} />
            <input ref={searchRef} type="search" value={query} placeholder="搜索 OFD 文本" aria-label="搜索 OFD 文本"
              onChange={(event) => {
                const next = event.target.value;
                setQuery(next);
                const term = next.trim().toLowerCase();
                if (!term || !preview) return;
                const hits = preview.pages.filter((p) => p.paragraphs.some((line) => line.toLowerCase().includes(term))
                  || p.text_nodes.some((node) => node.text.toLowerCase().includes(term))).map((p) => p.index + 1);
                if (hits.length > 0 && !hits.includes(pageIndex + 1)) goToPage(hits[0] - 1);
              }}
              onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); stepMatch(1); } }} />
          </label>
          {keyword && <span className="preview-status">{matchPages.length > 0 ? `命中 ${matchPages.length} 页` : "无匹配"}</span>}
          {matchPages.length > 0 && (
            <>
              <button className="icon-button" aria-label="上一命中页" title="上一命中页" onClick={() => stepMatch(-1)}><ChevronUp size={ICON} strokeWidth={STROKE} /></button>
              <button className="icon-button" aria-label="下一命中页" title="下一命中页（Enter）" onClick={() => stepMatch(1)}><ChevronDown size={ICON} strokeWidth={STROKE} /></button>
            </>
          )}
        </div>
        {matchPages.length > 0 && (
          <div className="preview-match-bar">
            {matchPages.slice(0, 30).map((p) => (
              <button key={p} type="button" className={`preview-match-chip ${p === pageIndex + 1 ? "active" : ""}`} onClick={() => goToPage(p - 1)}>第 {p} 页</button>
            ))}
          </div>
        )}
        <div className="preview-readout">
          <div className="preview-meta">
            {preview?.document_type && <span>类型：<strong>{preview.document_type}</strong></span>}
            {preview?.title && <span>标题：<strong>{preview.title}</strong></span>}
            {preview?.author && <span>作者：<strong>{preview.author}</strong></span>}
            {preview?.creation_date && <span>创建：<strong>{preview.creation_date}</strong></span>}
            {page && <span>页面尺寸：<strong>{page.width_mm} × {page.height_mm} mm</strong></span>}
          </div>
          <span className="preview-status" style={{ marginLeft: "auto" }}>←/→ 翻页 · Ctrl+F 搜索</span>
        </div>
        <div className="preview-body pdf-body" ref={bodyRef}>
          {loading ? <p className="preview-hint">正在解析 OFD 文档结构…</p>
            : error ? <p role="alert" className="preview-error">{error}</p>
            : preview && preview.page_count === 0 ? <p className="preview-muted">OFD 文档中未提取到可预览的文本页面。</p>
            : page ? (
              <div className="ofd-stage">
                {viewMode === "layout" ? (
                  <div className="ofd-sheet" style={{ width: page.width_mm * MM_TO_PX * zoom, height: page.height_mm * MM_TO_PX * zoom }}>
                    {page.text_nodes.map((node, index) => (
                      <span key={index}
                        className={`ofd-text-node ${isHit(node.text) ? "hit" : ""}`}
                        style={{ left: node.x_mm * MM_TO_PX * zoom, top: node.y_mm * MM_TO_PX * zoom, fontSize: `${14 * zoom}px` }}>
                        {node.text}
                      </span>
                    ))}
                  </div>
                ) : (
                  <article className="preview-doc">
                    {page.paragraphs.length === 0 ? <p className="preview-muted">本页无可提取文字。</p>
                      : page.paragraphs.map((line, index) => <p key={index} className={`ofd-paragraph ${isHit(line) ? "hit" : ""}`}>{line}</p>)}
                  </article>
                )}
                {preview.truncated && <p className="preview-truncated">为保障性能，仅解析前部页面或有限文本节点；原始文件未被修改。</p>}
              </div>
            ) : null}
        </div>
      </section>
    </div>
  );
}
