//
//  typography-11-5.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const root = new URL('../../', import.meta.url);
const out = new URL('DerivedData/typography-11.5/',root);
mkdirSync(out,{recursive:true});
const browser = await chromium.launch({channel:'chrome',headless:false});
const reference = new Map();
try {
  for (const [width,height] of [[980,580],[1440,900]]) {
    for (const theme of ['light','dark']) {
      const page = await browser.newPage({viewport:{width,height},colorScheme:theme,
        reducedMotion:theme === 'dark' ? 'reduce' : 'no-preference'});
      await page.goto(new URL('docs/concept/typography.html',root).href);
      await page.evaluate(() => document.fonts.ready);
      const shot = state => page.screenshot({path:fileURLToPath(new URL(width+'-'+theme+'-'+state+'.png',out))});
      const summary = page.locator('summary');
      const short = summary.locator('code');
      const full = page.locator('details > code');
      const symbol = await full.textContent();
      assert.equal(await short.textContent(),'ArticleCoordinator.init(…)');
      assert.equal(symbol.length,275);
      assert.equal(symbol.split(':').length-1,15);
      assert.ok(await short.evaluate(e => e.scrollWidth <= e.clientWidth));
      await shot('short');
      const controls = () => page.locator('.counter > *, h1, h2, summary').evaluateAll(elements =>
        elements.map(e => {
          const {x,y,width,height} = e.getBoundingClientRect();
          return [x,y,width,height];
        }));
      const initial = await controls();
      const centers = initial.slice(1,4).map(([,y,,h]) => y+h/2);
      assert.equal(new Set(centers).size,1);
      const output = page.locator('output');
      for (const n of [0,9,10,99,100,999,1000,1234567,9999999,999]) {
        await page.evaluate(value => adjust(value-count),n);
        assert.equal((await output.textContent()).replace(/\s/g,''),String(n));
        assert.ok(await output.evaluate(e => e.scrollWidth <= e.clientWidth &&
          getComputedStyle(e).fontVariantNumeric === 'tabular-nums'));
        assert.deepEqual(await controls(),initial);
      }
      await page.getByRole('button',{name:'Увеличить'}).click();
      assert.match(await output.textContent(),/^1\u00a0000$/);
      assert.deepEqual(await controls(),initial);
      await page.keyboard.press('Tab');
      assert.ok(await summary.evaluate(el => el.matches(':focus-visible')));
      await page.keyboard.press('Enter');
      await full.waitFor();
      await page.getByText('Свернуть',{exact:true}).waitFor();
      await page.mouse.move(1,1);
      assert.equal(await full.evaluate(e => {
        const range = document.createRange();
        range.selectNodeContents(e);
        const selection = getSelection();
        selection.removeAllRanges();
        selection.addRange(range);
        const selected = selection.toString();
        selection.removeAllRanges();
        return selected;
      }),symbol);
      assert.deepEqual(await controls(),initial);
      await shot('full');
      const sizes = await page.evaluate(() => {
        const metrics = {};
        for (const selector of ['h1','h2','h3','p','nav div','article small','details > code']) {
          const el = document.querySelector(selector);
          const css = getComputedStyle(el);
          const line = parseFloat(css.lineHeight);
          const box = el.getBoundingClientRect();
          const range = document.createRange();
          range.selectNodeContents(el);
          const rects = [...range.getClientRects()].filter(r=>r.width);
          const ys = [...new Set(rects.map(r=>r.y))];
          if (ys.some((y,i)=> Math.abs(y-ys[0]-i*line)>1)) throw Error(selector+' leading');
          metrics[selector] = [parseFloat(css.fontSize),line,Number(css.fontWeight),box.x,ys.length];
        }
        for (const node of document.querySelector('details > code').childNodes) {
          if (node.nodeType !== Node.TEXT_NODE) continue;
          const range = document.createRange();
          range.selectNodeContents(node);
          if (range.getClientRects().length !== 1) throw Error('Split argument '+node.textContent);
        }
        for (const el of document.querySelectorAll('body, article, article section, nav div, details > code, .scroll')) {
          if (el.scrollWidth>el.clientWidth+1 || el.scrollHeight>el.clientHeight+1) throw Error(el.outerHTML.slice(0,70));
        }
        return metrics;
      });
      console.log(width,theme,sizes,initial.slice(1,4));
      const expected = [[28,36,600],[20,28,600],[17,24,600],[16,24,400],[14,20,500],[13,18,400],[13,20,400]];
      assert.deepEqual(Object.values(sizes).map(row=>row.slice(0,3)),expected);
      for (const [key,row] of Object.entries(sizes)) assert.equal(row[3],key==='nav div'?20:296);
      assert.ok(sizes['nav div'][4]>1 && sizes['details > code'][4]>1);
      if (reference.has(width)) assert.deepEqual([initial,sizes],reference.get(width));
      reference.set(width,[initial,sizes]);
      // Reuse the same disclosure at the inspector's inner width (400 - 1 - 2 × 20).
      const compact = await page.addStyleTag({content:'.signature { width:359px }'});
      const lines = await full.evaluate(el => {
        if (el.scrollWidth > el.clientWidth) throw Error('Inspector overflow');
        const rows = new Set();
        for (const text of el.childNodes) {
          if (text.nodeType !== Node.TEXT_NODE) continue;
          const range = document.createRange();
          range.selectNodeContents(text);
          const parts = range.getClientRects();
          if (parts.length !== 1) throw Error(text.textContent);
          rows.add(parts[0].y);
        }
        return rows.size;
      });
      console.log('Inspector width 359, lines',lines);
      await compact.evaluate(el => el.remove());
      await page.keyboard.press('Space');
      await full.waitFor({state:'hidden'});
      await summary.dblclick();
      assert.equal(await full.isVisible(),false);
      await page.close();
    }
  }
} finally { await browser.close(); }
