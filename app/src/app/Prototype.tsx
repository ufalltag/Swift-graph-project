//
//  Prototype.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//
import { useRef, useState } from "react";
import { Button, Menu, TextField } from "../design-system/controls";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { libraryScenarios } from "../demo/library";
import { Inline, Section, Stack } from "../design-system/layout";
import "../design-system/tokens/index.css";
import { AppShell, ScenarioRow } from "./AppShell";
import { useNavigation, useWorkspaceView } from "./useNavigation";
import { StepCanvas } from "../features/graph/StepCanvas";
import styles from "./Prototype.module.css";

function Prototype() {
  const nav = useNavigation("favorites");
  const view = useWorkspaceView(nav, true);
  const scenario = libraryScenarios.find(item => item.id === nav.current.entry)!;
  const selected = nav.current.selection?.step ?? scenario.steps[0].id;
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
  const [opener, explain] = useState<HTMLElement>();
  const current = useRef<HTMLButtonElement>(null);
  const items = libraryScenarios.filter(item => item.title.toLowerCase().includes(query.trim().toLowerCase()));
  function clear() {
    flushSync(() => search(""));
    current.current?.focus();
  }
  return <div className={styles.prototype}>
    <AppShell documentRef={view.documentRef} sidebar={{
      title: <Menu label="Библиотека" value="library" options={[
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
        <Button onClick={event => explain(event.currentTarget)}>Открыть проект…</Button>
      </Stack>,
    }} inspector={opener && {
      title: "Открыть проект", opener, onClose: () => explain(undefined),
      children: <p>В прототипе доступна только «Библиотека». Чтобы открыть свой проект, запустите обычную версию Swift Graph.</p>,
    }} toolbar={<Inline role="group" aria-label="Представление">
      <Button aria-pressed={!graph} onClick={() => view.visit(scenario.id)}>Шаги</Button>
      <Button aria-pressed={graph} onClick={() => view.visit(scenario.id, "graph")}>Граф</Button>
    </Inline>} question={<small>В примере отправка вопросов отключена</small>}>
      <Stack gap="section">
        <Section><h1>{scenario.title}</h1><p>{scenario.summary}</p></Section>
        {graph ? <StepCanvas steps={nodes} selected={selected}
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

createRoot(document.getElementById("root")!).render(<Prototype/>);
