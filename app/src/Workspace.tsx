//
//  Workspace.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Chat, type Project } from "./Chat";
import { Graph, type Link, type Names } from "./Graph";
import { Inspector, Callers } from "./Inspector";
import "./workspace.css";

export type Entry = { id: string; title: string; summary: string };
type Props = { entry: Entry; rid: number; names: Names; codex: boolean; project: Project; back: () => void };
type Selection = { node: string } | { edge: Link };
type View = { root: string; selection?: Selection; expanded: boolean };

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

export function Workspace({ rid, names, entry, codex, project, back }: Props) {
  const [history, setHistory] = useState<View[]>([]);
  const [view, setView] = useState<View>({ root: entry.id, expanded: false });
  const { root, expanded, selection } = view;
  const [graph, setGraph] = useState<{ root: string; edges: Link[] }>();
  const [error, setError] = useState("");
  const [chat, setChat] = useState("");
  const [busy, setBusy] = useState(false);
  const title = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    title.current?.focus();
    let current = true;
    setError("");
    invoke<{ edges: Link[] }>("scenario_steps", { rid, entry: root }).then(
      result => { if (current) setGraph({ root, edges: result.edges }); },
      e => { if (current) setError(String(e)); });
    return () => { current = false; };
  }, [root, rid]);
  const links = useMemo(() => graph?.root === root
    ? graph.edges.filter(edge => expanded || edge.preferred) : [], [graph, expanded, root]);

  function visit(next: View) {
    setHistory(old => [...old.slice(-49), view]);
    setView(next);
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
  const actions = { rid, names, focus, inspect };
  return <div className="workspace" onKeyDown={e => {
    if (chat || busy) return;
    if (e.key === "Escape") back();
    if (e.metaKey && e.key === "[") undo();
  }}>
    <div className="canvas">
      <div className="canvas-bar">
        <button ref={title} onClick={undo} title="Назад (⌘[)">‹ Назад</button>
        <strong title={entry.summary}>{entry.title}</strong>
        <button onClick={back} aria-label="Закрыть граф">×</button>
      </div>
      {error && <p role="alert">{error}</p>}
      {busy && <p role="status">Подключаем чат…</p>}
      {graph?.root === root && <>
        <Graph key={root} root={root} links={links} names={names} selected={edge?.id} node={node ?? (!edge ? root : undefined)}
          focus={focus} inspect={inspect} />
        <div className="canvas-bar footer">
          <span>Переходы · {links.length} из {graph.edges.length}</span>
          {graph.edges.some(e => !e.preferred) && <button aria-pressed={expanded}
            onClick={() => visit({ root, expanded: !expanded })}>{expanded ? "Основной путь" : "Все ветви"}</button>}
          {root !== entry.id && <button onClick={() => visit({ root: entry.id, expanded: false })}>К началу</button>}
        </div>
      </>}
    </div>
    {graph?.root === root && (edge
      ? <Inspector key={edge.id} edge={edge} {...actions} />
      : <Callers key={node ?? root} {...actions} node={names.get(node ?? root)!} chat={() => {
          if (!busy) void openChat(node ?? root);
        }} />)}
    {chat && <NodeChat project={project} rid={rid} subject={chat} codex={codex} close={closeChat} />}
  </div>;
}
