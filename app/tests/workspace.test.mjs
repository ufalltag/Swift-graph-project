//
//  workspace.test.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const signature = "openArticle(withCanonicalTitle:preferredLanguage:presentingViewController:restorationIdentifier:completion:)";

// Exercise the production bundle without credentials, network requests or a user's database.
function bridge({ name, explanation }) {
  localStorage.setItem("codexSelected", "true");
  const edge = (id, source, node, kind, certainty, preferred) => ({
    id, source, target: { kind: "resolved", node }, kind, certainty, preferred,
  });
  const start = explanation?.draft.start ?? "a";
  const commands = {
    codex_status: { state: "chatGpt" },
    codex_limits: [],
    saved_actions: explanation,
    open_navigator: { rid: 1, snapshot: 2, snapshots: [[2, "Test"]], events: ["tap"], modules: { m: "Test" } },
    search_scenarios: [{ id: start, title: "Test", event: "tap", modules: ["m"] }],
    project_tree: [
      { id: start, kind: "event", name: "tap" }, { id: "b", kind: "method", name: "start()" },
      { id: "c", kind: "method", name: "open()" }, { id: "d", kind: "method", name },
    ],
    scenario_steps: { edges: [
      edge(1, start, "b", "event_delivery", "possible", "Event"),
      edge(2, "b", "c", "call", "established", "Exact"),
      edge(3, "b", "d", "call", "possible"),
      { id: 4, source: "d", target: { kind: "unresolved", reference: "unknown" }, kind: "call", certainty: "unresolved" },
    ] },
    inspect_edge: { location: { file: "Test.swift", start_byte: 0, end_byte: 6 }, source: { text: "open()" }, evidence: [] },
    node_calls: { incoming: [], outgoing: [] },
  };
  if (explanation) {
    const { steps, transitions } = explanation.draft;
    const ids = [...steps.flatMap(step => step.operations), ...transitions.map(t => t.edge)];
    commands.scenario_steps.edges = ids.map(id =>
      edge(id, start, "b", "call", "possible", steps.some(step => step.operations.includes(id)) ? undefined : "Test"));
  }
  window.__TAURI_INTERNALS__ = { invoke: async (command, args) => {
    if (command === "inspect_edge" && explanation) {
      return { ...commands.inspect_edge, source: { text: "call" + args.edge + "()", line: 58 } };
    }
    return commands[command];
  } };
}

async function openWorkspace(t, theme, motion, explanation = null) {
  const browser = await chromium.launch({ channel: "chrome" });
  t.after(() => browser.close());
  const page = await browser.newPage({ viewport: { width: 980, height: 580 }, colorScheme: theme, reducedMotion: motion });
  page.setDefaultTimeout(4000);
  await page.route("**/*", route => {
    const url = new URL(route.request().url());
    if (url.origin !== "https://graph.test") return route.abort();
    const path = url.pathname === "/" ? "index.html" : url.pathname.slice(1);
    return route.fulfill({ path: fileURLToPath(new URL("../dist/" + path, import.meta.url)) });
  });
  await page.addInitScript(bridge, { name: signature, explanation });
  await page.goto("https://graph.test");
  await page.getByText("Сохранённые сценарии").click();
  await page.locator(".hits button").waitFor();
  return page;
}

for (const theme of ["light", "dark"]) for (const motion of ["no-preference", "reduce"]) {
  test(theme + " / " + motion, async t => {
    const page = await openWorkspace(t, theme, motion);
    const press = key => page.keyboard.press(key);
    await press("Enter");
    await page.locator(".route").first().waitFor();
    assert.equal(await page.getByRole("button", { name: "Логика", exact: true }).isDisabled(), true);
    assert.equal(await page.getByRole("button", { name: "Код", exact: true }).getAttribute("aria-pressed"), "true");
    const position = () => page.locator(".react-flow__viewport").evaluate(el => el.style.transform);
    const palette = () => page.locator(".symbol.method").first().evaluate(el => [
      getComputedStyle(el).backgroundColor, getComputedStyle(el.querySelector("code")).color,
    ]);
    const colors = {
      light: ["rgb(255, 255, 255)", "rgb(25, 27, 32)"],
      dark: ["rgb(34, 34, 38)", "rgb(245, 245, 247)"],
    };
    assert.deepEqual(await palette(), colors[theme]);
    const other = theme === "light" ? "dark" : "light";
    await page.getByLabel("Оформление").selectOption(other);
    assert.deepEqual(await palette(), colors[other]);
    await page.getByLabel("Оформление").selectOption(theme);
    assert.deepEqual(await palette(), colors[theme]);
    await page.getByTitle("Назад (⌘[)").focus();
    const start = await position();
    await press("ArrowRight");
    const shifted = await position();
    assert.notEqual(start, shifted);
    await press("Equal");
    const moved = await position();
    assert.notEqual(shifted, moved);
    assert.equal(await page.evaluate(() => matchMedia("(prefers-reduced-motion: reduce)").matches), motion === "reduce");
    assert.equal(await page.locator(".navigator").evaluate(el => getComputedStyle(el).backgroundColor),
      theme === "light" ? "rgb(255, 255, 255)" : "rgb(29, 29, 31)");
    await press("n");
    await page.getByText("Вызов · № 2").waitFor();
    await press("Backspace");
    assert.equal(await position(), moved);
    await press("b");
    await page.getByText("Вызов · № 3").waitFor();
    await page.locator(".route").nth(3).waitFor();
    assert.deepEqual(await page.locator(".react-flow__edge-path").evaluateAll(paths =>
      paths.map(path => path.style.strokeDasharray)), ["7, 4", "", "7, 4", "2, 4"]);
    await press("t");
    const text = page.locator(".signature");
    assert.equal(await text.textContent(), signature);
    assert.ok(await text.evaluate(el => el.clientHeight > 40 && el.closest("aside").scrollWidth <= el.closest("aside").clientWidth));
    await press("ArrowDown");
    assert.notEqual(await position(), moved);
    await press("Backspace");
    await press("Backspace");
    assert.equal(await position(), moved);
    await press("b");
    await press("t");
    await press("ArrowLeft");
    await press("b");
    assert.equal(await position(), moved);
    for (let i = 0; i < 6; i++) await press("b");
    assert.equal(await position(), moved);
    await page.locator(".route").nth(1).waitFor();
    assert.equal(await page.locator(".route").count(), 2);
    assert.equal(await page.locator(".workspace").evaluate(el => el.getAnimations({ subtree: true }).length), 0);
    t.diagnostic(moved);
  });
}

