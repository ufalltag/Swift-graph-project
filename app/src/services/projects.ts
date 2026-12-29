//
//  projects.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { invoke, Resource } from "@tauri-apps/api/core";
import type { DesktopProject, Update } from "../domain/desktop";
import type { Catalog, Explanation, Item, Link, ProjectChoice, ProjectService, Proof, SymbolInfo } from "../domain/project";
import { askCodex } from "./desktop.ts";

async function openProject({ local, snapshot }: ProjectChoice): Promise<DesktopProject> {
  const { rid, ...catalog } = await invoke<Catalog & { rid: number }>("open_navigator", { local, snapshot });
  const resource = new Resource(rid);
  let closing: Promise<void> | undefined;
  function call<T>(command: string, args: Record<string, unknown> = {}) {
    if (closing) return Promise.reject<T>(new Error("Снимок закрыт."));
    return invoke<T>(command, { rid, ...args });
  }
  return {
    ...catalog,
    search: (query: string) => call<Item[]>("search_scenarios", { query }),
    savedActions: (entry: string) => call<Explanation | null>("saved_actions", { entry }),
    scenarioSteps: async (entry: string) => (await call<{ edges: Link[] }>("scenario_steps", { entry })).edges,
    inspectEdge: (edge: number) => call<Proof>("inspect_edge", { edge }),
    close: () => closing ??= resource.close(),

    projectTree: () => call<SymbolInfo[]>("project_tree"),
    nodeCalls: (node: string) => call<{ incoming: Link[]; outgoing: Link[] }>("node_calls", { node }),
    generateActions: (entry: string, codex: boolean) => call<Explanation>("generate_actions", { entry, codex }),
    openNodeChat: (codex: boolean) => call<void>("open_node_chat", { codex }),
    closeNodeChat: () => call<void>("close_node_chat"),
    askCodex: async (question: string, receive: (update: Update) => void) => {
      if (closing) throw new Error("Снимок закрыт.");
      return askCodex(question, receive, rid);
    },
  };
}

export const nativeProjects = { openProject } satisfies ProjectService;
