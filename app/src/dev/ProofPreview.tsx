//
//  ProofPreview.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { useState } from "react";
import type { ProjectService } from "../domain/project";
import { readTransition } from "../domain/readTransition";
import { AppShell } from "../app/AppShell";
import { Button } from "../design-system/controls";
import { Section, Stack } from "../design-system/layout";
import styles from "./ShellPreview.module.css";

export function ProofPreview({ service }: { service: ProjectService }) {
  const [result, setResult] = useState<Awaited<ReturnType<typeof readTransition>>>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function open() {
    setBusy(true);
    setError("");
    setResult(undefined);
    try {
      setResult(await readTransition(service, { local: true, snapshot: 1 }, "n53", 186));
    } catch (reason) {
      setError(String(reason));
    } finally { setBusy(false); }
  }
  return <div className={styles.preview}>
    <AppShell sidebar={{ title: <strong>Проекты</strong>, search: null, footer: null,
      content: <Button onClick={open} busy={busy}>ControlFlow</Button> }}
      toolbar={<strong>Проверка перехода</strong>} question={<small>Пример из ControlFlow</small>}>
      {error && <p role="alert">{error}</p>}
      {busy && <p role="status">Читаем снимок…</p>}
      {!busy && !error && !result && <p>Выберите проект слева, чтобы открыть пример вызова.</p>}
      {result && <Stack gap="section">
        <Section>
          <small>Снимок {result.snapshot} · Шаг {result.step.id}</small>
          <h1>{result.step.title}</h1>
          <p>Условие перехода № {result.link.id} — {result.transition.condition}.</p>
        </Section>
        <Section>
          <h2>{result.proof.location.file}</h2>
          {"error" in result.proof.source ? <p role="alert">{result.proof.source.error}</p> :
            <><small>Строка {result.proof.source.line}</small><pre>{result.proof.source.text}</pre></>}
        </Section>
      </Stack>}
    </AppShell>
  </div>;
}
