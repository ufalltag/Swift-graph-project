//
//  library.test.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { libraryFile, libraryScenarios } from "../src/demo/library.ts";

const lines = readFileSync(new URL("../../fixtures/Library/" + libraryFile, import.meta.url), "utf8").split("\n");
const paths = {
  favorites: [[15, 16, 19, 21], [15, 16, 17, 21]],
  search: [[28, 29, 30]],
  open: [[33, 34, 35]],
};

for (const [id, expected] of Object.entries(paths)) {
  test(id + " matches Swift source and all paths", () => {
    const { steps } = libraryScenarios.find(s => s.id === id);
    const byId = new Map(steps.map(step => [step.id, step]));
    assert.equal(byId.size, steps.length);
    assert.equal(steps.length, new Set(expected.flat()).size);
    if (id === "favorites") {
      assert.deepEqual(byId.get("check").next, [{ to: "add", condition: "Нет" }, { to: "remove", condition: "Да" }]);
      assert.equal(lines[24].trim(), "iconFilled = favorites.contains(title)");
    }
    function walk(step, prefix) {
      assert.ok(!prefix.includes(step.line));
      assert.equal(lines[step.line - 1].trim(), step.text);
      const path = [...prefix, step.line];
      return step.next.length ? step.next.flatMap(edge => walk(byId.get(edge.to), path)) : [path];
    }
    assert.deepEqual(walk(steps[0], []), expected);
  });
}
