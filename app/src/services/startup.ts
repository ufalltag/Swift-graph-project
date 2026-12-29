//
//  startup.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { invoke } from "@tauri-apps/api/core";

export type LastWorkspace =
  | { kind: "example" }
  | { kind: "folder"; path: string }
  | { kind: "snapshot"; local: boolean; snapshot: number; path: string; root: string };

export type RecentProject = Exclude<LastWorkspace, {kind:"example"}>;
export type ProjectHistory = LastWorkspace & {recent: RecentProject[]};

// A slow write for a previous snapshot must not replace a later selection.
let pending = Promise.resolve();

function enqueue(command: string, args: Record<string, unknown>) {
  if (!("__TAURI_INTERNALS__" in window)) return Promise.resolve();
  const write = pending.then(() => invoke<void>(command, args));
  pending = write.catch(() => {});
  return write;
}

export const startup = {
  async recent(): Promise<ProjectHistory> {
    await pending;
    if (!("__TAURI_INTERNALS__" in window)) return {kind:"example", recent:[]};
    return invoke<ProjectHistory>("recent_workspaces");
  },
  switchTo(choice: LastWorkspace) {
    return enqueue("switch_workspace", {choice});
  },
  restore(): Promise<LastWorkspace> {
    return "__TAURI_INTERNALS__" in window
      ? invoke<LastWorkspace>("restore_workspace")
      : Promise.resolve({ kind: "example" });
  },
  remember(choice: { folder: string } | { snapshot: number; local: boolean } | null) {
    return enqueue("remember_workspace", choice ?? {});
  },
};
