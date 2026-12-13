//
//  Usage.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-13.
//

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { importLog, totals } from "./tokenUsage";

type Window = { usedPercent: number; resetsAt: number | null; windowDurationMins: number | null };
type Limit = { limitId: string | null; primary: Window | null; secondary: Window | null; rateLimitReachedType: string | null };

function period(minutes: number | null) {
  if (!minutes) return "Период неизвестен";
  if (minutes % 1440 === 0) return minutes / 1440 + " дн.";
  return minutes % 60 === 0 ? minutes / 60 + " ч" : minutes + " мин";
}

function Quota({ value }: { value: Window | null }) {
  if (!value) return <p>Данные об окне недоступны</p>;
  const reset = value.resetsAt ? new Date(value.resetsAt * 1000).toLocaleString("ru", {
    day: "numeric", month: "short", hour: "2-digit", minute: "2-digit",
  }) : "неизвестен";
  return <div className="quota">
    <strong>{period(value.windowDurationMins)} · использовано {value.usedPercent}%</strong>
    <small>Сброс {reset}</small>
    <progress max={100} value={value.usedPercent} aria-label={period(value.windowDurationMins)} />
  </div>;
}

export function Usage({ close }: { close: () => void }) {
  const [rows, setRows] = useState(() => totals(localStorage));
  const [limits, setLimits] = useState<Limit[] | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  async function refresh() {
    setError("");
    setLimits(null);
    try { setLimits(await invoke<Limit[]>("codex_limits")); }
    catch (reason) { setError(String(reason)); setLimits([]); }
  }
  useEffect(() => { void refresh(); }, []);

  async function load(files: File[]) {
    try {
      let count = 0;
      for (const file of files) count += importLog(localStorage, await file.text());
      setRows(totals(localStorage));
      setNotice(count ? "Журнал учтён. Повторные записи объединены." : "В журнале нет данных Codex.");
    } catch { setNotice("Не удалось загрузить журнал."); }
  }

  return <main className="usage">
    <header><h1>Расход Codex</h1><button autoFocus className="secondary" onClick={close}>Назад</button></header>
    <table>
      <caption>Токены Swift Graph на этом Mac с учётом повторов</caption>
      <thead><tr><th>Задача и модель</th><th>Ходы</th><th>Вход</th><th>Выход</th></tr></thead>
      <tbody>{(["description", "chat"] as const).map(mode => {
        const items = rows.filter(r => r.mode === mode);
        const title = mode === "description" ? "Описания" : "Чат";
        if (!items.length) return <tr key={mode}><th>{title}</th><td colSpan={3}>Нет данных</td></tr>;
        return items.map(r => <tr key={mode + r.model}>
          <th>{title}{r.partial && " *"}<small>{r.model}</small></th>
          <td>{r.turns}</td><td>{r.inputTokens?.toLocaleString("ru") ?? "—"}</td>
          <td>{r.outputTokens?.toLocaleString("ru") ?? "—"}</td>
        </tr>);
      })}</tbody>
    </table>
    {rows.some(r => r.partial) && <small>* Для отдельных ходов точный расход недоступен. Показаны известные значения.</small>}
    <header><h2>Лимиты ChatGPT</h2><button className="secondary" disabled={!limits} onClick={refresh}>Обновить</button></header>
    {!limits && <p role="status">Запрашиваем лимиты…</p>}
    {error && <p role="alert">{error}</p>}
    {limits?.length === 0 && <p>Лимиты недоступны.</p>}
    {limits?.map((limit, index) => <section key={limit.limitId ?? index}>
      {limits.length > 1 && <strong>{limit.limitId}</strong>}
      {limit.rateLimitReachedType && <p>Лимит исчерпан</p>}
      <Quota value={limit.primary} /><Quota value={limit.secondary} />
    </section>)}
    <small>Лимиты относятся ко всему аккаунту. Остаток в токенах недоступен.</small>
    <details><summary>Импорт журналов Codex</summary>
      <p>Выберите локальные журналы описаний или чата. Импортируются только счётчики и идентификаторы ходов.</p>
      <input type="file" multiple aria-label="Журналы Codex" onChange={event => {
        void load(Array.from(event.target.files ?? []));
        event.target.value = "";
      }} />
      <p role="status">{notice}</p>
    </details>
  </main>;
}
