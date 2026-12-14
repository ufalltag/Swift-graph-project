//
//  Inspector.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { certainty, fullName, kinds, symbols, targetName, type Link, type Names, type SymbolInfo } from "./Graph";

type Location = { file: string; start_byte: number; end_byte: number; revision: string };
type Proof = {
  location: Location; evidence: { kind: string; detail: string; location: Location }[];
  source: { error: string } | { text: string; line: number };
};
const evidenceNames: Record<string, string> = {
  index: "Индекс Swift", syntax: "Синтаксис", receiver_binding: "Привязка получателя",
  protocol_conformance: "Соответствие протоколу", api_contract: "Контракт API",
  callback_argument: "Аргумент обработчика", callback_binding: "Привязка обработчика",
  await: "Ожидание", after_await: "После await", guard_passed: "Условие guard",
  if_true: "Ветка if", if_false: "Ветка else", switch_case: "Ветка switch",
};
type Actions = { rid: number; names: Names; focus: (node: string) => void; inspect: (link: Link) => void };

function Evidence({ rid, edge }: { rid: number; edge: number }) {
  const [proof, setProof] = useState<Proof>();
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let current = true;
    invoke<Proof>("inspect_edge", { rid, edge }).then(
      p => { if (current) setProof(p); }, e => { if (current) setError(String(e)); });
    return () => { current = false; };
  }, [rid, edge, attempt]);
  if (error) return <p role="alert">{error}</p>;
  if (!proof) return <p role="status">Проверяем исходник…</p>;
  const { source, location, evidence } = proof;
  return <>
    <h3>Место вызова</h3>
    <div title={location.revision}>{location.file}</div>
    <small>{"line" in source && "Строка " + source.line + " · "}Байты {location.start_byte}–{location.end_byte}</small>
    {"error" in source ? <p role="alert">{source.error}</p> : <pre>{source.text}</pre>}
    <button className="text-action" onClick={() => {
      setProof(undefined); setAttempt(a => a + 1);
    }}>Проверить исходник снова</button>
    <h3>Доказательства · {evidence.length}</h3>
    {evidence.map(({ kind, detail, location: loc }, i) => <div key={i} className="fact">
      <strong>{evidenceNames[kind] ?? kind}</strong>
      <code>{detail}</code>
      <small title={loc.revision}>{loc.file} · {loc.start_byte}–{loc.end_byte}</small>
    </div>)}
  </>;
}

export function Inspector({ edge, rid, names, focus }: Actions & { edge: Link }) {
  const target = edge.target;
  const external = target.kind === "resolved" ? names.get(target.node)?.api : undefined;
  return <aside className="inspector" aria-label="Инспектор перехода">
    <h2>{kinds[edge.kind]} · № {edge.id}</h2>
    <strong className={edge.certainty}>{certainty[edge.certainty]}{edge.external && " · Внешний"}</strong>
    <div className="endpoints">
      <button onClick={() => focus(edge.source)}>{fullName(names.get(edge.source)!, names)}</button>
      <span>↓</span>
      {target.kind === "resolved" ? <button onClick={() => focus(target.node)}>{targetName(edge, names)}</button>
        : <><code>{target.reference}</code><p>{target.reason}</p></>}
    </div>
    {edge.preferred && <p>{edge.preferred}</p>}
    {external && <p>{external.summary}<br /><small>{external.sdk} · {external.path}:{external.line}</small></p>}
    <Evidence key={edge.id} rid={rid} edge={edge.id} />
  </aside>;
}

type Calls = { incoming: Link[]; outgoing: Link[] };
export function Callers({ node, rid, names, focus, inspect, chat }: Actions & { node: SymbolInfo; chat: () => void }) {
  const [calls, setCalls] = useState<Calls>();
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<Calls>("node_calls", { rid, node: node.id }).then(setCalls, e => setError(String(e)));
  }, [rid, node.id]);
  return <aside className="inspector" aria-label="Связи узла">
    <h2>{symbols[node.kind]} · {node.id}</h2>
    <code className="signature">{fullName(node, names)}</code>
    <small>{node.file}</small>
    {node.api && <p>{node.api.summary}<br /><small>{node.api.sdk} · {node.api.path}:{node.api.line}</small></p>}
    <button className="chat-action" onClick={chat}>Чат по сценарию</button>
    {error && <p role="alert">{error}</p>}
    {calls && (["incoming", "outgoing"] as const).map(direction => {
      const incoming = direction === "incoming";
      return <div key={direction}>
        <h3>{incoming ? "Входящие" : "Исходящие"} · {calls[direction].length}</h3>
        {calls[direction].map(link => {
          const id = incoming ? link.source : link.target.kind === "resolved" ? link.target.node : undefined;
          const name = id ? fullName(names.get(id)!, names) : targetName(link, names);
          return <div className="call-row" key={link.id}>
            <button onClick={() => id ? focus(id) : inspect(link)}>
              <code>{name}</code>
              <small>{kinds[link.kind]} · {certainty[link.certainty]}</small>
            </button>
            <button title="Показать доказательство" onClick={() => inspect(link)}>№ {link.id}</button>
          </div>;
        })}
      </div>;
    })}
  </aside>;
}
