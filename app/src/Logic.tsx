//
//  Logic.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-26.
//

import { targetName, type Link, type Names } from "./Graph";
import { useLayoutEffect, useRef, type ReactNode } from "react";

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

export function Logic({ value, selected, select, position, zoom, setZoom }: {
  position: { x: number; y: number }; zoom: number; setZoom: (scale: number) => void;
  value: Explanation; selected?: string; select: (id: string) => void;
}) {
  const { draft, status } = value;
  const steps = new Map(draft.steps.map(step => [step.id, step]));
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const scroll = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = scroll.current!;
    element.scrollTo(position.x, position.y);
    return () => {
      position.x = element.scrollLeft;
      position.y = element.scrollTop;
    };
  }, [position]);
  const previous = useRef({ selected, zoom });
  useLayoutEffect(() => {
    if (selected && (previous.current.selected !== selected || previous.current.zoom !== zoom)) buttons.current.get(selected)?.scrollIntoView({ block: "nearest", inline: "nearest" });
    previous.current = { selected, zoom };
  }, [selected, zoom]);
  const seen = new Set<string>();

  function branch(link: Transition): ReactNode {
    const possible = status[link.edge].path === "possible";
    return <div key={link.edge} data-edge={link.edge} className="logic-branch">
      <div className="logic-condition">
        {link.condition && <span>{link.condition}</span>}
        {possible && <small>Возможный переход</small>}
      </div>
      {link.to === null ? <div className="logic-end">Продолжение неизвестно</div> : visit(link.to)}
    </div>;
  }

  function visit(id: string): ReactNode {
    const step = steps.get(id)!;
    // A shared destination or a cycle links back to the existing step.
    if (seen.has(id)) return <button className="logic-ref" onClick={() => {
      select(id);
      buttons.current.get(id)?.focus();
    }}>К шагу «{step.title}»</button>;
    seen.add(id);
    const outgoing = draft.transitions.filter(link => link.from === id);
    const choices = draft.choices.filter(choice => choice.at === id);
    const tails = outgoing.filter(link => choices.some(choice => choice.continuation === link.edge));
    const branches = outgoing.filter(link => !tails.includes(link));
    const choice = choices.find(item => item.alternatives.length === branches.length
      && branches.every(link => item.alternatives.includes(link.edge)));
    return <>
      <button className="logic-step" data-step={id} aria-pressed={selected === id}
        ref={el => { if (el) buttons.current.set(id, el); else buttons.current.delete(id); }}
        onClick={() => select(id)}>{step.title}</button>
      {branches.length > 0 && <div className="logic-fork" role="group"
        aria-label={choice ? "Варианты выбора" : "Следующие действия"}>{branches.map(branch)}</div>}
      {tails.length > 0 && <div className="logic-join">
        <strong>{choice ? "После любого из вариантов" : "Общее продолжение"}</strong>
        {tails.map(branch)}
      </div>}
    </>;
  }

  return <>
    <div ref={scroll} className="logic-scroll" tabIndex={0} role="region" aria-label="Граф действий">
      <div className="logic-tree" style={{ zoom: zoom / 100 }}>{visit(draft.start)}</div>
    </div>
    <div className="canvas-bar footer">
      <button aria-label="Уменьшить граф действий" disabled={zoom <= 50} onClick={() => setZoom(zoom - 10)}>−</button>
      <button aria-label="Сбросить масштаб" onClick={() => setZoom(100)}>{zoom}%</button>
      <button aria-label="Увеличить граф действий" disabled={zoom >= 200} onClick={() => setZoom(zoom + 10)}>+</button>
    </div>
    <div className="logic-boundary"><strong>Граница известного пути</strong> {draft.boundary}</div>
  </>;
}
