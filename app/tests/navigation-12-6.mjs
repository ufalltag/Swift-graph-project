//
//  navigation-12-6.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const root = fileURLToPath(new URL("../",import.meta.url));
const out = new URL("../../DerivedData/navigation-12.6/",import.meta.url);
mkdirSync(out,{recursive:true});
const server = await createServer({root,server:{host:"127.0.0.1",port:0}});
const browser = await chromium.launch({channel:"chrome",headless:false});

async function check(theme) {
  const page = await browser.newPage({viewport:{width:980,height:580},colorScheme:theme});
  const errors = [];
  page.on("pageerror",error=>errors.push(error.message));
  page.on("console",message=>{ if (message.type()==="error") errors.push(message.text()); });
  page.setDefaultTimeout(4000);
  const button = name=>page.getByRole("button",{name,exact:true});
  const show = text=>page.getByText(text,{exact:true}).waitFor();
  const shot = name=>page.screenshot({path:fileURLToPath(new URL(theme+"-"+name+".png",out))});
  const back = button("Назад");
  const area = page.getByRole("region",{name:"Документ"});
  const step = button("Проверить закладку");
  const camera = () => page.locator(".react-flow__viewport").evaluate(el=>{
    const {a,e,f} = new DOMMatrix(getComputedStyle(el).transform);
    return {zoom:a,x:e,y:f};
  });
  const reading = () => area.evaluate(el=>({
    scroll:el.scrollTop,
    selected:el.querySelector('[aria-pressed=true]')?.dataset.focus,
    expanded:[...el.querySelectorAll('[aria-expanded=true]')].map(e=>e.getAttribute("aria-controls")),
  }));
  await page.goto(server.resolvedUrls.local[0]+"shell.html?navigation");
  await show("Библиотека · Снимок 1");
  await step.click();
  const branches = area.locator("[aria-expanded]");
  for (const i of [0,2,3]) await branches.nth(i).click();
  await area.hover();
  await page.mouse.wheel(0,96);
  await page.waitForFunction(()=>document.querySelector("article").parentElement.scrollTop===96);
  await page.evaluate(()=>document.fonts.ready);
  const saved = await reading();
  assert.ok(saved.scroll>0);
  assert.equal(saved.selected,"s2");
  assert.deepEqual(saved.expanded,["s0","s2","s3"]);
  await shot("steps");
  await button("Граф").click();
  await page.locator(".react-flow__viewport").waitFor();
  assert.equal(await step.getAttribute("aria-pressed"),"true");
  await button("Увеличить").click();
  const zoomed = await camera();
  const pane = page.locator(".react-flow__pane");
  await pane.hover({position:{x:420,y:150}});
  await page.mouse.down();
  await page.mouse.move(800,310,{steps:5});
  await page.mouse.up();
  const moved = await camera();
  assert.ok(moved.zoom>1 && moved.x!==zoomed.x && moved.y!==zoomed.y);
  const other = button("Нажать «Сохранить»");
  await other.click();
  assert.equal(await other.getAttribute("aria-pressed"),"true");
  assert.ok(await other.evaluate(el=>el===document.activeElement));
  await shot("graph");
  await button("Поиск статьи").click();
  await show("Ввести запрос");
  await button("Ввести запрос").click();
  await back.click();
  await page.locator(".react-flow__viewport").waitFor();
  assert.deepEqual(await camera(),moved);
  assert.equal(await other.getAttribute("aria-pressed"),"true");
  await page.locator(".react-flow__viewport button:focus").waitFor();
  assert.ok(await other.evaluate(el=>el===document.activeElement));
  await back.click();
  await button("Подробнее").first().waitFor();
  assert.deepEqual(await reading(),saved);
  assert.ok(await step.evaluate(el=>el===document.activeElement));
  assert.ok(await back.isDisabled());
  // Return directly to a long document after the asynchronous reader remounts it.
  await button("Поиск статьи").click();
  await show("Ввести запрос");
  await back.click();
  await step.waitFor();
  await show("Да — удалить статью");
  assert.deepEqual(await reading(),saved);
  console.log(theme,"restored",saved,moved);

  await button("Граф").click();
  await button("Увеличить").click();
  assert.ok((await camera()).zoom>1);
  await page.getByRole("combobox",{name:"Снимок"}).selectOption("2");
  await show("Библиотека · Снимок 2");
  assert.equal(await step.getAttribute("data-focus"),"s2");
  assert.deepEqual(await reading(),{scroll:0,selected:undefined,expanded:[]});
  assert.ok(await back.isDisabled());
  await button("Граф").click();
  assert.deepEqual(await camera(),{zoom:1,x:0,y:0});
  await back.click();
  await step.click();

  const hold = async()=>{
    await button("Задержать запрос").click();
    await show("Загрузка сценария…");
  };
  const release = async name=>{
    await button(name).click();
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  };
  await hold();
  await page.getByRole("combobox",{name:"Проект"}).selectOption("Архив");
  await show("Архив · Снимок 1");
  await release("Вернуть ответ");
  await show("Архив · Снимок 1");
  assert.equal(await step.getAttribute("aria-pressed"),"false");
  await hold();
  await page.getByRole("combobox",{name:"Проект"}).selectOption("Библиотека");
  await show("Библиотека · Снимок 1");
  await release("Вернуть ошибку");
  await show("Библиотека · Снимок 1");
  await hold();
  await button("Поиск статьи").click();
  await show("Ввести запрос");
  await release("Вернуть ответ");
  await show("Ввести запрос");
  await hold();
  await button("Повторить чтение").click();
  await show("Ввести запрос");
  await release("Вернуть ошибку");
  await show("Ввести запрос");
  await hold();
  await release("Вернуть ошибку");
  await button("Повторить чтение").click();
  await show("Ввести запрос");
  assert.deepEqual(errors,[]);
  console.log(theme,"same IDs reset, stale results and errors ignored, retry OK");
  await page.close();
}

try {
  await server.listen();
  for (const theme of ["light","dark"]) await check(theme);
} finally {
  await browser.close();
  await server.close();
}
