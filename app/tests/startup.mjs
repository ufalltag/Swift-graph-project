//
//  startup.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const browser = await chromium.launch({channel: "chrome", headless: false});
try {
  const page = await browser.newPage({offline: true, viewport: {width: 980, height: 580}});
  page.setDefaultTimeout(4000);
  const errors = [];
  const calls = [];
  let last = {kind: "example"};
  let failure;
  page.on("pageerror", e => errors.push(e.message));
  await page.route("**/*", route => {
    const url = new URL(route.request().url());
    if (url.origin !== "https://local.invalid" || !/^\/(index.html|assets\/[\w.-]+)$/.test(url.pathname)) {
      errors.push(url.href);
      return route.abort();
    }
    return route.fulfill({ path: fileURLToPath(new URL("../dist" + url.pathname, import.meta.url)) });
  });
  await page.exposeFunction("bridge", (command, args) => {
    calls.push(command);
    switch (command) {
      case "restore_workspace": return failure ? {error: failure} : last;
      case "remember_workspace":
        failure = undefined;
        last = args.folder ? {kind:"folder", path:args.folder} :
          args.snapshot ? {kind:"snapshot", ...args} : {kind:"example"};
        return;
      case "codex_status": return {state:"chatGpt"};
      case "connect_codex": return true;
      case "choose_project": return "/Projects/Library";
      case "close_snapshot": return;
      case "open_snapshots": return [[8,"/Archive/Library"]];
      case "select_snapshot": return null;
      case "open_navigator":
        assert.equal(args.local,false);
        assert.equal(args.snapshot,8);
        return {rid:1, snapshot:8, snapshots:[[8,"/Archive/Library"]], modules:{}, events:[]};
      case "project_tree": return [];
      case "search_scenarios": return [{id:"1", title:"Запуск библиотеки", event:"tap", modules:[]}];
      default: errors.push(command);
    }
  });
  await page.addInitScript(() => {
    window.__TAURI_INTERNALS__ = { invoke: async (...args) => {
      const result = await window.bridge(...args);
      if (result?.error) throw result.error;
      return result;
    }};
  });
  const click = name => page.getByRole("button", {name, exact:true}).click();
  const wait = text => page.getByText(text, {exact:true}).first().waitFor();
  await page.goto("https://local.invalid/index.html");
  await wait("Пример проекта");
  assert.deepEqual(calls, ["restore_workspace"]);
  await click("Открыть проект…");
  await click("Подключить Codex");
  await click("Выбрать проект…");
  await wait("/Projects/Library");
  calls.length = 0;
  await page.reload();
  await wait("/Projects/Library");
  assert.deepEqual(calls, ["restore_workspace"]);
  await click("Подключить агента…");
  await wait("/Projects/Library");
  await click("Открыть снимок…");
  await wait("Создать описания");
  calls.length = 0;
  await page.reload();
  await wait("Запуск библиотеки");
  assert.deepEqual(calls.slice().sort(), ["open_navigator","project_tree","restore_workspace","search_scenarios"]);
  for (const reason of ["Папка проекта удалена, перемещена или недоступна.", "База снимков недоступна или повреждена."]) {
    failure = reason;
    calls.length = 0;
    await page.reload();
    await wait(reason);
    assert.deepEqual(calls, ["restore_workspace"]);
    await click("Выбрать проект…");
    await wait("Выберите проект");
  }
  await click("Открыть пример");
  await wait("Пример проекта");
  assert.deepEqual(last, {kind:"example"});
  assert.deepEqual(errors, []);
  console.log("example → folder → snapshot 8 → missing folder/database → example, no analysis OK");
} finally {
  await browser.close();
}
