//
//  tokenUsage.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-13.
//

export type Mode = "chat" | "description";
type Counts = { inputTokens: number | null; outputTokens: number | null };
export type Sample = {
  turn: string;
  model: string;
  thread?: string;
  status?: string;
  usage?: { total?: Counts | null } | null;
};
type Row = Counts & { mode: Mode; model: string; turns: number; partial: boolean };

function count(value: unknown) {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : null;
}

function maximum(a: number | null, b: number | null) {
  return a === null ? b : b === null ? a : Math.max(a, b);
}

function breakdown(data: Record<string, unknown> | undefined) {
  return {
    inputTokens: count(data?.inputTokens),
    outputTokens: count(data?.outputTokens),
    cachedInputTokens: count(data?.cachedInputTokens),
    cacheWriteInputTokens: count(data?.cacheWriteInputTokens),
    reasoningOutputTokens: count(data?.reasoningOutputTokens),
    totalTokens: count(data?.totalTokens),
  };
}

function sample(line: string): Sample | null {
  try {
    const { turn, model, thread, status, usage } = JSON.parse(line);
    if (![turn, model, thread ?? turn].every(id => typeof id === "string" && /^[\w.-]{1,128}$/.test(id))) return null;
    if (!usage && !status) return null;
    const counters = {
      total: breakdown(usage?.total),
      last: breakdown(usage?.last),
      modelContextWindow: count(usage?.modelContextWindow),
    };
    return {
      turn, model, thread,
      status: ["completed", "interrupted", "running", "failed"].includes(status) ? status : undefined,
      usage: counters,
    };
  } catch { return null; }
}

export function record(storage: Storage, entry: Sample) {
  // Description turns have their own isolated threads, including retries (7.6).
  const key = "codex." + (entry.thread ? "chat." : "description.") + entry.turn;
  const previous = sample(storage.getItem(key) ?? "");
  if (previous?.status && previous.status !== "running" && entry.status === "running") return;
  const old = previous?.usage?.total;
  const next = entry.usage?.total;
  const total = {
    inputTokens: maximum(old?.inputTokens ?? null, count(next?.inputTokens)),
    outputTokens: maximum(old?.outputTokens ?? null, count(next?.outputTokens)),
  };
  storage.setItem(key, JSON.stringify({ ...entry, usage: { ...entry.usage, total: { ...next, ...total } } }));
}

export function importLog(storage: Storage, text: string) {
  const turns = new Set<string>();
  for (const line of text.split("\n")) {
    const entry = sample(line);
    if (!entry) continue;
    record(storage, entry);
    turns.add(entry.turn);
  }
  return turns.size;
}

export function totals(storage: Storage): Row[] {
  const threads = new Map<string, Row>();
  for (let i = 0; i < storage.length; i++) {
    const key = storage.key(i)!;
    if (!/^codex\.(chat|description)\./.test(key)) continue;
    const entry = sample(storage.getItem(key) ?? "");
    if (!entry) continue;
    const mode = entry.thread ? "chat" : "description";
    const id = JSON.stringify([mode, entry.model, entry.thread ?? entry.turn]);
    const row = threads.get(id) ?? {
      mode, model: entry.model, turns: 0, partial: false, inputTokens: null, outputTokens: null,
    };
    const total = entry.usage?.total;
    row.turns++;
    row.partial ||= total?.inputTokens == null || total.outputTokens == null ||
      (entry.status !== undefined && entry.status !== "completed");
    row.inputTokens = maximum(row.inputTokens, total?.inputTokens ?? null);
    row.outputTokens = maximum(row.outputTokens, total?.outputTokens ?? null);
    threads.set(id, row);
  }
  const groups = new Map<string, Row>();
  for (const thread of threads.values()) {
    const id = thread.mode + "." + thread.model;
    const row = groups.get(id);
    if (!row) { groups.set(id, thread); continue; }
    row.turns += thread.turns;
    row.partial ||= thread.partial;
    for (const field of ["inputTokens", "outputTokens"] as const) {
      if (thread[field] !== null) row[field] = (row[field] ?? 0) + thread[field];
    }
  }
  return [...groups.values()];
}
