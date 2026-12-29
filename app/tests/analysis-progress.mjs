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
const {beforeError, failure, retry, summary} = JSON.parse(trace[1]);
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
    await page.addInitScript(folder => {
      window.runs = [];
      window.__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (command, args) => {
          switch (command) {
            case "restore_workspace": return {kind:"folder", path:folder};
            case "codex_status": return {state:"chatGpt"};
            case "connect_codex": return true;
            case "close_snapshot": case "remember_workspace": case "select_snapshot": return;
            case "describe_codex": return {created:0, skipped:5, failures:[]};
            case "analyze_project":
              window.runs.push(args.folder);
              window.operation = Promise.withResolvers();
              window.stage = args.progress.onmessage;
              return window.operation.promise;
            default: throw Error(command);
          }
        },
      };
    }, path);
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
    await page.getByText("Неполный индекс.").waitFor();
    await page.getByText("Создано описаний").waitFor();
    assert.equal(await page.getByRole("timer").count(), 0);
    await capture("partial");
    await page.getByText("Предупреждения (" + summary.warnings.length + ")").click();
    for (const warning of summary.warnings) await page.getByText(warning, {exact:true}).waitFor();
    assert.deepEqual(errors, []);
    console.log(colorScheme, beforeError.length, "stages, 10s wait, failure, retry", retry.length, "stages, warnings", summary.warnings.length);
    await page.close();
  }
} finally {
  await browser.close();
}
