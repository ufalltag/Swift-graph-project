//
//  prototype-matrix.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { build } from "vite";
import { libraryScenarios } from "../src/demo/library.ts";

const output = new URL("../../reports/tasks/13.7/", import.meta.url);
mkdirSync(output, { recursive: true });
const dist = new URL("../dist/", import.meta.url);
// Fixture overrides exist only in the test build, never in the app bundle.
const fixture = await build({
  logLevel: "error", build: { write: false },
  plugins: [{
    name: "test-library",
    transform(source, id) {
      if (id.endsWith("/demo/library.ts")) return source + `
        if (location.search === "?empty") libraryScenarios.length = 0;
        if (location.search === "?long") libraryScenarios[0].title = "Статья".repeat(36);
        if (location.search === "?missing") libraryScenarios[0].steps = [];
      `;
    },
  }],
});
const files = new Map(fixture.output.map(item => [item.fileName, item.code ?? item.source]));
const browser = await chromium.launch({ channel: "chrome", headless: false });
try {
  for (const [width, height] of [[980,580],[1240,760],[1440,900],[1728,1117]]) {
    for (const colorScheme of ["light", "dark"]) {
      const page = await browser.newPage({ viewport: {width,height}, colorScheme, offline: true });
      const errors = [];
      page.on("pageerror", e => errors.push(e.message));
      page.setDefaultTimeout(4000);
      let stress = false;
      await page.route("**/*", route => {
        const url = new URL(route.request().url());
        const file = url.pathname.slice(1);
        if (url.origin !== "https://local.invalid" || !files.has(file) && stress) {
          errors.push(url.href);
          return route.abort();
        }
        if (!stress) return route.fulfill({ path: fileURLToPath(new URL(file, dist)) });
        const contentType = file.endsWith(".js") ? "text/javascript" : file.endsWith(".css") ? "text/css" : "text/html";
        return route.fulfill({ contentType, body: files.get(file) });
      });
      const url = "https://local.invalid/prototype.html";
      await page.goto(url);
      const capture = async name => {
        await page.evaluate(() => document.fonts.ready);
        assert.deepEqual(await page.evaluate(() => Array.from(document.querySelectorAll("body, aside, main, [role=region], h1, li button"))
          .filter(el => el.scrollWidth > el.clientWidth + 1).map(el => el.tagName)), [], name);
        await page.mouse.move(1,1);
        await page.screenshot({path:fileURLToPath(new URL([width,colorScheme,name].join("-") + ".png",output))});
      };
      for (const scenario of libraryScenarios) {
        await page.getByRole("button", { name: scenario.title, exact: true }).click();
        await page.getByRole("heading", { name: scenario.title, exact:true }).waitFor();
        if (scenario.id === "favorites") await page.getByText("Показать оба варианта").click();
        for (const step of scenario.steps) {
          await page.locator('[data-focus="' + step.id + '"]').click();
          await page.getByText(step.detail, {exact:true}).waitFor();
          await page.locator('[data-focus="' + step.id + '"]').click();
        }
        await page.getByRole("region", {name:"Документ"}).evaluate(el => el.scrollTop = 0);
        await capture(scenario.id);
        await page.getByText("Граф", {exact:true}).click();
        await page.waitForFunction(count => {
          const paths = [...document.querySelectorAll(".react-flow__edge-path")];
          return paths.length === count && paths.every(path => path.getTotalLength() > 0);
        }, scenario.steps.flatMap(step => step.next).length);
        await page.getByText("Шаги", {exact:true}).click();
        await page.getByText("Код шага", {exact:true}).click();
        await page.getByRole("dialog").locator("code").waitFor();
        await page.keyboard.press("Escape");
      }
      stress = true;
      for (const [kind, title] of [["long", "Статья".repeat(36)], ["empty","В библиотеке пока нет сценариев"], ["missing","В этом сценарии пока нет шагов"]]) {
        await page.goto(url + "?" + kind);
        await page.locator("article").getByText(title,{exact:true}).waitFor();
        if (kind === "missing") assert.ok(await page.getByText("Код шага").isDisabled());
        if (width === 980) await capture(kind);
      }
      assert.deepEqual(errors, []);
      console.log(width,height,colorScheme,"3 scenarios + long, empty, missing OK");
      await page.close();
    }
  }
} finally {
  await browser.close();
}
