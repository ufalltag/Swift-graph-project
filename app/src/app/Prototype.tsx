//
//  Prototype.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//
import { createRoot } from "react-dom/client";
import { libraryScenarios } from "../demo/library";
import { Section, Stack } from "../design-system/layout";
import "../design-system/tokens/index.css";
import { AppShell, ScenarioRow } from "./AppShell";
import styles from "./Prototype.module.css";

function Prototype() {
  const scenario = libraryScenarios.find(item => item.id === "favorites")!;
  const first = scenario.steps[0];
  return <div className={styles.prototype}>
    <AppShell sidebar={{
      title: <strong>Библиотека</strong>,
      search: null,
      content: <Section><small>Сценарии</small><ul>
        <ScenarioRow current>{scenario.title}</ScenarioRow>
      </ul></Section>,
      footer: <small>Пример проекта</small>,
    }} toolbar={<strong>Шаги</strong>} question={<small>В примере отправка вопросов отключена</small>}>
      <Stack gap="section">
        <Section><h1>{scenario.title}</h1><p>{scenario.summary}</p></Section>
        <Section><h2>{first.title}</h2><p>{first.detail}</p></Section>
      </Stack>
    </AppShell>
  </div>;
}

createRoot(document.getElementById("root")!).render(<Prototype/>);
