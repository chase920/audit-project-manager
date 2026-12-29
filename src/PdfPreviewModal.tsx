import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import * as pdfjsLib from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { ChevronLeft, ChevronRight, RotateCw, Search, X, ZoomIn, ZoomOut } from "lucide-react";

pdfjsLib.GlobalWorkerOptions.workerSrc = workerUrl;

type DocumentBytes = { format: string; media_type: string; size_bytes: number; sha256: string; base64: string };
type HighlightBox = { left: number; top: number; width: number; height: number };

const SCALES = [0.5, 0.75, 1, 1.25, 1.5, 2];
const MAX_SEARCH_PAGES = 60;

function decodeBase64(base64: string): Uint8Array {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return bytes;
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
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [doc, setDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [pageNumber, setPageNumber] = useState(1);
  const [scaleIndex, setScaleIndex] = useState(2);
  const [rotation, setRotation] = useState(0);
  const [query, setQuery] = useState("");
  const [matches, setMatches] = useState<number[]>([]);
  const [highlights, setHighlights] = useState<HighlightBox[]>([]);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const renderTaskRef = useRef<pdfjsLib.RenderTask | null>(null);
  const textCacheRef = useRef<Map<number, string>>(new Map());

  const scale = SCALES[scaleIndex];

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError("");
    const load = async () => {
      if (dataBase64) {
        return decodeBase64(dataBase64);
      }
      if (!projectPath || !relativePath) throw new Error("缺少 PDF 文件路径");
      const result = await invoke<DocumentBytes>("read_project_document_bytes", { projectPath, relativePath });
      return decodeBase64(result.base64);
    };
    load()
      .then((buffer) => { if (!cancelled) setBytes(buffer); })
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
      .then((loaded) => {
        if (cancelled) { void loaded.destroy(); return; }
        textCacheRef.current.clear();
        setDoc(loaded);
        setPageNumber(1);
        setMatches([]);
        setQuery("");
        setLoading(false);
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
    if (renderTaskRef.current) {
      renderTaskRef.current.cancel();
      renderTaskRef.current = null;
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
      if (!cancelled && query.trim()) {
        const content = await page.getTextContent();
        const keyword = query.trim().toLowerCase();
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
        if (!cancelled) setHighlights(boxes);
      } else if (!cancelled) {
        setHighlights([]);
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
    };
  }, [doc, pageNumber, scale, rotation, query]);

  const runSearch = async (keyword: string) => {
    setQuery(keyword);
    setHighlights([]);
    if (!doc || !keyword.trim()) { setMatches([]); return; }
    const target = keyword.trim().toLowerCase();
    const found: number[] = [];
    const maxPages = Math.min(doc.numPages, MAX_SEARCH_PAGES);
    for (let page = 1; page <= maxPages; page += 1) {
      let text = textCacheRef.current.get(page);
      if (text === undefined) {
        const content = await (await doc.getPage(page)).getTextContent();
        text = content.items.map((item) => ("str" in item ? item.str : "")).join(" ");
        textCacheRef.current.set(page, text);
      }
      if (text.toLowerCase().includes(target)) found.push(page);
    }
    setMatches(found);
    if (found.length > 0 && !found.includes(pageNumber)) setPageNumber(found[0]);
  };

  return (
    <div className="overlay-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section className="preview-dialog" role="dialog" aria-modal="true" aria-label="PDF 文档预览">
        <header className="preview-header">
          <div className="preview-title-wrap">
            <strong className="preview-title">{title}</strong>
            <small className="preview-subtitle">本地只读 · PDF.js 渲染 · {doc ? `第 ${pageNumber} / ${doc.numPages} 页` : "加载中"}</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={18} /></button>
        </header>
        <div className="pdf-toolbar">
          <button className="icon-button" aria-label="上一页" disabled={!doc || pageNumber <= 1} onClick={() => setPageNumber((p) => Math.max(1, p - 1))}><ChevronLeft size={18} /></button>
          <span className="pdf-page-label">{pageNumber} / {doc?.numPages ?? "–"}</span>
          <button className="icon-button" aria-label="下一页" disabled={!doc || pageNumber >= doc.numPages} onClick={() => setPageNumber((p) => Math.min(doc?.numPages ?? 1, p + 1))}><ChevronRight size={18} /></button>
          <span className="pdf-tool-sep" />
          <button className="icon-button" aria-label="缩小" disabled={scaleIndex <= 0} onClick={() => setScaleIndex((s) => Math.max(0, s - 1))}><ZoomOut size={18} /></button>
          <span className="pdf-page-label">{Math.round(scale * 100)}%</span>
          <button className="icon-button" aria-label="放大" disabled={scaleIndex >= SCALES.length - 1} onClick={() => setScaleIndex((s) => Math.min(SCALES.length - 1, s + 1))}><ZoomIn size={18} /></button>
          <button className="icon-button" aria-label="旋转 90 度" disabled={!doc} onClick={() => setRotation((r) => (r + 90) % 360)}><RotateCw size={18} /></button>
          <span className="pdf-tool-sep" />
          <label className="pdf-search">
            <Search size={15} />
            <input
              type="search"
              value={query}
              placeholder="搜索页面文本"
              aria-label="搜索 PDF 文本"
              onChange={(event) => void runSearch(event.target.value)}
            />
          </label>
          {matches.length > 0 && <span className="pdf-match-count">命中 {matches.length} 页</span>}
          {query.trim() && matches.length === 0 && <span className="pdf-match-count">无匹配</span>}
        </div>
        {matches.length > 0 && (
          <div className="pdf-match-bar">
            {matches.slice(0, 30).map((page) => (
              <button key={page} type="button" className={`pdf-match-chip ${page === pageNumber ? "active" : ""}`} onClick={() => setPageNumber(page)}>第 {page} 页</button>
            ))}
          </div>
        )}
        <div className="preview-body pdf-body">
          {loading ? <p className="preview-hint">正在加载并渲染 PDF…</p>
            : error ? <p role="alert" className="preview-error">{error}</p>
            : doc ? (
              <div className="pdf-stage">
                <div className="pdf-page-wrap">
                  <canvas ref={canvasRef} className="pdf-canvas" />
                  {highlights.map((box, index) => (
                    <span key={index} className="pdf-highlight" style={{ left: box.left, top: box.top, width: box.width, height: box.height }} />
                  ))}
                </div>
              </div>
            ) : null}
        </div>
      </section>
    </div>
  );
}
