//
//  materials-11-6.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { contrast } from './contrast-ratio.mjs';

const root = new URL('../../',import.meta.url);
const out = new URL('DerivedData/materials-11.6/',root);
mkdirSync(out,{recursive:true});
const browser = await chromium.launch({channel:'chrome',headless:false});
const reference = new Map();

// Read the composited pixels, including blur, from a screenshot at 1×.
async function background(page) {
  const png = await page.screenshot({clip:{x:120,y:404,width:8,height:8}});
  return page.evaluate(async data => {
    const image = new Image();
    image.src = 'data:image/png;base64,'+data;
    await image.decode();
    const ctx = document.createElement('canvas').getContext('2d');
    ctx.drawImage(image,0,0);
    return '#'+Array.from(ctx.getImageData(4,4,1,1).data.slice(0,3),
      v=>v.toString(16).padStart(2,'0')).join('');
  },png.toString('base64'));
}

async function check(page,cdp,width,theme,mode) {
  await page.goto(new URL('docs/concept/materials.html',root).href);
  await page.evaluate(()=>document.fonts.ready);
  await page.bringToFront();
  const info = await page.evaluate(()=>{
    const css = selector=>getComputedStyle(document.querySelector(selector));
    function hex(color) {
      const ctx = document.createElement('canvas').getContext('2d');
      ctx.fillStyle=color;
      return ctx.fillStyle;
    }
    const icons = [...document.querySelectorAll('li svg')].map(svg=>{
      const {x,y,width,height} = svg.getBBox();
      const bounds = svg.getBoundingClientRect();
      return [svg.querySelector('use').getAttribute('href'),width,height,x+width/2,y+height/2,
        bounds.width,bounds.height,getComputedStyle(svg).strokeWidth];
    });
    return {icons,blur:css('aside').backdropFilter, material:css('aside').backgroundColor,
      solid:hex(css('button:disabled').backgroundColor),
      colors:['nav div:last-child','.catalog small','.open'].map(s=>hex(css(s).color)),
      control:hex(css('.search').boxShadow.split(')')[0]+')'),
      overflow:[...document.querySelectorAll('body,li,nav div,.scroll,button')].filter(e=>
        e.scrollWidth>e.clientWidth+1 || e.scrollHeight>e.clientHeight+1).map(e=>e.textContent)};
  });
  assert.deepEqual(info.overflow,[]);
  assert.equal(info.blur,mode==='solid'?'none':'blur(20px)');
  assert.equal(info.icons.length,12);
  for(const [id,w,h,cx,cy,sw,sh,stroke] of info.icons) {
    assert.deepEqual([sw,sh,stroke],[20,20,'1.5px']);
    const size = Math.max(w,h);
    assert.ok(size >= (id==='#chevron'?11:15) && size<=17.1,[id,w,h].join(' '));
    assert.ok(Math.abs(cx-10)<=0.75 && Math.abs(cy-10)<=0.75,[id,cx,cy].join(' '));
  }
  const layout = ()=>page.locator('aside,aside *,header,li,li svg,.actions,button,button svg,output').evaluateAll(
    els=>els.map(e=>{
      const {x,y,width,height} = e.getBoundingClientRect();
      return [x,y,width,height];
    }));
  const base = await layout();
  const project = await page.locator('.project svg').boundingBox();
  assert.equal(project.x,20);
  assert.equal(await page.evaluate(()=>matchMedia('(prefers-color-scheme: dark)').matches),theme==='dark');
  if (reference.has(width)) assert.deepEqual(base,reference.get(width));
  reference.set(width,base);
  const results = [];
  for(const underlay of ['var(--paper)','#000','#fff']) {
    await page.evaluate(value=>document.body.style.setProperty('--underlay',value),underlay);
    const bg = await background(page);
    const text = Math.min(...info.colors.map(c=>contrast(c,bg)));
    const border = contrast(info.control,bg);
    results.push([bg,text.toFixed(3),border.toFixed(3)]);
    assert.ok(text>=4.5 && border>=3,JSON.stringify(results));
    if(mode==='solid') assert.equal(bg,info.solid);
  }
  if(mode==='blur') assert.notEqual(results[1][0],results[2][0]);
  console.log(width,theme,mode,results);
  await page.evaluate(()=>document.body.style.removeProperty('--underlay'));
  const target = page.locator('button').nth(1);
  // Pin transient pseudo-classes only during screenshots. Input assertions use real events.
  await cdp.send('DOM.enable');
  await cdp.send('CSS.enable');
  const {root:documentNode} = await cdp.send('DOM.getDocument');
  const {nodeId} = await cdp.send('DOM.querySelector',{nodeId:documentNode.nodeId,selector:'.actions button:nth-child(2)'});
  const frames = new Set();
  async function shot(state) {
    const forcedPseudoClasses = state==='pressed' ? ['hover','active'] : state==='hover' ? ['hover'] : [];
    await cdp.send('CSS.forcePseudoState',{nodeId,forcedPseudoClasses});
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    const png = await page.screenshot({path:fileURLToPath(new URL([width,theme,mode,state].join('-')+'.png',out))});
    await cdp.send('CSS.forcePseudoState',{nodeId,forcedPseudoClasses:[]});
    for (const prior of frames) assert.ok(!png.equals(prior),'Repeated frame: '+state);
    frames.add(png);
  }
  const style = ()=>target.evaluate(b=>{
    const css=getComputedStyle(b);
    return [css.textDecorationLine,css.boxShadow,css.outlineStyle,b.getAttribute('aria-pressed')];
  });
  await page.mouse.move(1,1);
  assert.deepEqual(await style(),['none','none','none','false']);
  if (width===980 && mode==='blur') await shot('normal');
  await target.hover();
  assert.equal((await style())[0],'underline');
  assert.deepEqual(await layout(),base);
  if (width===980 && mode==='blur') await shot('hover');
  await page.mouse.down();
  assert.match((await style())[1],/inset/);
  assert.deepEqual(await layout(),base);
  if (width===980 && mode==='blur') await shot('pressed');
  await page.mouse.up();
  await page.mouse.move(1,1);
  assert.equal((await style())[3],'true');
  assert.deepEqual(await layout(),base);
  await target.dblclick();
  assert.equal((await style())[3],'true');
  await page.mouse.move(1,1);
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Tab');
  assert.equal((await style())[2],'solid');
  await page.keyboard.press('Space');
  assert.equal((await style())[3],'false');
  assert.deepEqual(await layout(),base);
  assert.equal(await page.locator('button:disabled').count(),1);
  await shot('focus');
  const disabled = page.locator('button:disabled');
  await disabled.hover();
  await page.mouse.down();
  await page.mouse.up();
  assert.equal(await disabled.getAttribute('aria-describedby'),'reason');
  assert.equal(await page.locator('button[aria-pressed=true]').count(),1);
  assert.deepEqual(await layout(),base);
}

try {
  for(const [width,height] of [[980,580],[1440,900]]) {
    for(const theme of ['light','dark']) {
      const page = await browser.newPage({viewport:{width,height},deviceScaleFactor:1});
      const cdp = await page.context().newCDPSession(page);
      for(const mode of ['blur','solid']) {
        await cdp.send('Emulation.setEmulatedMedia',{features:[
          {name:'prefers-color-scheme',value:theme},
          {name:'prefers-reduced-motion',value:theme==='dark'?'reduce':'no-preference'},
          {name:'prefers-reduced-transparency',value:mode==='solid'?'reduce':'no-preference'}
        ]});
        await check(page,cdp,width,theme,mode);
      }
      await page.close();
    }
  }
} finally { await browser.close(); }
