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
  | { kind: "snapshot"; local: boolean; snapshot: number; root: string };

// A slow write for a previous snapshot must not replace a later selection.
let pending = Promise.resolve();

export const startup = {
  restore(): Promise<LastWorkspace> {
    return "__TAURI_INTERNALS__" in window
      ? invoke<LastWorkspace>("restore_workspace")
      : Promise.resolve({ kind: "example" });
  },
  remember(choice: { folder: string } | { snapshot: number; local: boolean } | null) {
    if (!("__TAURI_INTERNALS__" in window)) return Promise.resolve();
    const write = pending.then(() => invoke<void>("remember_workspace", choice ?? {}));
    pending = write.catch(() => {});
    return write;
  },
};
