import { useEffect, useMemo, useRef, useState } from "react";
import cytoscape from "cytoscape";
import type { Core, ElementDefinition, NodeSingular, EdgeSingular, StylesheetJson } from "cytoscape";
import { Maximize2, ZoomIn, ZoomOut } from "lucide-react";
import { useApp } from "../app/AppContext";
import Dropdown from "./Dropdown";

export type GraphNode = { id: string; label: string; kind: string; meta?: string; flag?: "drift" | "isolated" | "broken" };
export type GraphEdge = { id: string; source: string; target: string; relation: string };

type Props = {
  nodes: GraphNode[];
  edges: GraphEdge[];
  onSelectNode: (node: GraphNode) => void;
  onSelectEdge?: (edge: GraphEdge) => void;
};

const KINDS = ["资料", "脚本", "记录", "异常", "成果", "编译页"] as const;
const RELATIONS = ["reference", "embed", "derive", "evidence", "contradicts", "supports", "supersedes"] as const;
const MAX_NODES = 600;

// v1.4 晴光·现代画廊色板：六类对象按 --chart-1 → 6 顺序取用，不与语义色混用。
const KIND_VAR: Record<string, string> = {
  "资料": "--chart-1", "脚本": "--chart-2", "记录": "--chart-3",
  "异常": "--chart-4", "成果": "--chart-5", "编译页": "--chart-6",
};

// 七类链接统一中性墨灰，以实线 / 点线 / 虚线 + 箭头区分，颜色之外提供冗余编码。
const REL_STYLE: Record<string, { line: string; color: string; dash?: string }> = {
  reference: { line: "solid", color: "--ink-3" },
  embed: { line: "dotted", color: "--ink-3" },
  derive: { line: "dashed", color: "--ink-3" },
  evidence: { line: "solid", color: "--line-control" },
  contradicts: { line: "dashed", color: "--line-control" },
  supports: { line: "solid", color: "--ink-3" },
  supersedes: { line: "dotted", color: "--line-control" },
};

function cssVar(name: string, fallback: string): string {
  if (typeof document === "undefined") return fallback;
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
}

