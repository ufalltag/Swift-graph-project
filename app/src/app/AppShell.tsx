//
//  AppShell.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { useId, useLayoutEffect, useRef, useState, type ReactNode, type Ref } from "react";
import { Button } from "../design-system/controls";
import { ScrollArea } from "../design-system/layout";
import styles from "./AppShell.module.css";

type InspectorProps = {
  title: string;
  children: ReactNode;
  opener: HTMLElement;
  onClose: () => void;
};

function Inspector({ title, children, opener, onClose }: InspectorProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  useLayoutEffect(() => {
    const panel = dialog.current!;
    panel.showModal();
    return () => {
      panel.close();
      opener.focus({ preventScroll: true });
    };
  }, [opener]);

  return <dialog ref={dialog} aria-labelledby={titleId} className={styles.inspector}
    onCancel={event => { event.preventDefault(); onClose(); }}>
    <header>
      <h2 id={titleId}>{title}</h2>
      <Button aria-label="Закрыть инспектор" onClick={onClose}>×</Button>
    </header>
    <ScrollArea aria-label="Содержимое инспектора" className={styles.details}>
      {children}
    </ScrollArea>
  </dialog>;
}

export function ScenarioRow({ current, children }: { current: boolean; children: ReactNode }) {
  return <li className={styles.row} aria-current={current ? "page" : undefined}>{children}</li>;
}

type ShellProps = {
  sidebar: { title: ReactNode; search: ReactNode; content: ReactNode; footer: ReactNode };
  documentRef?: Ref<HTMLDivElement>;
  toolbar: ReactNode;
  children: ReactNode;
  question: ReactNode;
  inspector?: InspectorProps;
};

export function AppShell({ sidebar, toolbar, children, question, inspector, documentRef }: ShellProps) {
  const panel = useRef<HTMLElement>(null);
  const panelId = useId();
  const [width, setWidth] = useState<number>();
  const [limits, setLimits] = useState<{ min: number; max: number; initial: number; step: number }>();
  const drag = useRef(0);

  useLayoutEffect(() => {
    const css = getComputedStyle(panel.current!);
    const px = (name: string) => parseFloat(css.getPropertyValue(name));
    setLimits({ min: px("--sidebar-min-width"), max: px("--sidebar-max-width"),
      initial: px("--sidebar-width"), step: px("--content-gap") });
  }, []);

  function resize(next: number) {
    if (limits) setWidth(Math.max(limits.min, Math.min(limits.max, Math.round(next))));
  }

  return <div className={styles.shell}>
    <aside ref={panel} id={panelId} aria-label="Навигация" className={styles.sidebar} style={{width}}>
      <div className={styles.project}>{sidebar.title}</div>
      <div className={styles.search}>{sidebar.search}</div>
      <ScrollArea aria-label="Список сценариев" className={styles.catalog}>
        {sidebar.content}
      </ScrollArea>
      <div className={styles.bottom}>{sidebar.footer}</div>
      <div role="separator" aria-label="Ширина навигации" aria-controls={panelId}
        aria-orientation="vertical" aria-valuemin={limits?.min} aria-valuemax={limits?.max}
        aria-valuenow={width ?? limits?.initial} tabIndex={0} className={styles.resize}
        onPointerDown={event => {
          if (event.button !== 0 || !event.isPrimary) return;
          drag.current = event.clientX - panel.current!.getBoundingClientRect().width;
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={event => {
          if (event.currentTarget.hasPointerCapture(event.pointerId)) resize(event.clientX - drag.current);
        }}
        onDoubleClick={() => setWidth(undefined)}
        onKeyDown={event => {
          if (!limits) return;
          const current = width ?? limits.initial;
          switch (event.key) {
            case "ArrowLeft": resize(current - limits.step); break;
            case "ArrowRight": resize(current + limits.step); break;
            case "Home": resize(limits.min); break;
            case "End": resize(limits.max); break;
            case "Enter": setWidth(undefined); break;
            default: return;
          }
          event.preventDefault();
        }}/>
    </aside>
    <main className={styles.main}>
      <header className={styles.toolbar}><div className={styles.column}>{toolbar}</div></header>
      <ScrollArea ref={documentRef} aria-label="Документ" className={styles.document}>
        <article className={styles.column}>{children}</article>
      </ScrollArea>
      <footer className={styles.footer}><div className={styles.column}>{question}</div></footer>
    </main>
    {inspector && <Inspector {...inspector}/>}
  </div>;
}
