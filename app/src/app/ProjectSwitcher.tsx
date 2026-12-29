//
//  ProjectSwitcher.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { startup, type LastWorkspace, type ProjectHistory, type RecentProject } from "../services/startup";
import "../design-system/tokens/index.css";
import styles from "./ProjectSwitcher.module.css";

type Props = {
  label?: string;
  disabled?: boolean;
  release?: () => Promise<void>;
};

function describe(project: RecentProject) {
  const root = project.kind === "folder" ? project.path : project.root;
  const name = root.split("/").filter(Boolean).at(-1) || root;
  const source = project.kind === "snapshot" && !project.local ? project.path : undefined;
  return { name, root, source };
}

function Projects({ close, release }: Pick<Props, "release"> & {close: () => void}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const title = useId();
  const [history, setHistory] = useState<ProjectHistory>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useLayoutEffect(() => {
    const panel = dialog.current!;
    panel.showModal();
    let active = true;
    startup.recent().then(result => { if (active) setHistory(result); },
      reason => { if (active) setError(String(reason)); });
    return () => { active = false; panel.close(); };
  }, []);

  async function choose(project: LastWorkspace) {
    setBusy(true);
    setError("");
    try {
      await startup.switchTo(project);
      await release?.();
      window.location.reload();
    } catch (reason) {
      setError(String(reason));
      setBusy(false);
    }
  }

  return <dialog ref={dialog} className={styles.dialog} aria-labelledby={title}
    onCancel={event => { event.preventDefault(); if (!busy) close(); }}>
    <div className={styles.heading}>
      <h2 id={title}>Проекты</h2>
      <button disabled={busy} aria-label="Закрыть список проектов" onClick={close}>×</button>
    </div>
    <button className={styles.item} disabled={busy} aria-current={history?.kind === "example" || undefined} onClick={() => void choose({kind:"example"})}>
      <strong>Библиотека</strong><span>Пример проекта</span>
    </button>
    <h3>Недавние проекты</h3>
    {!history && !error && <p role="status">Загружаем проекты…</p>}
    {history?.recent.length === 0 && <p>Здесь появятся проекты, которые вы откроете.</p>}
    {error && <p role="alert">{error}</p>}
    <div className={styles.list}>
      {history?.recent.map((project, index) => {
        const {name, root, source} = describe(project);
        return <button key={JSON.stringify([root, source])} className={styles.item} disabled={busy}
          aria-current={(index === 0 && history.kind !== "example") || undefined}
          onClick={() => void choose(project)}>
          <strong>{name}</strong><span>{root}</span>
          {source && <span>База снимков · {source}</span>}
        </button>;
      })}
    </div>
  </dialog>;
}

export function ProjectSwitcher({label = "Проекты", disabled, release}: Props) {
  const [open, setOpen] = useState(false);
  return <>
    <button className={styles.trigger} disabled={disabled} aria-haspopup="dialog"
      aria-expanded={open} onClick={() => setOpen(true)}>
      {label} <span aria-hidden="true">▾</span>
    </button>
    {open && createPortal(<Projects close={() => setOpen(false)} release={release}/>, document.body)}
  </>;
}
