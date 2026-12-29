//
//  projects.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import type { ProjectService, Proof } from "../domain/project";

// One verified transition from the ControlFlow fixture in 10.5, embedded offline.
const text = "protocols.dynamic(useRemote: choice.isOn, trace: trace)";
const location = {
  file: "Sources/ExamplesViewController.swift", start_byte: 5318, end_byte: 5373,
  revision: "db5ba9c4a56f928867cd5e413e4495eca5f47836d9c89092f5c3352a0705505e",
};
const proof: Proof = {
  location, source: { line: 122, text },
  evidence: [{ kind: "syntax", detail: text, location }],
};

export const demoProjects: ProjectService = {
  async openProject({ local, snapshot }) {
    if (!local || (snapshot !== null && snapshot !== 1)) throw new Error("Нет такого учебного снимка.");
    let closed = false;
    function check(entry = "n53") {
      if (closed) throw new Error("Снимок закрыт.");
      if (entry !== "n53") throw new Error("Сценарий не найден.");
    }
    const title = "Выбор строки таблицы";
    return {
      snapshot: 1, snapshots: [[1, "ControlFlow"]], modules: { ControlFlow: null }, events: ["UITableViewDelegate.didSelectRowAt"],
      async search(query) {
        check();
        return title.toLowerCase().includes(query.trim().toLowerCase())
          ? [{ id: "n53", title, event: "UITableViewDelegate.didSelectRowAt", modules: ["ControlFlow"], summary: "Выбрана первая строка." }] : [];
      },
      async savedActions(entry) {
        check(entry);
        return {
          draft: {
            start: entry, steps: [
              { id: entry, title: "Пользователь выбирает строку 1 или 4", nodes: [entry,"n30","n66"], operations: [] },
              { id: "n84", title: "Приложение выбирает локальное или удалённое действие", nodes: ["n84"], operations: [] },
            ],
            transitions: [{ from: entry, to: "n84", edge: 186, condition: "выбрана строка 1" }],
            choices: [], boundary: "В примере показан переход для первой строки.",
          },
          status: { 186: { target: "established", path: "possible" } },
        };
      },
      async scenarioSteps(entry) {
        check(entry);
        return [{ id: 186, source: "n30", target: { kind: "resolved", node: "n84" },
          kind: "call", certainty: "established", external: false }];
      },
      async inspectEdge(edge) {
        check();
        if (edge !== 186) throw new Error("Ребро не входит в снимок.");
        return structuredClone(proof);
      },
      async close() { closed = true; },
    };
  },
};
