//
//  contrast-11-4.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const root = new URL('../../', import.meta.url);
const out = new URL('DerivedData/contrast-11.4/', root);
mkdirSync(out, { recursive:true });

function luminance(hex) {
  const [r,g,b] = hex.slice(1).match(/../g).map(pair => {
    const s = parseInt(pair,16) / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126*r + 0.7152*g + 0.0722*b;
}
function contrast(a,b) {
  const x = luminance(a), y = luminance(b);
  return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05);
}
assert.equal(contrast('#ffffff','#000000'),21);

// Resolve light-dark() and composite the sidebar over the document in sRGB.
function palette() {
  const probe = document.createElement('span');
  document.body.append(probe);
  const ctx = document.createElement('canvas').getContext('2d');
  function hex(color) {
    ctx.fillStyle = getComputedStyle(document.body).backgroundColor;
    ctx.fillRect(0,0,1,1);
    ctx.fillStyle = color;
    ctx.fillRect(0,0,1,1);
    const rgb = ctx.getImageData(0,0,1,1).data.slice(0,3);
    return '#' + Array.from(rgb, v => v.toString(16).padStart(2,'0')).join('');
  }
  const colors = {};
  for (const role of 'paper side active ink muted blue warning error node edge focus control'.split(' ')) {
    if (!getComputedStyle(probe).getPropertyValue('--'+role)) throw Error(role);
    probe.style.color = 'var(--'+role+')';
    colors[role] = hex(getComputedStyle(probe).color);
  }
  colors.material = hex(getComputedStyle(document.querySelector('aside')).backgroundColor);
  probe.remove();
  return colors;
}

const browser = await chromium.launch({channel:'chrome',headless:false});
const rows = [];
let reference;
try {
  for (const theme of ['light','dark']) {
    const page = await browser.newPage({viewport:{width:980,height:580},colorScheme:theme,
      reducedMotion:theme === 'dark' ? 'reduce' : 'no-preference'});
    const go = async name => {
      await page.goto(new URL('docs/concept/'+name+'.html',root).href);
      await page.evaluate(() => document.fonts.ready);
    };
    const shot = name => page.screenshot({path:fileURLToPath(new URL(theme+'-'+name+'.png',out))});
    // Check the rendered elements too, so a detached token cannot mask a CSS regression.
    const verify = async entries => {
      const wrong = await page.evaluate(entries => {
        const sample = document.createElement('span');
        document.body.append(sample);
        const failures = entries.filter(([selector,property,role,pseudo]) => {
          sample.style.color = 'var(--'+role+')';
          return getComputedStyle(document.querySelector(selector),pseudo)[property] !== getComputedStyle(sample).color;
        });
        sample.remove();
        return failures;
      },entries);
      assert.deepEqual(wrong,[]);
    };
    await go('index');
    const colors = await page.evaluate(palette);
    const minima = {3:Infinity,4.5:Infinity};
    const check = (fg,bg,min) => {
      const ratio = contrast(colors[fg],colors[bg]);
      assert.ok(ratio >= min, [theme,fg,bg,ratio].join(' '));
      minima[min] = Math.min(minima[min],ratio);
      rows.push({theme,fg,foreground:colors[fg],bg,background:colors[bg],minimum:min,ratio:Number(ratio.toFixed(4))});
    };
    for (const bg of ['paper','side','material','active']) {
      for (const fg of ['ink','muted','blue','warning','error']) check(fg,bg,4.5);
      for (const fg of ['node','edge','focus','control']) check(fg,bg,3);
    }
    check('paper','blue',4.5);
    console.log(theme,colors,minima);
    await verify([
      ['#toggle','color','paper'], ['#toggle','backgroundColor','blue'],
      ['[aria-current]','color','blue'], ['[aria-current]','backgroundColor','active'],
      ['.field','borderTopColor','control'], ['.field','color','muted'],
      ['.first','backgroundColor','node','::before'], ['.first','backgroundColor','edge','::after']
    ]);
    await page.keyboard.press('Tab');
    assert.equal(await page.locator('#toggle:focus-visible').count(),1);
    await page.keyboard.press('Enter');
    await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await page.locator('dialog[open]').waitFor();
    await verify([['.highlight','color','blue'],['.highlight','backgroundColor','active'],
      ['.highlight','color','muted','::before'],['pre','backgroundColor','side']]);
    await page.keyboard.press('Escape');
    await page.keyboard.press('Tab');
    assert.equal(await page.locator('.branch[aria-pressed=true]').count(),1);
    assert.equal(await page.locator('.branch[aria-pressed=false]:focus-visible').count(),1);
    await shot('steps');
    await go('contrast');
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    async function bounds() {
      return page.locator('button, h3, .graph, .graph text').evaluateAll(elements => elements.map(e => {
        const {x,y,width,height} = e.getBoundingClientRect();
        return [x,y,width,height];
      }));
    }
    const before = await bounds();
    if (reference) assert.deepEqual(before,reference);
    reference = before;
    const flags = await page.evaluate(() => {
      const css = (selector,pseudo) => getComputedStyle(document.querySelector(selector),pseudo);
      return [
        css('[aria-pressed=true]','::after').content.includes('✓'),
        css('[aria-pressed=true]').boxShadow.includes('inset'),
        css('button:focus-visible').outlineWidth === '2px',
        css('button:focus-visible').outlineStyle === 'solid',
        ...['.warning svg','.error svg'].map(selector => {
          const icon = document.querySelector(selector);
          const box = icon.getBBox(), view = icon.viewBox.baseVal;
          return box.x >= 0 && box.y >= 0 && box.x+box.width <= view.width && box.y+box.height <= view.height;
        }),
        new Set([...document.querySelectorAll('g[marker-end] path')].map(e=>getComputedStyle(e).strokeDasharray)).size === 3,
        document.documentElement.scrollHeight <= innerHeight,
        document.documentElement.scrollWidth <= innerWidth,
      ];
    });
    assert.ok(flags.every(Boolean),String(flags));
    await verify([
      ['.warning','color','warning'], ['.error','color','error'],
      ['button:focus-visible','outlineColor','focus'], ['.graph .note','fill','muted'],
      ['.graph .dot','fill','node'], ['.graph .arrow','fill','edge'],
      ['.graph g path','stroke','edge'], ['.selected','stroke','blue']
    ]);
    await shot('sheet');
    await page.addStyleTag({content:'html { filter:grayscale(1) }'});
    await shot('gray');
    await page.keyboard.press('Space');
    assert.equal(await page.locator('button[aria-pressed=true]:focus-visible').count(),1);
    assert.deepEqual(await bounds(),before);
    await page.close();
  }
  writeFileSync(new URL('pairs.json',out),'[\n'+rows.map(row=>'  '+JSON.stringify(row)).join(',\n')+'\n]\n');
  console.log(rows.length,'pairs passed');
} finally { await browser.close(); }
