import type {
  AppEntry,
  AppInput,
  AppProblems,
  BuildFinishedEvent,
  BuildLogEvent,
  BuildQueueEvent,
  BuildStartedEvent,
  EnvReport,
  ExtensionInfo,
  FieldIssue,
  OldCopy,
  Settings,
  SiteIcon,
  Snapshot,
} from "./types";

export type Unlisten = () => void;

export type FileFilter = { name: string; extensions: string[] };

/** A newer Nativy release found by the updater. */
export interface UpdateInfo {
  version: string;
  currentVersion: string;
  date: string | null;
}

/** Everything the UI needs from the host. Implemented by the Tauri bridge
 *  and by an in-browser mock, so the UI also runs in plain Vite. */
export interface Backend {
  readonly kind: "tauri" | "mock";
  getSnapshot(): Promise<Snapshot>;
  validateApp(input: AppInput, id: string | null): Promise<FieldIssue[]>;
  createApp(input: AppInput): Promise<AppEntry>;
  updateApp(id: string, input: AppInput): Promise<AppEntry>;
  deleteApp(id: string, removeOutputs: boolean, resetData: boolean): Promise<void>;
  /** Build an app: right away, or after the builds queued before it.
   *  `monogram` (PNG, base64) is the icon for an app that has none and gets
   *  no site icon. */
  buildApp(id: string, monogram?: string): Promise<AppEntry>;
  /** Fetch a site's own icon (never from logo services) for the editor. */
  fetchSiteIcon(url: string): Promise<SiteIcon>;
  /** Stop `id`'s build, or take it out of the queue. Without an id, stop
   *  the running build. */
  cancelBuild(id?: string): Promise<void>;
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
  appProblems(id: string): Promise<AppProblems>;
  oldCopies(id: string): Promise<OldCopy[]>;
  /** What the unpacked extension in `path` may do; refuses a folder without a manifest. */
  readExtension(path: string): Promise<ExtensionInfo>;
  removeOldCopy(id: string, copy: string): Promise<void>;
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
  onBuildStarted(cb: (e: BuildStartedEvent) => void): Promise<Unlisten>;
  onBuildQueue(cb: (e: BuildQueueEvent) => void): Promise<Unlisten>;
  /** Ask the release feed for a newer version. */
  checkForUpdate(): Promise<UpdateInfo | null>;
  /** Download and verify the update found by the last check, then install
   *  it and restart. `percent` is null while the size is unknown. */
  installUpdate(onProgress: (percent: number | null, phase: "download" | "install") => void): Promise<void>;
  /** CHANGELOG.md as published with `version`. */
  appChangelog(version: string): Promise<string>;
  /** Raise and focus the main window (after an update restart). */
  bringToFront(): Promise<void>;
  /** The user tried to close or quit Nativy while a build runs; Nativy
   *  stayed open and asks first. */
  onQuitRequested(cb: () => void): Promise<Unlisten>;
  /** Stop the running build properly, then quit Nativy. */
  quitApp(): Promise<void>;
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
