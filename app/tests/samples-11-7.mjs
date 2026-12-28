//
//  samples-11-7.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { checkControls } from "./controls-12-4.mjs";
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
const sections = ["Состояния","Типографика","Цвета","Интервалы","Иконки","Компоновка","Управление"];
const keys = ["states","type","colors","space","icons","layout","controls"];
// Change one role and check every rendered use, including inherited SVG colors,
// focus outlines, selection markers and field borders. Leave the page unchanged.
function probeAccent() {
  const root = document.documentElement;
  const elements = [...document.querySelectorAll("aside, aside *, main, main *")];
  const snapshot = () => elements.map(element => {
    const css = getComputedStyle(element);
    const {x,y,width,height} = element.getBoundingClientRect();
    return [x,y,width,height,css.color,css.backgroundColor,css.outlineColor,css.boxShadow,css.stroke,css.accentColor];
  });
  const before = snapshot();
  const replacement = "rgb(123, 45, 167)";
  root.style.setProperty("--accent",replacement);
  try {
    return {before,after:snapshot(),replacement};
  } finally {
    root.style.removeProperty("--accent");
  }
}

async function checkLayout(page) {
  const area = page.getByRole("region",{name:"Описание контейнеров"});
  const toggle = page.getByRole("checkbox",{name:"Показать пояснение"});
  const measure = () => area.evaluate(el=>{
    const pane = el.parentElement;
    const rect = node => node.getBoundingClientRect();
    const [header,note,top,,bottom,footer] = pane.children;
    const [first,second] = el.querySelectorAll("section");
    const box = rect(pane);
    return {
      insets:[rect(header).top-box.top,rect(first).left-box.left,
        box.right-rect(first).right,box.bottom-rect(footer).bottom],
      gaps:[rect(top).top-rect(header).bottom,rect(second).top-rect(first).bottom,
        rect(first.lastElementChild).top-rect(first.firstElementChild).bottom],
      lines:[rect(top).height,rect(bottom).height,rect(header.querySelector('[role=separator]')).width],
      note:rect(note).height,
      fixed:[rect(header).top,rect(top).top,rect(bottom).top,rect(footer).top],
      outer:[window.scrollY,el.closest("article").scrollTop,pane.scrollTop],
      height:el.clientHeight,range:el.scrollHeight-el.clientHeight,
    };
  });
  const start = await measure();
  assert.deepEqual(start.insets,[20,20,20,20]);
  assert.deepEqual(start.gaps,[16,24,8]);
  assert.deepEqual(start.lines,[1,1,1]);
  assert.equal(start.note,0);
  assert.ok(start.range>0);
  await toggle.check();
  const expanded = await measure();
  assert.ok(expanded.note>0);
  assert.equal(start.height-expanded.height,expanded.note+16);
  await toggle.uncheck();
  assert.deepEqual(await measure(),start);

  await page.keyboard.press("Tab");
  assert.ok(await area.evaluate(el=>el.matches(":focus-visible")));
  // Wheel and keyboard animations can outlive the first frame at the boundary.
  async function scroll(action) {
    await area.evaluate(el=>{
      el.dataset.scrolling = "true";
      el.addEventListener("scrollend",()=>delete el.dataset.scrolling,{once:true});
    });
    await action();
    await page.waitForFunction(()=>!document.querySelector("[data-scrolling]"));
  }
  await area.hover();
  await scroll(()=>page.mouse.wheel(0,60));
  assert.ok(await area.evaluate(el=>el.scrollTop>0));
  await scroll(()=>page.keyboard.press("End"));
  assert.ok(await area.evaluate(el=>el.scrollTop+el.clientHeight>=el.scrollHeight-1));
  // Give the parent real overflow so it would scroll if the wheel chained.
  await area.evaluate(el=>{
    const article = el.closest("article");
    article.style.paddingBottom = "100vh";
    if (article.scrollHeight<=article.clientHeight) throw Error("No parent overflow");
  });
  await page.mouse.wheel(0,800);
  await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  const end = await measure();
  await area.evaluate(el=>el.closest("article").style.removeProperty("padding-bottom"));
  assert.deepEqual(end.fixed,start.fixed);
  assert.deepEqual(end.outer,[0,0,0]);
  await scroll(()=>page.keyboard.press("Home"));
  await page.waitForFunction(()=>document.querySelector("article [role=region]").scrollTop===0);
  assert.deepEqual(await measure(),start);
  console.log("layout",start.insets,"gaps",start.gaps,"scroll",start.range,"outer",end.outer);
}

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
          count:document.querySelectorAll("tbody tr,dt,li,h3,input[type=radio]").length,
        };
      });
      assert.equal(metrics.bg,theme==="light"?"rgb(255, 255, 255)":"rgb(25, 26, 29)");
      assert.equal(metrics.count,[8,7,13,9,12,6,4][i]);
      assert.deepEqual(metrics.overflow,[]);
      const {before,after,replacement} = await page.evaluate(probeAccent);
      const boxes = before.map(row=>row.slice(0,4));
      if (frames.has(i)) assert.deepEqual(boxes,frames.get(i));
      frames.set(i,boxes);
      const accent = theme==="light" ? "rgb(5, 110, 169)" : "rgb(100, 199, 255)";
      const expected = before.map(row=>row.map(value=>
        typeof value==="string" ? value.replaceAll(accent,replacement) : value));
      assert.notDeepEqual(expected,before);
      assert.deepEqual(after,expected,sections[i]+" / "+theme+" / --accent");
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
      if (width===1440 || i===0 || i>=5) await page.screenshot({path:fileURLToPath(new URL(width+"-"+theme+"-"+keys[i]+".png",out))});
      if (i===5) await checkLayout(page);
      if (i===6) {
        await checkControls(page);
        await nav.first().click();
        await nav.nth(i).click();
      }
    }
  }
  assert.deepEqual(errors,[]);
  console.log(width,height,"7 sections × 2 themes, geometry and --accent OK");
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
