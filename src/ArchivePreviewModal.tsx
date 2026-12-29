import { useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FileArchive, Search, X } from "lucide-react";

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
const ICON = 16;
const STROKE = 1.75;

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function extensionOf(name: string): string {
  return name.split(".").pop()?.toLowerCase() ?? "";
}

function entryKind(entry: ArchiveEntryPreview): string {
  if (entry.is_directory) return "目录";
  const ext = extensionOf(entry.name);
  if (ext === "pdf") return "PDF";
  if (TEXT_FORMATS.has(ext)) return "文本";
  if (IMAGE_FORMATS.has(ext)) return "图片";
  return "其他";
}

function pathDepth(name: string): number {
  return name.replace(/\\/g, "/").split("/").filter(Boolean).length - 1;
}

function cleanName(name: string): string {
  const parts = name.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] || name;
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
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const filterRef = useRef<HTMLInputElement | null>(null);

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

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        const target = event.target as HTMLElement | null;
        if (target?.closest(".preview-search")) { setFilter(""); return; }
        onClose();
        return;
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        filterRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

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

  const visibleEntries = useMemo(() => {
    const term = filter.trim().toLowerCase();
    const entries = preview?.entries ?? [];
    return term ? entries.filter((entry) => entry.name.toLowerCase().includes(term)) : entries;
  }, [preview, filter]);

  const directoryCount = (preview?.entries ?? []).filter((entry) => entry.is_directory).length;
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
          <button className="icon-button" aria-label="关闭预览" onClick={onClose}><X size={ICON} strokeWidth={STROKE} /></button>
        </header>
        <div className="preview-readout">
          <div className="preview-meta">
            <span><strong>{preview?.entry_count ?? 0}</strong> 个条目</span>
            <span>目录 <strong>{directoryCount}</strong> · 文件 <strong>{(preview?.entry_count ?? 0) - directoryCount}</strong></span>
            {filter.trim() && <span>筛选命中 <strong>{visibleEntries.length}</strong> / {preview?.entries.length ?? 0}</span>}
          </div>
          <span className="preview-status" style={{ marginLeft: "auto" }}>CRC32 已校验 · 仅预览</span>
        </div>
        <div className="archive-layout">
          <aside className="archive-sidebar">
            <div className="archive-sidebar-head"><FileArchive size={ICON} strokeWidth={STROKE} />条目清单</div>
            <div className="archive-filter">
              <label className="preview-search" style={{ width: "100%" }}>
                <Search size={ICON} strokeWidth={STROKE} />
                <input ref={filterRef} type="search" value={filter} placeholder="筛选条目名称" aria-label="筛选压缩包条目"
                  onChange={(event) => setFilter(event.target.value)} style={{ width: "100%" }} />
              </label>
            </div>
            <div className="archive-list">
              {visibleEntries.length === 0 ? <p className="list-empty">{preview?.entries.length ? "没有匹配的条目" : "压缩包目录为空"}</p> :
                visibleEntries.map((entry) => (
                  <button
                    key={entry.name}
                    type="button"
                    className={`archive-entry ${selected === entry.name ? "active" : ""}`}
                    style={{ "--depth": Math.min(6, Math.max(0, pathDepth(entry.name))) } as CSSProperties}
                    disabled={entry.is_directory}
                    onClick={() => void openEntry(entry.name)}
                    title={`${entry.name} · ${formatSize(entry.size_bytes)}`}
                  >
                    <span className="archive-entry-main">
                      <span className="archive-entry-kind">{entryKind(entry)}</span>
                      <span className="archive-entry-name">{cleanName(entry.name)}</span>
                    </span>
                    <span className="archive-entry-size">{entry.is_directory ? "—" : formatSize(entry.size_bytes)}</span>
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
                    <span>{formatSize(content.size_bytes)} · {content.format.toUpperCase()} · CRC32 {preview?.entries.find((e) => e.name === content.name)?.crc32 || "已校验"}</span>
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
