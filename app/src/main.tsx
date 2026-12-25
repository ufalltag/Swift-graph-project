//
//  main.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import React, { useEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Chat, type Project } from "./Chat";
import { Usage } from "./Usage";
import { record, type Sample } from "./tokenUsage";
import "./style.css";

const Navigator = React.lazy(() => import("./Navigator").then(m => ({ default: m.Navigator })));

const messages = {
  chatGpt: "Вход через ChatGPT выполнен.",
  apiKey: "В Codex настроен ключ API. Вход через ChatGPT заменит его в Codex.",
  signedOut: "Для входа через ChatGPT откроется браузер.",
  missing: "Codex CLI не найден. Установите его через Homebrew командой brew install --cask codex в Терминале.",
  incompatible: "Эта версия Codex CLI несовместима с Swift Graph. Обновите Codex через менеджер установки. Для Homebrew выполните brew upgrade --cask codex.",
  unavailable: "Не удалось проверить Codex. Выполните codex --version и codex login status в Терминале и повторите проверку.",
};

type CodexStatus = { version: string | null; state: keyof typeof messages };

type Summary = { snapshot: number; files: number; events: number; transitions: number; warnings: string[] };
type Descriptions = { created: number; skipped: number; failures: [string, string][] };

const preference = "codexSelected";

