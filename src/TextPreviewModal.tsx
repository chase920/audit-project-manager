import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { X } from "lucide-react";

type TextPreview = { format: string; content: string; size_bytes: number; truncated: boolean };

export default function TextPreviewModal({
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
  const [preview, setPreview] = useState<TextPreview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError("");
    invoke<TextPreview>("read_project_text_preview", { projectPath, relativePath })
      .then((result) => { if (!cancelled) setPreview(result); })
      .catch((reason: unknown) => { if (!cancelled) setError(String(reason)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [projectPath, relativePath]);

  return (
    <div className="overlay-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section className="preview-dialog" role="dialog" aria-modal="true" aria-label="文本资料预览">
        <header className="preview-header">
          <div className="preview-title-wrap">
            <strong className="preview-title">{title}</strong>
            <small className="preview-subtitle">本地只读 · {preview?.format.toUpperCase() || "文本"}</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={16} strokeWidth={1.75} /></button>
        </header>
        <div className="preview-body">
          {loading ? <p className="preview-hint">正在读取文本资料…</p>
            : error ? <p role="alert" className="preview-error">{error}</p>
            : <pre className="archive-text">{preview?.content}</pre>}
          {preview?.truncated && <p className="preview-truncated">为保障性能，仅显示前部文本内容；原始文件未被修改。</p>}
        </div>
      </section>
    </div>
  );
}
