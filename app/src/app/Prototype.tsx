//
//  Prototype.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//
import { useRef, useState } from "react";
import { Button, Menu, TextField } from "../design-system/controls";
import { flushSync } from "react-dom";
import { libraryFile, libraryScenarios } from "../demo/library";
import { Inline, Section, Stack } from "../design-system/layout";
import "../design-system/tokens/index.css";
import { ProjectSwitcher } from "./ProjectSwitcher";
import { AppShell, ScenarioRow } from "./AppShell";
import { useNavigation, useWorkspaceView } from "./useNavigation";
import { StepCanvas } from "../features/graph/StepCanvas";
import styles from "./Prototype.module.css";

export function Prototype({ openProject }: { openProject?: () => void }) {
  const first = libraryScenarios.find(item => item.id === "favorites") ?? libraryScenarios[0];
  if (!first) return <div className={styles.prototype}>
    <AppShell sidebar={{ title: "Библиотека", search: null, content: "Нет сценариев", footer: "Пример проекта" }}
      toolbar="Шаги" question="В примере вопросы не отправляются">
      <h1>В библиотеке пока нет сценариев</h1>
    </AppShell>
  </div>;
  return <Library initial={first.id} openProject={openProject}/>;
}

function Library({ initial, openProject }: { initial: string; openProject?: () => void }) {
  const nav = useNavigation(initial);
  const view = useWorkspaceView(nav, true);
  const scenario = libraryScenarios.find(item => item.id === nav.current.entry)!;
  const selected = nav.current.selection?.step ?? scenario.steps[0]?.id;
  const expanded = nav.current.view.expanded;
  const choice = scenario.steps.find(step => step.next.length > 1);
  const showBranches = expanded.includes("branches");
  const graph = nav.current.mode === "graph";
  const fork = choice ? scenario.steps.indexOf(choice) : -1;
  const nodes = scenario.steps.map((step, index) => {
    const lane = choice?.next.findIndex(edge => edge.to === step.id) ?? -1;
    const row = lane >= 0 ? fork + 1 : choice && index > fork ? index - 1 : index;
    return { ...step, position: { x: lane < 0 ? 154 : 10 + lane * 288, y: 64 + row * 96 } };
  });
  const [query, search] = useState("");
  const [panel, show] = useState<{ opener: HTMLElement; code: boolean }>();
  const step = scenario.steps.find(item => item.id === selected);
  const current = useRef<HTMLButtonElement>(null);
  const items = libraryScenarios.filter(item => item.title.toLowerCase().includes(query.trim().toLowerCase()));
  function clear() {
    flushSync(() => search(""));
    current.current?.focus();
  }
  return <div className={styles.prototype}>
    <AppShell documentRef={view.documentRef} sidebar={{
      title: openProject ? <ProjectSwitcher label="Библиотека"/> : <Menu label="Библиотека" value="library" options={[
        { id: "library", label: "Пример проекта" },
      ]} onChange={clear}/>,
      search: <TextField type="search" label="Поиск сценариев" placeholder="Поиск сценариев"
        value={query} onChange={event => search(event.target.value)}
        onKeyDown={event => {
          if (event.key === "Escape") { event.preventDefault(); clear(); }
          if (event.key === "Enter" && items.length) view.visit(items[0].id);
        }}/>,
      content: <Section><small>Сценарии</small><ul>
        {items.map(item => <ScenarioRow key={item.id} current={item === scenario}>
          <button ref={item === scenario ? current : undefined} className={styles.scenario}
            onClick={() => view.visit(item.id)}>{item.title}</button>
        </ScenarioRow>)}
      </ul>
        {!items.length && <p role="status">Сценарии не найдены</p>}
        {query && <Button onClick={clear}>Очистить поиск</Button>}
      </Section>,
      footer: <Stack gap="content"><small>Пример проекта</small>
        <Button onClick={openProject ?? (event => show({ opener: event.currentTarget, code: false }))}>Открыть проект…</Button>
      </Stack>,
    }} inspector={panel && {
      title: panel.code ? "Код шага" : "Открыть проект", opener: panel.opener, onClose: () => show(undefined),
      children: panel.code && step ? <Stack gap="section">
        <Section><small>Пример проекта</small><h2>{step.title}</h2><p>{step.detail}</p></Section>
        <Section>
          <strong>{libraryFile}</strong><small>Строка {step.line}</small>
          <pre className={styles.source}><code>{step.text}</code></pre>
        </Section>
      </Stack> : <p>В прототипе доступна только «Библиотека». Чтобы открыть свой проект, запустите обычную версию Swift Graph.</p>,
    }} toolbar={<Inline role="group" aria-label="Представление">
      <Button aria-pressed={!graph} onClick={() => view.visit(scenario.id)}>Шаги</Button>
      <Button disabled={!step} aria-pressed={graph} onClick={() => view.visit(scenario.id, "graph")}>Граф</Button>
      <Button disabled={!step} onClick={event => show({ opener: event.currentTarget, code: true })}>Код шага</Button>
    </Inline>} question={<Inline className={styles.question}>
      <TextField label="Вопрос о сценарии" disabled placeholder="Вопрос о сценарии" aria-describedby="reason"/>
      <small id="reason">В примере вопросы не отправляются</small>
    </Inline>}>
      <Stack gap="section">
        <Section><h1>{scenario.title}</h1><p>{scenario.summary}</p></Section>
        {!step ? <p>В этом сценарии пока нет шагов</p> : graph ? <StepCanvas steps={nodes} selected={selected}
          initial={nav.current.view.camera} onMove={view.rememberCamera}
          onSelect={id => {
            nav.select({ step: id });
            if (!showBranches && choice?.next.some(edge => edge.to === id)) nav.toggle("branches");
          }}/> : <Stack className={styles.path} gap="group">
          {scenario.steps.map(step => {
            const branch = choice?.next.find(edge => edge.to === step.id);
            if (branch && !showBranches) return null;
            const open = expanded.includes(step.id);
            return <Section key={step.id} className={branch ? styles.branch : undefined}>
              {branch && <small id={`condition-${step.id}`}>{branch.condition}</small>}
              <h2><button className={styles.step} aria-expanded={open} data-focus={step.id}
                aria-describedby={branch ? `condition-${step.id}` : undefined}
                aria-current={selected === step.id ? "step" : undefined}
                onClick={() => { nav.select({ step: step.id }); nav.toggle(step.id); }}>
                {step.title}<span aria-hidden="true">{open ? "−" : "+"}</span>
              </button></h2>
              {open && <p>{step.detail}</p>}
              {step === choice && <Button aria-expanded={showBranches} onClick={() => {
                if (showBranches && choice.next.some(edge => edge.to === selected)) nav.select({ step: step.id });
                nav.toggle("branches");
              }}>{showBranches ? "Скрыть варианты" : "Показать оба варианта"}</Button>}
            </Section>;
          })}
        </Stack>}
      </Stack>
    </AppShell>
  </div>;
}
