//
//  audit-11-1.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//

// Run explicitly against dist. Only the local, pinned Wikipedia fixture is read.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const root = new URL("../../", import.meta.url);
const out = new URL("DerivedData/audit-11.1/", root);
const db = new DatabaseSync(process.argv[2], { readOnly: true });
const explanation = JSON.parse(Buffer.from(db.prepare(
  "SELECT body FROM explanations WHERE snapshot=1 AND entry='n1414'").get().body).toString());
const rows = db.prepare("SELECT id,envelope FROM records WHERE snapshot=1 ORDER BY id").all();
db.close();
const nodes = [], parents = new Map(), outgoing = new Map();
for (const { id, envelope } of rows) {
  const p = JSON.parse(envelope).payload;
  if (p.record === "node") nodes.push({ id: p.id, name: p.name, module: p.module, kind: p.kind });
  if (p.record === "structural" && ["declares", "contains"].includes(p.kind) && !parents.has(p.target))
    parents.set(p.target, p.source);
  if (p.record !== "execution" || p.kind === "register_callback") continue;
  if (!outgoing.has(p.source)) outgoing.set(p.source, []);
  outgoing.get(p.source).push({ ...p, id, external: p.external_implementation });
}
const edges = [], seen = new Set([explanation.entry]);
for (const key of seen) {
  for (const edge of outgoing.get(key) ?? []) {
    edges.push(edge);
    if (edge.target.kind === "resolved") seen.add(edge.target.node);
  }
}
assert.equal(edges.length, 40);
const proof = edges.find(e => e.id === 3214);
const { file, start_byte, end_byte } = proof.location;
const bytes = readFileSync(new URL("DerivedData/wikipedia-source/" + file, root));
const source = { line: bytes.subarray(0, start_byte).toString().split("\n").length,
  text: bytes.subarray(start_byte, end_byte).toString() };
assert.deepEqual(source, { line: 58, text: "articleCoordinator.start()" });
const tree = nodes.filter(n => seen.has(n.id) || [...seen].some(id => parents.get(id) === n.id))
  .map(n => ({ ...n, parent: parents.get(n.id) }));

function bridge({ tree, edges, explanation, proof, source }) {
  const folder = "/Projects/Wikipedia";
  const event = "Выбор результата поиска";
  const results = ["Появление экрана", "Нажатие кнопки", "Появление экрана", "Появление экрана", "Открытие статьи"]
    .map((title, i) => ({ title, id: i === 4 ? explanation.entry : String(i), modules: ["Wikipedia"],
      event: i === 4 ? event : i === 1 ? "UIControl.touchUpInside" : "UIViewController.viewDidAppear",
      summary: i === 4 ? "Вы выбираете статью из результатов поиска. Приложение может начать открывать её. Появление статьи на экране не подтверждено." : "Описание ещё не создано." }));
  const commands = {
    restore_workspace: { kind: "example" }, remember_workspace: null,
    codex_status: { state: "chatGpt", version: "0.180.0" },
    connect_agent: false, choose_project: folder, close_snapshot: null, select_snapshot: null,
    describe_codex: { created: 1, skipped: 0, failures: [] },
    open_navigator: { rid: 1, snapshot: 1, snapshots: [[1, folder]], modules: { Wikipedia: "Wikipedia" },
      events: [...new Set(results.map(r => r.event))] },
    project_tree: tree, search_scenarios: results, saved_actions: explanation,
    scenario_steps: { edges }, inspect_edge: { ...proof, source },
    codex_limits: [{ primary: { windowDurationMins: 300, usedPercent: 36 },
      secondary: { windowDurationMins: 10080, usedPercent: 18 } }],
    ask_codex: { sources: [], assessment: { affected: "Открытие статьи из результатов поиска.",
      dependencies: "Проверка ссылки и подготовка экрана.", complexity: "Локальное изменение.",
      risks: "Особый обработчик может изменить путь.", uncertainty: "Показ текста не подтверждён.",
      plan: "Проверить оба варианта.", patch: "Нет изменений." } },
  };
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => 1,
    invoke: async (name, args) => {
      if (name === "connect_codex") return new Promise(resolve => { window.finishLogin = () => resolve(true); });
      if (name === "analyze_project") {
        args.progress.onmessage("Строим индекс Wikipedia…");
        return new Promise(resolve => { window.finishAnalysis = () => resolve({
          snapshot: 1, events: 5, files: 20, transitions: 40, warnings: [],
        }); });
      }
      if (name === "plugin:resources|close") return;
      if (!Object.hasOwn(commands, name)) throw Error("Unexpected command " + name);
      return commands[name];
    },
  };
}

