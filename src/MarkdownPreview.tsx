import type { ReactNode } from "react";
import "./markdown-wiki-links.css";

export function extractWikiLinks(value: string): string[] {
  const links = new Set<string>();
  const pattern = /\[\[([^\]]+)\]\]/g;
  const eligibleLines: string[] = [];
  let inFence = false;
  for (const line of value.replace(/\r\n?/g, "\n").split("\n")) {
    if (line.trimStart().startsWith("\x60\x60\x60")) {
      inFence = !inFence;
      continue;
    }
    if (!inFence) eligibleLines.push(line.replace(/\x60[^\x60]*\x60/g, ""));
  }
  for (const match of eligibleLines.join("\n").matchAll(pattern)) {
    const title = match[1].trim();
    if (title) links.add(title);
  }
  return Array.from(links);
}

function inlineMarkdown(value: string, onWikiLink?: (title: string) => void): ReactNode[] {
  const pattern = /(\*\*[^*]+\*\*|\x60[^\x60]+\x60|\[\[[^\]]+\]\])/g;
  return value.split(pattern).map((part, index) => {
    if (part.startsWith("**") && part.endsWith("**")) return <strong key={index}>{part.slice(2, -2)}</strong>;
    if (part.charCodeAt(0) === 96 && part.charCodeAt(part.length - 1) === 96) {
      return <code key={index} className="markdown-inline-code">{part.slice(1, -1)}</code>;
    }
    if (part.startsWith("[[") && part.endsWith("]]")) {
      const title = part.slice(2, -2).trim();
      return onWikiLink
        ? <button key={index} type="button" className="markdown-wikilink" onClick={() => onWikiLink(title)}>{title}</button>
        : <span key={index} className="markdown-wikilink">{title}</span>;
    }
    return part;
  });
}

export default function MarkdownPreview({ content, onWikiLink }: { content: string; onWikiLink?: (title: string) => void }) {
  const lines = content.replace(/\r\n?/g, "\n").split("\n");
  const blocks: ReactNode[] = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (!line.trim()) { index += 1; continue; }
    if (line.trimStart().startsWith("\x60\x60\x60")) {
      const code: string[] = [];
      index += 1;
      while (index < lines.length && !lines[index].trimStart().startsWith("\x60\x60\x60")) {
        code.push(lines[index]); index += 1;
      }
      if (index < lines.length) index += 1;
      blocks.push(<pre className="markdown-code-block" key={blocks.length}><code>{code.join("\n")}</code></pre>);
      continue;
    }
    const heading = /^(#{1,6})\s+(.+)$/.exec(line);
    if (heading) {
      const level = heading[1].length;
      const props = { key: blocks.length, className: "markdown-preview-heading" };
      const children = inlineMarkdown(heading[2], onWikiLink);
      if (level === 1) blocks.push(<h1 {...props}>{children}</h1>);
      else if (level === 2) blocks.push(<h2 {...props}>{children}</h2>);
      else if (level === 3) blocks.push(<h3 {...props}>{children}</h3>);
      else blocks.push(<h4 {...props}>{children}</h4>);
      index += 1; continue;
    }
    if (line.startsWith("> ")) {
      blocks.push(<blockquote className="markdown-preview-quote" key={blocks.length}>{inlineMarkdown(line.slice(2), onWikiLink)}</blockquote>);
      index += 1; continue;
    }
    if (/^\s*[-*+]\s+/.test(line)) {
      const items: ReactNode[] = [];
      while (index < lines.length && /^\s*[-*+]\s+/.test(lines[index])) {
        items.push(<li key={items.length}>{inlineMarkdown(lines[index].replace(/^\s*[-*+]\s+/, ""), onWikiLink)}</li>);
        index += 1;
      }
      blocks.push(<ul className="markdown-preview-list" key={blocks.length}>{items}</ul>); continue;
    }
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: ReactNode[] = [];
      while (index < lines.length && /^\s*\d+\.\s+/.test(lines[index])) {
        items.push(<li key={items.length}>{inlineMarkdown(lines[index].replace(/^\s*\d+\.\s+/, ""), onWikiLink)}</li>);
        index += 1;
      }
      blocks.push(<ol className="markdown-preview-list" key={blocks.length}>{items}</ol>); continue;
    }
    const paragraph: string[] = [line]; index += 1;
    while (index < lines.length && lines[index].trim() &&
      !/^#{1,6}\s+/.test(lines[index]) &&
      !lines[index].trimStart().startsWith("\x60\x60\x60") &&
      !lines[index].startsWith("> ") &&
      !/^\s*[-*+]\s+/.test(lines[index]) &&
      !/^\s*\d+\.\s+/.test(lines[index])) {
      paragraph.push(lines[index]); index += 1;
    }
    blocks.push(<p className="markdown-preview-paragraph" key={blocks.length}>
      {paragraph.map((part, partIndex) => <span key={partIndex}>{partIndex > 0 && <br />}{inlineMarkdown(part, onWikiLink)}</span>)}
    </p>);
  }
  return <div className="markdown-preview">{blocks.length ? blocks : <p className="markdown-preview-empty">暂无内容可预览。</p>}</div>;
}
