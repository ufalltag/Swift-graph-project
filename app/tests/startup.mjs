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
  let folder = "/Projects/Library";
  let recent = [];
  let unavailable;
  let closed = 0;
  let selected = 8;
  const snapshots = [[8,"/Archive/Library"],[3,"/Archive/Library"]];
  function select(choice) {
    last = choice;
    if (choice.kind !== "example") recent = [choice, ...recent.filter(item => item.path !== choice.path)];
  }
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
        select(args.folder ? {kind:"folder", path:args.folder} :
          args.snapshot ? {kind:"snapshot", ...args, path:"/Archive/Data.db", root:"/Archive/Library"} : {kind:"example"});
        return;
      case "recent_workspaces": return {...last, recent};
      case "switch_workspace":
        if (unavailable && args.choice.path === unavailable) return {error:"Папка проекта недоступна."};
        failure = undefined;
        select(args.choice);
        return;
      case "plugin:resources|close":
        closed++;
        return;
      case "codex_status": return {state:"chatGpt"};
      case "connect_codex": return true;
      case "choose_project": return folder;
      case "close_snapshot": return;
      case "open_snapshots": return snapshots;
      case "preview_snapshot":
        assert.equal(args.current, selected);
        selected = args.snapshot;
        return;
      case "select_snapshot":
        assert.equal(args.snapshot, selected);
        assert.equal(args.local, false);
        return null;
      case "open_navigator":
        assert.equal(args.local,false);
        assert.equal(args.snapshot,selected);
        return {rid:selected, snapshot:selected, snapshots, modules:{}, events:["tap"]};
      case "project_tree": return [];
      case "search_scenarios": return [{id:"1", title:args.rid === 8 ? "Запуск библиотеки" : "Выбор книги", event:"tap", modules:[]}];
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
  await click("Открыть базу…");
  await wait("Запуск библиотеки");
  const history = page.getByRole("dialog", {name:"История анализа"});
  for (const theme of ["light", "dark"]) {
    await page.emulateMedia({colorScheme:theme});
    await click("История анализа");
    assert.equal(await history.locator("[aria-current]").count(), 1);
    assert.ok(await history.evaluate(el => el.scrollWidth <= el.clientWidth));
    if (process.env.SG_CAPTURE) await page.screenshot({path:process.env.SG_CAPTURE + "-" + theme + ".png"});
    await history.getByText("Анализ 1", {exact:true}).click();
    await wait("Выбор книги");
    assert.equal(last.snapshot, 3);
    await page.getByRole("searchbox").fill("Книга");
    await click("История анализа");
    await history.getByText("Анализ 2", {exact:true}).click();
    await wait("Запуск библиотеки");
    assert.equal(await page.getByRole("searchbox").inputValue(), "");
    assert.equal(last.snapshot, 8);
  }
  assert.ok(!calls.includes("select_snapshot") && !calls.includes("describe_codex"));
  await click("‹ Проект");
  await page.getByText("Сведения о снимке и чат").click();
  await click("Подключить Codex к снимку");
  await wait("Создать описания");
  assert.equal(calls.filter(command => command === "select_snapshot").length, 1);
  assert.equal(closed, 5);
  closed = 0;
  console.log("history: 8 → 3 → 8 in both themes, preview only");
  calls.length = 0;
  await page.reload();
  await wait("Запуск библиотеки");
  assert.deepEqual(calls.slice().sort(), ["open_navigator","project_tree","restore_workspace","search_scenarios"]);
  const projects = page.getByRole("dialog", {name:"Проекты"});
  const pick = async text => {
    await Promise.all([page.waitForEvent("load"), projects.getByText(text, {exact:true}).click()]);
  };
  await page.getByRole("searchbox").fill("Старый запрос");
  await click("Проекты");
  await pick("/Projects/Library");
  await wait("/Projects/Library");
  assert.equal(closed, 1);
  await click("Выбрать другой проект…");
  folder = "/Other/Library";
  await click("Выбрать проект…");
  await wait(folder);
  await click("Проекты");
  await projects.getByText("/Projects/Library", {exact:true}).waitFor();
  assert.equal(await projects.getByText("Library", {exact:true}).count(), 3);
  assert.ok(await projects.evaluate(el => el.scrollWidth <= el.clientWidth));
  await page.keyboard.press("Escape");
  await projects.waitFor({state:"hidden"});
  await click("Проекты");
  unavailable = "/Projects/Library";
  await projects.getByText(unavailable).click();
  await wait("Папка проекта недоступна.");
  assert.equal(last.path, folder);
  unavailable = undefined;
  await pick("/Projects/Library");
  await wait("/Projects/Library");
  assert.equal(await page.getByText(folder).count(), 0);
  await click("Проекты");
  await pick(folder);
  await wait(folder);
  await click("Проекты");
  await pick("Пример проекта");
  await wait("Пример проекта");
  await click("Библиотека");
  await pick("/Archive/Library");
  await wait("Запуск библиотеки");
  assert.equal(await page.getByRole("searchbox").inputValue(), "");
  assert.equal(await page.locator(".hits [aria-current=true]").count(), 0);
  console.log("recent: Library A → B → A → B → example → snapshot, isolated search, stale path OK");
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