export default function RelationGraph({ nodes, edges, onSelectNode, onSelectEdge }: Props) {
  const app = useApp();
  const host = useRef<HTMLDivElement>(null);
  const cy = useRef<Core | null>(null);
  const [layout, setLayout] = useState<"auto" | "cose" | "breadthfirst" | "circle">("auto");
  const [activeKinds, setActiveKinds] = useState<string[]>([...KINDS]);
  const [filter, setFilter] = useState("");

  // 大项目按六类对象配额抽样，优先保留有链接节点，避免简单截断导致后几类对象与跨类边全部丢失。
  const visibleNodes = useMemo(() => {
    const pool = nodes.filter(n => activeKinds.includes(n.kind));
    if (pool.length <= MAX_NODES) return pool;
    const linked = new Set<string>();
    for (const e of edges) { linked.add(e.source); linked.add(e.target); }
    const byKind = new Map<string, GraphNode[]>();
    for (const n of pool) {
      const arr = byKind.get(n.kind) || [];
      arr.push(n);
      byKind.set(n.kind, arr);
    }
    const quota = Math.floor(MAX_NODES / 6);
    const picked: GraphNode[] = [];
    const rest: GraphNode[] = [];
    const rank = (n: GraphNode) => (linked.has(n.id) ? 0 : 1);
    for (const [, list] of byKind) {
      const sorted = [...list].sort((a, b) => rank(a) - rank(b));
      picked.push(...sorted.slice(0, quota));
      rest.push(...sorted.slice(quota));
    }
    rest.sort((a, b) => rank(a) - rank(b));
    return [...picked, ...rest].slice(0, MAX_NODES);
  }, [nodes, activeKinds, edges]);
  const visibleIds = useMemo(() => new Set(visibleNodes.map(n => n.id)), [visibleNodes]);
  const visibleEdges = useMemo(() => edges.filter(e => visibleIds.has(e.source) && visibleIds.has(e.target)), [edges, visibleIds]);

  // 大项目（>250 节点）默认层次布局，避免力导向迭代阻塞主线程；用户可手动切换。
  const effectiveLayout = layout === "auto" ? (visibleNodes.length > 250 ? "breadthfirst" : "cose") : layout;

  useEffect(() => {
    const parent = host.current;
    if (!parent || visibleNodes.length === 0) return;
    const keys = new Set<string>([
      "--surface", "--ink", "--line", "--chart-2", "--ink-3", "--line-control", "--warning", "--danger",
      ...Object.values(KIND_VAR), ...Object.values(REL_STYLE).map(item => item.color),
    ]);
    const vars: Record<string, string> = {};
    for (const key of keys) vars[key] = cssVar(key, "#4A90D9");
    const bg = vars["--surface"];
    const text = vars["--ink"];
    const accent = vars["--chart-2"];

    const elements: ElementDefinition[] = [
      ...visibleNodes.map(n => ({ data: { id: n.id, label: n.label.length > 26 ? n.label.slice(0, 25) + "…" : n.label, kind: n.kind, flag: n.flag || "", full: n } })),
      ...visibleEdges.map(e => ({ data: { id: e.id, source: e.source, target: e.target, relation: e.relation, full: e } })),
    ];

    const style: StylesheetJson = [
      { selector: "node", style: {
        "background-color": (ele: NodeSingular) => vars[KIND_VAR[ele.data("kind")] || "--chart-1"],
        "label": "data(label)", "color": text, "font-size": "14px", "text-valign": "bottom", "text-halign": "center",
        "text-margin-y": 5, "text-background-color": bg, "text-background-opacity": 0.9, "text-background-padding": "2px",
        "width": 28, "height": 28, "border-width": 2, "border-color": bg, "overlay-opacity": 0,
      } },
      { selector: "node[flag = 'drift']", style: { "border-width": 3, "border-color": vars["--warning"] } },
      { selector: "node[flag = 'broken']", style: { "border-width": 3, "border-color": vars["--danger"] } },
      { selector: "edge", style: {
        "width": 1.4, "line-color": (ele: EdgeSingular) => vars[REL_STYLE[ele.data("relation")]?.color || "--muted"],
        "line-style": (ele: EdgeSingular) => (REL_STYLE[ele.data("relation")]?.line || "solid") as "solid" | "dotted" | "dashed",
        "target-arrow-shape": "triangle", "target-arrow-color": (ele: EdgeSingular) => vars[REL_STYLE[ele.data("relation")]?.color || "--muted"],
        "curve-style": "bezier", "arrow-scale": 0.7, "opacity": 0.72,
      } },
      { selector: ":selected", style: { "border-width": 3, "border-color": accent, "width": 34, "height": 34 } },
      { selector: ".dim", style: { "opacity": 0.14 } },
      { selector: ".highlight", style: { "border-width": 3, "border-color": accent, "z-index": 10 } },
    ];

    const instance = cytoscape({ container: parent, elements, style, wheelSensitivity: 0.25, minZoom: 0.2, maxZoom: 3 });
    cy.current = instance;
    instance.layout({
      name: effectiveLayout, animate: false, padding: 40,
      idealEdgeLength: 60, nodeRepulsion: 2048, numIter: 250,
    } as cytoscape.LayoutOptions).run();
    instance.on("tap", "node", evt => onSelectNode(evt.target.data("full")));
    instance.on("tap", "edge", evt => onSelectEdge?.(evt.target.data("full")));
    return () => { instance.destroy(); cy.current = null; };
  }, [visibleNodes, visibleEdges, effectiveLayout, onSelectNode, onSelectEdge, app.theme, app.editorThemeResolved]);

  useEffect(() => {
    const instance = cy.current;
    if (!instance) return;
    instance.elements().removeClass("dim highlight");
    const q = filter.trim().toLowerCase();
    if (!q) return;
    const matches = instance.nodes().filter(n => (n.data("label") || "").toLowerCase().includes(q));
    matches.addClass("highlight");
    instance.elements().not(matches).not(matches.connectedEdges()).addClass("dim");
  }, [filter]);

  const toggleKind = (kind: string) => setActiveKinds(prev =>
    prev.includes(kind) ? (prev.length === 1 ? prev : prev.filter(k => k !== kind)) : [...prev, kind]);

  return <div className="graph-wrap">
    <div className="graph-toolbar">
      <div className="filter-row">{KINDS.map(kind => <button type="button" key={kind}
        className={"chip " + (activeKinds.includes(kind) ? "active" : "")} onClick={() => toggleKind(kind)}>{kind}</button>)}</div>
      <div className="inline-row">
        <Dropdown value={effectiveLayout} ariaLabel="图谱布局"
          options={[
            { value: "cose", label: "力导向" + (visibleNodes.length > 250 ? "（大图较慢）" : "") },
            { value: "breadthfirst", label: "层次" },
            { value: "circle", label: "环形" },
          ]}
          onChange={value => setLayout(value as "cose" | "breadthfirst" | "circle")} />
        <input value={filter} onChange={e => setFilter(e.target.value)} placeholder="高亮节点名称" style={{ width: 150 }} />
        <button type="button" className="btn btn-ghost" aria-label="放大" onClick={() => cy.current?.zoom(cy.current.zoom() * 1.2)}><ZoomIn size={16} strokeWidth={1.75} /></button>
        <button type="button" className="btn btn-ghost" aria-label="缩小" onClick={() => cy.current?.zoom(cy.current.zoom() / 1.2)}><ZoomOut size={16} strokeWidth={1.75} /></button>
        <button type="button" className="btn btn-ghost" aria-label="适配视图" onClick={() => cy.current?.fit(undefined, 40)}><Maximize2 size={16} strokeWidth={1.75} /></button>
      </div>
    </div>
    <div className="graph-canvas" ref={host} aria-label="对象关系图谱" />
    <div className="graph-legend">
      <span className="caption">六类对象色标：{KINDS.join(" / ")}</span>
      <span className="caption">七类链接线型：{RELATIONS.join(" / ")}</span>
      <span className="caption">{visibleNodes.length} 节点 · {visibleEdges.length} 条边{nodes.length > MAX_NODES ? ` · 已按六类配额抽样至 ${MAX_NODES} 节点` : ""}</span>
    </div>
  </div>;
}
