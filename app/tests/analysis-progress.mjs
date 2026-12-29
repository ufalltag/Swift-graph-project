//
//  analysis-progress.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

// Use stdout from analysis::tests::retries_after_unreadable_source with --nocapture.
const trace = readFileSync(process.argv[2], "utf8").match(/analysis-trace (.+)/);
assert.ok(trace, "Missing Rust analysis trace");
const {beforeError, failure, retry, summary, catalog} = JSON.parse(trace[1]);
assert.ok(summary.warnings.length);
const browser = await chromium.launch({ channel: "chrome", headless: false });
try {
  for (const colorScheme of ["light", "dark"]) {
    const page = await browser.newPage({offline:true, colorScheme, viewport:{width:980,height:580}});
    const errors = [];
    page.setDefaultTimeout(5000);
    page.on("pageerror", e => errors.push(e.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      if (url.origin !== "https://local.invalid" || !/^\/(index.html|assets\/[\w.-]+)$/.test(url.pathname)) {
        errors.push(url.href);
        return route.abort();
      }
      return route.fulfill({ path: fileURLToPath(new URL("../dist" + url.pathname, import.meta.url)) });
    });
    const path = "/Projects/ControlFlow";
    await page.addInitScript(({folder, catalog, snapshot}) => {
      window.runs = [];
      window.__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (command, args) => {
          switch (command) {
            case "restore_workspace": return {kind:"folder", path:folder};
            case "codex_status": return {state:"chatGpt"};
            case "connect_codex": return true;
            case "close_snapshot": case "remember_workspace": case "select_snapshot": return;
            case "describe_codex": return {created:0, skipped:0, failures:[]};
            case "open_navigator":
              if (!args.local || args.snapshot !== snapshot) throw Error("wrong snapshot");
              return {rid:42, snapshot, snapshots:[[snapshot+1,"/Other/ControlFlow"],[snapshot,folder]],
                events:catalog.events, modules:catalog.modules};
            case "project_tree": return [];
            case "search_scenarios":
              if (args.rid !== 42) throw Error("wrong navigator");
              return catalog.items.filter(item => item.title.includes(args.query));
            case "analyze_project":
              window.runs.push(args.folder);
              window.operation = Promise.withResolvers();
              window.stage = args.progress.onmessage;
              return window.operation.promise;
            default: throw Error(command);
          }
        },
      };
    }, {folder:path, catalog, snapshot:summary.snapshot});
    const button = name => page.getByRole("button", {name, exact:true});
    const capture = async name => {
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
      if (process.env.SG_CAPTURE) await page.screenshot({path:process.env.SG_CAPTURE + "-" + colorScheme + "-" + name + ".png"});
    };
    const send = async stage => {
      await page.evaluate(stage => window.stage(stage), stage);
      await page.getByText(stage, {exact:true}).waitFor();
    };
    await page.goto("https://local.invalid/index.html");
    await button("Подключить агента…").click();
    await button("Подключить Codex").click();
    await button("Анализ").click();
    await page.waitForFunction(() => window.runs.length === 1);
    for (const stage of beforeError) {
      await send(stage);
      if (stage.startsWith("Строим индекс")) {
        const top = (await button("Анализ").boundingBox()).y;
        await page.waitForFunction(() => /00:1\d/.test(document.querySelector('[role=timer]')?.textContent), null, {timeout:16000});
        assert.ok(await page.getByText(stage, {exact:true}).isVisible());
        assert.equal((await button("Анализ").boundingBox()).y, top);
        assert.equal(await page.locator("progress,[role=progressbar]").count(), 0);
        assert.doesNotMatch(await page.locator("main").innerText(), /\d+%/);
        assert.ok(await page.locator("details[inert]").count());
        await capture("waiting");
      }
    }
    await page.evaluate(reason => window.operation.reject(reason), failure);
    await page.getByRole("alert").filter({hasText:"Sources/AppDelegate.swift"}).waitFor();
    assert.equal(await page.getByRole("timer").count(), 0);
    await capture("error");
    await page.getByText("Технические подробности").click();
    await page.getByText(failure.split("\n")[1], {exact:true}).waitFor();
    await button("Повторить анализ").click();
    await page.waitForFunction(() => window.runs.length === 2);
    assert.deepEqual(await page.evaluate(() => window.runs), [path, path]);
    assert.equal(await page.getByRole("alert").count(), 0);
    for (const stage of retry) await send(stage);
    await page.evaluate(result => window.operation.resolve(result), summary);
    const rows = page.locator(".hits button");
    await rows.first().waitFor();
    assert.equal(await page.getByRole("timer").count(), 0);
    const history = button("История анализа");
    await history.click();
    assert.equal(await page.locator("dialog[open] [aria-current] > span").textContent(), path);
    await page.keyboard.press("Escape");
    assert.deepEqual(await rows.locator("strong").allTextContents(), catalog.items.map(item => item.title));
    assert.equal(await history.getAttribute("title"), path);
    await page.mouse.move(0, 0);
    await capture("result");
    const search = page.getByRole("searchbox");
    await search.fill("Нажатие");
    await page.getByText("Найдено сценариев · 1").waitFor();
    const warning = button("Предупреждения (" + summary.warnings.length + ")");
    await warning.click();
    await page.getByText("Неполный индекс.").waitFor();
    for (const message of summary.warnings) await page.getByText(message, {exact:true}).waitFor();
    await capture("warnings");
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({state:"hidden"});
    assert.equal(await search.inputValue(), "Нажатие");
    assert.equal(await rows.count(), 1);
    assert.ok(await warning.evaluate(el => document.activeElement === el));
    await search.fill("нет такого сценария");
    await page.getByText("Ничего не найдено.").waitFor();
    assert.equal(await page.getByText("Сценарии не найдены").count(), 0);
    await button("Сбросить").click();
    await page.getByText("Найдено сценариев · " + catalog.items.length).waitFor();
    const list = page.locator(".hits");
    await rows.last().scrollIntoViewIfNeeded();
    const offset = await list.evaluate(el => el.scrollTop);
    assert.ok(offset > 0);
    await warning.click();
    await button("Закрыть").click();
    assert.equal(await list.evaluate(el => el.scrollTop), offset);
    console.log(colorScheme, "snapshot", summary.snapshot, "scenarios", catalog.items.length, "filter retained");
    assert.deepEqual(errors, []);
    console.log(colorScheme, beforeError.length, "stages, 10s wait, failure, retry", retry.length, "stages, warnings", summary.warnings.length);
    await page.close();
  }
} finally {
  await browser.close();
}
