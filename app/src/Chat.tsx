//
//  Chat.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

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

export function Chat({ project, close }: { project: Project; close: () => void }) {
  const [turns, setTurns] = useState<Turn[]>([]);
  const [question, setQuestion] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const latest = useRef<HTMLElement>(null);

  useEffect(() => { latest.current?.scrollIntoView({ block: "start" }); }, [turns]);

  async function ask(event: React.FormEvent) {
    event.preventDefault();
    if (busy || !question.trim()) return;
    setBusy(true);
    setError("");
    try {
      const history = turns.slice(-2).map(({ question, assessment }) =>
        JSON.stringify({ question, assessment })).join("\n").slice(-6000);
      const reply = await invoke<Reply>("ask_change", { question, history });
      setTurns([...turns, { question, ...reply }]);
      setQuestion("");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="chat">
      <header>
        <div>
          <h1>Оценка изменения</h1>
          <small title={project.root}>{project.root.split("/").pop()} · Снимок №{project.snapshot}</small>
        </div>
        <button className="secondary" disabled={busy} onClick={close}>Закрыть чат</button>
      </header>
      <section className="thread" aria-live="polite">
        {!turns.length && <div>
          <h2>Что вы хотите изменить?</h2>
          <p>Укажите метод или сценарий. Например, «Как добавить параметр requestID в finish?»</p>
          <p>В OpenAI отправятся вопрос, контекст беседы и запрошенные агентом связи и фрагменты кода. Патч не применяется.</p>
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
      </section>
      <form onSubmit={ask}>
        {error && <p role="alert">{error}</p>}
        {busy && <small role="status">Агент проверяет связи и исходники…</small>}
        <div>
          <input autoFocus aria-label="Вопрос об изменении" placeholder="Спросите об изменении в коде"
            maxLength={2000} value={question} onChange={event => setQuestion(event.target.value)} disabled={busy} />
          <button disabled={busy || !question.trim()}>Спросить</button>
        </div>
      </form>
    </main>
  );
}
