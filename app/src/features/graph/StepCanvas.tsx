//
//  StepCanvas.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { useLayoutEffect, useRef, useState } from "react";
import { MarkerType, ReactFlow, type ReactFlowInstance, type Viewport } from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import { Button } from "../../design-system/controls";
import { Inline } from "../../design-system/layout";
import styles from "./StepCanvas.module.css";

type Props = {
  steps: readonly {
    id: string; title: string;
    position?: { x: number; y: number };
    next?: readonly { to: string; condition?: string }[];
  }[];
  selected?: string;
  initialFocus?: string;
  initial: Viewport;
  onMove: (camera: Viewport) => void;
  onSelect: (id: string) => void;
};

// The preview keeps linear positions. Only explicitly supplied paths have edges.
export function StepCanvas({ steps, selected, initial, initialFocus, onMove, onSelect }: Props) {
  const target = useRef<HTMLButtonElement>(null);
  // A measured node becomes focusable only after React Flow removes visibility:hidden.
  useLayoutEffect(() => {
    const button = target.current;
    const node = button?.closest(".react-flow__node");
    if (!button || !node) return;
    const restore = () => {
      if (getComputedStyle(button).visibility !== "visible") return;
      observer.disconnect();
      button.focus({ preventScroll: true });
    };
    const observer = new MutationObserver(restore);
    observer.observe(node, { attributes: true, attributeFilter: ["style"] });
    restore();
    return () => observer.disconnect();
  }, [initialFocus]);
  const instance = useRef<Pick<ReactFlowInstance, "zoomIn" | "zoomOut"> | null>(null);
  const [zoom, setZoom] = useState(initial.zoom);
  return <section data-path={steps.some(step => step.next) || undefined} className={styles.canvas} aria-label="Холст шагов">
    <ReactFlow nodes={steps.map(({id,title,position}, i) => ({
      id, position: position ?? { x: 48, y: 32 + i * 96 }, data: { label:
        <button ref={initialFocus === id ? target : undefined} className="nopan nodrag" data-focus={id} aria-pressed={selected === id} onClick={() => onSelect(id)}>{title}</button> },
      className: styles.step, selected: selected === id,
    }))} edges={steps.flatMap(step => (step.next ?? []).map(edge => ({
      id: step.id + "-" + edge.to, source: step.id, target: edge.to,
      label: edge.condition, markerEnd: { type: MarkerType.ArrowClosed, color: "var(--muted)" },
      style: { stroke: "var(--muted)" }, labelStyle: { fill: "var(--ink)" },
      labelBgStyle: { fill: "var(--paper)" },
    })))} defaultViewport={initial} onInit={flow => { instance.current = flow; }}
      onViewportChange={view => { setZoom(view.zoom); onMove(view); }}
      nodesFocusable={false}
      nodesConnectable={false} nodesDraggable={false} elementsSelectable={false}
      autoPanOnNodeFocus={false} deleteKeyCode={null} zoomOnDoubleClick={false}/>
    <Inline className={styles.tools}>
      <Button aria-label="Уменьшить" onClick={() => void instance.current?.zoomOut()}>−</Button>
      <output>{Math.round(zoom * 100)}%</output>
      <Button aria-label="Увеличить" onClick={() => void instance.current?.zoomIn()}>+</Button>
    </Inline>
  </section>;
}
