//
//  Graph.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useEffect, useMemo, useRef } from "react";
import { Graph as Layout, layout } from "@dagrejs/dagre";
import {
  ReactFlow, Background, BaseEdge, EdgeLabelRenderer, MarkerType,
  type Edge, type EdgeProps, type Node, type ReactFlowInstance,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";

export const kinds = {
  call: "Вызов", register_callback: "Регистрация", invoke_callback: "Обработчик",
  async_start: "Асинхронно", event_delivery: "Событие", publish_event: "Публикация",
  loop_enter: "Вход в цикл", loop_iteration: "Итерация", loop_back: "Повтор",
};
export const certainty = { established: "Установлен", possible: "Возможен", unresolved: "Цель неизвестна" };
export const symbols = {
  module: "Модуль", folder: "Папка", file: "Файл", type: "Тип", method: "Метод",
  protocol: "Протокол", extension: "Расширение", event: "Событие", closure: "Замыкание",
  external_operation: "Внешний API", loop_header: "Цикл", loop_body: "Тело цикла",
};
export type SymbolInfo = {
  id: string; name: string; kind: keyof typeof symbols; module: string; parent?: string; file?: string;
  api?: { summary: string; sdk: string; path: string; line: number };
};
export type Link = {
  id: number; source: string;
  target: { kind: "resolved"; node: string } | { kind: "unresolved"; reference: string; reason: string };
  kind: keyof typeof kinds; certainty: keyof typeof certainty; external: boolean; preferred?: string;
};
export type Names = Map<string, SymbolInfo>;
export function targetName(link: Link, names: Names) {
  return link.target.kind === "resolved" ? names.get(link.target.node)!.name : link.target.reference;
}

type Point = { x: number; y: number };
type Route = Edge<{ points: Point[]; caption: string; select: () => void }>;
function Transition({ id, data, markerEnd, style }: EdgeProps<Route>) {
  if (!data) return null;
  const { points, caption, select } = data;
  const center = points[Math.floor(points.length / 2)];
  const path = points.map(({ x, y }, i) => (i ? "L" : "M") + x + " " + y).join(" ");
  return <>
    <BaseEdge id={id} path={path} style={style} markerEnd={markerEnd} />
    <EdgeLabelRenderer>
      <button className="route nodrag nopan" style={{
        transform: "translate(-50%, -50%) translate(" + center.x + "px," + center.y + "px)",
        color: style?.stroke,
      }} onClick={select}>{caption}</button>
    </EdgeLabelRenderer>
  </>;
}
const edgeTypes = { transition: Transition };
const width = 216, height = 72;
const symbolKey = (id: string) => "symbol:" + id;
function arrange(root: string, links: Link[]) {
  const graph = new Layout({ multigraph: true });
  graph.setGraph({ rankdir: "TB", nodesep: 36, ranksep: 76, edgesep: 100 });
  const targets = new Map<string, Link>();
  const nodes = new Map([[symbolKey(root), root]]);
  for (const link of links) {
    nodes.set(symbolKey(link.source), link.source);
    if (link.target.kind === "resolved") nodes.set(symbolKey(link.target.node), link.target.node);
    else targets.set("unknown:" + link.id, link);
  }
  for (const key of [...nodes.keys(), ...targets.keys()]) graph.setNode(key, { width, height });
  const paths = links.map(link => {
    const source = symbolKey(link.source);
    const target = link.target.kind === "resolved" ? symbolKey(link.target.node) : "unknown:" + link.id;
    const id = String(link.id);
    graph.setEdge(source, target, {}, id);
    return { source, target, id, link };
  });
  layout(graph);
  return { graph, nodes, targets, paths };
}

type GraphProps = {
  root: string; links: Link[]; names: Names; selected?: number; node?: string;
  inspect: (link: Link) => void; focus: (id: string) => void;
};

export function Graph({ root, links, names, node, selected, inspect, focus }: GraphProps) {
  const { graph, nodes, targets, paths } = useMemo(() => arrange(root, links), [root, links]);
  const flow = useRef<ReactFlowInstance<Node, Route> | null>(null);
  const frame = useRef<HTMLDivElement>(null);
  function center(id: string) {
    const { x, y } = graph.node(symbolKey(id));
    const offset = (frame.current?.clientHeight ?? 400) / 2;
    const zoom = Math.max(0.7, Math.min(1, ((frame.current?.clientWidth ?? 640) - 36) / 720));
    void flow.current?.setCenter(x, y + (id === root ? (offset - 62) / zoom : 0), { zoom });

  }
  useEffect(() => {
    if (!node || !flow.current || !frame.current) return;
    const { x, y } = graph.node(symbolKey(node));
    const { x: left, y: top, zoom } = flow.current.getViewport();
    const cx = x * zoom + left, cy = y * zoom + top;
    const margin = width * zoom / 2;
    if (cx < margin || cx > frame.current.clientWidth - margin ||
        cy < 40 || cy > frame.current.clientHeight - 80) center(node);
  }, [node, graph]);
  const boxes: Node[] = graph.nodes().map(key => {
    const { x, y } = graph.node(key);
    const unresolved = targets.get(key);
    const id = nodes.get(key);
    const info = id === undefined ? undefined : names.get(id);
    const title = info ? info.name : targetName(unresolved!, names);
    return {
      id: key, style: { pointerEvents: "all" }, position: { x: x - width / 2, y: y - height / 2 }, width, height,
      className: "symbol " + (info?.kind ?? "unknown") + (id === node && info ? " active" : ""),
      data: { label: <button title={title} className="nodrag nopan"
        onClick={() => info ? focus(info.id) : inspect(unresolved!)}>
        <small>{info ? symbols[info.kind] : "Цель неизвестна"}</small>
        <code>{title}</code>
      </button> },
    };
  });
  const routes: Route[] = paths.map(({ link, id, source, target }) => {
    const points = graph.edge(source, target, id).points;
    const active = selected === link.id;
    const color = active ? "var(--accent)" : "var(--wire)";
    const suffix = link.certainty === "possible" ? " ?" : link.certainty === "unresolved" ? " …" : "";
    return { id, source, target, type: "transition",
      data: { points, caption: kinds[link.kind] + suffix, select: () => inspect(link) },
      markerEnd: { type: MarkerType.ArrowClosed, color },
      style: { stroke: color, strokeWidth: active ? 2.8 : 1.7,
        strokeDasharray: link.certainty === "possible" ? "7 4" : link.certainty === "unresolved" ? "2 4" : undefined },
    };
  });
  return <div ref={frame} className="diagram">
    <ReactFlow<Node, Route> nodes={boxes} edges={routes} edgeTypes={edgeTypes}
      onInit={instance => { flow.current = instance; center(root); }}
      onEdgeClick={(_, edge) => edge.data?.select()}
      nodesDraggable={false} nodesConnectable={false} elementsSelectable={false}
      nodesFocusable={false} edgesFocusable={false} deleteKeyCode={null} minZoom={0.05} maxZoom={2}>
      <Background gap={20} size={1} color="var(--dots)" />
    </ReactFlow>
    <div className="zoom">
      <button aria-label="Уменьшить" onClick={() => flow.current?.zoomOut()}>−</button>
      <button aria-label="Увеличить" onClick={() => flow.current?.zoomIn()}>+</button>
      <button onClick={() => center(node ?? root)}>К узлу</button>
      <button onClick={() => flow.current?.fitView({ padding: 0.1, maxZoom: 1 })}>Весь граф</button>
    </div>
  </div>;
}
