//
//  Samples.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
/// <reference types="vite/client" />

import { useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import "../../../docs/concept/foundations.css";
import "../../../docs/concept/icons.js";
import styles from "./Samples.module.css";

const icons = {
  book: "Проект", folder: "Папка", find: "Поиск", mark: "Избранное",
  sidebar: "Сценарии", inspector: "Инспектор", page: "Файл", code: "Код",
  gear: "Настройки", chevron: "Раскрытие", warning: "Предупреждение", error: "Ошибка",
};
type IconName = keyof typeof icons;

function Icon({ name }: { name: IconName }) {
  return <svg aria-hidden="true"><use href={`#${name}`} /></svg>;
}

const states = {
  normal: "Обычное", hover: "Наведение", pressed: "Нажатие", selected: "Выбор",
  disabled: "Недоступно", focus: "Фокус", loading: "Загрузка", error: "Ошибка",
};

// Fixed comparisons stay visible even when the pointer or focus moves.
function States() {
  const [selected, setSelected] = useState(false);
  return <>
    <div className={styles.try}>
      <button className={styles.sample} aria-pressed={selected} onClick={() => setSelected(!selected)}>
        <Icon name="inspector" />Инспектор
      </button>
      <span>Переключите выбор щелчком или клавишей пробела.</span>
    </div>
    <table className={styles.states}>
      <thead><tr><th>Состояние</th><th>Кнопка</th><th>Поле поиска</th></tr></thead>
      <tbody>{Object.entries(states).map(([state, label]) => {
        const error = state === "error", loading = state === "loading";
        return <tr key={state} data-state={state}>
          <th scope="row">{label}</th>
          <td><span className={styles.sample}>
            <Icon name={error ? "error" : "inspector"}/>
            {error ? "Повторить" : loading ? "Открываем…" : "Инспектор"}
          </span></td>
          <td><span className={styles.field}>
            <Icon name={error ? "error" : "find"}/>
            {error ? "Поиск не удался" : loading ? "Ищем…" :
              state === "selected" ? <mark>Открытие статьи</mark> : "Открытие статьи"}
          </span></td>
        </tr>;
      })}</tbody>
    </table>
  </>;
}

const types = {
  title: "Открытие статьи", section: "Действия приложения", action: "Проверка ссылки",
  body: "Вы выбираете статью в результатах поиска.", panel: "Добавление в избранное",
  caption: "Переходы · 40 из 40", swift: "articleCoordinator.start()",
};

function Typography() {
  return <dl>{Object.entries(types).map(([role, text]) =>
    <div className={styles.row} key={role}>
      <dt>--type-{role}<small>{token("type-"+role).split(" system-ui")[0].replace("ui-monospace,monospace","моно")}</small></dt>
      <dd style={{font:`var(--type-${role})`}}>{text}</dd>
    </div>)}</dl>;
}

const colors = {
  paper:"Документ", side:"Панель", ink:"Текст", muted:"Подпись", blue:"Действие",
  active:"Выделение", control:"Контур", rule:"Разделитель", focus:"Фокус",
  node:"Узел", edge:"Связь", warning:"Предупреждение", error:"Ошибка",
};

function token(name: string) {
  return getComputedStyle(document.documentElement).getPropertyValue("--"+name).trim();
}

function Colors() {
  const list = useRef<HTMLDListElement>(null);
  useLayoutEffect(() => {
    const ctx = document.createElement("canvas").getContext("2d")!;
    list.current!.querySelectorAll("dd").forEach(row => {
      ctx.fillStyle = getComputedStyle(row).backgroundColor;
      row.querySelector("code")!.textContent = ctx.fillStyle.toUpperCase();
    });
  });
  return <dl ref={list} className={styles.colors}>{Object.entries(colors).map(([role, label]) =>
    <div key={role}>
      <dt>{label}<small>--{role}</small></dt>
      <dd style={{backgroundColor:`var(--${role})`}}><code /></dd>
    </div>)}</dl>;
}

function Spacing() {
  return <dl>{[1,2,3,4,5,6,8,10,12].map(n =>
    <div key={n} className={styles.row}>
      <dt>--space-{n}</dt>
      <dd className={styles.measure}><span>{token("space-"+n)}</span>
        <i style={{width:`var(--space-${n})`}}/>
      </dd>
    </div>)}</dl>;
}

function Symbols() {
  return <ul className={styles.symbols}>{Object.entries(icons).map(([id,label]) =>
    <li key={id}><Icon name={id as IconName}/>{label}<small>{id}</small></li>)}</ul>;
}

const sections = [
  ["Состояния", "inspector", States], ["Типографика", "page", Typography],
  ["Цвета", "mark", Colors], ["Интервалы", "sidebar", Spacing], ["Иконки", "gear", Symbols],
] as const;

function Samples() {
  const [index, setIndex] = useState(0);
  const [theme, setTheme] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
  const [title,,Section] = sections[index];
  return <div className={styles.shell} style={{colorScheme:theme}}>
    <aside>
      <strong><Icon name="book"/>Swift Graph</strong>
      <nav aria-label="Образцы интерфейса">
        {sections.map(([name, icon],i) =>
          <button key={name} onClick={() => setIndex(i)} aria-current={index===i ? "page" : undefined}>
            <Icon name={icon}/>{name}
          </button>)}
      </nav>
      <small>Режим разработки</small>
    </aside>
    <main>
      <header><div>
        <span>Образцы интерфейса</span>
        <div role="group" aria-label="Тема">
          {(["light","dark"] as const).map(t =>
            <button key={t} aria-pressed={theme===t} onClick={() => setTheme(t)}>
              {t==="light" ? "Светлая" : "Тёмная"}
            </button>)}
        </div>
      </div></header>
      <article key={title} aria-label={title} tabIndex={0}>
        <h1>{title}</h1>
        <Section/>
      </article>
    </main>
  </div>;
}

if (import.meta.env.DEV) createRoot(document.getElementById("root")!).render(<Samples/>);
