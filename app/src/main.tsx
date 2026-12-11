//
//  main.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import React from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import "./style.css";

type AnalysisResult = {
  version: number;
  methodName?: string;
  diagnostic?: string;
};

function App() {
  const [result, setResult] = useState<AnalysisResult | null>(null);
  const [busy, setBusy] = useState(false);

  async function analyze() {
    setBusy(true);
    setResult(null);
    try {
      setResult(await invoke<AnalysisResult>("analyze_sample"));
    } catch (error) {
      setResult({ version: 1, diagnostic: String(error) });
    } finally {
      setBusy(false);
    }
  }

  return (
    <main>
      <h1>Swift Graph</h1>
      <p>Проверка связи с анализатором на BridgeSample.swift</p>
      <button type="button" onClick={analyze} disabled={busy}>
        {busy ? "Анализ…" : "Проверить метод"}
      </button>
      <output aria-live="polite">
        {result?.methodName && <span>Метод: <strong>{result.methodName}</strong></span>}
        {result?.diagnostic && <span>Диагностика: {result.diagnostic}</span>}
      </output>
    </main>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(<App />);
