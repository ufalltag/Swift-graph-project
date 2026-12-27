//
//  Network.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-27.
//

import { useLayoutEffect, useMemo, useRef, useState, type MutableRefObject } from "react";
import { forceSimulation, forceLink, forceManyBody, forceCollide, forceX, forceY } from "d3-force";
import { ReactFlow, BaseEdge, EdgeLabelRenderer, MarkerType, type Edge, type EdgeProps,
  type Node, type ReactFlowInstance, type Viewport, type XYPosition } from "@xyflow/react";
import "@xyflow/react/dist/style.css";

export type Vertex = { id: string; title: string; caption?: string; kind: string; edge?: number };
export type Connection = {
  source: string; target: string; id: number; status: "possible" | "established" | "unresolved";
  label: string; description: string;
};
type Dot = XYPosition & { id: string; radius: number };
type Route = Edge<{
  link: Connection; from: Dot; to: Dot; bend: number; active: boolean;
  select: () => void; reveal: (p: XYPosition) => void;
}>;
export type Camera = ReactFlowInstance<Node, Route>;
export type NetworkProps = {
  root: string; vertices: Vertex[]; connections: Connection[];
  camera: MutableRefObject<Camera | null>; restore?: Viewport;
  positions: Map<string, XYPosition>; selected?: string; edge?: number;
  focus: (id: string) => void; inspect: (id: number) => void;
  logic?: boolean; remember?: (viewport: Viewport) => void;
};

// Reserve a row for each leaf. Shared destinations and cycles keep their first position.
function placeSteps(dots: Dot[], links: Connection[], root: string) {
  const available = new Map(dots.map(dot => [dot.id, dot]));
  let row = 0;
  function place(id: string, depth: number): number | undefined {
    const dot = available.get(id);
    if (!dot) return;
    available.delete(id);
    const children = links.filter(link => link.source === id)
      .map(link => place(link.target, depth + 1)).filter(y => y !== undefined);
    const y = children.length ? (children[0] + children[children.length - 1]) / 2 : row++ * 124;
    dot.x = depth * 272 + (children.length ? 0 : (row % 2) * 94);
    dot.y = y + (depth % 2 ? -38 : 10);
    return y;
  }
  place(root, 0);
  for (const id of available.keys()) place(id, 0);
}

function arrange(vertices: Vertex[], links: Connection[], root: string, logic: boolean) {
  const degree = new Map<string, number>();
  const groups = new Map<string, Connection[]>();
  for (const link of links) {
    for (const id of [link.source, link.target]) degree.set(id, (degree.get(id) ?? 0) + 1);
    const key = JSON.stringify([link.source, link.target].sort());
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(link);
  }
  const bends = new Map<number, number>();
  for (const group of groups.values()) group.forEach((link, i) => {
    const offset = link.source === link.target ? i : i - (group.length - 1) / 2;
    bends.set(link.id, offset * (link.source > link.target ? -44 : 44));
  });
  const dots = vertices.map(({ id }, i) => ({
    id, radius: (logic ? 7 : 4) + Math.min(12, Math.sqrt(degree.get(id) ?? 1) * 2.6) + (id === root ? 3 : 0),
    x: Math.cos(i * 2.4) * Math.sqrt(i) * 50, y: Math.sin(i * 2.4) * Math.sqrt(i) * 50,
  }));
  if (logic) {
    placeSteps(dots, links, root);
    return { dots, bends };
  }
  // Solve once, off the animation loop. D3 mutates its own copies of the links.
  const simulation = forceSimulation(dots).stop()
    .force("links", forceLink<Dot, { source: string; target: string }>(links.map(({ source, target }) => ({ source, target })))
      .id(d => d.id).distance(135).strength(0.65))
    .force("charge", forceManyBody().strength(-780))
    .force("collision", forceCollide(68))
    .force("x", forceX().strength(0.045)).force("y", forceY().strength(0.12));
  simulation.tick(140);
  const start = dots.find(dot => dot.id === root)!;
  // Orient the entry towards the left so the path reads across the canvas.
  const angle = Math.PI - Math.atan2(start.y, start.x);
  const cos = Math.cos(angle), sin = Math.sin(angle);
  for (const dot of dots) {
    const { x, y } = dot;
    dot.x = x * cos - y * sin;
    dot.y = x * sin + y * cos;
  }
  return { dots, bends };
}

