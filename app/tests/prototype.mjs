//
//  prototype.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//
import assert from "node:assert/strict";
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
    } else {
      await page.getByRole("heading", { name: "Codex CLI" }).waitFor();
      assert.equal(await page.getByText("Пример проекта").count(), 0);
    }
    assert.deepEqual(errors, []);
    console.log(entry, await page.locator("h1").innerText(), "offline OK");
    await page.close();
  }
} finally {
  await browser.close();
}
