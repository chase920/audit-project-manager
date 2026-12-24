import { useEffect, useMemo, useRef, useState } from "react";
import cytoscape from "cytoscape";
import type { Core, ElementDefinition, NodeSingular, EdgeSingular, StylesheetJson } from "cytoscape";
import { Maximize2, ZoomIn, ZoomOut } from "lucide-react";
import { useApp } from "../app/AppContext";

export type GraphNode = { id: string; label: string; kind: string; meta?: string };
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

const KIND_VAR: Record<string, string> = {
  "资料": "--accent", "脚本": "--info", "记录": "--success",
  "异常": "--danger", "成果": "--warning", "编译页": "--muted",
};

const REL_STYLE: Record<string, { line: string; color: string; dash?: string }> = {
  reference: { line: "solid", color: "--muted" },
  embed: { line: "dotted", color: "--info" },
  derive: { line: "dashed", color: "--success" },
  evidence: { line: "solid", color: "--accent" },
  contradicts: { line: "dashed", color: "--danger" },
  supports: { line: "solid", color: "--success" },
  supersedes: { line: "dotted", color: "--warning" },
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
      "--surface", "--text", "--line", "--accent", "--muted",
      ...Object.values(KIND_VAR), ...Object.values(REL_STYLE).map(item => item.color),
    ]);
    const vars: Record<string, string> = {};
    for (const key of keys) vars[key] = cssVar(key, "#5269D8");
    const bg = vars["--surface"];
    const text = vars["--text"];
    const accent = vars["--accent"];

    const elements: ElementDefinition[] = [
      ...visibleNodes.map(n => ({ data: { id: n.id, label: n.label.length > 26 ? n.label.slice(0, 25) + "…" : n.label, kind: n.kind, full: n } })),
      ...visibleEdges.map(e => ({ data: { id: e.id, source: e.source, target: e.target, relation: e.relation, full: e } })),
    ];

    const style: StylesheetJson = [
      { selector: "node", style: {
        "background-color": (ele: NodeSingular) => vars[KIND_VAR[ele.data("kind")] || "--accent"],
        "label": "data(label)", "color": text, "font-size": "11px", "text-valign": "bottom", "text-halign": "center",
        "text-margin-y": 5, "text-background-color": bg, "text-background-opacity": 0.9, "text-background-padding": "2px",
        "width": 28, "height": 28, "border-width": 1, "border-color": bg, "overlay-opacity": 0,
      } },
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
        <select value={effectiveLayout} onChange={e => setLayout(e.target.value as "cose" | "breadthfirst" | "circle")} aria-label="图谱布局">
          <option value="cose">力导向{visibleNodes.length > 250 ? "（大图较慢）" : ""}</option>
          <option value="breadthfirst">层次</option><option value="circle">环形</option>
        </select>
        <input value={filter} onChange={e => setFilter(e.target.value)} placeholder="高亮节点名称" style={{ width: 150 }} />
        <button type="button" className="btn btn-ghost" aria-label="放大" onClick={() => cy.current?.zoom(cy.current.zoom() * 1.2)}><ZoomIn size={15} /></button>
        <button type="button" className="btn btn-ghost" aria-label="缩小" onClick={() => cy.current?.zoom(cy.current.zoom() / 1.2)}><ZoomOut size={15} /></button>
        <button type="button" className="btn btn-ghost" aria-label="适配视图" onClick={() => cy.current?.fit(undefined, 40)}><Maximize2 size={15} /></button>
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
