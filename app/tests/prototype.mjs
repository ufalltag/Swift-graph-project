//
//  prototype.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const dist = new URL("../dist/", import.meta.url);
const browser = await chromium.launch({ channel: "chrome", headless: false });
try {
  for (const entry of ["prototype", "index"]) {
    const page = await browser.newPage({ offline: true, viewport: { width: 1240, height: 760 } });
    page.setDefaultTimeout(4000);
    const errors = [];
    page.on("pageerror", e => errors.push(e.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      if (url.origin !== "https://local.invalid" || !/^\/(assets\/[^/]+\.(js|css)|\w+\.html)$/.test(url.pathname)) {
        errors.push(url.href);
        return route.abort();
      }
      return route.fulfill({ path: fileURLToPath(new URL(url.pathname.slice(1), dist)) });
    });
    await page.goto("https://local.invalid/" + entry + ".html");
    if (entry === "prototype") {
      await page.getByText("Пример проекта", { exact: true }).waitFor();
      await page.locator('li[aria-current="page"]').filter({hasText:"Добавление в избранное"}).waitFor();
      await page.getByRole("heading", { name: "Вы нажимаете «Сохранить»" }).waitFor();
      assert.equal(await page.evaluate(() => localStorage.length), 0);
      const search = page.getByRole("searchbox");
      const titles = ["Добавление в избранное", "Поиск статьи", "Открытие статьи"];
      for (const method of ["click", "Enter"]) {
        for (const title of titles) {
          await search.fill(title.toUpperCase());
          const row = page.getByRole("button", { name: title });
          if (method === "click") await row.click();
          else { await search.press("Tab");
            if (await page.locator("aside [tabindex='0']:focus").count()) await page.keyboard.press("Tab");
            assert.ok(await row.evaluate(node => node === document.activeElement));
            await page.keyboard.press(method);
          }
          await page.getByRole("heading", { name: title, exact: true }).waitFor();
          await search.press("Escape");
          await page.locator("li[aria-current] button:focus").filter({hasText:title}).waitFor();
        }
      }
      await search.fill("несуществующий");
      await page.getByText("Сценарии не найдены").waitFor();
      await page.getByRole("button", { name: "Очистить поиск" }).click();
      const separator = page.getByRole("separator", { name: "Ширина навигации" });
      await separator.press("End");
      assert.equal((await page.locator("aside").boundingBox()).width, 340);
      await separator.press("Home");
      assert.equal((await page.locator("aside").boundingBox()).width, 220);
      const project = page.getByRole("button", { name: "Библиотека" });
      await project.press("ArrowDown");
      const menu = page.getByRole("menu");
      await menu.waitFor();
      const bounds = await menu.boundingBox();
      assert.ok(bounds.x >= 0 && bounds.x + bounds.width <= 220, "Project menu fits the narrow sidebar");
      await page.keyboard.press("Escape");
      await separator.press("Enter");
      assert.equal(await page.locator("li[aria-current]").innerText(), titles[2]);
      await page.getByRole("button", { name: "Открыть проект…" }).click();
      await page.getByText(/В прототипе доступна только/).waitFor();
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: titles[0] }).click();
      console.log("sidebar: mouse, keyboard, clear, resize, selection, project OK");
      await page.setViewportSize({ width: 980, height: 580 });
      await page.getByRole("button", { name: "Показать оба варианта" }).click();
      for (const [id, label, title] of [
        ["add", "Нет", "Приложение добавляет статью"],
        ["remove", "Да", "Приложение убирает статью из избранного"],
        ["icon", "", "Значок обновляется"],
      ]) {
        const step = page.getByRole("button", { name: title, exact: true });
        assert.equal(await step.count(), 1);
        if (label) assert.ok((await step.locator("../..").innerText()).startsWith(label));
        await step.scrollIntoViewIfNeeded();
        const before = (await step.boundingBox()).y;
        await step.click();
        assert.equal(await step.getAttribute("aria-expanded"), "true");
        assert.equal(await step.getAttribute("data-focus"), id);
        assert.equal((await step.boundingBox()).y, before);
      }
      console.log("branches: add, remove, one icon, header shift 0 px");
      await page.setViewportSize({ width: 1240, height: 760 });
      await page.locator('[data-focus="add"]').click();
      const graph = page.getByRole("button", { name: "Граф", exact: true });
      const steps = page.getByRole("button", { name: "Шаги", exact: true });
      await graph.click();
      const canvas = page.locator(".react-flow__viewport");
      await canvas.locator('[data-focus="add"][aria-pressed=true]').waitFor();
      await canvas.locator(".react-flow__edge").nth(4).waitFor();
      assert.equal(await canvas.locator(".react-flow__edge").count(), 5);
      const camera = () => canvas.evaluate(el => getComputedStyle(el).transform);
      const original = await camera();
      await page.getByRole("button", { name: "Увеличить" }).click();
      await page.getByText("120%", {exact:true}).waitFor();
      await canvas.locator('[data-focus="remove"]').click();
      const changed = await camera();
      assert.notEqual(changed, original);
      await steps.click();
      assert.equal(await page.locator('[aria-current=step]').getAttribute("data-focus"), "remove");
      await graph.click();
      await canvas.locator('[data-focus="remove"][aria-pressed=true]').waitFor();
      assert.equal(await canvas.locator('[aria-pressed=true]').count(), 1);
      assert.equal(await camera(), changed);
      console.log("graph: 5 edges, add → remove, restored", changed);
      await steps.click();
      const file = "Sources/Library/main.swift";
      const lines = readFileSync(new URL("../../fixtures/Library/" + file, import.meta.url), "utf8").split("\n");
      const code = page.getByRole("button", { name: "Код шага" });
      for (const [id, line] of [["add", 19], ["remove", 17]]) {
        await page.locator('[data-focus="' + id + '"]').click();
        await code.click();
        const dialog = page.getByRole("dialog");
        await dialog.getByText(file).waitFor();
        await dialog.getByText("Строка " + line, {exact:true}).waitFor();
        assert.equal(await dialog.locator("code").innerText(), lines[line - 1].trim());
        await page.keyboard.press("Escape");
        await dialog.waitFor({state:"hidden"});
        assert.ok(await code.evaluate(node => node === document.activeElement));
      }
      assert.ok(await page.getByLabel("Вопрос о сценарии").isDisabled());
      await page.getByText("В примере вопросы не отправляются").waitFor();
      console.log("source: main.swift 19, 17, Escape, chat disabled OK");
    } else {
      await page.getByRole("heading", { name: "Добавление в избранное" }).waitFor();
      await page.getByRole("button", { name: "Открыть проект…" }).click();
      await page.getByRole("heading", { name: "Подключение агента" }).waitFor();
      assert.equal(await page.getByText("Пример проекта").count(), 0);
    }
    assert.deepEqual(errors, []);
    console.log(entry, await page.locator("h1").innerText(), "offline OK");
    await page.close();
  }
} finally {
  await browser.close();
}
