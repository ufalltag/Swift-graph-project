//
//  Logic.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-26.
//

import { targetName, type Link, type Names } from "./Graph";
import { useMemo } from "react";
import { Network, type NetworkProps, type Vertex } from "./Network";

type Step = { id: string; title: string; nodes: string[]; operations: number[] };
type Transition = { edge: number; from: string; to: string | null; condition: string };
type Choice = { at: string; alternatives: number[]; continuation: number | null };
export type Explanation = {
  draft: { start: string; steps: Step[]; transitions: Transition[]; choices: Choice[]; boundary: string };
  status: Record<number, { path: "possible" | "established" | "unresolved" }>;
};

export function StepInspector({ value, step, edges, names, open, close }: {
  value: Explanation; step: Step; edges: Link[]; names: Names;
  open: (edge: Link) => void; close: () => void;
}) {
  const { draft, status } = value;
  const incoming = draft.transitions.filter(t => t.to === step.id);
  const outgoing = draft.transitions.filter(t => t.from === step.id);
  const title = (id: string) => draft.steps.find(item => item.id === id)?.title;
  function reason(link: Transition, before: boolean) {
    return <p key={link.edge}>
      <strong>{before ? title(link.from) : link.to ? title(link.to) : "Продолжение неизвестно"}</strong>
      {draft.choices.some(c => c.continuation === link.edge) && <small>После любого из вариантов</small>}
      {link.condition && <span>{link.condition}</span>}
      {status[link.edge].path === "possible" && <small>Возможный переход</small>}
    </p>;
  }
  const calls = new Set([...incoming.map(t => t.edge), ...step.operations, ...outgoing.map(t => t.edge)]);
  return <aside className="inspector step-details" aria-label="Инспектор действия">
    <button className="dismiss" aria-label="Закрыть инспектор" onClick={close}>×</button>
    <h2>{step.title}</h2>
    <h3>Почему этот шаг</h3>
    {step.id === draft.start && <p>С этого действия начинается сценарий.</p>}
    {incoming.map(t => reason(t, true))}
    {outgoing.length > 0 && <h3>Что дальше</h3>}
    {outgoing.map(t => reason(t, false))}
    <h3>Вызовы в Swift</h3>
    {[...calls].map(id => {
      const edge = edges.find(item => item.id === id);
      const label = step.operations.includes(id) ? "Внутри шага"
        : incoming.some(t => t.edge === id) ? "Вход" : "Выход";
      return edge ? <button key={id} onClick={() => open(edge)}>
        {label} · № {id}<code>{targetName(edge, names)}</code>
      </button> : <p key={id}>Вызов № {id} недоступен</p>;
    })}
  </aside>;
}

export function Logic({ value, ...props }: Pick<NetworkProps, "camera" | "restore" | "remember" | "positions" | "selected" | "focus"> & {
  value: Explanation;
}) {
  const { draft, status } = value;
  const { vertices, connections } = useMemo(() => {
    const vertices: Vertex[] = draft.steps.map(({ id, title }) => ({ id, title, kind: "action" }));
    const connections = draft.transitions.map(t => {
      const target = t.to ?? "unknown:" + t.edge;
      if (!t.to) vertices.push({ id: target, kind: "unknown", title: "Продолжение неизвестно", edge: t.edge });
      const path = status[t.edge].path;
      const label = [
        draft.choices.some(c => c.continuation === t.edge) && "После любого из вариантов",
        t.condition, path === "possible" && "Возможный переход",
        !t.to && "Продолжение неизвестно",
      ].filter(Boolean).join(" · ") || "Следующий шаг";
      return { id: t.edge, source: t.from, target, status: path, label,
        description: label + " → " + vertices.find(v => v.id === target)!.title };
    });
    return { vertices, connections };
  }, [draft, status]);
  return <>
    <Network {...props} logic root={draft.start} vertices={vertices} connections={connections}
      inspect={id => props.focus(connections.find(link => link.id === id)!.source)} />
    <div className="logic-boundary"><strong>Граница известного пути</strong> {draft.boundary}</div>
  </>;
}
