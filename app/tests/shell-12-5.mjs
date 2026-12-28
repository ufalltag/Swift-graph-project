//
//  shell-12-5.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const root = fileURLToPath(new URL("../",import.meta.url));
const out = new URL("../../DerivedData/shell-12.5/",import.meta.url);
mkdirSync(out,{recursive:true});
const config = JSON.parse(readFileSync(root+"src-tauri/tauri.conf.json","utf8"));
const {width,height,minWidth,minHeight} = config.app.windows[0];
assert.deepEqual([width,height,minWidth,minHeight],[1240,760,980,580]);

function measure() {
  const box = selector => {
    const {x,y,width,height} = document.querySelector(selector).getBoundingClientRect();
    return [x,y,width,height];
  };
  const doc = document.querySelector("article").parentElement;
  const text = document.querySelector("article p").firstChild;
  const range = document.createRange();
  const words = [...text.textContent.matchAll(/\S+/g)].map(match=>{
    range.setStart(text,match.index);
    range.setEnd(text,match.index+match[0].length);
    const {x,y,width,height} = range.getBoundingClientRect();
    return [x,y,width,height];
  });
  return {
    sidebar:box("aside"),toolbar:box("main header"),bar:box("main header > div"),
    title:box("h1"),article:box("article"),question:box("footer > div > div"),
    row:box("li"),words,scroll:doc.scrollTop,overflow:doc.scrollWidth-doc.clientWidth,
    outer:[window.scrollX,window.scrollY,document.body.scrollWidth-innerWidth,document.body.scrollHeight-innerHeight],
  };
}

