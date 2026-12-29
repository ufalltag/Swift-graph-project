//
//  AnalysisResult.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { useId, useRef } from "react";
import { Button } from "../../design-system/controls";
import { Inline, Stack } from "../../design-system/layout";
import styles from "./AnalysisResult.module.css";

export function AnalysisWarnings({ warnings, error }: { warnings: string[]; error: string }) {
  const panel = useRef<HTMLDialogElement>(null);
  const title = useId();
  if (!warnings.length && !error) return null;
  return <>
    <Button className={styles.warning} aria-haspopup="dialog" onClick={() => panel.current?.showModal()}>
      Предупреждения ({warnings.length + Number(!!error)})
    </Button>
    <dialog ref={panel} className={styles.panel} aria-labelledby={title}>
      <Stack>
        <Inline className={styles.heading}>
          <h2 id={title}>Предупреждения анализа</h2>
          <Button onClick={() => panel.current?.close()}>Закрыть</Button>
        </Inline>
        {error && <p>{error}</p>}
        {warnings.length > 0 && <>
          <p>Неполный индекс. В графе могут отсутствовать связи между вызовами и методами.</p>
          {warnings.map((message, index) => <p className={styles.detail} key={index}>{message}</p>)}
        </>}
      </Stack>
    </dialog>
  </>;
}

export function EmptyResult({ close }: { close: () => void }) {
  return <Stack className={styles.empty}>
    <h2>Сценарии не найдены</h2>
    <p role="status">Анализатор не нашёл событий, с которых начинается сценарий. Проверьте, что выбрана папка приложения с исходным кодом Swift.</p>
    <Inline><Button className={styles.action} onClick={close}>Вернуться к выбору папки</Button></Inline>
  </Stack>;
}
