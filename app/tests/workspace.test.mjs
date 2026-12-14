//
//  workspace.test.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const signature = "openArticle(withCanonicalTitle:preferredLanguage:presentingViewController:restorationIdentifier:completion:)";

// Exercise the production bundle without credentials, network requests or a user's database.
function bridge(name) {
  localStorage.setItem("codexSelected", "true");
  const edge = (id, source, node, kind, certainty, preferred) => ({
    id, source, target: { kind: "resolved", node }, kind, certainty, preferred,
  });
  const commands = {
    codex_status: { state: "chatGpt" },
    codex_limits: [],
    open_navigator: { rid: 1, snapshot: 2, snapshots: [[2, "Test"]], events: ["tap"], modules: { m: "Test" } },
    search_scenarios: [{ id: "a", title: "Test", event: "tap", modules: ["m"] }],
    project_tree: [
      { id: "a", kind: "event", name: "tap" }, { id: "b", kind: "method", name: "start()" },
      { id: "c", kind: "method", name: "open()" }, { id: "d", kind: "method", name },
    ],
    scenario_steps: { edges: [
      edge(1, "a", "b", "event_delivery", "possible", "Event"),
      edge(2, "b", "c", "call", "established", "Exact"),
      edge(3, "b", "d", "call", "possible"),
      { id: 4, source: "d", target: { kind: "unresolved", reference: "unknown" }, kind: "call", certainty: "unresolved" },
    ] },
    inspect_edge: { location: { file: "Test.swift", start_byte: 0, end_byte: 6 }, source: { text: "open()" }, evidence: [] },
    node_calls: { incoming: [], outgoing: [] },
  };
  window.__TAURI_INTERNALS__ = { invoke: async command => commands[command] };
}

for (const theme of ["light", "dark"]) for (const motion of ["no-preference", "reduce"]) {
  test(theme + " / " + motion, async t => {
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
    await page.addInitScript(bridge, signature);
    await page.goto("https://graph.test");
    await page.getByText("Сохранённые сценарии").click();
    await page.locator(".hits button").waitFor();
    const press = key => page.keyboard.press(key);
    await press("Enter");
    await page.locator(".route").first().waitFor();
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
