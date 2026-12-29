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
import { Section, Stack } from "../design-system/layout";
import "../design-system/tokens/index.css";
import { AppShell, ScenarioRow } from "./AppShell";
import styles from "./Prototype.module.css";

function Prototype() {
  const [scenario, select] = useState(libraryScenarios.find(item => item.id === "favorites")!);
  const [query, search] = useState("");
  const [opener, explain] = useState<HTMLElement>();
  const current = useRef<HTMLButtonElement>(null);
  const items = libraryScenarios.filter(item => item.title.toLowerCase().includes(query.trim().toLowerCase()));
  function clear() {
    flushSync(() => search(""));
    current.current?.focus();
  }
  const first = scenario.steps[0];
  return <div className={styles.prototype}>
    <AppShell sidebar={{
      title: <Menu label="Библиотека" value="library" options={[
        { id: "library", label: "Пример проекта" },
      ]} onChange={clear}/>,
      search: <TextField type="search" label="Поиск сценариев" placeholder="Поиск сценариев"
        value={query} onChange={event => search(event.target.value)}
        onKeyDown={event => {
          if (event.key === "Escape") { event.preventDefault(); clear(); }
          if (event.key === "Enter" && items.length) select(items[0]);
        }}/>,
      content: <Section><small>Сценарии</small><ul>
        {items.map(item => <ScenarioRow key={item.id} current={item === scenario}>
          <button ref={item === scenario ? current : undefined} className={styles.scenario}
            onClick={() => select(item)}>{item.title}</button>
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
    }} toolbar={<strong>Шаги</strong>} question={<small>В примере отправка вопросов отключена</small>}>
      <Stack gap="section">
        <Section><h1>{scenario.title}</h1><p>{scenario.summary}</p></Section>
        <Section><h2>{first.title}</h2><p>{first.detail}</p></Section>
      </Stack>
    </AppShell>
  </div>;
}

createRoot(document.getElementById("root")!).render(<Prototype/>);