function Transition({ id, data, markerEnd, style }: EdgeProps<Route>) {
  if (!data) return null;
  const { from: a, to: b, link, bend } = data;
  const dx = b.x - a.x, dy = b.y - a.y, length = Math.hypot(dx, dy) || 1;
  const cx = (a.x + b.x) / 2 - dy / length * bend;
  const cy = (a.y + b.y) / 2 + dx / length * bend;
  const end = (dot: Dot) => {
    const scale = (dot.radius + 3) / (Math.hypot(cx - dot.x, cy - dot.y) || 1);
    return [dot.x + (cx - dot.x) * scale, dot.y + (cy - dot.y) * scale];
  };
  const loop = a.id === b.id;
  const size = 54 + bend;
  const path = loop
    ? `M${a.x - a.radius},${a.y} c${-size},${-size} ${size + 2*a.radius},${-size} ${2*a.radius},0`
    : `M${end(a)} Q${cx},${cy} ${end(b)}`;
  const x = (a.x + 2 * cx + b.x) / 4, y = loop ? a.y - size * .75 : (a.y + 2 * cy + b.y) / 4;
  return <>
    <BaseEdge id={id} path={path} style={style} markerEnd={markerEnd} />
    <EdgeLabelRenderer>
      <button className="route nodrag nopan" data-edge={id} aria-pressed={data.active}
        aria-label={link.description} style={{ left: x, top: y }}
        onFocus={e => { if (e.target.matches(":focus-visible")) data.reveal({ x, y }); }}
        onClick={data.select}><span>{link.label}</span></button>
    </EdgeLabelRenderer>
  </>;
}
const edgeTypes = { transition: Transition };

