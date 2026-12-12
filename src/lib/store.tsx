// Application state, separate from presentation: the snapshot from the
// backend, live build logs, navigation and the editor dialog.

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type MutableRefObject, type ReactNode } from "react";
import { getBackend, type Backend } from "./backend";
import type { AppEntry, AppInput, Settings, Snapshot } from "./types";
import { errorMessage } from "./types";
import { renderMonogram } from "./monogram";
import { useToast } from "../components/overlays";

export type Route = { name: "apps" } | { name: "app"; id: string } | { name: "settings" } | { name: "about" };
/** `imported`: the editor opens filled in from a `.nativy` file, to review. */
export type EditorState = { mode: "create"; imported?: { input: AppInput; file: string } } | { mode: "edit"; id: string } | null;

interface Store {
  backend: Backend;
  snapshot: Snapshot;
  route: Route;
  navigate: (r: Route) => void;
  editor: EditorState;
  openEditor: (e: EditorState) => void;
  /** Whether the open editor holds changes not saved yet (set by the editor). */
  editorDirty: MutableRefObject<boolean>;
  /** Live log lines per app since Nativy started (the full log is on disk). */
  liveLogs: Record<string, string[]>;
  createApp: (input: AppInput, build: boolean) => Promise<AppEntry>;
  updateApp: (id: string, input: AppInput) => Promise<AppEntry>;
  deleteApp: (id: string, removeOutputs: boolean, resetData: boolean) => Promise<void>;
  buildApp: (id: string) => Promise<void>;
  /** Stop `id`'s build or take it out of the queue; without an id, stop
   *  the running build. */
  cancelBuild: (id: string) => Promise<void>;
  launchApp: (id: string) => Promise<void>;
  revealApp: (id: string) => Promise<void>;
  saveSettings: (s: Settings) => Promise<void>;
}

const StoreContext = createContext<Store | null>(null);

export function useStore(): Store {
  const s = useContext(StoreContext);
  if (!s) throw new Error("useStore outside StoreProvider");
  return s;
}

const MAX_LIVE_LINES = 4000;

