//
//  main.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import React, { useCallback, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { ProjectSwitcher } from "./app/ProjectSwitcher";
import { desktop } from "./services/desktop";
import { AgentConnection } from "./features/onboarding/AgentConnection";
import type { AnalysisState } from "./features/onboarding/AnalysisStatus";
import { FolderSelection } from "./features/onboarding/FolderSelection";
import { Button } from "./design-system/controls";
import { Inline, Stack } from "./design-system/layout";
import styles from "./features/onboarding/Onboarding.module.css";
import type { Summary } from "./domain/desktop";
import { Chat, type Project } from "./Chat";
import { Usage } from "./Usage";
import { record, type Sample } from "./tokenUsage";
import { startup, type LastWorkspace } from "./services/startup";

const Navigator = React.lazy(() => import("./Navigator").then(m => ({ default: m.Navigator })));

const preference = "codexSelected";

function chooseMethod(method: "codex" | "api") {
  // Restore Codex automatically only after a confirmed login.
  if (method === "codex") localStorage.removeItem(preference);
  else localStorage.setItem(preference, "false");
}

function App({ initialFolder = "" }: { initialFolder?: string }) {
  const [agent, setAgent] = useState<"codex" | "api" | null>(null);
  const api = agent === "api";
  const [project, setProject] = useState<Project | null>(null);
  const [navigating, setNavigating] = useState(false);
  const [showUsage, setShowUsage] = useState(false);
  const [summary, setSummary] = useState<Summary | null>(null);
  const [analysis, setAnalysis] = useState<AnalysisState>({ kind: "idle" });
  const [report, setReport] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [folder, setFolder] = useState(initialFolder);
  const [snapshots, setSnapshots] = useState<[number, string][]>([]);
  const [previewWarning, setPreviewWarning] = useState("");
  const [snapshot, setSnapshot] = useState<number | null>(null);
  const external = snapshots.length > 0;
  const [preview, setPreview] = useState(false);

  const connected = useCallback((method: "codex" | "api") => {
    localStorage.setItem(preference, String(method === "codex"));
    setError("");
    setAgent(method);
  }, []);

  async function chooseProject(directory?: string) {
    setBusy(true);
    setError("");
    try {
      const path = directory ?? await desktop.chooseProject(!api);
      if (path) {
        await closeSnapshot();
        await startup.remember({ folder: path });
        setFolder(path);
      }
    } catch (reason) {
      if (!api) {
        await closeSnapshot().catch(() => {});
        localStorage.removeItem(preference);
        setAgent(null);
        setFolder("");
      }
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function closeSnapshot() {
    setSummary(null);
    setAnalysis({ kind: "idle" });
    setReport("");
    setPreview(false);
    setSnapshot(null);
    setPreviewWarning("");
    setSnapshots([]);
    if (!api || external) await desktop.closeSnapshot();
  }

  function previewSnapshot(id: number) {
    setSnapshot(id);
    setPreview(true);
    setPreviewWarning("");
    setReport("");
    setError("");
  }

  async function openDatabase() {
    setBusy(true);
    setError("");
    try {
      const choices = await desktop.openSnapshots(!api);
      if (!choices) return;
      const id = choices[0][0];
      setFolder("");
      setAnalysis({ kind: "idle" });
      setSummary(null);
      setSnapshots(choices);
      previewSnapshot(id);
      await startup.remember({ snapshot: id, local: false }).catch(reason => setError(String(reason)));
      setNavigating(true);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function connectSnapshot() {
    if (snapshot === null) return;
    setBusy(true);
    setError("");
    try {
      const warning = await desktop.selectSnapshot(snapshot);
      setPreviewWarning(warning ?? "");
      setPreview(!!warning);
    } catch (reason) {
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
      setError("");
      setAgent(null);
      setFolder("");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function generate(id: number) {
    setReport("Создаём описания сценариев…");
    const receive = (entry: Sample) => {
      try { record(localStorage, entry); }
      catch { setError("Не удалось сохранить расход Codex."); }
    };
    const result = api
      ? await desktop.describeScenarios(id)
      : await desktop.describeCodex(receive);
    setReport(`Создано описаний ${result.created} · Уже было ${result.skipped} · Ошибок ${result.failures.length}`);
    if (result.failures.length) setError(result.failures[0][1]);
  }

  const analyzing = useRef(false);
  async function analyze() {
    if (!agent || !folder || busy || analyzing.current) return;
    analyzing.current = true;
    const started = performance.now();
    let saved = false;
    setBusy(true);
    setError("");
    try {
      const closing = closeSnapshot();
      setAnalysis({ kind: "running", started });
      setReport("Подготовка к анализу…");
      await closing;
      setReport("Проверяем подключение…");
      const result = await desktop.analyze(folder, !api, setReport);
      saved = true;
      setSummary(result);
      setReport("Снимок сохранён.");
      await startup.remember({ snapshot: result.snapshot, local: true }).catch(reason => setError(String(reason)));
      if (!result.events) {
        setReport("События для описания не найдены.");
        return;
      }
      if (!api) {
        setReport("Подключаем Codex к снимку…");
        await desktop.selectSnapshot(result.snapshot, true);
        setSnapshot(result.snapshot);
      }
      await generate(result.snapshot);
    } catch (reason) {
      if (!saved) {
        setAnalysis({ kind: "failed", reason: String(reason) });
      } else {
        setReport("Снимок сохранён. Не удалось завершить подготовку описаний.");
        setError(String(reason));
      }
    } finally {
      if (saved) {
        setAnalysis({ kind: "idle" });
        setNavigating(true);
      }
      analyzing.current = false;
      setBusy(false);
    }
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
      setProject(await desktop.openChat());
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  if (!agent) {
    const saved = localStorage.getItem(preference);
    return <AgentConnection access={desktop} choose={chooseMethod} connected={connected} initialError={error}
      previous={saved === "true" ? "codex" : saved === "false" ? "api" : null}
      projects={disabled => <ProjectSwitcher disabled={disabled}/>} example={showExample}/>;
  }

  if (navigating) return <React.Suspense fallback={<p role="status">Открываем навигатор…</p>}>
    <Navigator codex={!api} local={!external} initial={summary?.snapshot ?? snapshot} onPreview={previewSnapshot}
      result={summary ? { summary, error } : undefined}
      close={() => setNavigating(false)} />
  </React.Suspense>;
  if (showUsage) return <Usage close={() => setShowUsage(false)} />;
  if (project) return <Chat project={project} codex={!api} close={() => {
    setProject(null);
    if (!api) void closeSnapshot().catch(reason => setError(String(reason)));
  }} />;

  return (
    <FolderSelection state={analysis} report={report} warnings={summary?.warnings ?? []}
      folder={folder} api={api} busy={busy} choose={chooseProject} analyze={analyze}
      navigation={<>
        <ProjectSwitcher disabled={busy}/>
        <Button disabled={busy} onClick={() => void showExample().catch(e => setError(String(e)))}>Открыть пример</Button>
      </>}
      connection={<>
        <Button disabled={busy} onClick={changeConnection}>Сменить подключение</Button>
        {!api && <Button disabled={busy} onClick={() => setShowUsage(true)}>Расход и лимиты</Button>}
      </>}>
      {error && <p role="alert">{error}</p>}
      <Stack className={styles.tools}>
        <h2>История анализа</h2>
        <Inline className={styles.actions}>
          <Button disabled={busy} onClick={() => setNavigating(true)}>
            {summary || snapshot !== null ? "Сценарии снимка" : "Сохранённые сценарии"}
          </Button>
          <Button disabled={busy} onClick={openDatabase}>Открыть базу…</Button>
        </Inline>
        <details>
          <summary>Сведения о снимке и чат</summary>
          <Stack>
            <p className={styles.note}>Открывайте только доверенные базы SQLite. Просмотр истории не запускает генерацию.</p>
            {summary && <div className="result">
              <strong>Сохранён снимок № {summary.snapshot}</strong>
              <div>Файлов {summary.files} · Переходов {summary.transitions} · Событий {summary.events}</div>
            </div>}
            {external && <p>Снимок № {snapshot} · {snapshots.find(([id]) => id === snapshot)?.[1]}</p>}
            {api ? <>
              <Button disabled={busy} onClick={openChat}>Чат по снимку…</Button>
              <p className={styles.note}>Для чата выберите базу. Откроется её последний снимок.</p>
            </> : preview ? <>
              <Button disabled={busy} onClick={connectSnapshot}>Подключить Codex к снимку</Button>
              {previewWarning && <p role="status">{previewWarning} Сценарии доступны без чата.</p>}
            </> : snapshot !== null && <>
              <Button disabled={busy} onClick={() => {
                const root = summary ? folder : snapshots.find(([id]) => id === snapshot)?.[1];
                if (root) setProject({ snapshot, root });
              }}>Открыть чат с Codex</Button>
              <Button disabled={busy} onClick={describe}>Создать описания</Button>
            </>}
          </Stack>
        </details>
      </Stack>
    </FolderSelection>
  );
}

const root = ReactDOM.createRoot(document.getElementById("root")!);

async function showExample() {
  await startup.switchTo({ kind: "example" });
  window.location.reload();
}

// Load legacy global styles only when entering the existing project tools.
async function openTools(initialFolder?: string) {
  await import("./legacy/style.css");
  root.render(<App initialFolder={initialFolder}/>);
}

async function start() {
  let last: LastWorkspace;
  try {
    last = await startup.restore();
  } catch (reason) {
    const { Start } = await import("./features/onboarding/Start");
    root.render(<Start switcher={<ProjectSwitcher/>} reason={String(reason)} open={openTools} example={showExample}/>);
    return;
  }
  if (last.kind === "folder") {
    const { Start } = await import("./features/onboarding/Start");
    root.render(<Start switcher={<ProjectSwitcher/>} folder={last.path} open={openTools} example={showExample}/>);
  } else if (last.kind === "snapshot") {
    await import("./legacy/style.css");
    const method = localStorage.getItem(preference);
    const codex = method === "true" || (!last.local && method === null);
    root.render(<React.Suspense fallback={<p role="status">Открываем проект…</p>}>
      <Navigator local={last.local} initial={last.snapshot} codex={codex} close={() => void openTools()}/>
    </React.Suspense>);
  } else {
    const { Prototype } = await import("./app/Prototype");
    root.render(<Prototype openProject={() => void openTools()}/>);
  }
}

void start();