for (const [entry, theme] of [["n53", "light"], ["n1414", "dark"]]) {
  test("Режимы сценария " + entry, async t => {
    const drafts = JSON.parse(readFileSync(new URL("../../reports/tasks/10.3-codex.json", import.meta.url)));
    const draft = drafts[entry];
    const status = Object.fromEntries(draft.transitions.map(link =>
      [link.edge, { path: link.to === null ? "unresolved" : "possible" }]));
    const page = await openWorkspace(t, theme, "reduce", { draft, status });
    await page.locator(".hits button").first().click();
    const logic = page.getByRole("region", { name: "Граф действий" });
    await logic.waitFor();
    assert.equal(await page.locator(".inspector, .react-flow").count(), 0);
    assert.equal(await page.locator(".logic-step").count(), draft.steps.length);
    assert.equal(await page.locator(".logic-end").count(), draft.transitions.filter(t => t.to === null).length);
    assert.ok((await page.locator(".logic-boundary").innerText()).includes(draft.boundary));
    assert.equal(await logic.locator(".logic-condition small").count(), draft.transitions.length - (entry === "n53" ? 0 : 2));
    for (const link of draft.transitions) {
      const branch = logic.locator(`[data-edge="${link.edge}"]`);
      const target = branch.locator(":scope > .logic-step, :scope > .logic-end");
      assert.equal(await target.innerText(), draft.steps.find(step => step.id === link.to)?.title ?? "Продолжение неизвестно");
      const label = branch.locator(":scope > .logic-condition > span");
      assert.deepEqual(await label.allTextContents(), link.condition ? [link.condition] : []);
    }
    if (entry === "n53") assert.match(await page.locator(".logic-join").innerText(), /отметку о завершении/);
    const action = draft.steps.find(step => step.operations.length && draft.transitions.some(t => t.to === step.id));
    await logic.locator(`[data-step="${action.id}"]`).click();
    const details = page.getByLabel("Инспектор действия");
    const incoming = draft.transitions.find(t => t.to === action.id);
    assert.ok((await details.innerText()).includes(incoming.condition));
    await page.getByLabel("Увеличить граф действий").click();
    const viewport = () => logic.evaluate(el => [el.scrollLeft, el.scrollTop, el.firstChild.style.zoom]);
    await logic.evaluate(el => el.scrollTo(67, 117));
    const before = await viewport();
    assert.ok(before[0] > 0 && before[1] > 0);
    t.diagnostic(JSON.stringify(before));
    assert.equal(before[2], "1.1");
    for (const id of [action.operations[0], incoming.edge]) {
      await details.getByRole("button", { name: new RegExp("№ " + id) }).click();
      assert.ok((await page.locator('.route[aria-pressed="true"]').getAttribute("aria-label")).includes("№ " + id + " →"));
      assert.equal(await page.locator(".inspector pre").innerText(), "call" + id + "()");
      assert.match(await page.locator(".inspector").innerText(), /Строка 58/);
      await page.getByRole("button", { name: "Логика", exact: true }).click();
      assert.deepEqual(await viewport(), before);
      assert.equal(await logic.locator('[aria-pressed="true"]').innerText(), action.title);
    }
    const target = draft.steps.at(-1);
    await page.getByLabel("Найти действие").fill(target.title);
    await page.keyboard.press("Enter");
    assert.equal(await logic.locator('[aria-pressed="true"]').innerText(), target.title);
    await page.getByRole("button", { name: "Код", exact: true }).click();
    await page.locator(".route").first().waitFor();
    assert.equal(await logic.count(), 0);
    await page.getByRole("button", { name: "Логика", exact: true }).click();
    await logic.waitFor();
    assert.equal(await logic.locator('[aria-pressed="true"]').innerText(), target.title);
  });
}
