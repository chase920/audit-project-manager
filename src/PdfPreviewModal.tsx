import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/tauri";
// WebKitGTK 2.30 (UOS 20) lacks structuredClone, which PDF.js 3.x main build calls directly.
// The legacy build ships the required polyfills and runs on the older JavaScriptCore.
import { AnnotationMode, getDocument, GlobalWorkerOptions, type PDFDocumentProxy, type PDFDocumentLoadingTask, type RenderTask } from "pdfjs-dist/legacy/build/pdf";
import workerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.js?url";
import { ChevronLeft, ChevronRight, Minus, Plus, X } from "lucide-react";

GlobalWorkerOptions.workerSrc = workerUrl;

function decodeBase64(encoded: string): Uint8Array {
  const binary = atob(encoded);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

export default function PdfPreviewModal({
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
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [pageCount, setPageCount] = useState(0);
  const [pageNumber, setPageNumber] = useState(1);
  const [scale, setScale] = useState(1.15);
  const [rendering, setRendering] = useState(false);
  const documentRef = useRef<PDFDocumentProxy | null>(null);
  const renderTaskRef = useRef<RenderTask | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    let disposed = false;
    let loadingTask: PDFDocumentLoadingTask | null = null;
    setLoading(true);
    setError("");
    setPageNumber(1);
    setPageCount(0);
    documentRef.current = null;

    async function loadPdf() {
      // Tauri 2 returns the raw PDF as an ArrayBuffer; the UOS 20 (Tauri 1) build returns base64 text.
      const payload = await invoke<ArrayBuffer | string>("read_project_pdf", { projectPath, relativePath });
      if (disposed) return;
      const data = typeof payload === "string" ? decodeBase64(payload) : new Uint8Array(payload);
      loadingTask = getDocument({
        data,
        enableXfa: false,
        isEvalSupported: false,
      });
      const pdf = await loadingTask.promise;
      if (disposed) {
        await loadingTask?.destroy();
        return;
      }
      documentRef.current = pdf;
      setPageCount(pdf.numPages);
      setLoading(false);
    }

    loadPdf().catch((reason: unknown) => {
      if (!disposed) {
        const message = String(reason);
        setError(message.includes("PasswordException") || message.toLowerCase().includes("password")
          ? "该 PDF 需要密码，当前版本暂不支持密码输入。"
          : message);
        setLoading(false);
      }
    });

    return () => {
      disposed = true;
      renderTaskRef.current?.cancel();
      if (loadingTask) void loadingTask.destroy();
      documentRef.current = null;
    };
  }, [projectPath, relativePath]);

  useEffect(() => {
    let disposed = false;
    async function renderPage() {
      const pdf = documentRef.current;
      const canvas = canvasRef.current;
      const context = canvas?.getContext("2d");
      if (!pdf || !canvas || !context || pageNumber < 1 || pageNumber > pdf.numPages) return;
      setRendering(true);
      setError("");
      renderTaskRef.current?.cancel();
      const page = await pdf.getPage(pageNumber);
      if (disposed) return;
      const viewport = page.getViewport({ scale });
      const outputScale = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.floor(viewport.width * outputScale);
      canvas.height = Math.floor(viewport.height * outputScale);
      canvas.style.width = `${Math.floor(viewport.width)}px`;
      canvas.style.height = `${Math.floor(viewport.height)}px`;
      const task = page.render({
        canvasContext: context,
        viewport,
        annotationMode: AnnotationMode.DISABLE,
        transform: outputScale === 1 ? undefined : [outputScale, 0, 0, outputScale, 0, 0],
      });
      renderTaskRef.current = task;
      await task.promise;
      if (!disposed) setRendering(false);
    }

    if (documentRef.current) {
      renderPage().catch((reason: unknown) => {
        if (!disposed && !String(reason).toLowerCase().includes("cancel")) {
          setError(`页面渲染失败：${String(reason)}`);
          setRendering(false);
        }
      });
    }
    return () => {
      disposed = true;
      renderTaskRef.current?.cancel();
    };
  }, [pageNumber, scale, pageCount]);

  function changeScale(delta: number) {
    setScale((value) => Math.max(0.6, Math.min(2.4, Math.round((value + delta) * 100) / 100)));
  }

  return (
    <div
      role="presentation"
      onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}
      style={{ position: "fixed", top: 0, right: 0, bottom: 0, left: 0, zIndex: 10000, background: "rgba(10,15,25,.72)", display: "flex", alignItems: "center", justifyContent: "center", padding: "var(--sp-18)" }}
    >
      <section role="dialog" aria-modal="true" aria-label="PDF 预览" style={{ width: "min(1100px, 100%)", height: "min(92vh, 900px)", display: "flex", flexDirection: "column", background: "var(--surface, #fff)", color: "var(--text, #111827)", border: "1px solid var(--border)", borderRadius: 14, overflow: "hidden", boxShadow: "0 24px 80px rgba(0,0,0,.35)" }}>
        <header data-fg="12" style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "var(--sp-12)", padding: "var(--sp-12) var(--sp-16)", borderBottom: "1px solid var(--border)" }}>
          <div style={{ minWidth: 0 }}>
            <strong style={{ display: "block", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{title}</strong>
            <small style={{ color: "var(--muted)" }}>本地只读预览 · PDF.js</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={18} /></button>
        </header>
        <div data-fg="8" style={{ display: "flex", alignItems: "center", justifyContent: "center", flexWrap: "wrap", gap: "var(--sp-8)", padding: "var(--sp-9) var(--sp-12)", borderBottom: "1px solid var(--border)" }}>
          <button className="subtle-button" disabled={loading || pageNumber <= 1} onClick={() => setPageNumber((value) => Math.max(1, value - 1))}><ChevronLeft size={15} />上一页</button>
          <span style={{ fontSize: "var(--fs-12)", fontVariantNumeric: "tabular-nums" }}>{pageCount ? `${pageNumber} / ${pageCount} 页` : "—"}</span>
          <button className="subtle-button" disabled={loading || pageNumber >= pageCount} onClick={() => setPageNumber((value) => Math.min(pageCount, value + 1))}>下一页<ChevronRight size={15} /></button>
          <span style={{ width: 1, height: 20, background: "var(--border)", margin: "0 var(--sp-5)" }} />
          <button className="subtle-button" disabled={scale <= 0.6} onClick={() => changeScale(-0.15)} aria-label="缩小"><Minus size={15} /></button>
          <span style={{ fontSize: "var(--fs-12)", minWidth: 44, textAlign: "center" }}>{Math.round(scale * 100)}%</span>
          <button className="subtle-button" disabled={scale >= 2.4} onClick={() => changeScale(0.15)} aria-label="放大"><Plus size={15} /></button>
        </div>
        <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "var(--sp-18)", display: "flex", justifyContent: "center", alignItems: loading || error ? "center" : "flex-start", background: "var(--surface-muted, #eef1f5)" }}>
          {loading ? <p style={{ color: "var(--muted)", fontSize: "var(--fs-13)" }}>正在读取并解析 PDF…</p>
            : error ? <p role="alert" style={{ color: "var(--danger, #b42318)", fontSize: "var(--fs-13)", maxWidth: 620, overflowWrap: "anywhere" }}>{error}</p>
            : <div style={{ position: "relative", background: "#fff", boxShadow: "0 2px 16px rgba(0,0,0,.16)", lineHeight: 0 }}>
                <canvas ref={canvasRef} style={{ display: "block", maxWidth: "100%", height: "auto" }} />
                {rendering && <span style={{ position: "absolute", right: 8, bottom: 8, background: "rgba(0,0,0,.65)", color: "#fff", borderRadius: 5, padding: "var(--sp-4) var(--sp-7)", fontSize: "var(--fs-10)", lineHeight: 1.2 }}>渲染中…</span>}
              </div>}
        </div>
      </section>
    </div>
  );
}
