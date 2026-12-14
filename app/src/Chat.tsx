//
//  Chat.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";

import { record, type Sample } from "./tokenUsage";

export type Project = { snapshot: number; root: string };
const headings = {
  affected: "Затронутые места",
  dependencies: "Зависимости",
  complexity: "Сложность",
  risks: "Риски",
  uncertainty: "Что требует проверки",
  plan: "План изменений",
  patch: "Пример патча",
};
const certainty = {
  declaration: "Объявление",
  established: "Установленная цель",
  possible: "Возможная цель",
  unresolved: "Цель неизвестна",
};
type Reply = {
  assessment: Record<keyof typeof headings, string>;
  sources: {
    reference: number;
    location: { file: string };
    line: number;
    code: string;
    certainty: keyof typeof certainty;
  }[];
};
type Turn = Reply & { question: string };

type Update = { delta?: string; item?: string; tool?: string; summary?: Sample };

type Context = { rid: number; subject: string };

export function Chat({ project, close, codex, context }: {
  project: Project; codex: boolean; close: () => void; context?: Context;
}) {
  const prefix = context ? context.subject + "\n" : "";
  const [turns, setTurns] = useState<Turn[]>([]);
  const [question, setQuestion] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [draft, setDraft] = useState("");
  const [tool, setTool] = useState("");
  const [stopping, setStopping] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const pending = useRef<HTMLElement>(null);
  const latest = useRef<HTMLElement>(null);

  useEffect(() => { latest.current?.scrollIntoView({ block: "start" }); }, [turns]);

  useEffect(() => {
    if (busy) pending.current?.scrollIntoView({ block: "end" });
    else input.current?.focus();
  }, [busy, draft]);

  async function stop() {
    setStopping(true);
    try {
      await invoke("interrupt_codex");
    } catch (reason) {
      setError(String(reason));
      setStopping(false);
    }
  }

  async function ask(event: React.FormEvent) {
    event.preventDefault();
    if (busy || !question.trim()) return;
    const prompt = prefix + question;
    setBusy(true);
    setStopping(false);
    setDraft("");
    setTool("");
    let active = true;
    setError("");
    try {
      const askCodex = () => {
        const stream = new Channel<Update>();
        let item: string | undefined;
        stream.onmessage = update => {
          if (update.summary) {
            try { record(localStorage, update.summary); }
            catch { setError("Не удалось сохранить расход Codex."); }
          }
          if (!active) return;
          if (update.tool) setTool(update.tool);
          if (update.delta) {
            const reset = item !== update.item;
            item = update.item;
            setDraft(previous => (reset ? "" : previous) + update.delta);
          }
        };
        return invoke<Reply>("ask_codex", { question: prompt, stream, rid: context?.rid });
      };
      const askApi = () => {
        const history = turns.slice(-2).map(({ question, assessment }) =>
          JSON.stringify({ question, assessment })).join("\n").slice(-6000);
        return invoke<Reply>("ask_change", { question: prompt, history });
      };
      const reply = await (codex ? askCodex() : askApi());
      setTurns([...turns, { question, ...reply }]);
      setQuestion("");
    } catch (reason) {
      setError(String(reason));
    } finally {
      active = false;
      setBusy(false);
    }
  }

  return (
    <main className="chat">
      <header>
        <div>
          <h1>Оценка изменения{codex && " · Codex"}</h1>
          <small title={project.root}>{project.root.split("/").pop()} · Снимок №{project.snapshot}</small>
        </div>
        {context && <small className="subject">{context.subject}</small>}
        <button className="secondary" disabled={busy} onClick={close}>Закрыть чат</button>
      </header>
      <section className="thread" aria-live="polite">
        {!turns.length && !busy && <div>
          <h2>Что вы хотите изменить?</h2>
          <p>Укажите метод или сценарий. Например, «Как добавить параметр requestID в finish?»</p>
          <p>В {codex ? "Codex через ChatGPT" : "OpenAI"} отправятся вопрос, контекст беседы и запрошенные агентом связи и фрагменты кода. Патч не применяется.</p>
          <small>{project.root}</small>
        </div>}
        {turns.map(({ question, assessment, sources }, index) => (
          <article key={index} ref={index === turns.length - 1 ? latest : null}>
            <blockquote>{question}</blockquote>
            {(Object.keys(headings) as (keyof typeof headings)[]).map(field => (
              <section key={field}>
                <h2>{headings[field]}</h2>
                {field === "patch" ? <pre>{assessment[field]}</pre> : <p>{assessment[field]}</p>}
              </section>
            ))}
            <h2>Код снимка</h2>
            {sources.map(source => (
              <details key={source.reference}>
                <summary>[{source.reference}] {source.location.file}:{source.line} · {certainty[source.certainty]}</summary>
                <pre>{source.code}</pre>
              </details>
            ))}
          </article>
        ))}
        {busy && <article ref={pending} aria-busy="true">
          <blockquote>{question}</blockquote>
          {draft && <p>{draft}</p>}
        </article>}
      </section>
      <form onSubmit={ask}>
        {error && <p role="alert">{error}</p>}
        {busy && <small role="status">{stopping ? "Останавливаем запрос…" : draft ? "Черновик · ссылки ещё не проверены" : tool ? "Проверяем граф · " + tool : "Агент проверяет связи и исходники…"}</small>}
        <div>
          <input ref={input} autoFocus aria-label="Вопрос об изменении" placeholder="Спросите об изменении в коде"
            maxLength={2000 - prefix.length} value={question} onChange={event => setQuestion(event.target.value)} disabled={busy} />
          {codex && busy
            ? <button type="button" disabled={stopping} onClick={stop}>Остановить</button>
            : <button type="submit" disabled={busy || !question.trim()}>Спросить</button>}
        </div>
      </form>
    </main>
  );
}
