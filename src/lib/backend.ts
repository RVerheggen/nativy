import type {
  AppEntry,
  AppInput,
  BuildFinishedEvent,
  BuildLogEvent,
  EnvReport,
  FieldIssue,
  Settings,
  Snapshot,
} from "./types";

export type Unlisten = () => void;

export type FileFilter = { name: string; extensions: string[] };

/** Everything the UI needs from the host. Implemented by the Tauri bridge
 *  and by an in-browser mock, so the UI also runs in plain Vite. */
export interface Backend {
  readonly kind: "tauri" | "mock";
  getSnapshot(): Promise<Snapshot>;
  validateApp(input: AppInput, id: string | null): Promise<FieldIssue[]>;
  createApp(input: AppInput): Promise<AppEntry>;
  updateApp(id: string, input: AppInput): Promise<AppEntry>;
  deleteApp(id: string, removeOutputs: boolean, resetData: boolean): Promise<void>;
  buildApp(id: string): Promise<AppEntry>;
  cancelBuild(): Promise<void>;
  launchApp(id: string): Promise<void>;
  revealApp(id: string): Promise<void>;
  revealPath(which: "output" | "data" | "cache"): Promise<void>;
  readBuildLog(id: string): Promise<string>;
  updateSettings(settings: Settings): Promise<Settings>;
  checkEnvironment(): Promise<EnvReport>;
  clearBuildLock(): Promise<void>;
  getCacheSize(): Promise<number>;
  clearBuildCache(): Promise<void>;
  appDataPaths(id: string): Promise<string[]>;
  resetAppData(id: string): Promise<string[]>;
  readIconPreview(path: string): Promise<string>;
  /** URL the webview can display for an icon in Nativy's icon store. */
  iconUrl(path: string): string;
  pickFile(filters: FileFilter[], title: string): Promise<string | null>;
  pickFiles(filters: FileFilter[], title: string): Promise<string[]>;
  pickFolder(title: string): Promise<string | null>;
  openUrl(url: string): Promise<void>;
  setWindowTheme(theme: "light" | "dark" | null): Promise<void>;
  onBuildLog(cb: (e: BuildLogEvent) => void): Promise<Unlisten>;
  onBuildFinished(cb: (e: BuildFinishedEvent) => void): Promise<Unlisten>;
}

export const isTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

let instance: Promise<Backend> | null = null;

/** The backend for this environment, loaded once. */
export function getBackend(): Promise<Backend> {
  instance ??= isTauri()
    ? import("./tauriBackend").then((m) => m.createTauriBackend())
    : import("./mockBackend").then((m) => m.createMockBackend());
  return instance;
}
