// App updates: periodic checks, the install flow and the "updated" notice.

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useToast } from "../components/overlays";
import type { UpdateInfo } from "./backend";
import { changelogUrl, compareVersions } from "./changelog";
import { useStore } from "./store";
import { errorMessage } from "./types";

const FIRST_CHECK_MS = 5_000;
const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;
const VERSION_KEY = "nativy.version";

export type CheckState =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "current"; at: number }
  | { phase: "available"; info: UpdateInfo; at: number }
  | { phase: "error"; message: string; at: number };

export type InstallState =
  | { phase: "idle" }
  | { phase: "download"; percent: number | null }
  | { phase: "install" }
  | { phase: "error"; message: string };

interface UpdatesValue {
  check: CheckState;
  install: InstallState;
  /** The available update, if any (kept while a later check is running). */
  available: UpdateInfo | null;
  dialogOpen: boolean;
  checkNow(): Promise<void>;
  openDialog(): void;
  closeDialog(): void;
  installNow(): Promise<void>;
}

const UpdatesContext = createContext<UpdatesValue | null>(null);

export function useUpdates(): UpdatesValue {
  const v = useContext(UpdatesContext);
  if (!v) throw new Error("useUpdates outside UpdateProvider");
  return v;
}

export function UpdateProvider({ children }: { children: ReactNode }) {
  const { backend, snapshot } = useStore();
  const toast = useToast();
  const [check, setCheck] = useState<CheckState>({ phase: "idle" });
  const [available, setAvailable] = useState<UpdateInfo | null>(null);
  const [install, setInstall] = useState<InstallState>({ phase: "idle" });
  const [dialogOpen, setDialogOpen] = useState(false);
  const running = useRef(false);

  const checkNow = useCallback(async () => {
    if (running.current) return;
    running.current = true;
    setCheck({ phase: "checking" });
    try {
      const info = await backend.checkForUpdate();
      setAvailable(info);
      setCheck(info ? { phase: "available", info, at: Date.now() } : { phase: "current", at: Date.now() });
    } catch (e) {
      setCheck({ phase: "error", message: errorMessage(e), at: Date.now() });
    } finally {
      running.current = false;
    }
  }, [backend]);

  // Quietly check a few seconds after start, then every few hours.
  useEffect(() => {
    const first = setTimeout(() => void checkNow(), FIRST_CHECK_MS);
    const every = setInterval(() => void checkNow(), CHECK_EVERY_MS);
    return () => {
      clearTimeout(first);
      clearInterval(every);
    };
  }, [checkNow]);

  // First start after an update: say so, and bring the window forward
  // (Windows reopens it behind other windows after the installer).
  useEffect(() => {
    if (backend.kind !== "tauri") return;
    const current = snapshot.version;
    const previous = localStorage.getItem(VERSION_KEY);
    localStorage.setItem(VERSION_KEY, current);
    if (previous && compareVersions(current, previous) > 0) {
      void backend.bringToFront().catch(() => {});
      toast({
        tone: "success",
        title: `Updated to Nativy ${current}`,
        text: `You were on ${previous}.`,
        action: { label: "What's new", onClick: () => void backend.openUrl(changelogUrl(current)).catch(() => {}) },
      });
    }
    // Once per start.
  }, []);

  const installNow = useCallback(async () => {
    if (snapshot.building) {
      setInstall({ phase: "error", message: "Finish or cancel the running build first." });
      return;
    }
    setInstall({ phase: "download", percent: null });
    try {
      await backend.installUpdate((percent, phase) =>
        setInstall(phase === "install" ? { phase: "install" } : { phase: "download", percent }),
      );
    } catch (e) {
      setInstall({ phase: "error", message: errorMessage(e) });
    }
  }, [backend, snapshot.building]);

  const value = useMemo<UpdatesValue>(
    () => ({
      check,
      install,
      available,
      dialogOpen,
      checkNow,
      openDialog: () => {
        setInstall((s) => (s.phase === "error" ? { phase: "idle" } : s));
        setDialogOpen(true);
      },
      closeDialog: () => setDialogOpen(false),
      installNow,
    }),
    [check, install, available, dialogOpen, checkNow, installNow],
  );

  return <UpdatesContext.Provider value={value}>{children}</UpdatesContext.Provider>;
}
