//
//  Navigator.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useEffect, useMemo, useRef, useState } from "react";
import { invoke, Resource } from "@tauri-apps/api/core";
import "./navigator.css";

type Catalog = {
  rid: number;
  snapshot: number;
  snapshots: [number, string][];
  events: string[];
  modules: Record<string, string | null>;
};
type Item = { id: string; event: string; title: string; summary: string; modules: string[] };
const kinds = {
  call: "Вызов", invoke_callback: "Вызов обработчика", async_start: "Асинхронный запуск",
  event_delivery: "Доставка события", publish_event: "Публикация события",
  loop_enter: "Вход в цикл", loop_iteration: "Итерация", loop_back: "Возврат к условию",
};
const certainty = { established: "Установлен", possible: "Возможен", unresolved: "Цель неизвестна" };
type Step = { from: string; to: string; kind: keyof typeof kinds; certainty: keyof typeof certainty };

function moduleLabels(modules: Catalog["modules"]) {
  const labels = new Map<string, string>();
  const used = new Set<string>();
  const duplicates = new Set<string>();
  for (const [id, folder] of Object.entries(modules)) {
    const match = id.match(/(?:^|\/)([^/]+)\.xcodeproj:([A-F0-9]{24})$/i);
    const label = match ? match[1] + " · " + (folder || match[2].slice(-6)) : id;
    if (used.has(label)) duplicates.add(label);
    used.add(label);
    labels.set(id, label);
  }
  for (const [id, label] of labels) if (duplicates.has(label)) labels.set(id, id);
  return labels;
}

function Chain({ rid, item, back }: { rid: number; item: Item; back: () => void }) {
  const [steps, setSteps] = useState<Step[]>();
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<Step[]>("scenario_steps", { rid, entry: item.id }).then(setSteps, e => setError(String(e)));
  }, [rid, item.id]);
  return <article className="chain" onKeyDown={e => { if (e.key === "Escape") back(); }}>
    <button autoFocus className="secondary" onClick={back}>‹ К результатам</button>
    <h1>{item.title}</h1>
    <code>{item.event}</code>
    <p>{item.summary}</p>
    {error ? <p role="alert">{error}</p> : !steps ? <p role="status">Загружаем переходы…</p> : <>
      <h2>Переходы · {steps.length}</h2>
      {!steps.length && <p>Переходы из события не найдены.</p>}
      <ol>{steps.map((step, index) => <li key={index}>
        <small>{kinds[step.kind]} · {certainty[step.certainty]}</small>
        <div><code>{step.from}</code> → <code>{step.to}</code></div>
      </li>)}</ol>
    </>}
  </article>;
}

