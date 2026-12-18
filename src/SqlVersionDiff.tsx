import { useMemo } from "react";
import { X } from "lucide-react";

type Version = { version_number: number; content: string; sha256: string; created_at: string };
type DiffLine = { kind: "same" | "add" | "remove"; text: string; changeCount?: number };
const MAX_MATRIX_CELLS = 500_000;
const MAX_RENDERED_LINES = 2_000;

export function buildLineDiff(previous: string, current: string): DiffLine[] {
  const left = previous.replace(/\r\n?/g, "\n").split("\n");
  const right = current.replace(/\r\n?/g, "\n").split("\n");
  const rows = left.length;
  const columns = right.length;
  if (rows * columns > MAX_MATRIX_CELLS) {
    let prefix = 0;
    while (prefix < rows && prefix < columns && left[prefix] === right[prefix]) prefix++;
    let suffix = 0;
    while (suffix < rows - prefix && suffix < columns - prefix &&
      left[rows - 1 - suffix] === right[columns - 1 - suffix]) suffix++;
    if (prefix === rows && prefix === columns) {
      return [{ kind: "same", text: "两个版本内容一致（大文件已使用快速比较）" }];
    }
    const result: DiffLine[] = [];
    const visiblePrefix = Math.min(prefix, 500);
    const visibleSuffix = Math.min(suffix, 500);
    for (let i = 0; i < visiblePrefix; i++) result.push({ kind: "same", text: left[i] });
    if (prefix > visiblePrefix) {
      result.push({ kind: "same", text: "… 已折叠 " + (prefix - visiblePrefix) + " 行相同前置内容 …" });
    }
    const removedCount = rows - prefix - suffix;
    const addedCount = columns - prefix - suffix;
    if (removedCount > 0) result.push({
      kind: "remove", changeCount: removedCount,
      text: "… 旧版本中间区域已折叠，共 " + removedCount + " 行 …",
    });
    if (addedCount > 0) result.push({
      kind: "add", changeCount: addedCount,
      text: "… 新版本中间区域已折叠，共 " + addedCount + " 行 …",
    });
    if (suffix > visibleSuffix) {
      result.push({ kind: "same", text: "… 已折叠 " + (suffix - visibleSuffix) + " 行相同尾部内容 …" });
    }
    for (let i = visibleSuffix; i > 0; i--) result.push({ kind: "same", text: left[rows - i] });
    return result;
  }
  const width = columns + 1;
  const table = new Uint32Array((rows + 1) * width);
  for (let i = rows - 1; i >= 0; i--) for (let j = columns - 1; j >= 0; j--) {
    const at = i * width + j;
    table[at] = left[i] === right[j] ? table[(i + 1) * width + j + 1] + 1 :
      Math.max(table[(i + 1) * width + j], table[i * width + j + 1]);
  }
  const result: DiffLine[] = [];
  let i = 0; let j = 0;
  while (i < rows || j < columns) {
    if (i < rows && j < columns && left[i] === right[j]) {
      result.push({ kind: "same", text: left[i++] }); j++;
    } else if (i < rows && (j >= columns || table[(i + 1) * width + j] >= table[i * width + j + 1])) {
      result.push({ kind: "remove", text: left[i++] });
    } else result.push({ kind: "add", text: right[j++] });
    if (result.length >= MAX_RENDERED_LINES) {
      result.push({ kind: "same", text: "… 差异超过显示上限，剩余内容已省略 …" }); break;
    }
  }
  return result;
}

export default function SqlVersionDiff({ previous, current, onClose }: {
  previous: Version; current: Version | null; onClose: () => void;
}) {
  const lines = useMemo(() => current ? buildLineDiff(previous.content, current.content) : [],
    [previous.content, current?.content]);
  const added = lines.filter((line) => line.kind === "add").reduce((sum, line) => sum + (line.changeCount ?? 1), 0);
  const removed = lines.filter((line) => line.kind === "remove").reduce((sum, line) => sum + (line.changeCount ?? 1), 0);
  return <div className="modal-backdrop" role="presentation" onMouseDown={(event) => {
    if (event.target === event.currentTarget) onClose();
  }}>
    <section className="modal sql-diff-modal" role="dialog" aria-modal="true" aria-labelledby="sql-diff-title">
      <div className="modal-top"><div className="modal-icon">Δ</div>
        <button type="button" className="icon-button" onClick={onClose} aria-label="关闭版本比较"><X size={17} /></button>
      </div>
      <h2 id="sql-diff-title">SQL 版本差异</h2>
      {current ? <>
        <p>比较 V{previous.version_number} 与当前 V{current.version_number}。仅比较已保存文本，不执行 SQL。</p>
        <div className="sql-diff-summary"><span>旧版本：V{previous.version_number} · {previous.created_at}</span>
          <span>当前版本：V{current.version_number} · {current.created_at}</span><b>+{added} 新增 / −{removed} 删除</b>
        </div>
        <div className="sql-diff-lines" aria-label="逐行差异">{lines.map((line, index) =>
          <div className={`sql-diff-line ${line.kind}`} key={index}>
            <span className="sql-diff-marker">{line.kind === "add" ? "+" : line.kind === "remove" ? "−" : " "}</span>
            <code>{line.text || " "}</code>
          </div>)}
        </div>
        <small className="sql-muted">SHA-256：{previous.sha256.slice(0, 16)}… → {current.sha256.slice(0, 16)}…</small>
      </> : <p>当前版本内容暂不可用，请刷新脚本后重试。</p>}
      <div className="modal-actions"><button type="button" className="primary-button" onClick={onClose}>关闭</button></div>
    </section>
  </div>;
}
