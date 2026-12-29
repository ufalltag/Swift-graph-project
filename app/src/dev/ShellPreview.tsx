//
//  ShellPreview.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
/// <reference types="vite/client" />

import { useState } from "react";
import { createRoot } from "react-dom/client";
import { AppShell, ScenarioRow } from "../app/AppShell";
import { Button, Switch, TextField } from "../design-system/controls";
import { Inline, Section, Stack } from "../design-system/layout";
import "../design-system/tokens/index.css";
import "../../../docs/concept/icons.js";
import styles from "./ShellPreview.module.css";

// Illustrative text and Swift excerpt from the 11.2 concept, independent of user projects.
const scenarios = [
  ["mark", "Добавление в избранное"],
  ["find", "Поиск статьи"],
  ["page", "Открытие статьи"],
];
const branches = [
  { answer: "Нет", title: "Добавить статью", line: 5, condition: "Статьи ещё нет в избранном." },
  { answer: "Да", title: "Удалить из избранного", line: 3, condition: "Статья уже есть в избранном." },
];
const lines = ["func save() {", "    if saved {", "        removeArticle()", "    } else {",
  "        addArticle()", "    }", "    updateBookmark()", "}"];

function Icon({ name }: { name: string }) {
  return <svg aria-hidden="true"><use href={`#${name}`}/></svg>;
}

function ShellPreview() {
  const [query, setQuery] = useState("");
  const [dark, setDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  const [selected, select] = useState<{ branch: typeof branches[number]; opener: HTMLButtonElement }>();
  const items = scenarios.filter(([,title]) => title.toLowerCase().includes(query.trim().toLowerCase()));
  const branch = selected?.branch;

  return <div className={styles.preview} style={{colorScheme: dark ? "dark" : "light"}}>
    <AppShell sidebar={{
      title: <Inline className={styles.title}><Icon name="book"/>Библиотека</Inline>,
      search: <TextField type="search" label="Поиск сценариев" placeholder="Поиск сценариев"
        value={query} onChange={event => setQuery(event.target.value)}/>,
      content: <Section>
        <small>Сценарии</small>
        <ul>{items.map(([icon,title]) =>
          <ScenarioRow key={title} current={title === scenarios[0][1]}>
            <Icon name={icon}/>{title}
          </ScenarioRow>)}</ul>
        {!items.length && <small>Сценарии не найдены</small>}
      </Section>,
      footer: <small>Пример проекта</small>,
    }} toolbar={
      <Inline className={styles.toolbar}>
        <Inline><Icon name="sidebar"/>Шаги</Inline>
        <Switch label="Тёмная тема" checked={dark} onChange={event => setDark(event.target.checked)}/>
      </Inline>
    } question={
      <Inline className={styles.question}>
        <input disabled aria-label="Вопрос о сценарии" aria-describedby="reason" placeholder="Вопрос о сценарии"/>
        <small id="reason">В примере отправка отключена</small>
      </Inline>
    } inspector={selected && {
      title: "Код шага", opener: selected.opener, onClose: () => select(undefined),
      children: <Stack gap="section">
        <Section><small>Пример проекта</small><h2>{selected.branch.title}</h2><p>{selected.branch.condition}</p></Section>
        <Section>
          <Inline><Icon name="page"/>Favorites.swift <small>Строка {selected.branch.line}</small></Inline>
          <pre tabIndex={0}><code>{lines.map((text,i) =>
            <span key={i} aria-current={selected.branch.line === i+1 ? "location" : undefined}>{text}</span>)}</code></pre>
        </Section>
        <Section><h2>Что дальше</h2><p>В обоих случаях приложение обновляет значок закладки.</p></Section>
      </Stack>,
    }}>
      <Section className={styles.intro}>
        <h1>Добавление в избранное</h1>
        <p>Одна кнопка добавляет статью в избранное или удаляет её оттуда.</p>
      </Section>
      <Stack gap="section" className={styles.path}>
        <h2>Вы нажимаете «Сохранить»</h2>
        <Section>
          <h2>Статья уже в избранном?</h2>
          {branches.map(item =>
            <Button key={item.answer} className={styles.branch} aria-haspopup="dialog"
              aria-pressed={branch === item} onClick={event => select({branch:item, opener:event.currentTarget})}>
              <b>{item.answer}</b>{item.title}<Icon name="code"/>Код
            </Button>)}
        </Section>
        <Section>
          <h2>Значок закладки обновляется</h2>
          <small>На этом пример заканчивается.</small>
        </Section>
      </Stack>
    </AppShell>
  </div>;
}

if (import.meta.env.DEV) {
  const root = createRoot(document.getElementById("root")!);
  const params = new URLSearchParams(location.search);
  if (params.has("proof")) {
    void Promise.all([import("./ProofPreview"), import("../demo/projects")])
      .then(([{ ProofPreview }, { demoProjects }]) => root.render(<ProofPreview service={demoProjects}/>));
  } else if (params.has("navigation")) {
    void import("./NavigationPreview").then(({ NavigationPreview }) => root.render(<NavigationPreview/>));
  } else root.render(<ShellPreview/>);
}
