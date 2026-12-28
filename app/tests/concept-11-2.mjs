//
//  concept-11-2.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { markSpacing } from './spacing-11-3.mjs';
import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { mkdirSync } from 'node:fs';

const root = new URL('../../', import.meta.url);
const out = new URL('DerivedData/concept-11.2/', root);
const annotated = new URL('DerivedData/spacing-11.3/', root);
const spacing = process.argv.includes('--spacing');
if (spacing) mkdirSync(annotated, { recursive:true });
mkdirSync(out, { recursive: true });
const chrome = await chromium.launch({ channel: 'chrome', headless: false });
const baseline = new Map();
try {
  for (const [width, height] of [[980,580], [1440,900]]) {
    for (const theme of ['light','dark']) {
      const page = await chrome.newPage({ viewport: {width,height}, colorScheme:theme,
        reducedMotion:theme === 'dark' ? 'reduce' : 'no-preference' });
      await page.goto(new URL('docs/concept/index.html', root).href);
      await page.evaluate(() => document.fonts.ready);
      async function capture(state) {
        await page.mouse.move(1,1);
        const metrics = await page.evaluate(() => {
          const box = e => {
            const {x,y,width,height} = e.getBoundingClientRect();
            return [x,y,width,height];
          };
          const all = [...document.querySelectorAll('body *')].filter(e => e.getClientRects().length);
          return {
            boxes: all.map(box),
            overflow: [document.documentElement,...all].filter(e => e.clientWidth &&
              (e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1)).map(e => e.outerHTML.slice(0,60)),
            document: [...document.querySelectorAll('article,article *,footer,header .column')].map(box),
            scroll: document.querySelector('.scroll').scrollTop,
            panel: box(document.querySelector('dialog')),
            anchors: [...document.querySelectorAll('h1,article p,.first,.question')].map(box),
            columns: [...document.querySelectorAll('.column')].map(box)
          };
        });
        const key = width + '-' + state;
        console.log(key,theme,metrics.columns,metrics.panel,metrics.overflow);
        assert.deepEqual(metrics.overflow, []);
        assert.equal(metrics.scroll,0);
        for (const [x,,w] of metrics.columns) assert.deepEqual([x,w],[296,Math.min(720,width-328)]);
        if (state === 'code') assert.deepEqual(metrics.panel,[width-400,0,400,height]);
        if (baseline.has(key)) assert.deepEqual(metrics,baseline.get(key));
        else baseline.set(key,metrics);
        await page.screenshot({path:fileURLToPath(new URL(key+'-'+theme+'.png',out))});
        if (spacing) {
          const count = await page.evaluate(markSpacing,state);
          console.log(key,theme,'intervals',count);
          await page.screenshot({path:fileURLToPath(new URL(key+'-'+theme+'.png',annotated))});
          await page.locator('#measurements').evaluate(el => el.remove());
        }
        return metrics;
      }
      const start = await capture('start');
      const toggle = page.locator('#toggle');
      await toggle.click();
      const reading = await capture('read');
      // Title, summary and both headings above the disclosure stay anchored.
      assert.deepEqual(reading.anchors,start.anchors);
      const branches = page.locator('.branch');
      for (const i of [0,1,0]) {
        await branches.nth(i).click();
        assert.equal(await page.locator('.highlight').getAttribute('data-line'),i ? '3':'5');
        if (i===0) assert.deepEqual((await capture('code')).document,reading.document);
        await page.keyboard.press('Escape');
        assert.equal(await page.evaluate(() => document.activeElement.dataset.index),String(i));
      }
      await toggle.dblclick();
      assert.equal(await toggle.getAttribute('aria-expanded'),'true');
      await page.close();
    }
  }
} finally { await chrome.close(); }
