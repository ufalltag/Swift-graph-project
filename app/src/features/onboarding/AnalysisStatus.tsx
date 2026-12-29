//
//  AnalysisStatus.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { useEffect, useState } from "react";
import { Inline, Stack } from "../../design-system/layout";
import styles from "./Onboarding.module.css";

export type AnalysisState =
  | { kind: "running"; started: number }
  | { kind: "failed"; reason: string }
  | { kind: "idle" };

function Elapsed({ started }: { started: number }) {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => {
      setSeconds(Math.floor((performance.now() - started) / 1000));
    }, 1000);
    return () => window.clearInterval(timer);
  }, [started]);
  const format = (n: number) => String(n).padStart(2, "0");
  return <span role="timer" className={styles.note}>
    Прошло {format(Math.floor(seconds / 60))}:{format(seconds % 60)}
  </span>;
}

type Props = { state: AnalysisState; report: string; warnings: string[] };

export function AnalysisStatus({ state, report, warnings }: Props) {
  if (state.kind === "failed") {
    const [reason, ...details] = state.reason.split("\n");
    return <Stack gap="content">
      <p role="alert">Анализ остановлен. {reason}</p>
      {report && <p className={styles.note}>Последний этап — {report}</p>}
      {details.length > 0 && <details>
        <summary>Технические подробности</summary>
        <p className={styles.note}>{details.join("\n")}</p>
      </details>}
    </Stack>;
  }
  return <>
    {state.kind === "running" ? <Inline className={styles.progress}>
      <strong role="status">{report}</strong>
      <Elapsed started={state.started}/>
    </Inline> : report && <p role="status">{report}</p>}
    {warnings.length > 0 && <Stack gap="content">
      <p role="status"><strong className={styles.warning}>Неполный индекс. </strong>
        В графе могут отсутствовать связи между вызовами и методами.</p>
      <details>
        <summary>Предупреждения ({warnings.length})</summary>
        <Stack gap="content">
          {warnings.map((message, index) => <p className={styles.note} key={index}>{message}</p>)}
        </Stack>
      </details>
    </Stack>}
  </>;
}
