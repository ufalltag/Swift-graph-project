//
//  Graph.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useLayoutEffect, useMemo, useRef, type MutableRefObject } from "react";
import { Graph as Layout, layout } from "@dagrejs/dagre";
import {
  ReactFlow, Background, BaseEdge, EdgeLabelRenderer, MarkerType,
  type Viewport, type Edge, type EdgeProps, type Node, type ReactFlowInstance,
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
export function fullName(info: SymbolInfo, names: Names) {
  const parent = info.parent && names.get(info.parent);
  return info.kind === "method" && parent && ["type", "extension", "protocol"].includes(parent.kind)
    ? parent.name + "." + info.name : info.name;
}
export function targetName(link: Link, names: Names) {
  return link.target.kind === "resolved" ? fullName(names.get(link.target.node)!, names) : link.target.reference;
}

type Point = { x: number; y: number };
type Route = Edge<{ points: Point[]; caption: string; active: boolean; description: string; reveal: () => void; select: () => void }>;
function Transition({ id, data, markerEnd, style }: EdgeProps<Route>) {
  if (!data) return null;
  const { points, caption, select } = data;
  const center = points[Math.floor(points.length / 2)];
  const path = points.map(({ x, y }, i) => (i ? "L" : "M") + x + " " + y).join(" ");
  return <>
    <BaseEdge id={id} path={path} style={style} markerEnd={markerEnd} />
    <EdgeLabelRenderer>
      <button className="route nodrag nopan" aria-pressed={data.active} aria-label={data.description} style={{
        transform: "translate(-50%, -50%) translate(" + center.x + "px," + center.y + "px)",
        color: style?.stroke,
      }} onFocus={e => { if (e.target.matches(":focus-visible")) data.reveal(); }} onClick={select}>{caption}</button>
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

export type Camera = ReactFlowInstance<Node, Route>;
type GraphProps = {
  camera: MutableRefObject<Camera | null>; restore?: Viewport;
  root: string; links: Link[]; names: Names; selected?: number; node?: string;
  inspect: (link: Link) => void; focus: (id: string) => void;
};

export function Graph({ camera: flow, restore, root, links, names, node, selected, inspect, focus }: GraphProps) {
  const { graph, nodes, targets, paths } = useMemo(() => arrange(root, links), [root, links]);
  const frame = useRef<HTMLDivElement>(null);
  function center(id: string) {
    const { x, y } = graph.node(symbolKey(id));
    const offset = (frame.current?.clientHeight ?? 400) / 2;
    const zoom = Math.max(0.7, Math.min(1, ((frame.current?.clientWidth ?? 640) - 36) / 720));
    void flow.current?.setCenter(x, y + (id === root ? (offset - 62) / zoom : 0), { zoom });
  }
  function reveal(point: Point) {
    if (!flow.current || !frame.current) return;
    const { x, y, zoom } = flow.current.getViewport();
    const cx = point.x * zoom + x, cy = point.y * zoom + y;
    const margin = width * zoom / 2 + 6;
    if (cx < margin || cx > frame.current.clientWidth - margin ||
        cy < height * zoom / 2 + 6 || cy > frame.current.clientHeight - height * zoom / 2 - 60) {
      void flow.current.setCenter(point.x, point.y, { zoom: Math.max(zoom, 0.8) });
    }
  }
  function position(initial: boolean) {
    if (restore) {
      void flow.current?.setViewport(restore);
      return;
    }
    if (initial) center(root);
    if (node) reveal(graph.node(symbolKey(node)));
    else if (selected !== undefined) {
      const route = paths.find(p => p.link.id === selected);
      if (!route || (initial && route === paths[0])) return;
      const points = graph.edge(route.source, route.target, route.id).points;
      reveal(points[Math.floor(points.length / 2)]);
    }
  }
  useLayoutEffect(() => {
    if (flow.current) position(false);
  }, [node, selected, graph, restore]);
  useLayoutEffect(() => () => { flow.current = null; }, [flow]);
  const boxes: Node[] = graph.nodes().map(key => {
    const { x, y } = graph.node(key);
    const unresolved = targets.get(key);
    const id = nodes.get(key);
    const info = id === undefined ? undefined : names.get(id);
    const title = info ? fullName(info, names) : targetName(unresolved!, names);
    return {
      id: key, style: { pointerEvents: "all" }, position: { x: x - width / 2, y: y - height / 2 }, width, height,
      className: "symbol " + (info?.kind ?? "unknown") + (id === node && info ? " active" : ""),
      data: { label: <button title={title} className="nodrag nopan"
        onFocus={e => { if (e.target.matches(":focus-visible")) reveal({ x, y }); }}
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
      data: { points, active, caption: kinds[link.kind] + suffix,
        description: kinds[link.kind] + " · " + certainty[link.certainty] + " · № " + id + " → " + targetName(link, names),
        reveal: () => reveal(points[Math.floor(points.length / 2)]), select: () => inspect(link) },
      markerEnd: { type: MarkerType.ArrowClosed, color },
      style: { stroke: color, strokeWidth: active ? 2.8 : 1.7,
        strokeDasharray: link.certainty === "possible" ? "7 4" : link.certainty === "unresolved" ? "2 4" : undefined },
    };
  });
  return <div ref={frame} className="diagram">
    <ReactFlow<Node, Route> nodes={boxes} edges={routes} edgeTypes={edgeTypes}
      onInit={instance => { flow.current = instance; position(true); }}
      onEdgeClick={(_, edge) => edge.data?.select()}
      zoomOnDoubleClick={false} autoPanOnNodeFocus={false} panActivationKeyCode={null}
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
