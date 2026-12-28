//
//  contrast-ratio.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
function luminance(hex) {
  const [r,g,b] = hex.slice(1).match(/../g).map(pair => {
    const s = parseInt(pair,16) / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126*r + 0.7152*g + 0.0722*b;
}
export function contrast(a,b) {
  const x = luminance(a), y = luminance(b);
  return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05);
}
