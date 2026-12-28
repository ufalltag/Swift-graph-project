//
//  NavigationPreview.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { useCallback, useRef, useState } from "react";
import { AppShell, ScenarioRow } from "../app/AppShell";
import { WorkspaceSession, useSession, useSessionQuery, type Session } from "../app/WorkspaceSession";
import { useNavigation, useWorkspaceView } from "../app/useNavigation";
import { Button } from "../design-system/controls";
import { Inline, Section, Stack } from "../design-system/layout";
import { StepCanvas } from "../features/graph/StepCanvas";
import styles from "./NavigationPreview.module.css";

const entries = [
  { id: "save", title: "Добавление в избранное", steps: [
    ["Выбрать статью", "Открывается карточка выбранной статьи."],
    ["Нажать «Сохранить»", "Кнопка передаёт идентификатор открытой статьи."],
    ["Проверить закладку", "Статья уже в избранном?", "Нет — добавить статью", "Да — удалить статью"],
    ["Изменить избранное", "Сохранённая статья удаляется, новая добавляется."],
    ["Обновить список", "Теперь список избранного отражает сделанный выбор."],
    ["Обновить значок", "Значок закладки показывает новое состояние статьи."],
  ] },
  { id: "find", title: "Поиск статьи", steps: [
    ["Ввести запрос", "Введите часть названия статьи."],
    ["Показать результаты", "Список содержит подходящие заголовки."],
    ["Открыть статью", "Выбранная статья открывается для чтения."],
  ] },
];

function example(session: Session, entry: string) {
  const item = entries.find(item => item.id === entry)!;
  return {
    source: session.project + " · Снимок " + session.snapshot,
    title: item.title,
    steps: item.steps.map(([title, detail, ...paths], index) => ({ id: "s" + index, title, detail, paths })),
  };
}
type Reader = (session: Session, entry: string) => Promise<ReturnType<typeof example>>;

function PreviewWindow({ read, delay }: { read: Reader; delay: (retry: () => void) => void }) {
  const { session, open } = useSession();
  const nav = useNavigation(entries[0].id);
  const { entry, mode, selection, view } = nav.current;
  const { result, retry } = useSessionQuery(entry, read);
  const { documentRef, visit, rememberCamera } = useWorkspaceView(nav, result.status === "ready");
  const scenario = result.status === "ready" ? result.data : undefined;
  const chosen = scenario?.steps.find(item => item.id === selection?.step);
  const select = (step: string) => nav.select({step});

  return <AppShell documentRef={documentRef} sidebar={{
    title: <strong>{session.project}</strong>,
    search: <Stack gap="content">
      <label>Проект <select value={session.project}
        onChange={event => open({project:event.target.value,snapshot:1})}>
        <option>Библиотека</option><option>Архив</option>
      </select></label>
      <label>Снимок <select value={session.snapshot}
        onChange={event => open({project:session.project,snapshot:Number(event.target.value)})}>
        <option>1</option><option>2</option>
      </select></label>
    </Stack>,
    content: <Section><small>Сценарии</small><ul>
      {entries.map(item => <ScenarioRow key={item.id} current={entry===item.id}>
        <button onClick={() => visit(item.id)}>{item.title}</button>
      </ScenarioRow>)}
    </ul></Section>,
    footer: <Button onClick={() => delay(retry)}>Задержать запрос</Button>,
  }} toolbar={<Inline>
    <Button disabled={!nav.history.length} onClick={nav.back}>Назад</Button>
    <Button aria-pressed={mode==="steps"} onClick={() => visit(entry)}>Шаги</Button>
    <Button aria-pressed={mode==="graph"} onClick={() => visit(entry,"graph")}>Граф</Button>
  </Inline>} question={<small role="status">{chosen ? "Выбран шаг · " + chosen.title : "Шаг не выбран"}</small>}>
    {result.status === "loading" && <Inline>
      <p>Загрузка сценария…</p><Button onClick={retry}>Повторить чтение</Button>
    </Inline>}
    {result.status === "error" && <Button onClick={retry}>Повторить чтение</Button>}
    {scenario && <Stack gap="section">
      <Section><small>{scenario.source}</small><h1>{scenario.title}</h1></Section>
      {mode === "graph" ?
        <StepCanvas key={nav.revision} steps={scenario.steps} selected={selection?.step}
          initial={view.camera} initialFocus={view.focus} onMove={rememberCamera} onSelect={select}/> :
        scenario.steps.map(step => {
          const expanded = view.expanded.includes(step.id);
          return <Section key={step.id}>
            <Inline>
              <Button data-focus={step.id} aria-pressed={selection?.step===step.id}
                onClick={() => select(step.id)}>{step.title}</Button>
              <Button aria-expanded={expanded} aria-controls={step.id}
                onClick={() => nav.toggle(step.id)}>{expanded ? "Свернуть" : "Подробнее"}</Button>
            </Inline>
            <div hidden={!expanded} id={step.id}>
              <p>{step.detail}</p>
              {step.paths.length>0 && <ul>{step.paths.map(path => <li key={path}>{path}</li>)}</ul>}
            </div>
          </Section>;
        })}
    </Stack>}
  </AppShell>;
}

export function NavigationPreview() {
  // A deliberately non-cancellable reader lets the user release a stale response
  // after switching project, snapshot or entry, without a network or a database.
  const hold = useRef(false);
  const [pending, setPending] = useState<{ accept: () => void; fail: () => void }>();
  const read = useCallback<Reader>((session, entry) => {
    const data = example(session, entry);
    if (!hold.current) return new Promise(resolve => setTimeout(() => resolve(data), 80));
    hold.current = false;
    return new Promise((resolve,reject) => setPending({
      accept: () => { resolve(data); setPending(undefined); },
      fail: () => { reject(new Error("Пример ошибки")); setPending(undefined); },
    }));
  }, []);
  return <div className={styles.preview}>
    <WorkspaceSession initial={{project:"Библиотека",snapshot:1}}>
      <PreviewWindow read={read} delay={retry => { if (!pending) { hold.current = true; retry(); } }}/>
    </WorkspaceSession>
    {pending && <Inline className={styles.pending}>
      <Button onClick={pending.accept}>Вернуть ответ</Button>
      <Button onClick={pending.fail}>Вернуть ошибку</Button>
    </Inline>}
  </div>;
}
