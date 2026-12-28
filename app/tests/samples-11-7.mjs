//
//  samples-11-7.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from "node:assert/strict";
import { mkdirSync, readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer, preview } from "vite";

const root = fileURLToPath(new URL("../", import.meta.url));
const out = new URL("../../DerivedData/samples-11.7/",import.meta.url);
mkdirSync(out,{recursive:true});
const dist = new URL("../dist/",import.meta.url);
for (const file of readdirSync(dist,{recursive:true,withFileTypes:true})) {
  if (!file.isFile()) continue;
  assert.doesNotMatch(file.name,/samples/i);
  assert.doesNotMatch(readFileSync(file.parentPath+"/"+file.name,"utf8"),/Образцы интерфейса|samples\.html|--type-swift/);
}

const browser = await chromium.launch({channel:"chrome",headless:false});
const settings = {host:"127.0.0.1",port:0,strictPort:false};
const sections = ["Состояния","Типографика","Цвета","Интервалы","Иконки"];
const keys = ["states","type","colors","space","icons"];
async function check(origin,width,height) {
  const page = await browser.newPage({viewport:{width,height},colorScheme:"light",
    reducedMotion:width===980?"reduce":"no-preference"});
  const errors = [];
  page.on("pageerror",error=>errors.push(error.message));
  page.on("response",response=>{ if (!response.ok() && response.status()!==304) errors.push(response.url()); });
  page.on("console",msg=>{ if (msg.type()==="error") errors.push(msg.text()); });
  page.setDefaultTimeout(5000);
  await page.goto(origin+"samples.html");
  await page.locator("h1").waitFor();
  await page.evaluate(()=>document.fonts.ready);
  const control = page.getByRole("button",{name:"Инспектор",exact:true});
  const baseline = await control.boundingBox();
  await control.hover();
  await page.mouse.down();
  assert.equal(await control.evaluate(e=>e.matches(":active")),true);
  assert.deepEqual(await control.boundingBox(),baseline);
  await page.mouse.up();
  assert.equal(await control.getAttribute("aria-pressed"),"true");
  await control.dblclick();
  assert.equal(await control.getAttribute("aria-pressed"),"true");
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  assert.ok(await control.evaluate(e=>e.matches(":focus-visible")));
  await page.keyboard.press("Space");
  assert.equal(await control.getAttribute("aria-pressed"),"false");
  assert.deepEqual(await control.boundingBox(),baseline);
  const nav = page.locator("nav button");
  const frames = new Map();
  for (let i=0;i<sections.length;i++) {
    await nav.nth(i).click();
    assert.equal(await page.locator("h1").innerText(),sections[i]);
    for (const [theme,name] of [["light","Светлая"],["dark","Тёмная"]]) {
      await page.getByRole("button",{name}).click();
      await page.mouse.move(1,1);
      const metrics = await page.evaluate(()=>{
        const article = document.querySelector("article");
        const elements = [...document.querySelectorAll("nav button,header button,h1,td > span,dt,dd,li")];
        return {
          bg:getComputedStyle(document.querySelector("aside").parentElement).backgroundColor,
          overflow:[document.documentElement,article,...elements].filter(e=>e.scrollWidth>e.clientWidth+1)
            .map(e=>e.tagName),
          count:document.querySelectorAll("tbody tr,dt,li").length,
          boxes:elements.map(e=>{
            const {x,y,width,height} = e.getBoundingClientRect();
            return [x,y,width,height];
          }),
        };
      });
      assert.equal(metrics.bg,theme==="light"?"rgb(255, 255, 255)":"rgb(25, 26, 29)");
      assert.equal(metrics.count,[8,7,13,9,12][i]);
      assert.deepEqual(metrics.overflow,[]);
      if (frames.has(i)) assert.deepEqual(metrics.boxes,frames.get(i));
      frames.set(i,metrics.boxes);
      if (i===0) {
        const rows = await page.locator("tbody tr").evaluateAll(els=>els.map(e=>e.dataset.state));
        assert.deepEqual(rows,["normal","hover","pressed","selected","disabled","focus","loading","error"]);
        assert.ok(await page.locator("tbody").evaluate(e=>e.getBoundingClientRect().bottom<=innerHeight));
        assert.ok(await page.locator("tbody").evaluate(e=>{
          const style = state=>getComputedStyle(e.querySelector('[data-state="'+state+'"] td span'));
          return style("normal").backgroundColor!==style("selected").backgroundColor &&
            style("selected").boxShadow.includes("inset") && style("focus").outlineStyle==="solid" &&
            style("pressed").boxShadow.includes("inset") && style("disabled").outlineStyle==="dashed" &&
            style("hover").textDecorationLine==="underline" && style("loading").color!==style("error").color;
        }));
      }
      if (i===1) assert.deepEqual(await page.locator("dd").evaluateAll(els=>els.map(e=>getComputedStyle(e).lineHeight)),
        ["36px","28px","24px","24px","20px","18px","20px"]);
      if (i===3) assert.deepEqual(await page.locator("dd i").evaluateAll(els=>els.map(e=>e.offsetWidth)),
        [4,8,12,16,20,24,32,40,48]);
      if (i===2) assert.equal(await page.locator("dd code").first().innerText(),theme==="light"?"#FFFFFF":"#191A1D");
      if (i===4) assert.ok(await page.locator("li svg").evaluateAll(els=>els.every(e=>e.getBBox().width>0)));
      if (width===1440 || i===0) await page.screenshot({path:fileURLToPath(new URL(width+"-"+theme+"-"+keys[i]+".png",out))});
    }
  }
  assert.deepEqual(errors,[]);
  console.log(width,height,"5 sections × 2 themes OK");
  await page.close();
}

let dev, prod;
try {
  dev = await createServer({root,server:settings});
  await dev.listen();
  for (const [w,h] of [[980,580],[1440,900]]) await check(dev.resolvedUrls.local[0],w,h);
  prod = await preview({root,preview:settings});
  const origin = prod.resolvedUrls.local[0];
  const normal = await (await fetch(origin)).text();
  const request = await fetch(origin+"samples.html",{headers:{accept:"text/html"}});
  assert.ok(request.status===404 || await request.text()===normal);
  console.log("production /samples.html:",request.status===404?"404":"normal entry");
} finally {
  await dev?.close();
  await prod?.close();
  await browser.close();
}
