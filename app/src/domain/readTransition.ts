//
//  readTransition.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import type { ProjectChoice, ProjectService } from "./project";

export async function readTransition(service: ProjectService, choice: ProjectChoice, entry: string, edge: number) {
  const reader = await service.openProject(choice);
  try {
    const project = reader.snapshots.find(([id]) => id === reader.snapshot);
    if (!project) throw new Error("Снимок не найден.");
    const scenario = (await reader.search("")).find(item => item.id === entry);
    if (!scenario) throw new Error("Сценарий не найден.");
    const actions = await reader.savedActions(entry);
    if (!actions) throw new Error("Нет сохранённых шагов.");
    const transition = actions.draft.transitions.find(item => item.edge === edge);
    const step = actions.draft.steps.find(item => item.id === transition?.from);
    const link = (await reader.scenarioSteps(entry)).find(item => item.id === edge);
    if (!transition || !step || !link || !step.nodes.includes(link.source)) {
      throw new Error("Переход не найден в выбранном шаге.");
    }
    const proof = await reader.inspectEdge(link.id);
    return { project: project[1], snapshot: reader.snapshot, entry: scenario.id, step, transition,
      status: actions.status[link.id], link, proof };
  } finally {
    await reader.close();
  }
}
