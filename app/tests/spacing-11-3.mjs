//
//  spacing-11-3.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//

// Runs inside the mock page. Read actual box edges before painting the overlay.
export function markSpacing(state) {
  const box = selector => document.querySelector(selector).getBoundingClientRect();
  const root = getComputedStyle(document.documentElement);
  const scale = new Map();
  for (const n of [1,2,3,4,5,6,8,10,12]) {
    const value = root.getPropertyValue('--space-' + n).trim();
    if (value !== n * 4 + 'px') throw Error('space-' + n + ' = ' + value);
    scale.set(n, n * 4);
  }
  const canvas = document.createElement('canvas');
  canvas.id = 'measurements';
  canvas.width = innerWidth;
  canvas.height = innerHeight;
  canvas.style.cssText = 'position:fixed;inset:0;pointer-events:none;z-index:10';
  const ctx = canvas.getContext('2d');
  ctx.font = '600 12px system-ui';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  const dark = matchMedia('(prefers-color-scheme: dark)').matches;
  const ink = dark ? '#ffbada' : '#a00050';
  let count = 0;
  function dimension(token, x, y, dx, dy, labelX, labelY) {
    const px = dx || dy;
    if (px !== scale.get(token)) throw Error('space-' + token + ' measured ' + px);
    count++;
    ctx.strokeStyle = ctx.fillStyle = ink;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(x,y);
    ctx.lineTo(x + dx,y + dy);
    for (const end of [0,1]) {
      const a = x + end * dx, b = y + end * dy;
      ctx.moveTo(a - (dy ? 4 : 0), b - (dx ? 4 : 0));
      ctx.lineTo(a + (dy ? 4 : 0), b + (dx ? 4 : 0));
    }
    ctx.stroke();
    ctx.beginPath();
    ctx.roundRect(labelX - 13,labelY - 9,26,18,4);
    ctx.fill();
    ctx.fillStyle = dark ? '#24101a' : 'white';
    ctx.fillText(String(px),labelX,labelY);
  }
  function across(token, left, right, y, offset=16, shift=0) {
    dimension(token,left,y,right-left,0,(left+right)/2+shift,y+offset);
  }
  function down(token, top, bottom, x, offset=24) {
    dimension(token,x,top,0,bottom-top,x+offset,(top+bottom)/2);
  }
  const doc = box('article');
  if (state === 'start') {
    const search = box('.search'), caption = box('.catalog small');
    across(5,box('aside').left,search.left,search.top+16,28,8);
    down(6,search.bottom,caption.top,search.right-48);
    down(2,caption.bottom,box('nav').top,search.right-100);
    const title = box('h1'), p = box('.intro p');
    across(8,box('aside').right,doc.left,title.top+16);
    const block = innerHeight <= 640 ? 5 : 8;
    down(block,doc.top,title.top,doc.right-184);
    down(2,title.bottom,p.top,doc.right-100);
    down(block,p.bottom,box('.first').top,doc.right-56);
    down(6,box('.first').bottom,box('.question').top,doc.left+344);
    down(3,box('.question').bottom,box('#toggle').top,doc.left+300);
    across(5,box('main header small').right,box('main header svg').left,36);
  } else if (state === 'read') {
    const a = box('.branch'), b = box('.branch:last-child'), end = box('.last');
    const dot = parseFloat(getComputedStyle(document.querySelector('.step'),'::before').width);
    across(4,doc.left+dot,box('#toggle').left,box('.first').bottom+10,0,28);
    down(2,box('#toggle').bottom,a.top,a.right-152);
    down(2,a.bottom,b.top,a.right-152);
    down(4,b.bottom,end.top,a.right-152);
    down(1,end.bottom,box('.ending small').top,doc.left+328);
    across(3,a.left,box('.branch b').left,a.top+8,-16);
    const label = document.createRange();
    label.selectNodeContents(document.querySelector('.branch').lastChild);
    across(2,box('.branch svg').right,label.getBoundingClientRect().left,a.bottom+2,0,24);
  } else {
    const details = box('.details'), file = box('.file'), pre = box('pre');
    const x = file.right-60;
    across(5,details.left,file.left,details.top+12,0,30);
    down(5,details.top,box('.summary').top,x);
    down(2,box('#action').bottom,box('#condition').top,x);
    down(6,box('#condition').bottom,file.top,x);
    down(3,file.bottom,pre.top,x-116);
    down(3,pre.top,box('code').top,x-64);
    across(4,pre.left,box('code span').left+parseFloat(getComputedStyle(
      document.querySelector('code span')).paddingLeft),pre.bottom-8);
    down(6,pre.bottom,box('.next').top,x);
    down(2,box('h3').bottom,box('.next p').top,x);
  }
  (document.querySelector('dialog[open]') ?? document.body).append(canvas);
  return count;
}
