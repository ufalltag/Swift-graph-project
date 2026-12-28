//
//  WorkspaceSession.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { createContext, useContext, useLayoutEffect, useMemo, useReducer, useState, type ReactNode } from "react";

type Project = { project: string; snapshot: number };
export type Session = Project & { generation: number };
const SessionContext = createContext<{ session: Session; open: (project: Project) => void } | null>(null);

export function WorkspaceSession({ initial, children }: { initial: Project; children: ReactNode }) {
  const [session, open] = useReducer((previous: Session, next: Project) =>
    ({ ...next, generation: previous.generation + 1 }), { ...initial, generation: 0 });

  // Even reopening the same database and snapshot starts a new lifetime for local IDs.
  return <SessionContext.Provider key={session.generation} value={{session, open}}>
    {children}
  </SessionContext.Provider>;
}

export function useSession() {
  const context = useContext(SessionContext);
  if (!context) throw new Error("WorkspaceSession is missing");
  return context;
}

type Result<T> = { status: "loading" } | { status: "ready"; data: T } | { status: "error"; error: unknown };
type Reader<T> = (session: Session, key: string, signal: AbortSignal) => Promise<T>;

// Pass a stable reader and a key identifying the requested entry or selection.
export function useSessionQuery<T>(key: string, read: Reader<T>) {
  const { session } = useSession();
  const [attempt, retry] = useReducer((n: number) => n + 1, 0);
  const request = useMemo(() => ({ session, key, read, attempt }), [session, key, read, attempt]);
  const [response, setResponse] = useState<{ request: typeof request; result: Result<T> }>();

  useLayoutEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    function accept(result: Result<T>) {
      if (!signal.aborted) setResponse({ request, result });
    }
    async function run() {
      try {
        const data = await request.read(request.session, request.key, signal);
        accept({ status: "ready", data });
      } catch (error) {
        accept({ status: "error", error });
      }
    }
    void run();
    return () => controller.abort();
  }, [request]);

  const result: Result<T> = response?.request === request ? response.result : { status: "loading" };
  return { result, retry };
}
