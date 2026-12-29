//
//  Navigator.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useEffect, useMemo, useRef, useState } from "react";
import { AnalysisWarnings, EmptyResult } from "./features/onboarding/AnalysisResult";
import type { DesktopProject, Summary } from "./domain/desktop";
import { AnalysisHistory } from "./app/AnalysisHistory";
import { desktop } from "./services/desktop";
import { ProjectSwitcher } from "./app/ProjectSwitcher";
import { startup } from "./services/startup";
import { nativeProjects } from "./services/projects";
import type { Catalog, Item } from "./domain/project";
import { Workspace, type Entry } from "./Workspace";
import { ProjectTree } from "./ProjectTree";
import type { Names } from "./Graph";
import "./legacy/navigator.css";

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

function Results({ catalog, codex, close }: { catalog: DesktopProject; codex: boolean; close: () => void }) {
  const [query, setQuery] = useState("");
  const [module, setModule] = useState("");
  const [event, setEvent] = useState("");
  const [items, setItems] = useState<Item[]>();
  const [error, setError] = useState("");
  const [sidebar, setSidebar] = useState(false);
  const [opened, setOpened] = useState<Entry>();
  const [tree, setTree] = useState(false);
  const [names, setNames] = useState<Names>();
  const [treeError, setTreeError] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const rows = useRef<HTMLDivElement>(null);
  const previous = useRef<HTMLButtonElement | null>(null);
  const { modules, events } = catalog;
  const labels = useMemo(() => moduleLabels(modules), [modules]);
  useEffect(() => {
    catalog.projectTree().then(
      list => setNames(new Map(list.map(n => [n.id, n]))),
      e => setTreeError(String(e)));
  }, [catalog]);
  const pending = useRef<"ArrowDown" | "Enter" | null>(null);

  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      catalog.search(query).then(
        result => { if (active) setItems(result); },
        reason => { if (active) setError(String(reason)); },
      );
    }, query ? 120 : 0);
    return () => { active = false; clearTimeout(timer); };
  }, [catalog, query]);

  useEffect(() => {
    if (!opened && !tree) (previous.current?.isConnected ? previous.current : search.current)?.focus();
  }, [opened, tree]);

  function changeQuery(value: string) {
    if (value === query) return;
    pending.current = null;
    setError("");
    setItems(undefined);
    setQuery(value);
  }

  const empty = items?.length === 0 && !query;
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
  return <div className={opened ? (sidebar ? "explorer" : "explorer collapsed") : "browse"}>
    <div className="sidebar">
      <div className="tabs">
        <button aria-pressed={!tree} onClick={() => setTree(false)}>Сценарии</button>
        <button aria-pressed={tree} onClick={() => setTree(true)}>Дерево проекта</button>
      </div>
      {treeError && <p role="alert">{treeError}</p>}
      {tree && names && <ProjectTree names={names} labels={labels} open={info =>
        setOpened({ id: info.id, title: info.name, summary: info.file ?? info.module })} />}
      {!tree && empty && <EmptyResult close={close}/>}
      <section hidden={tree || empty} aria-label="Поиск сценариев">
        <div className="filters">
          <input ref={search} type="search" aria-label="Поиск сценариев" spellCheck={false}
            placeholder={opened ? "Метод или вопрос" : "Имя метода или вопрос о сценарии"} value={query}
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
          {!hits ? "Ищем…" : hits.length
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
          {hits?.map(item => <button key={item.id} aria-current={opened?.id === item.id} onClick={e => {
            previous.current = e.currentTarget;
            setOpened(item);
          }}>
            <strong>{item.title}</strong>
            <span>{item.summary}</span>
            <small>{item.event} · {item.modules.map(m => labels.get(m)).join(", ")}</small>
          </button>)}
        </div>
      </section>
    </div>
    {opened && names && <Workspace sidebar={sidebar} toggleSidebar={() => setSidebar(!sidebar)} key={opened.id} reader={catalog} names={names} entry={opened} codex={codex}
      project={{ snapshot: catalog.snapshot, root: catalog.snapshots.find(([id]) => id === catalog.snapshot)![1] }}
      back={() => setOpened(undefined)} />}
  </div>;
}

type Props = {
  codex: boolean;
  local: boolean;
  initial: number | null;
  onPreview?: (id: number) => void;
  result?: { summary: Summary; error: string };
  close: () => void;
};

export function Navigator({ codex, local, initial, result, onPreview, close }: Props) {
  const [snapshot, setSnapshot] = useState(initial);
  const [switching, setSwitching] = useState(false);
  const remembered = useRef(initial);
  const [catalog, setCatalog] = useState<DesktopProject>();
  const [warning, setWarning] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    let resource: DesktopProject | undefined;
    nativeProjects.openProject({ local, snapshot }).then(result => {
      resource = result;
      if (!active) { void resource.close(); return; }
      setCatalog(result);
      if (remembered.current !== result.snapshot) {
        remembered.current = result.snapshot;
        setWarning("");
        void startup.remember({ local, snapshot: result.snapshot }).catch(reason => {
          if (active) setWarning(String(reason));
        });
      }
    }, reason => { if (active) setError(String(reason)); });
    return () => { active = false; void resource?.close(); };
  }, [local, snapshot]);

  async function choose(id: number) {
    if (!catalog || switching) return;
    setSwitching(true);
    setWarning("");
    try {
      if (!local) {
        await desktop.previewSnapshot(catalog.snapshot, id);
        onPreview?.(id);
      }
      setCatalog(undefined);
      setSnapshot(id);
    } catch (reason) {
      setWarning(String(reason));
    } finally {
      setSwitching(false);
    }
  }

  const [theme, setTheme] = useState("light dark");
  return <main className="navigator" style={{ colorScheme: theme }}>
    <header>
      <button className="secondary" disabled={switching} onClick={close}>‹ Проект</button>
      <ProjectSwitcher disabled={switching || (!catalog && !error)} release={catalog?.close}/>
      <h1>Сценарии</h1>
      {result && catalog?.snapshot === result.summary.snapshot &&
        <AnalysisWarnings warnings={result.summary.warnings} error={result.error}/>}
      <select aria-label="Оформление" value={theme} onChange={e => setTheme(e.target.value)}>
        <option value="light dark">Как в системе</option>
        <option value="light">Светлая тема</option>
        <option value="dark">Тёмная тема</option>
      </select>
      {catalog && <AnalysisHistory catalog={catalog} local={local} busy={switching} choose={choose}/>}
    </header>
    {warning && <p role="alert">{warning}</p>}
    {error ? <div role="alert"><p>{error}</p><button onClick={close}>Выбрать проект…</button></div> : catalog ? <Results catalog={catalog} codex={codex} close={close} /> :
      <p role="status">Открываем снимок…</p>}
  </main>;
}
