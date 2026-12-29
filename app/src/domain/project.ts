//
//  project.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
export type Catalog = {
  snapshot: number;
  snapshots: [number, string][];
  events: string[];
  modules: Record<string, string | null>;
};
export type Item = { id: string; event: string; title: string; summary: string; modules: string[] };

export type SymbolInfo = {
  id: string; name: string; kind:
    | "module" | "folder" | "file" | "type" | "method" | "protocol" | "extension" | "event"
    | "closure" | "external_operation" | "loop_header" | "loop_body";
  module: string; parent?: string; file?: string;
  api?: { summary: string; sdk: string; path: string; line: number };
};
export type Link = {
  id: number; source: string;
  target: { kind: "resolved"; node: string } | { kind: "unresolved"; reference: string; reason: string };
  kind:
    | "call" | "register_callback" | "invoke_callback" | "async_start" | "event_delivery"
    | "publish_event" | "loop_enter" | "loop_iteration" | "loop_back";
  certainty: "established" | "possible" | "unresolved"; external: boolean; preferred?: string | null;
};

export type Step = { id: string; title: string; nodes: string[]; operations: number[] };
export type Transition = { edge: number; from: string; to: string | null; condition: string };
type Choice = { at: string; alternatives: number[]; continuation: number | null };
export type Explanation = {
  draft: { start: string; steps: Step[]; transitions: Transition[]; choices: Choice[]; boundary: string };
  status: Record<number, { target: Link["certainty"]; path: Link["certainty"] }>;
};

type Location = { file: string; start_byte: number; end_byte: number; revision: string };
export type Proof = {
  location: Location; evidence: { kind: string; detail: string; location: Location }[];
  source: { error: string } | { text: string; line: number };
};

export type ProjectChoice = { local: boolean; snapshot: number | null };
export interface ProjectReader extends Catalog {
  search(query: string): Promise<Item[]>;
  savedActions(entry: string): Promise<Explanation | null>;
  scenarioSteps(entry: string): Promise<Link[]>;
  inspectEdge(edge: number): Promise<Proof>;
  close(): Promise<void>;
}

export interface ProjectService {
  openProject(choice: ProjectChoice): Promise<ProjectReader>;
}
