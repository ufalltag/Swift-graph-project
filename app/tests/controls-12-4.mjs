//
//  controls-12-4.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from "node:assert/strict";

export async function checkControls(page) {
  const panel = page.locator("article");
  const field = panel.getByRole("searchbox");
  const toggle = panel.getByRole("switch");
  const menu = panel.getByRole("button",{name:"Порядок"});
  const radios = panel.getByRole("radio");
  const action = panel.getByRole("button",{name:"Открыть"});
  const hint = panel.getByRole("tooltip");
  const progress = panel.getByRole("progressbar");
  const key = name => page.keyboard.press(name);
  const focused = locator => locator.evaluate(el=>el.matches(":focus-visible"));
  const boxes = () => panel.locator("input,label,button,progress,small").evaluateAll(els=>els.map(el=>{
    const {x,y,width,height} = el.getBoundingClientRect();
    return [x,y,width,height];
  }));
  const baseline = await boxes();
  for (const control of [field,toggle,menu,radios.first(),action]) {
    await control.hover();
    assert.deepEqual(await boxes(),baseline);
  }
  assert.ok(await hint.isVisible());
  await page.mouse.move(1,1);
  assert.ok(await hint.isHidden());
  await panel.focus();
  await key("Tab");
  assert.ok(await focused(field));
  await page.keyboard.insertText("истор");
  assert.equal(await radios.count(),1);
  await action.hover();
  await hint.waitFor();
  await key("Escape");
  assert.ok(await hint.isHidden());
  assert.equal(await field.inputValue(),"истор");
  await page.mouse.move(1,1);
  await field.fill("нет такого сценария");
  assert.ok(await action.isDisabled());
  assert.equal(await radios.count(),0);
  await key("Escape");
  assert.equal(await field.inputValue(),"");
  assert.equal(await radios.count(),4);
  await key("Tab");
  assert.ok(await focused(toggle));
  await key("Space");
  assert.ok(await toggle.isChecked());
  assert.equal(await radios.count(),2);
  await key("Space");
  assert.deepEqual(await boxes(),baseline);
  await key("Tab");
  assert.ok(await focused(menu));
  await key("ArrowDown");
  await key("Tab");
  assert.ok(await focused(radios.first()));
  await key("Shift+Tab");
  assert.ok(await focused(menu));
  await key("ArrowUp");
  const items = panel.getByRole("menuitemradio");
  assert.ok(await focused(items.last()));
  await key("ArrowDown");
  assert.ok(await focused(items.first()));
  await key("Escape");
  assert.ok(await focused(menu));
  assert.ok(await panel.getByRole("menu").isHidden());
  await key("Enter");
  await key("End");
  await key("Enter");
  assert.equal(await radios.first().inputValue(),"save");
  assert.ok(await focused(menu));
  await menu.click();
  await field.click();
  assert.ok(await panel.getByRole("menu").isHidden());
  await menu.click();
  await items.first().click();
  await key("Tab");
  assert.ok(await focused(radios.first()));
  await key("ArrowDown");
  assert.ok(await radios.nth(1).isChecked());
  await key("Tab");
  assert.ok(await focused(action));
  assert.ok(await hint.isVisible());
  await key("Escape");
  assert.ok(await hint.isHidden());
  assert.deepEqual(await boxes(),baseline);
  await key("Space");
  assert.equal(await action.getAttribute("aria-busy"),"true");
  assert.ok(await focused(action));
  assert.deepEqual(await boxes(),baseline);
  await page.waitForFunction(()=>document.querySelector("progress").value>=30);
  await key("Enter");
  assert.ok(await progress.evaluate(el=>el.value>=30));
  await panel.getByText("Поиск выводит подходящие заголовки статей.").waitFor();
  assert.equal(await action.getAttribute("aria-busy"),"false");
  assert.equal(await progress.evaluate(el=>el.value),100);
  assert.deepEqual(await boxes(),baseline);
  await action.click();
  await toggle.click();
  assert.equal(await progress.evaluate(el=>el.value),0);
  console.log("controls: filter, menu, keyboard, tooltip, progress, stable boxes OK");
}
