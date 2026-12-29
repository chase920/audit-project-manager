import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FileArchive, X } from "lucide-react";

type ArchiveEntryPreview = {
  name: string;
  size_bytes: number;
  compressed_size_bytes: number;
  is_directory: boolean;
  crc32: string;
};
type ArchiveEntryContent = {
  name: string;
  format: string;
  media_type: string;
  size_bytes: number;
  text: string;
  base64: string;
  truncated: boolean;
};
type ArchivePreview = {
  format: string;
  entry_count: number;
  truncated: boolean;
  entries: ArchiveEntryPreview[];
  content: ArchiveEntryContent | null;
};

const TEXT_FORMATS = new Set(["txt", "md", "csv", "json", "sql", "xml", "log"]);
const IMAGE_FORMATS = new Set(["png", "jpg", "jpeg", "gif", "webp", "svg"]);

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export default function ArchivePreviewModal({
  projectPath,
  relativePath,
  title,
  onOpenEmbeddedPdf,
  onClose,
}: {
  projectPath: string;
  relativePath: string;
  title: string;
  onOpenEmbeddedPdf: (name: string, base64: string) => void;
  onClose: () => void;
}) {
  const [preview, setPreview] = useState<ArchivePreview | null>(null);
  const [selected, setSelected] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError("");
    invoke<ArchivePreview>("read_project_archive_preview", { projectPath, relativePath, entryName: "" })
      .then((result) => { if (!cancelled) setPreview(result); })
      .catch((reason: unknown) => { if (!cancelled) setError(String(reason)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [projectPath, relativePath]);

  const openEntry = async (name: string) => {
    setSelected(name);
    setError("");
    try {
      const result = await invoke<ArchivePreview>("read_project_archive_preview", {
        projectPath,
        relativePath,
        entryName: name,
      });
      setPreview(result);
    } catch (reason: unknown) {
      setError(String(reason));
    }
  };

  const content = preview?.content;
  const isText = content && TEXT_FORMATS.has(content.format);
  const isImage = content && IMAGE_FORMATS.has(content.format);
  const isEmbeddedPdf = content?.format === "pdf" && Boolean(content.base64);

  return (
    <div className="overlay-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section className="preview-dialog" role="dialog" aria-modal="true" aria-label="压缩包预览">
        <header className="preview-header">
          <div className="preview-title-wrap">
            <strong className="preview-title">{title}</strong>
            <small className="preview-subtitle">本地只读 · {preview?.format.toUpperCase() || "压缩包"} 包内清单 · 不写盘、不执行包内脚本</small>
          </div>
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={18} /></button>
        </header>
        <div className="archive-layout">
          <aside className="archive-sidebar">
            <div className="archive-sidebar-head"><FileArchive size={15} /> {preview?.entry_count ?? 0} 个条目</div>
            <div className="archive-list">
              {(preview?.entries ?? []).map((entry) => (
                <button
                  key={entry.name}
                  type="button"
                  className={`archive-entry ${selected === entry.name ? "active" : ""}`}
                  disabled={entry.is_directory}
                  onClick={() => void openEntry(entry.name)}
                  title={`${entry.name} · ${formatSize(entry.size_bytes)}`}
                >
                  <span className="archive-entry-name">{entry.is_directory ? "📁 " : "📄 "}{entry.name}</span>
                  <span className="archive-entry-size">{formatSize(entry.size_bytes)}</span>
                </button>
              ))}
            </div>
          </aside>
          <div className="preview-body archive-body">
            {loading ? <p className="preview-hint">正在读取压缩包目录…</p>
              : error ? <p role="alert" className="preview-error">{error}</p>
              : !content ? <p className="preview-muted">点击左侧条目查看包内内容；仅预览不解压写盘。</p>
              : (
                <div className="archive-content">
                  <div className="archive-content-head">
                    <strong>{content.name}</strong>
                    <span>{formatSize(content.size_bytes)} · {content.format.toUpperCase()} · CRC32 已校验</span>
                  </div>
                  {isText ? <pre className="archive-text">{content.text}</pre>
                    : isImage ? <img className="archive-image" src={`data:${content.media_type};base64,${content.base64}`} alt={content.name} />
                    : isEmbeddedPdf ? (
                      <div className="archive-hint">
                        <p>包内 PDF 文档已识别（{formatSize(content.size_bytes)}）。</p>
                        <button type="button" className="btn btn-primary" onClick={() => onOpenEmbeddedPdf(content.name, content.base64)}>用 PDF 预览器打开</button>
                      </div>
                    ) : (
                      <p className="archive-hint">条目为 {content.format.toUpperCase()} 文档（{formatSize(content.size_bytes)}），当前只读预览提供目录清单与元数据，不展开二级内容；请解压后用主预览器打开。</p>
                    )}
                  {content.truncated && <p className="preview-truncated">条目内容超过 4 MB 预览上限，仅显示前部内容。</p>}
                </div>
              )}
            {preview?.truncated && <p className="preview-truncated">压缩包条目数量或累计解压量达到安全上限，目录清单可能不完整。</p>}
          </div>
        </div>
      </section>
    </div>
  );
}
