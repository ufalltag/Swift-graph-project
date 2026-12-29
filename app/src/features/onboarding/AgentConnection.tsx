//
//  AgentConnection.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { Button, TextField } from "../../design-system/controls";
import { Inline, Section, Stack } from "../../design-system/layout";
import type { CodexStatus } from "../../domain/desktop";
import styles from "./AgentConnection.module.css";

type Method = "codex" | "api";
type Phase = "checking" | "idle" | "login" | "cancelling" | "verifying";
type Props = {
  access: {
    status(restore: boolean): Promise<CodexStatus>;
    connectCodex(): Promise<boolean>;
    cancelLogin(): Promise<void>;
    connectAgent(key: string | null): Promise<boolean>;
  };
  previous: Method | null;
  choose: (method: Method) => void;
  connected: (method: Method) => void;
  example: () => Promise<void>;
  projects: (disabled: boolean) => ReactNode;
  initialError?: string;
};

const messages = {
  chatGpt: "Вход в ChatGPT уже выполнен. Можно подключить Codex.",
  apiKey: "Codex использует ключ API. Вход через ChatGPT заменит этот способ входа в Codex.",
  signedOut: "Для входа в ChatGPT откроется браузер. Отдельный ключ API не нужен.",
  missing: "Codex CLI не найден. Установите его командой brew install --cask codex в Терминале.",
  incompatible: "Обновите Codex CLI. Если вы используете Homebrew, выполните brew upgrade --cask codex.",
  unavailable: "Не удалось проверить Codex. Проверьте установку командой codex --version в Терминале.",
};

export function AgentConnection({ access, previous, choose, connected, example, projects, initialError }: Props) {
  const [method, setMethod] = useState<Method>(previous ?? "codex");
  const [phase, setPhase] = useState<Phase>(method === "codex" ? "checking" : "idle");
  const [status, setStatus] = useState<CodexStatus>();
  const [error, setError] = useState(initialError ?? "");
  const [cancelled, setCancelled] = useState(false);
  const [attempt, retry] = useState(0);
  const field = useRef<HTMLInputElement>(null);
  const cancellation = useRef<Promise<void> | null>(null);
  const pending = phase !== "idle";
  const login = phase === "login" || phase === "cancelling";
  const ready = status && ["chatGpt", "signedOut", "apiKey"].includes(status.state);

  useEffect(() => {
    if (method !== "codex") return;
    let active = true;
    const restore = previous === "codex" && attempt === 0;
    access.status(restore).then(result => {
      if (!active) return;
      if (restore && result.state === "chatGpt") connected("codex");
      else setStatus(result);
    }, () => {
      if (active) setStatus({version:null, state:"unavailable"});
    }).finally(() => { if (active) setPhase("idle"); });
    return () => { active = false; };
  }, [access, method, previous, attempt, connected]);

  function chooseApi() {
    choose("api");
    setError("");
    setMethod("api");
    setPhase("idle");
  }

  function check() {
    choose("codex");
    setError("");
    setCancelled(false);
    setStatus(undefined);
    setMethod("codex");
    setPhase("checking");
    retry(value => value + 1);
  }

  async function signIn() {
    choose("codex");
    cancellation.current = null;
    setError("");
    setCancelled(false);
    setPhase("login");
    let success: boolean | undefined;
    try {
      success = await access.connectCodex();
    } catch {
      if (!cancellation.current) setError("Не удалось подтвердить вход через ChatGPT. Повторите попытку.");
    }
    // A completion can arrive while the user is cancelling. Never accept that login.
    const cancelling = cancellation.current;
    if (cancelling) await cancelling;
    if (success && !cancelling) connected("codex");
    else {
      setCancelled(success === false || !!cancellation.current);
      setPhase("idle");
    }
  }

  function cancel() {
    setPhase("cancelling");
    cancellation.current = access.cancelLogin().catch(() => {
      cancellation.current = null;
      setError("Не удалось отменить вход. Повторите попытку.");
      setPhase("login");
    });
  }

  async function verify(key: string | null) {
    setError("");
    setPhase("verifying");
    try {
      if (await access.connectAgent(key)) connected("api");
      else setError("В Связке ключей нет сохранённого ключа. Введите ключ API.");
    } catch {
      // Never show raw errors from a request carrying a credential.
      setError("Не удалось подключить OpenAI API. Проверьте ключ, доступ к модели, Связку ключей и сеть.");
    } finally {
      setPhase("idle");
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    if (pending || !field.current) return;
    const key = field.current.value.trim();
    field.current.value = "";
    if (!key) { setError("Введите ключ API."); return; }
    void verify(key);
  }

  return <main className={styles.screen}>
    <Stack className={styles.content} gap="section">
      <Inline className={styles.navigation}>
        {projects(pending)}
        <Button disabled={pending} onClick={() => void example().catch(() => setError("Не удалось открыть пример."))}>Открыть пример</Button>
      </Inline>
      <Section>
        <h1>Подключение агента</h1>
        <p id="privacy">ИИ объясняет сценарии и отвечает на вопросы о проекте. Для этого в OpenAI могут передаваться ваши вопросы, имена файлов и методов, связи и фрагменты кода.</p>
        <p className={styles.note}>При подключении код проекта не отправляется. Пример работает без агента.</p>
      </Section>
      {method === "codex" ? <Section gap="group">
        <h2>Codex CLI{status?.version && " " + status.version}</h2>
        <p role="status">{phase === "checking" ? "Проверяем Codex…" :
          phase === "cancelling" ? "Отменяем вход…" :
          login ? status?.state === "chatGpt" ? "Подтверждаем вход…" : "Завершите вход через ChatGPT в браузере." :
          cancelled ? "Вход отменён. Можно попробовать снова." : status && messages[status.state]}</p>
        <Inline className={styles.actions}>
          {login ? <Button disabled={phase === "cancelling"} onClick={cancel}>Отменить вход</Button> : <>
            {ready && <Button className={styles.primary} aria-describedby="privacy" onClick={signIn}>Подключить Codex</Button>}
            <Button disabled={pending} onClick={check}>Проверить снова</Button>
            <Button onClick={chooseApi}>Выбрать OpenAI API…</Button>
          </>}
        </Inline>
      </Section> : <form onSubmit={submit} autoComplete="off">
        <Section gap="group">
          <h2>OpenAI API</h2>
          <Section>
            <label htmlFor="key">Ключ API OpenAI</label>
            <TextField ref={field} label="Ключ API OpenAI" id="key" type="password" autoComplete="off"
              required autoFocus disabled={pending} spellCheck={false} aria-describedby="privacy key-storage"/>
            <p className={styles.note} id="key-storage">Проверим доступ к модели и сохраним ключ в Связке ключей macOS.</p>
          </Section>
          <Inline className={styles.actions}>
            <Button type="submit" className={styles.primary} disabled={pending}>Подключить агента</Button>
            <Button type="button" disabled={pending} onClick={() => {
              if (field.current) field.current.value = "";
              void verify(null);
            }}>Использовать сохранённый ключ</Button>
            <Button type="button" disabled={pending} onClick={check}>Вернуться к Codex</Button>
          </Inline>
          {pending && <p role="status">Проверяем доступ к модели…</p>}
        </Section>
      </form>}
      {error && <p role="alert">{error}</p>}
    </Stack>
  </main>;
}
