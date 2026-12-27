//
//  Workspace.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Chat, type Project } from "./Chat";
import type { Viewport, XYPosition } from "@xyflow/react";
import { Graph, type Camera, type Link, type Names } from "./Graph";
import { Inspector, Callers } from "./Inspector";
import { Logic, StepInspector, type Explanation } from "./Logic";
import "./workspace.css";

export type Entry = { id: string; title: string; summary: string };
type Props = { sidebar: boolean; toggleSidebar: () => void; entry: Entry; rid: number; names: Names; codex: boolean; project: Project; back: () => void };
type Selection = { node: string } | { edge: Link };
type View = { root: string; selection?: Selection; expanded: boolean; restore?: Viewport };

function NodeChat({ rid, project, codex, subject, close }: {
  rid: number; project: Project; codex: boolean; subject: string; close: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    element.querySelector("input")?.focus();
    return () => element.close();
  }, []);
  return <dialog ref={dialog} onCancel={e => e.preventDefault()} className="node-chat">
    <Chat context={{ rid, subject }} project={project} close={close} codex={codex} />
  </dialog>;
}

function useExplanation(rid: number, entry: string, codex: boolean) {
  const [code, setCode] = useState(false);
  const [value, setValue] = useState<Explanation | null>();
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  useEffect(() => {
    let active = true;
    invoke<Explanation | null>("saved_actions", { rid, entry }).then(
      result => { if (active) setValue(result ?? null); },
      reason => { if (active) { setError(String(reason)); setValue(null); } });
    return () => { active = false; };
  }, [rid, entry]);

  async function generate() {
    setPending(true);
    setError("");
    try {
      setValue(await invoke<Explanation>("generate_actions", { rid, entry, codex }));
      setCode(false);
    }
    catch (reason) { setError(String(reason)); }
    finally { setPending(false); }
  }

  return { value, code, setCode, pending, generate, error };
}

function Actions({ state, codex, focus, count }: {
  state: ReturnType<typeof useExplanation>; codex: boolean; focus: (id: string) => void; count: number;
}) {
  const { value, pending, generate, error } = state;
  const [query, setQuery] = useState("");
  if (value === undefined || (!value && !count)) return null;
  const matches = value?.draft.steps.filter(step => step.title.toLowerCase().includes(query.trim().toLowerCase()));
  return <section className="action-search" aria-label="Действия сценария" onKeyDown={e => e.stopPropagation()}>
    {value ? <>
      <input type="search" aria-label="Найти действие" placeholder="Найти действие" value={query}
        onChange={e => setQuery(e.target.value)}
        onKeyDown={e => { if (e.key === "Enter" && matches?.length) focus(matches[0].id); }} />
      {query.trim() && <span role="status">{matches?.length ? "Найдено · " + matches.length : "Нет совпадений"}</span>}
      {query.trim() && <div className="action-hits">{matches?.map(step =>
        <button key={step.id} onClick={() => focus(step.id)}>{step.title}</button>)}</div>}
    </> : <>
      <button className="secondary" disabled={pending} onClick={generate}>
        {pending ? "Создаём объяснение…" : "Создать объяснение"}
      </button>
      <span>{codex ? "Codex" : "OpenAI API"} получит фрагменты кода. Результат сохранится в этой базе.</span>
    </>}
    {!value && count > 32 && <span>Для генерации берём первые 32 перехода.</span>}
    {error && <span role="alert">{error}</span>}
  </section>;
}

