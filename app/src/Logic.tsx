//
//  Logic.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-26.
//

import { useRef, type ReactNode } from "react";

type Step = { id: string; title: string; nodes: string[] };
type Transition = { edge: number; from: string; to: string | null; condition: string };
type Choice = { at: string; alternatives: number[]; continuation: number | null };
export type Explanation = {
  draft: { start: string; steps: Step[]; transitions: Transition[]; choices: Choice[]; boundary: string };
  status: Record<number, { path: "possible" | "established" | "unresolved" }>;
};

export function Logic({ value, selected, select }: {
  value: Explanation; selected?: string; select: (id: string) => void;
}) {
  const { draft, status } = value;
  const steps = new Map(draft.steps.map(step => [step.id, step]));
  const buttons = useRef(new Map<string, HTMLButtonElement>());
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
    <div className="logic-scroll" tabIndex={0} role="region" aria-label="Граф действий">
      <div className="logic-tree">{visit(draft.start)}</div>
    </div>
    <div className="logic-boundary"><strong>Граница известного пути</strong> {draft.boundary}</div>
  </>;
}