function Codex({ chooseApi, connected }: { chooseApi: () => void; connected: () => void }) {
  const [status, setStatus] = useState<CodexStatus | null>(null);
  const [phase, setPhase] = useState<"idle" | "connecting" | "cancelling">("idle");
  const [error, setError] = useState("");
  const [cancelled, setCancelled] = useState(false);
  const pending = phase !== "idle";
  const ready = status && ["chatGpt", "signedOut", "apiKey"].includes(status.state);

  function statusText() {
    if (phase === "cancelling") return "Отменяем вход…";
    if (phase === "connecting") {
      return status?.state === "chatGpt" ? "Проверяем вход…" : "Завершите вход через ChatGPT в браузере.";
    }
    if (cancelled) return "Вход отменён.";
    return status ? messages[status.state] : "Проверяем версию и способ входа…";
  }

  async function check() {
    setStatus(null);
    setError("");
    try {
      const restore = localStorage.getItem(preference) === "true";
      const result = await invoke<CodexStatus>("codex_status", { restore });
      if (restore && result.state === "chatGpt") {
        connected();
        return;
      }
      localStorage.removeItem(preference);
      setStatus(result);
    } catch {
      setStatus({ version: null, state: "unavailable" });
    }
  }

  useEffect(() => { void check(); }, []);

  async function start() {
    setError("");
    setCancelled(false);
    setPhase("connecting");
    try {
      if (await invoke<boolean>("connect_codex")) {
        localStorage.setItem(preference, "true");
        connected();
      } else {
        setCancelled(true);
      }
    } catch (reason) {
      setError(String(reason));
    } finally {
      setPhase("idle");
    }
  }

  async function cancel() {
    setPhase("cancelling");
    try {
      await invoke("cancel_codex_login");
    } catch {
      setError("Не удалось отменить вход. Повторите попытку.");
      setPhase("connecting");
    }
  }

  return (
    <section>
      <h1>Codex CLI{status?.version && ` ${status.version}`}</h1>
      <p role="status">{statusText()}</p>
      <p id="privacy">Для описаний и чата Codex может передавать в OpenAI ваши вопросы, имена файлов и методов, связи графа и фрагменты кода. При подключении код проекта не отправляется.</p>
      {pending ? (
        <button disabled={phase === "cancelling"} onClick={cancel}>Отменить вход</button>
      ) : (
        <>
          {ready && <button aria-describedby="privacy" onClick={start}>Подключить Codex</button>}
          <button className={ready ? "secondary" : ""} disabled={!status}
            onClick={() => { setCancelled(false); void check(); }}>Проверить снова</button>
          <div><button className="secondary" disabled={!status} onClick={chooseApi}>Выбрать OpenAI API…</button></div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}

function App() {
  const [api, setApi] = useState(false);
  const [project, setProject] = useState<Project | null>(null);
  const [navigating, setNavigating] = useState(false);
  const [showUsage, setShowUsage] = useState(false);
  const [summary, setSummary] = useState<Summary | null>(null);
  const [report, setReport] = useState("");
  const [connected, setConnected] = useState(false);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [folder, setFolder] = useState("");
  const [snapshots, setSnapshots] = useState<[number, string][]>([]);
  const [previewWarning, setPreviewWarning] = useState("");
  const [snapshot, setSnapshot] = useState<number | null>(null);
  const keyField = useRef<HTMLInputElement>(null);
  const snapshotField = useRef<HTMLSelectElement>(null);

  useEffect(() => {
    if (snapshot !== null) snapshotField.current?.focus();
  }, [snapshot]);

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

  async function chooseProject(directory?: string) {
    setBusy(true);
    setError("");
    try {
      const path = directory ?? await invoke<string | null>("choose_project", { codex: !api });
      if (path) {
        await closeSnapshot();
        setFolder(path);
      }
    } catch (reason) {
      if (!api) {
        await closeSnapshot().catch(() => {});
        localStorage.removeItem(preference);
        setConnected(false);
        setFolder("");
      }
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function closeSnapshot() {
    setSummary(null);
    setReport("");
    if (api) return;
    setSnapshot(null);
    setPreviewWarning("");
    setSnapshots([]);
    await invoke("close_snapshot");
  }

  async function openSnapshot(id?: number) {
    setBusy(true);
    setError("");
    try {
      if (id === undefined) {
        const choices = await invoke<[number, string][] | null>("open_snapshots");
        if (!choices) return;
        setFolder("");
        setSummary(null);
        setSnapshots(choices);
        id = choices[0][0];
      }
      setReport("");
      setSnapshot(null);
      setPreviewWarning("");
      const warning = await invoke<string | null>("select_snapshot", { snapshot: id });
      setPreviewWarning(warning ?? "");
      setSnapshot(id);
    } catch (reason) {
      await closeSnapshot().catch(() => {});
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function changeConnection() {
    setBusy(true);
    try {
      await closeSnapshot();
      localStorage.removeItem(preference);
      setApi(false);
      setError("");
      setConnected(false);
      setFolder("");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function generate(id: number) {
    setReport("Создаём описания сценариев…");
    const stream = new Channel<Sample>();
    stream.onmessage = entry => {
      try { record(localStorage, entry); }
      catch { setError("Не удалось сохранить расход Codex."); }
    };
    const result = api
      ? await invoke<Descriptions>("describe_scenarios", { snapshot: id })
      : await invoke<Descriptions>("describe_codex", { stream });
    setReport(`Создано описаний ${result.created} · Уже было ${result.skipped} · Ошибок ${result.failures.length}`);
    if (result.failures.length) setError(result.failures[0][1]);
  }

  async function analyze() {
    if (!folder || busy) return;
    setBusy(true);
    setError("");
    try {
      await closeSnapshot();
      setReport("Проверяем подключение…");
      const progress = new Channel<string>();
      let reading = true;
      progress.onmessage = stage => { if (reading) setReport(stage); };
      const result = await invoke<Summary>("analyze_project", { folder, codex: !api, progress })
        .finally(() => { reading = false; });
      setSummary(result);
      if (!result.events) {
        setReport("События для описания не найдены.");
        return;
      }
      if (!api) {
        setReport("Подключаем Codex к снимку…");
        await invoke("select_snapshot", { snapshot: result.snapshot, local: true });
        setSnapshot(result.snapshot);
      }
      await generate(result.snapshot);
    } catch (reason) {
      setReport("");
      setError(String(reason));
    } finally { setBusy(false); }
  }

  async function describe() {
    if (snapshot === null) return;
    setBusy(true);
    setError("");
    try {
      await generate(snapshot);
    } catch (reason) {
      setReport("");
      setError(String(reason));
    } finally { setBusy(false); }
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

  if (navigating) return <React.Suspense fallback={<p role="status">Открываем навигатор…</p>}>
    <Navigator codex={!api} local={!snapshots.length} initial={summary?.snapshot ?? snapshot}
      close={() => setNavigating(false)} />
  </React.Suspense>;
  if (showUsage) return <Usage close={() => setShowUsage(false)} />;
  if (project) return <Chat project={project} codex={!api} close={() => {
    setProject(null);
    if (!api) void closeSnapshot().catch(reason => setError(String(reason)));
  }} />;

  return (
    <main>
      <svg width="48" height="48" viewBox="0 0 48 48" fill="none" stroke="currentColor"
        strokeWidth="3" strokeLinecap="round" aria-hidden="true">
        <path d="M11 14v20m0-7c0-11 26 0 26-13" />
        <circle cx="11" cy="9" r="5" /><circle cx="11" cy="39" r="5" /><circle cx="37" cy="9" r="5" />
      </svg>
      {connected ? (
        <section>
          <h1>{folder ? "Анализ проекта" : "Выберите проект"}</h1>
          <p role="status">{api ? "Агент OpenAI подключён." : "Codex подключён через ChatGPT."} Выбор папки не запускает анализ.</p>
          {folder && <output>{folder}</output>}
          {folder && <button disabled={busy} onClick={analyze}>Анализ</button>}
          <button autoFocus className={folder || snapshot !== null ? "secondary" : ""} disabled={busy} onClick={() => chooseProject()}>
            {folder ? "Выбрать другую папку…" : "Выбрать проект…"}
          </button>
          <div role="status">{report}</div>
          {error && <p role="alert">{error}</p>}
          <details className="directory" key={folder}>
            <summary>Указать путь к папке…</summary>
            <form onSubmit={event => {
              event.preventDefault();
              if (busy) return;
              event.currentTarget.closest("details")!.open = false;
              void chooseProject(String(new FormData(event.currentTarget).get("directory")));
            }}>
              <label htmlFor="directory">Полный путь к папке проекта</label>
              <input id="directory" name="directory" required pattern="/.*" title="Путь должен начинаться с /"
                defaultValue={folder} disabled={busy} autoComplete="off" spellCheck={false} />
              <button disabled={busy}>Выбрать папку</button>
            </form>
          </details>
          {summary && <div className="result">
            <strong>Сохранён снимок № {summary.snapshot}</strong>
            <div>Файлов {summary.files} · Переходов {summary.transitions} · Событий {summary.events}</div>
            {summary.warnings.length > 0 && <details>
              <summary>Неполный индекс · Предупреждений {summary.warnings.length}</summary>
              {summary.warnings.map((message, i) => <p key={i}>{message}</p>)}
            </details>}
          </div>}
          <button className="secondary" disabled={busy} onClick={() => setNavigating(true)}>
            {summary || snapshot !== null ? "Сценарии снимка" : "Сохранённые сценарии"}
          </button>
          {api ? <>
            <button className="secondary" disabled={busy} onClick={openChat}>Чат по снимку…</button>
            <p id="snapshot-help">Для чата откройте доверенную базу SQLite. Будет выбран последний сохранённый снимок из неё.</p>
          </> : <>
            <button className="secondary" disabled={busy} onClick={() => openSnapshot()}>
              {snapshots.length ? "Сменить базу…" : "Открыть снимок…"}
            </button>
            {snapshots.length > 0 && <div className="snapshot">
              <label htmlFor="snapshot">Снимок графа</label>
              <select ref={snapshotField} id="snapshot" disabled={busy}
                title={snapshots.find(([id]) => id === snapshot)?.[1]} value={snapshot ?? ""}
                onChange={event => openSnapshot(Number(event.target.value))}>
                {snapshot === null && <option disabled value="">Подключение…</option>}
                {snapshots.map(([id, root]) => <option key={id} value={id} title={root}>
                  № {id} · {root.length > 40 ? "…/" + root.split("/").slice(-2).join("/") : root}
                </option>)}
              </select>
            </div>}
            {snapshot !== null && !previewWarning && <button className={summary ? "secondary" : ""} disabled={busy} onClick={() => {
              if (summary) { setProject({ snapshot, root: folder }); return; }
              const selected = snapshots.find(([id]) => id === snapshot);
              if (selected) setProject({ snapshot, root: selected[1] });
            }}>Открыть чат с Codex</button>}
            {snapshot !== null && !previewWarning && <button className="secondary" disabled={busy} onClick={describe}>Создать описания</button>}
            {!folder && <p id="snapshot-help" role="status">{previewWarning
              ? `${previewWarning} Сценарии можно искать и открывать без чата.`
              : snapshot !== null
              ? "Codex обнаружил все 5 инструментов Swift Graph."
              : snapshots.length ? "Проверяем инструменты Swift Graph…"
              : "Откройте доверенную базу SQLite. Codex подключит последний снимок, затем можно выбрать другой."}</p>}
          </>}
        </section>
      ) : !api ? (
        <Codex chooseApi={chooseApi} connected={() => { setError(""); setConnected(true); setBusy(false); }} />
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
      {connected && !api && <button className="secondary" disabled={busy} onClick={() => setShowUsage(true)}>Расход и лимиты</button>}
      {(api || connected) && <button className="secondary" disabled={busy} onClick={changeConnection}>{api ? "Вернуться к Codex" : "Сменить подключение"}</button>}
      {!connected && error && <p role="alert">{error}</p>}
    </main>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(<App />);