async function check(browser, width, height, theme) {
  const page = await browser.newPage({viewport:{width,height},colorScheme:theme});
  const errors = [];
  page.on("pageerror",error=>errors.push(error.message));
  page.on("console",message=>{ if (message.type()==="error") errors.push(message.text()); });
  page.setDefaultTimeout(4000);
  await page.goto(server.resolvedUrls.local[0]+"shell.html");
  await page.locator("h1").waitFor();
  await page.evaluate(()=>document.fonts.ready);
  const shot = name=>page.screenshot({path:fileURLToPath(new URL([width,theme,name].join("-")+".png",out))});
  const initial = await page.evaluate(measure);
  const verify = (m,side) => {
    const x = side+32, w = Math.min(720,width-side-64);
    assert.deepEqual(m.sidebar,[0,0,side,height]);
    assert.deepEqual(m.toolbar,[side,0,width-side,52]);
    assert.deepEqual([m.bar[0],m.bar[2]],[x,w]);
    assert.deepEqual(m.article.slice(0,3),[x,height<=640?72:84,w]);
    assert.deepEqual(m.question,[x,height-58,w,44]);
    assert.ok(m.row[3]>=48);
    assert.equal(m.overflow,0);
    assert.deepEqual(m.outer,[0,0,0,0]);
  };
  verify(initial,264);
  await shot("steps");
  const opener = page.getByRole("button",{name:/Добавить статью/});
  const dialog = page.getByRole("dialog");
  await opener.click();
  await dialog.waitFor();
  assert.deepEqual(await dialog.boundingBox(),{x:width-400,y:0,width:400,height});
  assert.deepEqual(await page.evaluate(measure),initial);
  await shot("code");
  await dialog.getByRole("button",{name:"Закрыть инспектор"}).click();
  assert.ok(await opener.evaluate(el=>el===document.activeElement));

  const handle = page.getByRole("separator",{name:"Ширина навигации"});
  await handle.focus();
  for (const [key,side] of [["Home",220],["ArrowRight",228],["End",340],["ArrowLeft",332],["Enter",264]]) {
    await page.keyboard.press(key);
    verify(await page.evaluate(measure),side);
    assert.equal(await handle.getAttribute("aria-valuenow"),String(side));
  }
  await handle.hover();
  await page.mouse.down();
  await page.mouse.move(500,100);
  await page.mouse.up();
  const wide = await page.evaluate(measure);
  verify(wide,340);
  const second = page.getByRole("button",{name:/Удалить из избранного/});
  await second.click();
  await dialog.waitFor();
  assert.equal((await dialog.locator("code [aria-current]").innerText()).trim(),"removeArticle()");
  assert.deepEqual(await page.evaluate(measure),wide);
  await page.keyboard.press("Escape");
  await dialog.waitFor({state:"detached"});
  assert.ok(await second.evaluate(el=>el===document.activeElement));
  await handle.dblclick();
  verify(await page.evaluate(measure),264);

  // Reserve space for non-overlay scrollbars even on a Mac with overlay scrolling.
  await page.addStyleTag({content:"::-webkit-scrollbar { width: 16px; height: 16px }"});
  const classic = await page.evaluate(measure);
  verify(classic,264);
  assert.deepEqual(classic.words,initial.words);
  assert.deepEqual(classic.question,initial.question);

  // Stress the scrollports without making the example artificially long.
  await page.evaluate(()=>{
    document.querySelector("li").textContent = "Очень длинное название сценария ".repeat(5);
    const article = document.querySelector("article");
    article.querySelector("p").textContent += " Проверяем положение каждого слова в длинном абзаце.".repeat(7);
    const extra = document.createElement("p");
    extra.textContent = "История выбранного сценария. ".repeat(300);
    article.append(extra);
  });
  const long = await page.evaluate(measure);
  verify(long,264);
  assert.ok(long.row[3]>48);
  const list = page.getByRole("region",{name:"Список сценариев"});
  const search = page.getByRole("searchbox");
  const searchBox = await search.boundingBox();
  assert.ok(await list.evaluate(el=>{
    const ul = el.querySelector("ul");
    for (let i=0;i<30;i++) ul.append(ul.lastElementChild.cloneNode(true));
    el.scrollTop=120;
    return el.scrollTop===120;
  }));
  assert.deepEqual(await search.boundingBox(),searchBox);
  assert.deepEqual((await page.evaluate(measure)).words,long.words);
  assert.ok(await page.locator("article").evaluate(el=>{
    const scroller = el.parentElement;
    return scroller.offsetWidth-scroller.clientWidth===16;
  }));
  assert.ok(new Set(long.words.map(w=>w[1])).size>2);
  assert.deepEqual(long.title,initial.title);
  await opener.focus();
  await page.locator("article").evaluate(el=>el.parentElement.scrollTop=96);
  const before = await page.evaluate(measure);
  assert.equal(before.scroll,96);
  await page.keyboard.press("Enter");
  await dialog.waitFor();
  assert.deepEqual(await page.evaluate(measure),before);
  const close = dialog.getByRole("button");
  const fixed = await close.boundingBox();
  assert.ok(await close.evaluate(el=>el===document.activeElement));
  await page.keyboard.press("Tab");
  const details = dialog.getByRole("region");
  assert.ok(await details.evaluate(el=>el===document.activeElement));
  await details.evaluate(el=>el.append("Сведения о шаге. ".repeat(400)));
  await details.hover();
  await page.mouse.wheel(0,300);
  await page.waitForFunction(()=>document.querySelector("dialog [role=region]").scrollTop>0);
  assert.deepEqual(await close.boundingBox(),fixed);
  assert.deepEqual(await page.evaluate(measure),before);
  await page.locator("h1").evaluate(el=>el.parentElement.parentElement.focus());
  assert.ok(await dialog.evaluate(el=>el.contains(document.activeElement)));
  await page.keyboard.press("Escape");
  await dialog.waitFor({state:"detached"});
  assert.ok(await opener.evaluate(el=>el===document.activeElement));
  assert.deepEqual(await page.evaluate(measure),before);
  assert.deepEqual(errors,[]);
  console.log(width,height,theme,"column",initial.article[0],initial.article[2],"lines",
    new Set(before.words.map(w=>w[1])).size,"scroll",before.scroll,"resize, dialog, focus OK");
  await page.close();
}

const server = await createServer({root,server:{host:"127.0.0.1",port:0}});
const browser = await chromium.launch({channel:"chrome",headless:false});
try {
  await server.listen();
  for (const [w,h] of [[980,580],[1240,760],[1440,900],[1728,1117]]) {
    for (const theme of ["light","dark"]) await check(browser,w,h,theme);
  }
} finally {
  await browser.close();
  await server.close();
}