function Results({ catalog }: { catalog: Catalog }) {
  const [query, setQuery] = useState("");
  const [module, setModule] = useState("");
  const [event, setEvent] = useState("");
  const [items, setItems] = useState<Item[]>();
  const [error, setError] = useState("");
  const [opened, setOpened] = useState<Item>();
  const search = useRef<HTMLInputElement>(null);
  const rows = useRef<HTMLDivElement>(null);
  const previous = useRef<HTMLButtonElement | null>(null);
  const { rid, modules, events } = catalog;
  const labels = useMemo(() => moduleLabels(modules), [modules]);
  const pending = useRef<"ArrowDown" | "Enter" | null>(null);

  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      invoke<Item[]>("search_scenarios", { rid, query }).then(
        result => { if (active) setItems(result); },
        reason => { if (active) setError(String(reason)); },
      );
    }, query ? 120 : 0);
    return () => { active = false; clearTimeout(timer); };
  }, [rid, query]);

  useEffect(() => {
    if (!opened) (previous.current ?? search.current)?.focus();
  }, [opened]);

  function changeQuery(value: string) {
    if (value === query) return;
    pending.current = null;
    setError("");
    setItems(undefined);
    setQuery(value);
  }

  const hits = items?.filter(i => (!module || i.modules.includes(module)) && (!event || i.event === event));
  function activate(key: "Enter" | "ArrowDown") {
    const first = rows.current?.querySelector("button");
    if (key === "Enter") first?.click();
    else first?.focus();
  }

  useEffect(() => {
    const key = pending.current;
    pending.current = null;
    if (items && key && document.activeElement === search.current) activate(key);
  }, [items]);
  return <>
    <section hidden={!!opened} aria-label="Поиск сценариев">
      <div className="filters">
        <input ref={search} type="search" aria-label="Поиск сценариев" spellCheck={false}
          placeholder="Имя метода или вопрос о сценарии" value={query}
          onChange={e => changeQuery(e.target.value)}
          onKeyDown={e => {
            if (e.nativeEvent.isComposing) return;
            if (e.key === "ArrowDown" || e.key === "Enter") {
              e.preventDefault();
              if (!items && !error) pending.current = e.key;
              else activate(e.key);
            }
          }} />
        <select aria-label="Модуль" value={module} onChange={e => setModule(e.target.value)}>
          <option value="">Все модули</option>
          {Array.from(labels, ([m, label]) => <option key={m} value={m} title={m}>{label}</option>)}
        </select>
        <select aria-label="Событие" value={event} onChange={e => setEvent(e.target.value)}>
          <option value="">Все события</option>
          {events.map(name => <option key={name}>{name}</option>)}
        </select>
        <button className="secondary" onClick={() => {
          changeQuery(""); setModule(""); setEvent(""); search.current?.focus();
        }}>Сбросить</button>
      </div>
      {error ? <p role="alert">{error}</p> : <div className="count" role="status">
        {!hits ? "Ищем…" : !events.length ? "В снимке нет событий." : hits.length
          ? "Найдено сценариев · " + hits.length : "Ничего не найдено. Измените запрос или фильтры."}
      </div>}
      <div className="hits" ref={rows} onKeyDown={e => {
        if (!(e.target instanceof HTMLButtonElement)) return;
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          const next = e.key === "ArrowDown" ? e.target.nextElementSibling : e.target.previousElementSibling;
          if (next instanceof HTMLButtonElement) next.focus();
          else if (e.key === "ArrowUp") search.current?.focus();
        }
      }}>
        {hits?.map(item => <button key={item.id} onClick={e => {
          previous.current = e.currentTarget;
          setOpened(item);
        }}>
          <strong>{item.title}</strong>
          <span>{item.summary}</span>
          <small>{item.event} · {item.modules.map(m => labels.get(m)).join(", ")}</small>
        </button>)}
      </div>
    </section>
    {opened && <Chain rid={rid} item={opened} back={() => setOpened(undefined)} />}
  </>;
}

type Props = { local: boolean; initial: number | null; close: () => void };

export function Navigator({ local, initial, close }: Props) {
  const [snapshot, setSnapshot] = useState(initial);
  const [catalog, setCatalog] = useState<Catalog>();
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    let resource: Resource | undefined;
    invoke<Catalog>("open_navigator", { local, snapshot }).then(result => {
      resource = new Resource(result.rid);
      if (active) setCatalog(result);
      else void resource.close();
    }, reason => { if (active) setError(String(reason)); });
    return () => { active = false; void resource?.close(); };
  }, [local, snapshot]);

  return <main className="navigator">
    <header>
      <button className="secondary" onClick={close}>‹ Проект</button>
      <h1>Сценарии</h1>
      {catalog && <select aria-label="Снимок" value={catalog.snapshot} disabled={!local}
        onChange={e => { setCatalog(undefined); setSnapshot(Number(e.target.value)); }}>
        {catalog.snapshots.map(([id, path]) => <option key={id} value={id} title={path}>
          № {id} · {path.split("/").pop() || path}
        </option>)}
      </select>}
    </header>
    {error ? <p role="alert">{error}</p> : catalog ? <Results catalog={catalog} /> :
      <p role="status">Открываем снимок…</p>}
  </main>;
}
