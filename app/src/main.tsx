//
//  main.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import React, { useEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { Chat, type Project } from "./Chat";
import "./style.css";

function App() {
  const [project, setProject] = useState<Project | null>(null);
  const [connected, setConnected] = useState(false);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [folder, setFolder] = useState("");
  const keyField = useRef<HTMLInputElement>(null);

  async function connect(key: string | null) {
    setBusy(true);
    setError("");
    try {
      setConnected(await invoke<boolean>("connect_agent", { key }));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => { void connect(null); }, []);

  async function chooseProject() {
    setBusy(true);
    setError("");
    try {
      const path = await invoke<string | null>("choose_project");
      if (path) setFolder(path);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function openChat() {
    setBusy(true);
    setError("");
    try {
      setProject(await invoke<Project | null>("open_chat"));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  function submit(event: React.FormEvent) {
    event.preventDefault();
    const field = keyField.current;
    if (!field || busy) return;
    void connect(field.value);
    field.value = "";
  }

  if (project) return <Chat project={project} close={() => setProject(null)} />;

  return (
    <main>
      <svg width="48" height="48" viewBox="0 0 48 48" fill="none" stroke="currentColor"
        strokeWidth="3" strokeLinecap="round" aria-hidden="true">
        <path d="M11 14v20m0-7c0-11 26 0 26-13" />
        <circle cx="11" cy="9" r="5" /><circle cx="11" cy="39" r="5" /><circle cx="37" cy="9" r="5" />
      </svg>
      {connected ? (
        <section>
          <h1>Выберите проект</h1>
          <p role="status">Агент OpenAI подключён. Выбор папки не запускает анализ.</p>
          {folder && <output>{folder}</output>}
          <button autoFocus disabled={busy} onClick={chooseProject}>
            {folder ? "Выбрать другую папку…" : "Выбрать проект…"}
          </button>
          <button className="secondary" disabled={busy} onClick={openChat}>Чат по снимку…</button>
          <p id="snapshot-help">Для чата откройте доверенную базу SQLite. Будет выбран последний сохранённый снимок из неё.</p>
        </section>
      ) : (
        <form onSubmit={submit} autoComplete="off">
          <h1>Подключение к OpenAI</h1>
          <p id="privacy">Для описания сценариев и ответов в чате Swift Graph может отправлять в OpenAI ваши вопросы, имена файлов и методов, связи графа и фрагменты исходного кода.</p>
          <label htmlFor="key">Ключ API OpenAI</label>
          <input ref={keyField} id="key" type="password" autoComplete="off" spellCheck={false}
            required disabled={busy} aria-describedby="privacy storage" />
          <p id="storage">При подключении проверяется только доступ к модели. Ключ сохранится в Связке ключей macOS.</p>
          <button disabled={busy}>{busy ? "Проверка подключения…" : "Подключить агента"}</button>
        </form>
      )}
      {error && <p role="alert">{error}</p>}
    </main>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(<App />);
