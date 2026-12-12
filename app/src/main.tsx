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

const messages = {
  chatGpt: "Вход через ChatGPT выполнен.",
  apiKey: "В Codex настроен ключ API. Для входа через ChatGPT выполните codex logout, затем codex login в Терминале.",
  signedOut: "Вход не выполнен. В Терминале запустите codex login и выберите ChatGPT.",
  missing: "Codex CLI не найден. Установите его через Homebrew командой brew install --cask codex в Терминале.",
  incompatible: "Эта версия Codex CLI несовместима с Swift Graph. Обновите Codex через менеджер установки. Для Homebrew выполните brew upgrade --cask codex.",
  unavailable: "Не удалось проверить Codex. Выполните codex --version и codex login status в Терминале и повторите проверку.",
};

type CodexStatus = { version: string | null; state: keyof typeof messages };

function Codex({ chooseApi }: { chooseApi: () => void }) {
  const [status, setStatus] = useState<CodexStatus | null>(null);

  async function check() {
    setStatus(null);
    try {
      setStatus(await invoke<CodexStatus>("codex_status"));
    } catch {
      setStatus({ version: null, state: "unavailable" });
    }
  }

  useEffect(() => { void check(); }, []);

  return (
    <section>
      <h1>Codex CLI{status?.version && ` ${status.version}`}</h1>
      <p role="status">{status ? messages[status.state] : "Проверяем версию и способ входа…"}</p>
      <button disabled={!status} onClick={check}>Проверить снова</button>
      <button className="secondary" onClick={chooseApi}>Выбрать OpenAI API…</button>
    </section>
  );
}

function App() {
  const [api, setApi] = useState(false);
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

  function chooseApi() {
    setApi(true);
    void connect(null);
  }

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
      {!api ? <Codex chooseApi={chooseApi} /> : connected ? (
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
      {api && <button className="secondary" disabled={busy} onClick={() => {
        setApi(false);
        setError("");
        setConnected(false);
        setFolder("");
      }}>Вернуться к Codex</button>}
      {error && <p role="alert">{error}</p>}
    </main>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(<App />);
