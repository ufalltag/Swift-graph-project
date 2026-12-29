//
//  FolderSelection.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { useState, type ReactNode } from "react";
import { AnalysisStatus, type AnalysisState } from "./AnalysisStatus";
import { Button, TextField } from "../../design-system/controls";
import { Inline, Section, Stack } from "../../design-system/layout";
import styles from "./Onboarding.module.css";

type Props = {
  folder: string;
  state: AnalysisState;
  report: string;
  warnings: string[];
  busy: boolean;
  api: boolean;
  choose: (path?: string) => void;
  analyze: () => void;
  navigation: ReactNode;
  connection: ReactNode;
  children: ReactNode;
};

export function FolderSelection({
  state, report, warnings, folder, busy, api, choose, analyze, navigation, connection, children,
}: Props) {
  const [editing, setEditing] = useState(false);
  return <main className={styles.screen}>
    <Stack className={styles.content} gap="section">
      <Inline className={styles.navigation}>{navigation}</Inline>
      <Section>
        <h1>{folder ? "Анализ проекта" : "Выберите проект"}</h1>
        {state.kind !== "idle" || report || warnings.length
          ? <AnalysisStatus state={state} report={report} warnings={warnings}/>
          : <p>{folder ? "Проверьте путь и нажмите «Анализ», чтобы начать обработку." :
            "Выберите папку с исходным кодом Swift. Анализ запускается отдельно."}</p>}
      </Section>
      <Section gap="group">
        {folder && <output className={styles.path} aria-label="Папка проекта">{folder}</output>}
        <Inline className={styles.actions}>
          <Button autoFocus className={folder ? "" : styles.primary} disabled={busy}
            onClick={() => { setEditing(false); choose(); }}>
            {folder ? "Выбрать другую папку…" : "Выбрать проект…"}
          </Button>
          {folder && <Button className={styles.primary} disabled={busy || editing} onClick={analyze}>
            {state.kind === "failed" ? "Повторить анализ" : "Анализ"}
          </Button>}
        </Inline>
        <details inert={busy} open={editing} onToggle={event => setEditing(event.currentTarget.open)}>
          <summary>Указать путь к папке…</summary>
          {editing && <form onSubmit={event => {
            event.preventDefault();
            if (busy) return;
            const path = String(new FormData(event.currentTarget).get("directory"));
            setEditing(false);
            choose(path);
          }}>
            <Stack gap="content">
              <label htmlFor="directory">Полный путь к папке проекта</label>
              <TextField autoFocus id="directory" label="Полный путь к папке проекта" name="directory"
                required pattern="/.*" title="Путь должен начинаться с /" defaultValue={folder}
                disabled={busy} autoComplete="off" spellCheck={false}/>
              <Inline><Button type="submit" disabled={busy}>Выбрать папку</Button></Inline>
            </Stack>
          </form>}
        </details>
      </Section>
      <Inline className={styles.actions}>
        <p className={styles.note}>{api ? "Агент OpenAI подключён." : "Codex подключён через ChatGPT."}</p>
        {connection}
      </Inline>
      {children}
    </Stack>
  </main>;
}
