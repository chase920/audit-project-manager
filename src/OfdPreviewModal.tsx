import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight, X } from "lucide-react";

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
  const [viewMode, setViewMode] = useState<"layout" | "text">("layout");

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError("");
    invoke<OfdPreview>("read_project_ofd_preview", { projectPath, relativePath })
      .then((result) => { if (!cancelled) { setPreview(result); setPageIndex(0); } })
      .catch((reason: unknown) => { if (!cancelled) setError(String(reason)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [projectPath, relativePath]);

  const page = preview?.pages[pageIndex];

  return (
    <div className="overlay-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section className="preview-dialog" role="dialog" aria-modal="true" aria-label="OFD 版式文件预览">
        <header className="preview-header">
          <div className="preview-title-wrap">
            <strong className="preview-title">{title}</strong>
            <small className="preview-subtitle">本地只读 · OFD 版式解析 · 不验证数字签名/印章法律效力</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={18} /></button>
        </header>
        <div className="pdf-toolbar">
          <button className="icon-button" aria-label="上一页" disabled={pageIndex <= 0} onClick={() => setPageIndex((i) => Math.max(0, i - 1))}><ChevronLeft size={18} /></button>
          <span className="pdf-page-label">{preview ? `${pageIndex + 1} / ${preview.page_count}` : "–"}</span>
          <button className="icon-button" aria-label="下一页" disabled={!preview || pageIndex >= preview.pages.length - 1} onClick={() => setPageIndex((i) => i + 1)}><ChevronRight size={18} /></button>
          <span className="pdf-tool-sep" />
          <button type="button" className={`btn btn-secondary ${viewMode === "layout" ? "btn-active" : ""}`} onClick={() => setViewMode("layout")}>版式视图</button>
          <button type="button" className={`btn btn-secondary ${viewMode === "text" ? "btn-active" : ""}`} onClick={() => setViewMode("text")}>文本视图</button>
          {preview?.title && <span className="pdf-match-count">标题：{preview.title}</span>}
        </div>
        <div className="preview-body pdf-body">
          {loading ? <p className="preview-hint">正在解析 OFD 文档结构…</p>
            : error ? <p role="alert" className="preview-error">{error}</p>
            : preview && preview.page_count === 0 ? <p className="preview-muted">OFD 文档中未提取到可预览的文本页面。</p>
            : page ? (
              <div className="ofd-stage">
                <div className="ofd-meta">
                  {preview.document_type && <span>类型：{preview.document_type}</span>}
                  {preview.author && <span>作者：{preview.author}</span>}
                  {preview.creation_date && <span>创建：{preview.creation_date}</span>}
                  <span>页面尺寸：{page.width_mm} × {page.height_mm} mm</span>
                </div>
                {viewMode === "layout" ? (
                  <div className="ofd-sheet" style={{ width: page.width_mm * MM_TO_PX, height: page.height_mm * MM_TO_PX }}>
                    {page.text_nodes.map((node, index) => (
                      <span key={index} className="ofd-text-node" style={{ left: node.x_mm * MM_TO_PX, top: node.y_mm * MM_TO_PX }}>
                        {node.text}
                      </span>
                    ))}
                  </div>
                ) : (
                  <article className="preview-doc">
                    {page.paragraphs.length === 0 ? <p className="preview-muted">本页无可提取文字。</p>
                      : page.paragraphs.map((line, index) => <p key={index}>{line}</p>)}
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