export function StoreProvider({ children, fallback }: { children: ReactNode; fallback: (error: string | null) => ReactNode }) {
  const toast = useToast();
  const [backend, setBackend] = useState<Backend | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [route, setRoute] = useState<Route>({ name: "apps" });
  const [editor, setEditor] = useState<EditorState>(null);
  const [liveLogs, setLiveLogs] = useState<Record<string, string[]>>({});
  const pending = useRef<Record<string, string[]>>({});
  const editorDirty = useRef(false);

  useEffect(() => {
    let cancelled = false;
    getBackend()
      .then(async (b) => {
        const snap = await b.getSnapshot();
        if (!cancelled) {
          setBackend(b);
          setSnapshot(snap);
        }
      })
      .catch((e) => !cancelled && setLoadError(errorMessage(e)));
    return () => {
      cancelled = true;
    };
  }, []);

  const replaceApp = useCallback((app: AppEntry) => {
    setSnapshot((s) => (s ? { ...s, apps: s.apps.map((a) => (a.id === app.id ? app : a)) } : s));
  }, []);

  // Build events. Log lines are batched per animation frame.
  useEffect(() => {
    if (!backend) return;
    let frame = 0;
    const flush = () => {
      frame = 0;
      const batch = pending.current;
      pending.current = {};
      setLiveLogs((logs) => {
        const next = { ...logs };
        for (const [id, lines] of Object.entries(batch)) next[id] = [...(next[id] ?? []), ...lines].slice(-MAX_LIVE_LINES);
        return next;
      });
    };
    const offs = [
      backend.onBuildLog((e) => {
        (pending.current[e.appId] ??= []).push(e.line);
        if (!frame) frame = requestAnimationFrame(flush);
      }),
      backend.onBuildStarted((e) => {
        replaceApp(e.app);
        setLiveLogs((l) => ({ ...l, [e.app.id]: [] }));
        setSnapshot((s) => (s ? { ...s, building: { appId: e.app.id, startedAt: e.startedAt } } : s));
      }),
      backend.onBuildQueue((e) => setSnapshot((s) => (s ? { ...s, queue: e.queue } : s))),
      backend.onBuildFinished((e) => {
        replaceApp(e.app);
        setSnapshot((s) => (s ? { ...s, building: s.building?.appId === e.app.id ? null : s.building } : s));
        if (e.cancelled) toast({ tone: "info", title: `Build of ${e.app.name} cancelled` });
        else if (e.ok)
          toast({
            tone: "success",
            title: `${e.app.name} is ready`,
            text: "The desktop app was built.",
            action: { label: "Launch", onClick: () => void backend.launchApp(e.app.id).catch(() => {}) },
          });
        else
          toast({
            tone: "error",
            title: `${e.app.name} failed to build`,
            text: e.app.lastBuild?.error?.message ?? "See the build log.",
          });
      }),
    ];
    return () => {
      if (frame) cancelAnimationFrame(frame);
      offs.forEach((p) => void p.then((off) => off()));
    };
  }, [backend, replaceApp, toast]);

  const store = useMemo<Store | null>(() => {
    if (!backend || !snapshot) return null;
    const report = (title: string) => (e: unknown) => {
      toast({ tone: "error", title, text: errorMessage(e) });
      throw e;
    };
    const buildApp = async (id: string, entry?: AppEntry) => {
      // Without an icon the build may get the site's; if not, this monogram.
      const known = entry ?? snapshot.apps.find((a) => a.id === id);
      const monogram = known && !known.icon ? await renderMonogram(known.name).catch(() => undefined) : undefined;
      const app = await backend.buildApp(id, monogram).catch(report("Could not start the build"));
      replaceApp(app);
      // The started and queue events update the snapshot. Waiting changes
      // nothing else on screen, so say so.
      const running = snapshot.building && snapshot.building.appId !== id ? snapshot.apps.find((a) => a.id === snapshot.building?.appId) : undefined;
      if (running && !snapshot.queue.includes(id))
        toast({ tone: "info", title: `${app.name} is queued`, text: `It builds after ${running.name}${snapshot.queue.length ? " and the apps before it" : ""}.` });
    };
    return {
      backend,
      snapshot,
      route,
      navigate: setRoute,
      editor,
      openEditor: setEditor,
      editorDirty,
      liveLogs,
      async createApp(input, build) {
        const app = await backend.createApp(input);
        setSnapshot((s) => (s ? { ...s, apps: [...s.apps, app] } : s));
        if (build) await buildApp(app.id, app).catch(() => {});
        return app;
      },
      async updateApp(id, input) {
        const app = await backend.updateApp(id, input);
        replaceApp(app);
        return app;
      },
      async deleteApp(id, removeOutputs, resetData) {
        await backend.deleteApp(id, removeOutputs, resetData);
        setSnapshot((s) => (s ? { ...s, apps: s.apps.filter((a) => a.id !== id) } : s));
        setRoute({ name: "apps" });
      },
      buildApp,
      async cancelBuild(id) {
        await backend.cancelBuild(id).catch(report("Could not cancel the build"));
      },
      async launchApp(id) {
        await backend.launchApp(id).catch(report("Could not launch the app"));
      },
      async revealApp(id) {
        await backend.revealApp(id).catch(report("Could not show the build output"));
      },
      async saveSettings(settings) {
        const saved = await backend.updateSettings(settings).catch(report("Could not save settings"));
        setSnapshot((s) => (s ? { ...s, settings: saved } : s));
      },
    };
  }, [backend, snapshot, route, editor, liveLogs, replaceApp, toast]);

  if (!store) return <>{fallback(loadError)}</>;
  return <StoreContext.Provider value={store}>{children}</StoreContext.Provider>;
}
