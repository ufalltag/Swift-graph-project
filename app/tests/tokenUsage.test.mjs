//
//  tokenUsage.test.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-13.
//

import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { importLog, record, totals } from "../src/tokenUsage.ts";

class Storage extends Map {
  get length() { return this.size; }
  key(i) { return [...this.keys()][i]; }
  getItem(key) { return this.get(key); }
  setItem(key, value) { this.set(key, value); }
}

test("cumulative updates, replay, retries, missing values and separate models", () => {
  const store = new Storage();
  const add = (turn, inputTokens, outputTokens, thread, model = "a") =>
    record(store, { model, turn, thread, usage: { total: { inputTokens, outputTokens } } });
  add("first", 10, 2, "one");
  add("first", 15, 5, "one");
  add("second", 23, 8, "one");
  add("second", 19, 7, "one");
  add("retry", 3, 1, "two");
  add("missing", null, null, "two");
  add("other", 0, null, "three", "b");
  add("desc", 10, 3);
  add("desc", 20, 6);
  add("retryDesc", 5, 1);
  assert.deepEqual(totals(store), [
    { mode: "chat", model: "a", turns: 4, inputTokens: 26, outputTokens: 9, partial: true },
    { mode: "chat", model: "b", turns: 1, inputTokens: 0, outputTokens: null, partial: true },
    { mode: "description", model: "a", turns: 2, inputTokens: 25, outputTokens: 7, partial: false },
  ]);
});

test("import ignores unrelated text and strips private fields", () => {
  const store = new Storage();
  const line = JSON.stringify({ model: "a", turn: "1", secret: "PRIVATE", usage: { total: { inputTokens: 10 } } });
  assert.equal(importLog(store, "PRIVATE\n" + line + "\n" + line), 1);
  assert.ok(![...store.values()][0].includes("PRIVATE"));
  assert.equal(totals(store)[0].outputTokens, null);
});

test("actual 7.6 and 7.7 logs including failed write and interrupt", { skip: !process.env.SG_CHAT_LOG }, () => {
  const store = new Storage();
  for (const log of ["../DerivedData/usage76.log", process.env.SG_CHAT_LOG]) {
    const data = readFileSync(log, "utf8");
    importLog(store, data);
    importLog(store, data);
  }
  console.log(totals(store));
  assert.deepEqual(totals(store), [
    { mode: "description", model: "gpt-5.6-luna", turns: 6, inputTokens: 75695, outputTokens: 2453, partial: false },
    { mode: "chat", model: "gpt-5.6-luna", turns: 4, inputTokens: 56220, outputTokens: 5389, partial: true },
  ]);
});
