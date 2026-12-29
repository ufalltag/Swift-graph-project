//
//  AnalysisHistory.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { useId, useRef } from "react";
import type { Catalog } from "../domain/project";
import styles from "./ProjectDialogs.module.css";

type Props = {
  catalog: Catalog;
  local: boolean;
  busy: boolean;
  choose: (snapshot: number) => void;
};

function name(path: string) {
  return path.split("/").filter(Boolean).at(-1) || path;
}

export function AnalysisHistory({ catalog, local, busy, choose }: Props) {
  const panel = useRef<HTMLDialogElement>(null);
  const title = useId();
  const position = catalog.snapshots.findIndex(([id]) => id === catalog.snapshot);
  const current = catalog.snapshots[position]?.[1];
  return <>
    <button className={styles.trigger + " " + styles.history} aria-haspopup="dialog"
      aria-label="История анализа" title={current} disabled={busy}
      onClick={() => {
        panel.current?.showModal();
        panel.current?.querySelector<HTMLButtonElement>("[aria-current]")?.focus();
      }}>
      {current && <span>{name(current)} · {catalog.snapshots.length - position}</span>} История анализа ▾
    </button>
    <dialog ref={panel} className={styles.dialog} aria-labelledby={title}>
      <div className={styles.heading}>
        <h2 id={title}>История анализа</h2>
        <button onClick={() => panel.current?.close()}>Закрыть</button>
      </div>
      <p>{local ? "На этом Mac" : "Открытая база"} · Сначала новые результаты</p>
      <div className={styles.list}>
        {catalog.snapshots.map(([id, path], index) => {
          const selected = id === catalog.snapshot;
          return <button key={id} className={styles.item} aria-current={selected || undefined}
            onClick={() => {
              panel.current?.close();
              if (!selected) choose(id);
            }}>
            <div className={styles.row}>
              <strong>{name(path)}</strong>
              <span>{selected && "Открыт · "}Анализ {catalog.snapshots.length - index}</span>
            </div>
            <span>{path}</span>
          </button>;
        })}
      </div>
    </dialog>
  </>;
}