export function Network({ vertices, connections, root, selected, edge, camera, positions,
  restore, focus, inspect, logic = false, remember }: NetworkProps) {
  const frame = useRef<HTMLDivElement>(null);
  const fitted = useRef<Viewport | null>(null);
  const [hover, setHover] = useState<string>();
  const [hoverEdge, setHoverEdge] = useState<number>();
  const [zoom, setZoom] = useState(restore?.zoom ?? 1);
  const [dragged, setDragged] = useState<Dot>();
  const { dots, bends } = useMemo(() => arrange(vertices, connections, root, logic), [vertices, connections, root, logic]);
  const points = new Map(dots.map(dot => [dot.id,
    dragged?.id === dot.id ? dragged : { ...dot, ...positions.get(dot.id) }]));
  const neighbors = new Set([hover]);
  if (hover) for (const link of connections) {
    if (link.source === hover) neighbors.add(link.target);
    if (link.target === hover) neighbors.add(link.source);
  }
  function fit() {
    const el = frame.current;
    if (!el || !camera.current) return;
    const xs = [...points.values()].map(p => p.x), ys = [...points.values()].map(p => p.y);
    const x = Math.min(...xs), y = Math.min(...ys), w = Math.max(...xs) - x, h = Math.max(...ys) - y;
    const scale = Math.max(.05, Math.min(1.25, el.clientWidth / (w + 240), (el.clientHeight - 42) / (h + 152)));
    fitted.current = { zoom: scale, x: el.clientWidth / 2 - (x + w / 2) * scale,
      y: (el.clientHeight - 42) / 2 - (y + h / 2 + 16) * scale };
    void camera.current.setViewport(fitted.current);
  }
  function reveal(point: XYPosition) {
    if (!camera.current || !frame.current) return;
    const { x, y, zoom } = camera.current.getViewport();
    const cx = point.x * zoom + x, cy = point.y * zoom + y;
    if (zoom < .65 || cx < 96 || cx > frame.current.clientWidth - 96 ||
        cy < 32 || cy > frame.current.clientHeight - 105) {
      void camera.current.setCenter(point.x, point.y, { zoom: Math.max(zoom, .9) });
    }
  }
  function locate() {
    const link = connections.find(l => l.id === edge);
    if (selected) reveal(points.get(selected)!);
    else if (link) {
      const a = points.get(link.source)!, b = points.get(link.target)!;
      reveal({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
    }
  }
  useLayoutEffect(() => {
    if (!camera.current) return;
    if (restore && !logic) void camera.current.setViewport(restore);
    else locate();
  }, [selected, edge, dots, restore]);
  useLayoutEffect(() => () => { camera.current = null; }, [camera]);
  useLayoutEffect(() => {
    const observer = new ResizeObserver(() => {
      const current = camera.current?.getViewport();
      const last = fitted.current;
      if (current && last && current.zoom === last.zoom && current.x === last.x && current.y === last.y) fit();
    });
    observer.observe(frame.current!);
    return () => observer.disconnect();
  }, [dots]);

  const selectedLink = connections.find(l => l.id === edge);
  const nodes: Node[] = vertices.map(({ id, title, caption, kind, edge: unknown }) => {
    const { x, y, radius } = points.get(id)!;
    const active = selected === id || (unknown !== undefined && unknown === edge);
    const faded = hover && !neighbors.has(id);
    const endpoint = selectedLink?.source === id || selectedLink?.target === id;
    const shortName = title.split("(")[0].split(".").pop() || title;
    const label = logic ? title : caption ?? (title.includes("(") ? shortName + "()" : shortName);
    const important = active || endpoint || id === root || (radius > 9 && zoom > .36);
    const hideLabel = !logic && !important && !neighbors.has(id) && zoom < (unknown === undefined ? .72 : .96);
    return { id, position: { x: x - radius, y: y - radius }, width: radius * 2, height: radius * 2,
      className: ["symbol", kind, active && "active", id === root && "origin", faded && "dim",
        hover === id && "hot", hideLabel && "distant", endpoint && "endpoint"].filter(Boolean).join(" "),
      zIndex: hover === id ? 3 : active || endpoint ? 2 : 1,
      data: { label: <button title={title} aria-label={title} aria-pressed={active}
        data-step={logic && unknown === undefined ? id : undefined} className={logic ? (unknown !== undefined ? "logic-end" : "logic-step") : undefined}
        onFocus={e => { if (e.target.matches(":focus-visible")) reveal({ x, y }); }}
        onClick={() => unknown !== undefined ? inspect(unknown) : focus(id)}>
        <code style={{ fontSize: Math.min(20, Math.max(12, (logic ? 14 : 12.5) / zoom)) }}>{label}</code>
      </button> },
    };
  });
  const routes: Route[] = connections.map(link => {
    const { source, target, id, status } = link;
    const active = edge === id;
    const hot = hover ? source === hover || target === hover : hoverEdge === id || active || selected === source || selected === target;
    const color = hot ? "var(--sky)" : "var(--wire)";
    return { id: String(id), source, target, type: "transition",
      data: { link, active, from: points.get(source)!, to: points.get(target)!, bend: bends.get(id)!,
        reveal, select: () => inspect(id) },
      markerEnd: { type: MarkerType.ArrowClosed, color, width: 9, height: 9 },
      style: { stroke: color, opacity: hover && !hot ? .18 : 1, strokeWidth: hot ? 2 : 1.35,
        strokeDasharray: status === "possible" ? "7 4" : status === "unresolved" ? "2 4" : undefined } };
  });
  const hint = connections.find(link => link.id === hoverEdge)
    ?? (logic && hover ? connections.find(link => link.target === hover) : undefined);
  return <div ref={frame} className={logic ? "diagram logic" : "diagram"} role="region"
    aria-label={logic ? "Граф действий" : "Граф вызовов"}>
    <ReactFlow<Node, Route> nodes={nodes} edges={routes} edgeTypes={edgeTypes} defaultViewport={restore}
      onInit={instance => {
        camera.current = instance;
        if (restore) void instance.setViewport(restore);
        else { fit(); if (edge !== undefined && edge !== connections[0]?.id) locate(); }
      }}
      onViewportChange={view => { setZoom(view.zoom); if (camera.current) remember?.(view); }}
      onNodeDragStart={() => { fitted.current = null; }}
      onNodeDragStop={() => {
        setHover(undefined);
        setDragged(undefined);
      }}
      onNodeMouseEnter={(_, n) => setHover(n.id)} onNodeMouseLeave={() => setHover(undefined)}
      onEdgeMouseEnter={(_, e) => setHoverEdge(Number(e.id))} onEdgeMouseLeave={() => setHoverEdge(undefined)}
      onEdgeClick={(_, e) => e.data?.select()}
      onNodesChange={changes => {
        for (const change of changes) if (change.type === "position" && change.position) {
          const r = points.get(change.id)!.radius;
          const point = { x: change.position.x + r, y: change.position.y + r };
          positions.set(change.id, point);
          if (change.dragging) setDragged({ ...point, id: change.id, radius: r });
        }
      }}
      zoomOnDoubleClick={false} autoPanOnNodeFocus={false} panActivationKeyCode={null}
      nodeDragThreshold={4} nodesConnectable={false} elementsSelectable={false}
      nodesFocusable={false} edgesFocusable={false} deleteKeyCode={null} minZoom={0.05} maxZoom={3} />
    {hint && <div className="edge-hint">{hint.label}</div>}
    <div className="zoom">
      <button aria-label="Уменьшить" onClick={() => { void camera.current?.zoomOut(); }}>−</button>
      <button title="Весь граф" aria-label="Весь граф" onClick={fit}>{Math.round(zoom * 100)}%</button>
      <button aria-label="Увеличить" onClick={() => { void camera.current?.zoomIn(); }}>+</button>
      <button title="К узлу" aria-label="К узлу" onClick={() => {
        const { x, y } = points.get(selected ?? root)!;
        void camera.current?.setCenter(x, y, { zoom: 1.2 });
      }}>◎</button>
    </div>
  </div>;
}
