//
//  desktop.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { Channel, invoke } from "@tauri-apps/api/core";
import type { CodexStatus, Descriptions, Limit, Project, Reply, Sample, Summary, Update } from "../domain/desktop";

function channel<T>(receive: (message: T) => void) {
  const stream = new Channel<T>();
  stream.onmessage = receive;
  return stream;
}

export function askCodex(question: string, receive: (update: Update) => void, rid?: number) {
  return invoke<Reply>("ask_codex", { question, stream: channel(receive), rid });
}

export const desktop = {
  status: (restore: boolean) => invoke<CodexStatus>("codex_status", { restore }),
  connectCodex: () => invoke<boolean>("connect_codex"),
  cancelLogin: () => invoke<void>("cancel_codex_login"),
  limits: () => invoke<Limit[]>("codex_limits"),
  connectAgent: (key: string | null) => invoke<boolean>("connect_agent", { key }),
  chooseProject: (codex: boolean) => invoke<string | null>("choose_project", { codex }),
  closeSnapshot: () => invoke<void>("close_snapshot"),
  openSnapshots: (codex: boolean) => invoke<[number, string][] | null>("open_snapshots", { codex }),
  previewSnapshot: (current: number, snapshot: number) => invoke<void>("preview_snapshot", { current, snapshot }),
  selectSnapshot: (snapshot: number, local = false) =>
    invoke<string | null>("select_snapshot", { snapshot, local }),
  describeScenarios: (snapshot: number) => invoke<Descriptions>("describe_scenarios", { snapshot }),
  describeCodex: (receive: (sample: Sample) => void) =>
    invoke<Descriptions>("describe_codex", { stream: channel(receive) }),
  analyze(folder: string, codex: boolean, receive: (stage: string) => void) {
    let active = true;
    const progress = channel<string>(stage => { if (active) receive(stage); });
    return invoke<Summary>("analyze_project", { folder, codex, progress })
      .finally(() => { active = false; });
  },
  openChat: () => invoke<Project | null>("open_chat"),
  interrupt: () => invoke<void>("interrupt_codex"),
  askCodex: (question: string, receive: (update: Update) => void) => askCodex(question, receive),
  askChange: (question: string, history: string) => invoke<Reply>("ask_change", { question, history }),
};