async function capture(browser, theme, width, height) {
  const page = await browser.newPage({ viewport: { width, height }, colorScheme: theme,
    reducedMotion: width === 980 ? "reduce" : "no-preference", locale: "ru-RU" });
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  await page.route("**/*", route => {
    const url = new URL(route.request().url());
    if (url.origin !== "https://graph.test") return route.abort();
    return route.fulfill({ path: fileURLToPath(new URL("../dist/" +
      (url.pathname === "/" ? "index.html" : url.pathname.slice(1)), import.meta.url)) });
  });
  await page.addInitScript(bridge, { tree, edges, explanation, proof, source });
  await page.goto("https://graph.test");
  await page.getByRole("button", { name: "Открыть проект…" }).click();
  const button = name => page.getByRole("button", { name, exact: true });
  const click = name => button(name).click();
  const metrics = {};
  async function shot(key, selectors) {
    await page.mouse.move(1, 1);
    await page.evaluate(async () => {
      await document.fonts.ready;
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    });
    metrics[key] = await page.evaluate(list => {
      const result = { pageHeight: document.documentElement.scrollHeight, scrollY };
      for (const selector of list) {
        const el = document.querySelector(selector);
        if (!el) throw Error(selector);
        const { x, y, width, height } = el.getBoundingClientRect();
        const css = getComputedStyle(el);
        const range = document.createRange();
        range.selectNodeContents(el);
        const lines = el.children.length ? undefined : range.getClientRects().length;
        result[selector] = [x, y, width, height].map(Math.round).concat(css.padding, css.fontSize, lines ?? null,
          el.scrollWidth - el.clientWidth, el.scrollHeight - el.clientHeight);
      }
      return result;
    }, selectors);
    if (width === 1240 || ["result", "panels", "return-panels"].includes(key))
      await page.screenshot({ path: fileURLToPath(new URL(theme + "-" + width + "-" + key + ".png", out)) });
  }
  await button("Подключить Codex").waitFor();
  await shot("start", ["main", "h1", "#privacy", "section button"]);
  await click("Выбрать OpenAI API…");
  await button("Подключить агента").waitFor();
  await shot("api", ["#key", "#privacy"]);
  await click("Вернуться к Codex");
  await click("Подключить Codex");
  await button("Отменить вход").waitFor();
  await shot("connecting", ["h1", "#privacy"]);
  await page.evaluate(() => window.finishLogin());
  await button("Выбрать проект…").waitFor();
  await shot("project", ["main", "h1", "#snapshot-help"]);
  await click("Выбрать проект…");
  const analysis = ["main", "h1", "output", "section button", ".directory"];
  await shot("folder", analysis);
  await click("Анализ");
  await page.getByText("Строим индекс Wikipedia…").waitFor();
  await shot("analysis", analysis);
  await page.evaluate(() => window.finishAnalysis());
  await button("Открыть чат с Codex").waitFor();
  await shot("result", [...analysis, ".result", "main > button:last-child"]);
  await click("Расход и лимиты");
  await page.locator("progress").first().waitFor();
  await shot("usage", [".usage", "table", "caption", ".quota"]);
  await click("Назад");
  await click("Открыть чат с Codex");
  await shot("chat", [".chat header", ".thread", ".chat input", ".chat h1"]);
  await page.locator(".chat input").fill("Как изменить открытие статьи?");
  await click("Спросить");
  await page.locator("blockquote").waitFor();
  await shot("reply", ["blockquote", ".thread", ".chat input"]);
  await click("Закрыть чат");
  await button("Сохранённые сценарии").waitFor();
  await shot("after-chat", analysis);
  await click("Сохранённые сценарии");
  await page.locator(".hits button").nth(4).waitFor();
  await shot("navigator", [".sidebar", ".hits", ".hits button:last-child span", ".filters input"]);
  await page.locator(".hits button").nth(4).click();
  await page.locator(".route").first().waitFor();
  const layout = [".canvas", ".canvas-bar", ".action-search", ".diagram", ".mode-switch"];
  const logic = [...layout, ".logic-boundary", '[data-step="n1377"] code'];
  await shot("logic", logic);
  await page.locator('[data-step="n1377"]').click();
  await shot("step", [...logic, ".inspector", ".inspector h2", ".step-details button:nth-last-child(2) code"]);
  await page.getByRole("button", { name: /Выход · № 3214/ }).click();
  await page.getByText(/Строка 58/).waitFor();
  await click("Весь граф");
  await shot("code", [...layout, ".inspector", ".inspector pre"]);
  await click("Инспектор");
  await shot("wide", layout);
  await click("Инспектор");
  await click("Боковая панель");
  await shot("panels", [...layout, ".sidebar", ".inspector", ".hits button:last-child span", ".canvas-bar strong"]);
  await click("Логика");
  await page.locator('.logic-step[aria-pressed="true"]').waitFor();
  await shot("return-panels", [...logic, '[data-step="n797"] code', ".sidebar", ".inspector"]);
  await click("Боковая панель");
  await shot("return", logic);
  assert.deepEqual(errors, []);
  await page.close();
  return metrics;
}

mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ channel: "chrome" });
try {
  const results = { chrome: browser.version() };
  for (const theme of ["light", "dark"]) for (const [w, h] of [[1240, 760], [980, 580]]) {
    results[theme + w] = await capture(browser, theme, w, h);
    console.log(theme, w, h, Object.keys(results[theme + w]).length);
  }
  writeFileSync(new URL("measurements.json", out),
    JSON.stringify(results, null, 2).replace(/\[\n[^\[\]]*\]/g, a => JSON.stringify(JSON.parse(a))) + "\n");
} finally { await browser.close(); }
