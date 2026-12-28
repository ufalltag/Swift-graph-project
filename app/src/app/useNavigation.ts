//
//  useNavigation.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { useLayoutEffect, useReducer, useRef } from "react";

type Selection =
  | { step: string; node?: string; edge?: number }
  | { step?: string; node: string; edge?: number }
  | { step?: string; node?: string; edge: number };
type Camera = { x: number; y: number; zoom: number };
type View = {
  expanded: readonly string[];
  scrollTop: number;
  camera: Camera;
  focus?: string;
};
type Page = {
  entry: string;
  mode: "steps" | "graph";
  selection?: Selection;
  view: View;
};
type Navigation = { current: Page; history: readonly Page[]; revision: number };
type Action =
  | { type: "select"; selection?: Selection }
  | { type: "toggle"; branch: string }
  | { type: "visit"; entry: string; mode: Page["mode"]; view: View }
  | { type: "back" };

function firstPage(entry: string): Page {
  return { entry, mode: "steps", view: { expanded: [], scrollTop: 0, camera: { x: 0, y: 0, zoom: 1 } } };
}

function reduce(state: Navigation, action: Action): Navigation {
  const { current, history, revision } = state;
  switch (action.type) {
    case "select":
      return { ...state, current: { ...current, selection: action.selection } };
    case "toggle": {
      const ids = current.view.expanded;
      const expanded = ids.includes(action.branch)
        ? ids.filter(id => id !== action.branch) : [...ids, action.branch];
      return { ...state, current: { ...current, view: { ...current.view, expanded } } };
    }
    case "visit": {
      if (current.entry === action.entry && current.mode === action.mode) return state;
      const saved = { ...current, view: action.view };
      const next = current.entry === action.entry ? saved : firstPage(action.entry);
      return { current: { ...next, mode: action.mode }, history: [...history.slice(-49), saved], revision: revision + 1 };
    }
    case "back": {
      const previous = history.at(-1);
      return previous ? { current: previous, history: history.slice(0,-1), revision: revision + 1 } : state;
    }
  }
}

export function useNavigation(initialEntry: string) {
  const [state, dispatch] = useReducer(reduce, initialEntry, entry => ({
    current: firstPage(entry), history: [], revision: 0,
  }));
  return {
    ...state,
    select: (selection?: Selection) => dispatch({ type: "select", selection }),
    toggle: (branch: string) => dispatch({ type: "toggle", branch }),
    visit: (entry: string, mode: Page["mode"], view: View) => dispatch({ type: "visit", entry, mode, view }),
    back: () => dispatch({ type: "back" }),
  };
}

// Read the live viewport only at a navigation boundary. Panning and scrolling
// never dispatch navigation actions or append entries to history.
export function useWorkspaceView(nav: ReturnType<typeof useNavigation>, ready: boolean) {
  const { current, revision } = nav;
  const documentRef = useRef<HTMLDivElement>(null);
  const camera = useRef(current.view.camera);
  const restored = useRef(-1);
  const lastFocus = useRef<string | undefined>(undefined);

  // The navigation button has already taken focus by the time its click runs.
  useLayoutEffect(() => {
    const area = documentRef.current;
    if (!area) return;
    function remember(event: FocusEvent) {
      if (event.target instanceof HTMLElement && event.target.dataset.focus) {
        lastFocus.current = event.target.dataset.focus;
      }
    }
    area.addEventListener("focusin", remember);
    return () => area.removeEventListener("focusin", remember);
  }, []);

  useLayoutEffect(() => {
    const area = documentRef.current;
    if (!area || !ready || restored.current === revision) return;
    restored.current = revision;
    camera.current = current.view.camera;
    area.scrollTop = current.mode === "steps" ? current.view.scrollTop : 0;
    lastFocus.current = current.view.focus;
    if (current.mode === "steps" && current.view.focus) {
      area.querySelector<HTMLElement>(`[data-focus="${CSS.escape(current.view.focus)}"]`)
        ?.focus({ preventScroll: true });
    }
  }, [current, revision, ready]);

  function visit(entry: string, mode: Page["mode"] = "steps") {
    const area = documentRef.current;
    const view = { ...current.view, camera: ready ? { ...camera.current } : current.view.camera };
    if (area && ready) {
      if (current.mode === "steps") view.scrollTop = area.scrollTop;
      view.focus = lastFocus.current ?? current.selection?.step;
    }
    nav.visit(entry, mode, view);
  }
  return {
    documentRef, visit,
    rememberCamera: (position: Camera) => { camera.current = position; },
  };
}
