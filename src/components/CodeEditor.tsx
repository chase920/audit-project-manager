import { useEffect, useRef } from "react";
import type { CSSProperties } from "react";
import { Compartment, EditorState } from "@codemirror/state";
import type { Extension } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection, dropCursor, placeholder as cmPlaceholder } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { syntaxHighlighting, HighlightStyle, indentOnInput, bracketMatching, foldGutter, foldKeymap } from "@codemirror/language";
import { sql, SQLDialect } from "@codemirror/lang-sql";
import { markdown } from "@codemirror/lang-markdown";
import { autocompletion, completionKeymap, closeBrackets, closeBracketsKeymap, startCompletion } from "@codemirror/autocomplete";
import type { CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { searchKeymap, highlightSelectionMatches } from "@codemirror/search";
import { tags } from "@lezer/highlight";
import { formatSql } from "../lib/sqlFormatter.js";

export type WikiTarget = { id: string; label: string; kind: string; insert: string };
export type EditorLanguage = "sql" | "markdown";

type Props = {
  value: string;
  onChange: (next: string) => void;
  language: EditorLanguage;
  dialect?: SQLDialect;
  editorTheme: "light" | "dark" | "sepia" | "high-contrast";
  wikiTargets?: WikiTarget[];
  placeholder?: string;
  ariaLabel?: string;
  minHeight?: number;
  maxHeight?: number;
  formatOnPaste?: boolean;
  onFormat?: (formatted: string) => void;
  jumpTo?: { line: number; column: number; token: number } | null;
};

const LIGHT_TAGS = HighlightStyle.define([
  { tag: tags.keyword, color: "#4A90D9", fontWeight: "700" },
  { tag: [tags.string, tags.special(tags.string)], color: "#0E7A5F" },
  { tag: [tags.number, tags.bool, tags.null], color: "#8F5200" },
  { tag: [tags.comment, tags.lineComment, tags.blockComment], color: "#625A57", fontStyle: "italic" },
  { tag: [tags.operator, tags.punctuation], color: "#1C1918" },
  { tag: [tags.heading, tags.strong], color: "#1C1918", fontWeight: "700" },
  { tag: tags.emphasis, color: "#4A90D9", fontStyle: "italic" },
  { tag: tags.link, color: "#4A90D9", textDecoration: "underline" },
  { tag: tags.monospace, color: "#7E76CC" },
  { tag: tags.meta, color: "#625A57" },
]);

const DARK_TAGS = HighlightStyle.define([
  { tag: tags.keyword, color: "#7BB4EC", fontWeight: "700" },
  { tag: [tags.string, tags.special(tags.string)], color: "#5AC7A5" },
  { tag: [tags.number, tags.bool, tags.null], color: "#E0A75C" },
  { tag: [tags.comment, tags.lineComment, tags.blockComment], color: "#B8AFA9", fontStyle: "italic" },
  { tag: [tags.operator, tags.punctuation], color: "#F5F1EC" },
  { tag: [tags.heading, tags.strong], color: "#F5F1EC", fontWeight: "700" },
  { tag: tags.emphasis, color: "#7BB4EC", fontStyle: "italic" },
  { tag: tags.link, color: "#7BB4EC", textDecoration: "underline" },
  { tag: tags.monospace, color: "#A8A1E5" },
  { tag: tags.meta, color: "#B8AFA9" },
]);

const SEPIA_TAGS = HighlightStyle.define([
  { tag: tags.keyword, color: "#1C1918", fontWeight: "700" },
  { tag: [tags.string, tags.special(tags.string)], color: "#0E7A5F" },
  { tag: [tags.number, tags.bool, tags.null], color: "#8F5200" },
  { tag: [tags.comment, tags.lineComment, tags.blockComment], color: "#625A57", fontStyle: "italic" },
  { tag: [tags.operator, tags.punctuation], color: "#1C1918" },
  { tag: [tags.heading, tags.strong], color: "#1C1918", fontWeight: "700" },
  { tag: tags.emphasis, color: "#4A90D9", fontStyle: "italic" },
  { tag: tags.link, color: "#4A90D9", textDecoration: "underline" },
  { tag: tags.monospace, color: "#7E76CC" },
  { tag: tags.meta, color: "#625A57" },
]);

const CONTRAST_TAGS = HighlightStyle.define([
  { tag: tags.keyword, color: "#7BB4EC", fontWeight: "700" },
  { tag: [tags.string, tags.special(tags.string)], color: "#5AC7A5" },
  { tag: [tags.number, tags.bool, tags.null], color: "#F0D578" },
  { tag: [tags.comment, tags.lineComment, tags.blockComment], color: "#D6CEC7", fontStyle: "italic" },
  { tag: [tags.operator, tags.punctuation], color: "#FFFFFF" },
  { tag: [tags.heading, tags.strong], color: "#FFFFFF", fontWeight: "700" },
  { tag: tags.emphasis, color: "#7BB4EC", fontStyle: "italic" },
  { tag: tags.link, color: "#7BB4EC", textDecoration: "underline" },
  { tag: tags.monospace, color: "#A8A1E5" },
  { tag: tags.meta, color: "#D6CEC7" },
]);

function highlightFor(theme: Props["editorTheme"]): HighlightStyle {
  switch (theme) {
    case "dark": return DARK_TAGS;
    case "sepia": return SEPIA_TAGS;
    case "high-contrast": return CONTRAST_TAGS;
    default: return LIGHT_TAGS;
  }
}

function subsequenceMatch(query: string, label: string): boolean {
  const q = query.toLowerCase().trim();
  if (!q) return true;
  const s = label.toLowerCase();
  if (s.includes(q)) return true;
  let i = 0;
  for (const ch of s) { if (ch === q[i]) i++; if (i === q.length) return true; }
  return false;
}

const KIND_BY_PREFIX: Record<string, string> = {
  asset: "资料", sql: "脚本", log: "日志", anomaly: "异常", deliverable: "成果",
};

function wikiCompletion(targets: WikiTarget[]) {
  return (context: CompletionContext): CompletionResult | null => {
    const before = context.state.doc.sliceString(Math.max(0, context.pos - 200), context.pos);
    const m = before.match(/\[\[([^\]\n]*)$/);
    if (!m) return null;
    const raw = m[1];
    const colon = raw.indexOf(":");
    const prefix = (colon >= 0 ? raw.slice(0, colon) : raw).toLowerCase();
    const exactKind = KIND_BY_PREFIX[prefix];
    const prefixKind = exactKind || (prefix.length >= 2
      ? Object.entries(KIND_BY_PREFIX).find(([k]) => k.startsWith(prefix))?.[1]
      : undefined);
    const query = colon >= 0 ? raw.slice(colon + 1) : (exactKind || prefixKind ? "" : raw);
    const kind = colon >= 0 ? exactKind : prefixKind;
    return {
      from: context.pos,
      options: targets
        .filter(t => (!kind || t.kind === kind) && (subsequenceMatch(query, t.label) || subsequenceMatch(query, t.id)))
        .slice(0, 24)
        .map(t => ({
          label: t.label,
          detail: t.kind,
          type: "text",
          apply: (view: EditorView) => {
            const head = view.state.selection.main.head;
            const prev = view.state.doc.sliceString(Math.max(0, head - 200), head);
            const wm = prev.match(/\[\[[^\]\n]*$/);
            const start = wm ? head - wm[0].length : head;
            const tail = view.state.doc.sliceString(head, head + 2) === "]]" ? 2 : 0;
            view.dispatch({ changes: { from: start, to: head + tail, insert: t.insert } });
          },
        })),
      validFor: /^[^\]\n]*$/,
    };
  };
}

const baseTheme = EditorView.theme({
  "&": {
    background: "var(--editor-bg)",
    color: "var(--editor-text)",
    fontSize: "var(--editor-font-size, calc(14px * var(--text-scale)))",
    fontFamily: "var(--mono)",
  },
  ".cm-editor": {
    maxHeight: "var(--editor-max-height, 560px)",
  },
  ".cm-scroller": {
    lineHeight: "var(--editor-line-height-px, 24px)",
    fontFamily: "var(--mono)",
    maxHeight: "var(--editor-max-height, 560px)",
    overflow: "auto",
    overscrollBehavior: "contain",
  },
  ".cm-content": { padding: "12px 14px", caretColor: "var(--ink)" },
  ".cm-gutters": { background: "var(--editor-bg)", color: "var(--ink-3)", borderRight: "1px solid var(--line)" },
  ".cm-activeLine": { background: "var(--surface-2)" },
  ".cm-activeLineGutter": { background: "var(--surface-2)", color: "var(--ink)" },
  ".cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection": { background: "var(--brand-surface)" },
  ".cm-cursor": { borderLeftColor: "var(--ink)", borderLeftWidth: "2px" },
  ".cm-matchingBracket": { background: "var(--surface-2)", outline: "1px solid var(--ink)" },
  ".cm-tooltip": { background: "var(--surface)", color: "var(--ink)", border: "1px solid var(--line)", borderRadius: "var(--r-sm)", boxShadow: "var(--shadow-lg)" },
  ".cm-tooltip-autocomplete > ul > li[aria-selected]": { background: "var(--brand-surface)", color: "var(--brand-ink)" },
  ".cm-tooltip-autocomplete > ul > li": { padding: "4px 10px", fontSize: "var(--fs-14)" },
  ".cm-panels": { background: "var(--surface-2)", color: "var(--ink)", borderTop: "1px solid var(--line)" },
  ".cm-panels input": { background: "var(--surface)", color: "var(--ink)", border: "1px solid var(--line-control)", borderRadius: "var(--r-xs)", padding: "2px 6px" },
  "&.cm-focused": { outline: "none" },
}, { dark: false });

export default function CodeEditor({
  value, onChange, language, dialect, editorTheme, wikiTargets = [], placeholder, ariaLabel,
  minHeight = 140, maxHeight = 560, formatOnPaste = false, onFormat, jumpTo,
}: Props) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const onChangeRef = useRef(onChange);
  const onFormatRef = useRef(onFormat);
  const formatOnPasteRef = useRef(formatOnPaste && language === "sql");
  const wikiEnabled = useRef(false);
  const langComp = useRef(new Compartment());
  const highlightComp = useRef(new Compartment());
  const wikiComp = useRef(new Compartment());

  onChangeRef.current = onChange;
  onFormatRef.current = onFormat;
  formatOnPasteRef.current = formatOnPaste && language === "sql";

  useEffect(() => {
    const parent = host.current;
    if (!parent) return;
    // CodeMirror 的 scrollIntoView 会连带滚动所有可滚动祖先（含 .content），
    // 使页面标题被顶栏遮挡并造成行命中漂移；编辑器聚焦期间锁定外层滚动基线。
    const contentEl = parent.closest(".content") as HTMLElement | null;
    let lockedScroll: number | null = null;
    let allowContentScroll = false;
    const onFocusIn = () => { lockedScroll = contentEl?.scrollTop ?? null; allowContentScroll = false; };
    const onFocusOut = () => { lockedScroll = null; allowContentScroll = false; };
    const onWheel = (event: WheelEvent) => {
      allowContentScroll = !parent.contains(event.target as Node);
    };
    const onContentScroll = () => {
      if (lockedScroll === null || allowContentScroll || !contentEl) return;
      if (contentEl.scrollTop !== lockedScroll) contentEl.scrollTop = lockedScroll;
    };
    parent.addEventListener("focusin", onFocusIn);
    parent.addEventListener("focusout", onFocusOut);
    contentEl?.addEventListener("wheel", onWheel, { passive: true });
    contentEl?.addEventListener("scroll", onContentScroll);
    const start: Extension[] = [
      lineNumbers(), highlightActiveLineGutter(), highlightActiveLine(), drawSelection(), dropCursor(),
      history(), indentOnInput(), bracketMatching(), closeBrackets(), highlightSelectionMatches(),
      foldGutter(), keymap.of([
        { key: "Mod-Shift-f", run: target => {
          if (!onFormatRef.current) return false;
          onFormatRef.current(formatSql(target.state.doc.toString()));
          return true;
        } },
        ...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap, ...completionKeymap, indentWithTab,
      ]),
      EditorView.domEventHandlers({
        paste: (event, target) => {
          if (!formatOnPasteRef.current) return false;
          const text = event.clipboardData?.getData("text/plain");
          if (!text || !text.trim()) return false;
          event.preventDefault();
          const formatted = formatSql(text);
          const main = target.state.selection.main;
          target.dispatch({
            changes: { from: main.from, to: main.to, insert: formatted },
            selection: { anchor: main.from + formatted.length },
          });
          return true;
        },
      }),
      baseTheme,
      langComp.current.of(language === "sql" ? sql({ dialect }) : markdown()),
      highlightComp.current.of(syntaxHighlighting(highlightFor(editorTheme))),
      wikiComp.current.of(language === "markdown" && wikiTargets.length > 0
        ? autocompletion({ override: [wikiCompletion(wikiTargets)], activateOnTyping: true, activateOnTypingDelay: 80 })
        : autocompletion()),
      EditorView.lineWrapping,
      EditorView.updateListener.of(update => {
        if (!update.docChanged) return;
        onChangeRef.current(update.state.doc.toString());
        if (!wikiEnabled.current) return;
        let inserted = "";
        update.changes.iterChanges((_f1, _t1, _f2, _t2, ins) => { inserted += ins.toString(); });
        if (inserted.includes("[[")) {
          queueMicrotask(() => { if (view.current) startCompletion(view.current); });
        }
      }),
      EditorView.contentAttributes.of({ "aria-label": ariaLabel || "代码编辑器" }),
    ];
    if (placeholder) start.push(cmPlaceholder(placeholder));
    const inst = new EditorView({ state: EditorState.create({ doc: value, extensions: start }), parent });
    view.current = inst;
    return () => {
      inst.destroy();
      view.current = null;
      parent.removeEventListener("focusin", onFocusIn);
      parent.removeEventListener("focusout", onFocusOut);
      contentEl?.removeEventListener("wheel", onWheel);
      contentEl?.removeEventListener("scroll", onContentScroll);
    };
    // 编辑器实例只挂载一次，所有可变配置通过 Compartment 热更新。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const inst = view.current;
    if (!inst) return;
    inst.dispatch({ effects: langComp.current.reconfigure(language === "sql" ? sql({ dialect }) : markdown()) });
  }, [language, dialect]);

  useEffect(() => {
    view.current?.dispatch({ effects: highlightComp.current.reconfigure(syntaxHighlighting(highlightFor(editorTheme))) });
  }, [editorTheme]);

  useEffect(() => {
    const inst = view.current;
    if (!inst) return;
    wikiEnabled.current = language === "markdown" && wikiTargets.length > 0;
    inst.dispatch({
      effects: wikiComp.current.reconfigure(
        language === "markdown" && wikiTargets.length > 0
          ? autocompletion({ override: [wikiCompletion(wikiTargets)], activateOnTyping: true, activateOnTypingDelay: 80 })
          : autocompletion(),
      ),
    });
  }, [language, wikiTargets]);

  useEffect(() => {
    const inst = view.current;
    if (!inst) return;
    if (inst.state.doc.toString() !== value) {
      inst.dispatch({ changes: { from: 0, to: inst.state.doc.length, insert: value } });
    }
  }, [value]);

  useEffect(() => {
    const inst = view.current;
    if (!inst || !jumpTo) return;
    const targetLine = Math.min(Math.max(1, jumpTo.line), inst.state.doc.lines);
    const line = inst.state.doc.line(targetLine);
    const pos = Math.min(line.from + Math.max(0, jumpTo.column - 1), line.to);
    inst.dispatch({
      selection: { anchor: pos, head: Math.min(pos + 1, line.to) },
      effects: EditorView.scrollIntoView(pos, { y: "center" }),
    });
    inst.focus();
  }, [jumpTo]);

  return <div className="cm-host editor-surface"
    style={{ minHeight, maxHeight, "--editor-max-height": `${maxHeight}px` } as CSSProperties} ref={host} />;
}
