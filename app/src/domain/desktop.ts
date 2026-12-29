//
//  desktop.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import type { Explanation, Link, ProjectReader, SymbolInfo } from "./project";

export type Counts = { inputTokens: number | null; outputTokens: number | null };
export type Sample = {
  turn: string;
  model: string;
  thread?: string;
  status?: string;
  usage?: { total?: Counts | null } | null;
};
export type Project = { snapshot: number; root: string };
export type Update = { delta?: string; item?: string; tool?: string; summary?: Sample };
export type Reply = {
  assessment: Record<"affected" | "dependencies" | "complexity" | "risks" | "uncertainty" | "plan" | "patch", string>;
  sources: {
    reference: number;
    location: { file: string };
    line: number;
    code: string;
    certainty: "declaration" | "established" | "possible" | "unresolved";
  }[];
};
export type Window = { usedPercent: number; resetsAt: number | null; windowDurationMins: number | null };
export type Limit = { limitId: string | null; primary: Window | null; secondary: Window | null; rateLimitReachedType: string | null };

export type CodexStatus = { version: string | null; state: "chatGpt" | "apiKey" | "signedOut" | "missing" | "incompatible" | "unavailable" };

export type Summary = { snapshot: number; files: number; events: number; transitions: number; warnings: string[] };
export type Descriptions = { created: number; skipped: number; failures: [string, string][] };

export interface DesktopProject extends ProjectReader {
  projectTree(): Promise<SymbolInfo[]>;
  nodeCalls(node: string): Promise<{ incoming: Link[]; outgoing: Link[] }>;
  generateActions(entry: string, codex: boolean): Promise<Explanation>;
  openNodeChat(codex: boolean): Promise<void>;
  closeNodeChat(): Promise<void>;
  askCodex(question: string, receive: (update: Update) => void): Promise<Reply>;
}
