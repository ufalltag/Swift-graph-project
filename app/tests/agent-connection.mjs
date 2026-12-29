//
//  agent-connection.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const browser = await chromium.launch({channel: "chrome", headless: false});
try {
  for (const colorScheme of ["light", "dark"]) {
    const page = await browser.newPage({offline: true, colorScheme, viewport: {width:980,height:580}});
    const marker = randomUUID();
    let leaked = false;
    const calls = [];
    const analyses = [];
    const folders = [];
    let analysis;
    let state = "signedOut";
    let loginCount = 0;
    let keyCount = 0;
    const login = Promise.withResolvers();
    const errors = [];
    page.setDefaultTimeout(4000);
    page.on("console", message => { leaked ||= message.text().includes(marker); });
    page.on("pageerror", () => errors.push("page error"));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      if (url.origin !== "https://local.invalid" || !/^\/(index.html|assets\/[\w.-]+)$/.test(url.pathname)) {
        errors.push("non-local request");
        return route.abort();
      }
      return route.fulfill({ path: fileURLToPath(new URL("../dist" + url.pathname, import.meta.url)) });
    });
    await page.exposeFunction("bridge", async (command, args) => {
      calls.push(command);
      switch (command) {
        case "restore_workspace": return {kind:"example"};
        case "codex_status": return {state, version:"0.180.0"};
        case "connect_codex": {
          loginCount++;
          if (loginCount === 1) return login.promise;
          if (loginCount === 2) throw Error("failed login");
          return true;
        }
        case "cancel_codex_login":
          // Simulate success arriving after the user's cancellation.
          login.resolve(true);
          return;
        case "open_navigator":
          if (args.snapshot !== 7 || !args.local) errors.push("wrong empty snapshot");
          return {rid:7, snapshot:7, snapshots:[[7,analyses.at(-1)[0]]], modules:{}, events:[]};
        case "search_scenarios": case "project_tree": return [];
        case "plugin:resources|close":
        case "close_snapshot": return;
        case "remember_workspace": return;
        case "choose_project": return folders.shift();
        case "analyze_project":
          analyses.push([args.folder, args.codex]);
          return analysis.promise;
        case "connect_agent":
          if (args.key === null) return keyCount === 2;
          if (args.key !== marker) errors.push("unexpected key");
          if (++keyCount === 1) throw Error(marker);
          return true;
        default: errors.push(command);
      }
    });
    await page.addInitScript(() => { window.__TAURI_INTERNALS__ = { invoke: window.bridge, transformCallback: () => 1 }; });
    const button = name => page.getByRole("button", {name,exact:true});
    const click = name => button(name).click();
    const wait = text => page.getByText(text).first().waitFor();
    const checkScreen = async () => {
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
      if (process.env.SG_CAPTURE) await page.screenshot({path:process.env.SG_CAPTURE + "-" + colorScheme + "-" + calls.length + ".png"});
    };
    const checkSecret = async () => {
      const exposed = await page.evaluate(value => [
        document.body.innerHTML, JSON.stringify(localStorage), JSON.stringify(sessionStorage),
        ...[...document.querySelectorAll("input")].map(input => input.value),
      ].some(text => text.includes(value)), marker);
      assert.ok(!exposed && !leaked, "credential exposed");
    };
    async function checkFolder(codex) {
      const first = "/Projects/Library";
      const second = "/Users/Developer/" + "Long Project Name/".repeat(6) + "Library";
      const manual = "/Projects/Мой проект";
      const before = analyses.length;
      folders.push(first, second, null);
      analysis = Promise.withResolvers();
      assert.equal(await button("Анализ").count(), 0);
      const heading = async () => (await page.locator("h1").boundingBox()).y;
      const top = await heading();
      await checkScreen();
      await click("Выбрать проект…");
      await wait(first);
      assert.equal(await heading(), top);
      await click("Выбрать другую папку…");
      await wait(second);
      await click("Выбрать другую папку…");
      await page.waitForFunction(() => !document.querySelector("main button:disabled"));
      await wait(second);
      await checkScreen();
      if (codex) {
        await page.getByText("Указать путь к папке…").click();
        const path = page.getByLabel("Полный путь к папке проекта");
        await path.fill(manual);
        assert.ok(await button("Анализ").isDisabled());
        await path.press("Enter");
        await wait(manual);
      }
      assert.equal(analyses.length, before);
      if (codex) await button("Анализ").dblclick();
      else await click("Анализ");
      await wait("Проверяем подключение…");
      assert.ok(await button("Анализ").isDisabled());
      assert.ok(await button("Выбрать другую папку…").isDisabled());
      analysis.resolve({snapshot:7, files:1, events:0, transitions:0, warnings:[]});
      await wait("Сценарии не найдены");
      await wait("Анализатор не нашёл событий");
      if (process.env.SG_CAPTURE) await page.screenshot({path:process.env.SG_CAPTURE + "-" + colorScheme + "-empty.png"});
      await click("Вернуться к выбору папки");
      await wait(codex ? manual : second);
      assert.ok(await button("Анализ").isEnabled());
      assert.deepEqual(analyses.slice(before), [[codex ? manual : second, codex]]);
      console.log(colorScheme, codex ? "Codex" : "API", "before analysis = 0", codex ? "double click = 1" : "click = 1");
    }
    await page.goto("https://local.invalid/index.html");
    await click("Открыть проект…");
    await wait("ИИ объясняет сценарии");
    await wait("фрагменты кода");
    await wait("Для входа в ChatGPT");
    assert.deepEqual(calls, ["restore_workspace","codex_status"]);
    await checkScreen();
    const top = async () => (await page.locator("h1").boundingBox()).y;
    const initialTop = await top();
    await click("Подключить Codex");
    await click("Отменить вход");
    await wait("Вход отменён");
    assert.equal(await page.evaluate(() => localStorage.getItem("codexSelected")), null);
    await click("Подключить Codex");
    await wait("Не удалось подтвердить вход");
    assert.ok(!calls.includes("connect_agent"));
    await click("Подключить Codex");
    await wait("Выберите проект");
    assert.equal(await page.evaluate(() => localStorage.getItem("codexSelected")), "true");
    await checkFolder(true);
    state = "missing";
    await click("Сменить подключение");
    await wait("Codex CLI не найден");
    await click("Выбрать OpenAI API…");
    await checkScreen();
    assert.equal(await top(), initialTop);
    assert.ok(!calls.includes("connect_agent"));
    await click("Использовать сохранённый ключ");
    await wait("нет сохранённого ключа");
    const field = page.getByLabel("Ключ API OpenAI");
    assert.equal(await field.getAttribute("type"), "password");
    await field.fill(marker);
    await field.press("Enter");
    await wait("Не удалось подключить OpenAI API");
    await checkSecret();
    await field.fill(marker);
    await click("Подключить агента");
    await wait("Агент OpenAI подключён");
    await checkSecret();
    calls.length = 0;
    await page.reload();
    await click("Открыть проект…");
    await field.waitFor();
    assert.deepEqual(calls, ["restore_workspace"]);
    await checkSecret();
    await click("Использовать сохранённый ключ");
    await wait("Агент OpenAI подключён");
    assert.deepEqual(calls, ["restore_workspace","connect_agent"]);
    await checkSecret();
    await checkFolder(false);
    assert.deepEqual(errors, []);
    console.log(colorScheme, "privacy, cancel, late success, retry, explicit API, saved key, no leaks OK");
    await page.close();
  }
} finally {
  await browser.close();
}
