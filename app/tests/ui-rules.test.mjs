//
//  ui-rules.test.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import assert from "node:assert/strict";
import test from "node:test";
import { check } from "../scripts/check-ui.mjs";

const css = "features/chat/Card.module.css";
function rejects(file, source, rule) {
  const errors = check(file, source);
  assert.equal(errors.length, 1, source);
  assert.ok(errors[0].includes(":1 [" + rule + "]"), errors[0]);
}

test("layer boundaries include types, re-exports, dynamic imports and old styles", () => {
  rejects("design-system/Button.tsx", 'import type { Step } from "../domain/project"', "import");
  rejects("features/chat/Chat.tsx", 'export * from "../graph/StepCanvas"', "import");
  rejects("demo/data.ts", 'import("@tauri-apps/api/core")', "import");
  rejects("app/main.tsx", 'import "../legacy/workspace.css?inline"', "import");
  rejects(css, '@import url("../../legacy/style.css");', "import");
  assert.deepEqual(check("features/chat/Chat.tsx", 'import type { Step } from "../../domain/project"'), []);
});

test("literal colors in CSS and JSX", () => {
  for (const value of ["#abc", "rgb(0 1 2)", "red", "var(--ink, #123456)"])
    rejects(css, ".card { border: solid " + value + " }", "color");
  rejects("app/Card.tsx", '<i style={{ backgroundColor: "blue" }}/> ', "color");
});

test("spacing requires scale or role tokens", () => {
  for (const value of ["7px", "0 1rem", "calc(var(--space-2) + 2px)", "var(--space-7)"])
    rejects(css, ".card { padding-inline: " + value + " }", "spacing");
  rejects(css, ".card { --content-gap: 13px; gap: var(--content-gap) }", "spacing");
  rejects("app/Card.tsx", "<i style={{ rowGap: 8 }}/> ", "spacing");
  assert.deepEqual(check(css, ".card { gap: var(--group-gap); margin: 0 auto; color: var(--ink) }"), []);
});