export function Workspace({ sidebar, toggleSidebar, rid, names, entry, codex, project, back }: Props) {
  const state = useExplanation(rid, entry.id, codex);
  const logic = state.value && !state.code;
  const [showInspector, setShowInspector] = useState(true);
  const [selected, setSelected] = useState<string>();
  const step = logic && state.value?.draft.steps.find(item => item.id === selected);
  const logicView = useRef<Viewport | undefined>(undefined);
  const logicPositions = useRef(new Map<string, XYPosition>());
  const codePositions = useRef(new Map<string, XYPosition>());
  const [scenario, setScenario] = useState<Link[]>([]);
  const canvas = useRef<HTMLDivElement>(null);
  const [history, setHistory] = useState<View[]>([]);
  const [view, setView] = useState<View>({ root: entry.id, expanded: false });
  const { root, expanded, selection } = view;
  const [graph, setGraph] = useState<{ root: string; edges: Link[] }>();
  const [error, setError] = useState("");
  const [chat, setChat] = useState("");
  const [busy, setBusy] = useState(false);
  const camera = useRef<Camera | null>(null);
  const title = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    title.current?.focus();
    let current = true;
    setError("");
    invoke<{ edges: Link[] }>("scenario_steps", { rid, entry: root }).then(
      result => {
        if (!current) return;
        setGraph({ root, edges: result.edges });
        if (root === entry.id) setScenario(result.edges);
      },
      e => { if (current) setError(String(e)); });
    return () => { current = false; };
  }, [root, rid, entry.id]);
  useEffect(() => {
    // Removing the focused inspector row or branch must not strand shortcuts on the document.
    if (document.activeElement === document.body) title.current?.focus({ preventScroll: true });
  }, [view]);
  const links = useMemo(() => graph?.root === root
    ? graph.edges.filter(edge => expanded || edge.preferred) : [], [graph, expanded, root]);

  const alternative = graph?.edges.find(e => !e.preferred);
  function visit(next: View) {
    if (next.selection) setShowInspector(true);
    const restore = camera.current?.getViewport();
    setHistory(old => [...old.slice(-49), { ...view, restore }]);
    setView({ ...next, restore: undefined });
  }
  function toggle() {
    if (!alternative) return;
    if (expanded) {
      // Return directly to the point where this branch was opened, even after inspecting its nodes.
      let index = history.length - 1;
      while (index >= 0 && (history[index].root !== root || history[index].expanded)) index--;
      if (index >= 0) {
        setView(history[index]);
        setHistory(history.slice(0, index));
      } else visit({ root, expanded: false });
    } else visit({ root, expanded: true, selection: { edge: alternative } });
  }
  function undo() {
    if (!history.length) return back();
    setView(history[history.length - 1]);
    setHistory(history.slice(0, -1));
  }
  function focus(node: string) {
    const visible = node === root || links.some(e => e.target.kind === "resolved" && e.target.node === node);
    visit({ root: visible ? root : node, expanded: visible && expanded, selection: { node } });
  }
  function inspect(edge: Link) {
    const shown = links.find(e => e.id === edge.id);
    if (shown) visit({ ...view, selection: { edge: shown } });
    else visit({ root: edge.source, expanded: true, selection: { edge } });
  }

  async function openChat(node: string) {
    const subject = "Сценарий " + entry.id + " · " + names.get(entry.id)!.name.slice(0, 180)
      + " / Узел " + node + " · " + names.get(node)!.name.slice(0, 240);
    setBusy(true);
    setError("");
    try {
      await invoke("open_node_chat", { rid, codex });
      setChat(subject.slice(0, 800));
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  async function closeChat() {
    setChat("");
    if (!codex) return;
    setBusy(true);
    try { await invoke("close_node_chat", { rid }); }
    catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }

  const edge = selection ? ("edge" in selection ? selection.edge : undefined) : links[0];
  const node = selection && "node" in selection ? selection.node : undefined;
  function findStep(id: string) {
    const step = state.value?.draft.steps.find(item => item.id === id);
    if (!step) return;
    if (!logic) return focus(step.nodes[0]);
    setSelected(id);
    const target = canvas.current?.querySelector<HTMLButtonElement>(`[data-step="${CSS.escape(id)}"]`);
    target?.focus({ preventScroll: true });
  }
  const actions = { rid, names, focus, inspect };
  const showCode = state.value !== undefined && !logic;
  return <div className={(showCode && showInspector) || step ? "workspace" : "workspace wide"} onKeyDown={e => {
    if (chat || busy) return;
    if (e.key === "Escape") return back();
    if (!showCode) {
      if (e.metaKey && e.code === "BracketLeft") { e.preventDefault(); back(); }
      if (!["Equal", "Minus", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.code)) return;
    }
    if (e.metaKey && e.code === "BracketLeft") { e.preventDefault(); return undo(); }
    const flow = camera.current;
    if (e.metaKey || e.ctrlKey || e.altKey || !flow || graph?.root !== root) return;
    const { x, y, zoom } = flow.getViewport();
    switch (e.code) {
      case "Backspace": undo(); break;
      case "KeyB": if (!e.repeat) toggle(); break;
      case "KeyT": if (edge?.target.kind === "resolved") focus(edge.target.node); break;
      case "KeyS": focus(edge?.source ?? root); break;
      case "KeyN":
      case "KeyP": {
        if (!links.length) return;
        const i = links.findIndex(link => link.id === edge?.id);
        const next = e.code === "KeyN" ? i + 1 : (i < 0 ? 0 : i) - 1;
        inspect(links[(next + links.length) % links.length]);
        break;
      }
      case "Equal": void flow.zoomIn(); break;
      case "Minus": void flow.zoomOut(); break;
      case "ArrowUp": case "ArrowDown": case "ArrowLeft": case "ArrowRight":
        if ((e.target as HTMLElement).closest(".inspector")) return;
        void flow.setViewport({ zoom,
          x: x + (e.code === "ArrowLeft" ? 64 : e.code === "ArrowRight" ? -64 : 0),
          y: y + (e.code === "ArrowUp" ? 64 : e.code === "ArrowDown" ? -64 : 0) });
        break;
      default: return;
    }
    e.preventDefault();
  }}>
    <div className="canvas" ref={canvas}>
      <div className="canvas-bar">
        <button aria-label="Боковая панель" aria-expanded={sidebar} title="Сценарии и дерево проекта" onClick={toggleSidebar}>
          <svg width="18" height="16" viewBox="0 0 18 16" fill="none" stroke="currentColor" aria-hidden="true">
            <rect x="1" y="1" width="16" height="14" rx="3" /><path d="M6 1v14" />
          </svg>
        </button>
        <button ref={title} onClick={logic ? back : undo} title="Назад (⌘[)">‹ Назад</button>
        <strong title={logic ? undefined : entry.summary}>{logic ? state.value?.draft.steps.find(step => step.id === entry.id)?.title : entry.title}</strong>
        {state.value !== undefined && <div className="mode-switch" role="group" aria-label="Режим графа">
          <button disabled={!state.value} title={state.value ? undefined : "Для логики нужно объяснение"} aria-pressed={!!logic} onClick={() => state.setCode(false)}>Логика</button>
          <button aria-pressed={showCode} onClick={() => state.setCode(true)}>Код</button>
        </div>}
        {showCode && <button aria-label="Инспектор" title="Инспектор" aria-expanded={showInspector}
          onClick={() => setShowInspector(!showInspector)}>
          <svg width="18" height="16" viewBox="0 0 18 16" fill="none" stroke="currentColor" aria-hidden="true">
            <rect x="1" y="1" width="16" height="14" rx="3" /><path d="M12 1v14" />
          </svg>
        </button>}
        <button onClick={back} aria-label="Закрыть граф">×</button>
      </div>
      <Actions state={state} codex={codex} focus={findStep} count={scenario.length} />
      {state.value === undefined && <p role="status">Открываем сценарий…</p>}
      {logic && state.value && <Logic value={state.value} selected={selected} focus={setSelected}
        camera={camera} positions={logicPositions.current} restore={logicView.current}
        remember={viewport => { logicView.current = viewport; }} />}
      {error && <p role="alert">{error}</p>}
      {busy && <p role="status">Подключаем чат…</p>}
      {showCode && graph?.root === root && <>
        <Graph positions={codePositions.current} key={root} root={root} links={links} names={names} selected={edge?.id} node={node ?? (!edge ? root : undefined)}
          camera={camera} restore={view.restore} focus={focus} inspect={inspect} />
        <div className="canvas-bar footer">
          <span>Переходы · {links.length} из {graph.edges.length}</span>
          <details className="shortcuts">
            <summary>Клавиши</summary>
            <div>Стрелки — сдвиг графа<br />− / + — масштаб<br />N / P — следующий / предыдущий переход<br />
              S / T — откуда / куда<br />B — все ветви / основной путь<br />⌫ — назад<br />Esc — закрыть граф</div>
          </details>
          {alternative && <button aria-pressed={expanded}
            onClick={toggle}>{expanded ? "Основной путь" : "Все ветви"}</button>}
          {root !== entry.id && <button onClick={() => visit({ root: entry.id, expanded: false })}>К началу</button>}
        </div>
      </>}
    </div>
    {step && state.value && <StepInspector key={step.id} value={state.value} step={step}
      edges={scenario} names={names} close={() => {
        canvas.current?.querySelector<HTMLButtonElement>(".logic-step[aria-pressed=true]")?.focus();
        setSelected(undefined);
      }} open={link => {
        visit({ root: entry.id, expanded: !link.preferred, selection: { edge: link } });
        state.setCode(true);
        title.current?.focus();
      }} />}
    {showCode && showInspector && graph?.root === root && (edge
      ? <Inspector key={edge.id} edge={edge} {...actions} />
      : <Callers key={node ?? root} {...actions} node={names.get(node ?? root)!} chat={() => {
          if (!busy) void openChat(node ?? root);
        }} />)}
    {chat && <NodeChat project={project} rid={rid} subject={chat} codex={codex} close={closeChat} />}
  </div>;
}
