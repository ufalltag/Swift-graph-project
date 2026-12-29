//
//  Start.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { useState, type ReactNode } from "react";
import { Button } from "../../design-system/controls";
import { Inline, Stack } from "../../design-system/layout";
import "../../design-system/tokens/index.css";
import styles from "./Start.module.css";

type Props = {
  switcher: ReactNode;
  folder?: string;
  reason?: string;
  open: (folder?: string) => void;
  example: () => Promise<void>;
};

export function Start({ folder, reason, open, example, switcher }: Props) {
  const [error, setError] = useState("");
  return <main className={styles.start}>
    <Stack gap="section">
      <Inline>{switcher}</Inline>
      <Stack gap="content">
        <h1>{folder ? folder.split("/").filter(Boolean).at(-1) || folder : "Не удалось открыть проект"}</h1>
        {folder && <p>{folder}</p>}
        {reason && <p role="alert">{reason}</p>}
      </Stack>
      {folder && <p>Папка выбрана. Подключите агента, чтобы запустить анализ вручную.</p>}
      <Inline className={styles.actions}>
        {folder && <Button onClick={() => open(folder)}>Подключить агента…</Button>}
        <Button onClick={() => open()}>{folder ? "Выбрать другой проект…" : "Выбрать проект…"}</Button>
        <Button onClick={() => void example().catch(e => setError(String(e)))}>Открыть пример</Button>
      </Inline>
      {error && <p role="alert">{error}</p>}
    </Stack>
  </main>;
}
