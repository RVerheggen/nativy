// Mirrors src-tauri/src/models.rs (camelCase on the wire).

export type OS = "windows" | "macos" | "linux";

export interface AppOptions {
  useLocalFile: boolean;
  appVersion: string;
  title: string;
  width: number;
  height: number;
  minWidth: number;
  minHeight: number;
  fullscreen: boolean;
  maximize: boolean;
  alwaysOnTop: boolean;
  hideTitleBar: boolean;
  hideWindowDecorations: boolean;
  darkMode: boolean;
  zoom: number;
  showSystemTray: boolean;
  startToTray: boolean;
  /** Apps made from the runtime only. */
  launchAtLogin: boolean;
  /** Unpacked extension folders; Windows and macOS, runtime apps only. */
  extensions: string[];
  /** macOS, apps made from the runtime only. */
  titleBarFollowsPage: boolean;
  navigationButtons: boolean;
  hideDockIcon: boolean;
  hideOnClose: boolean | null;
  activationShortcut: string;
  multiWindow: boolean;
  multiInstance: boolean;
  newWindow: boolean;
  enableFind: boolean;
  disabledWebShortcuts: boolean;
  restoreLastUrl: boolean;
  safeDomain: string;
  internalUrlRegex: string;
  forceInternalNavigation: boolean;
  inject: string[];
  runScriptsEarly: boolean;
  downloadDir: string;
  incognito: boolean;
  passwordAutosave: boolean;
  basicAuth: boolean;
  camera: boolean;
  microphone: boolean;
  blockAds: boolean;
  blockTrackers: boolean;
  blockCookieNotices: boolean;
  blockChina: boolean;
  /** Sites where nothing is blocked, one per line or separated by commas. */
  blockingAllow: string;
  proxyUrl: string;
  userAgent: string;
  ignoreCertificateErrors: boolean;
  wasm: boolean;
  targets: string;
  multiArch: boolean;
  bundle: boolean;
  install: boolean;
  windowsToolchain: string;
  installerLanguage: string;
  debug: boolean;
}

export const DEFAULT_OPTIONS: AppOptions = {
  useLocalFile: false,
  appVersion: "1.0.0",
  title: "",
  width: 1200,
  height: 780,
  minWidth: 0,
  minHeight: 0,
  fullscreen: false,
  maximize: false,
  alwaysOnTop: false,
  hideTitleBar: false,
  hideWindowDecorations: false,
  darkMode: false,
  zoom: 100,
  showSystemTray: false,
  startToTray: false,
  launchAtLogin: false,
  extensions: [],
  titleBarFollowsPage: false,
  navigationButtons: false,
  hideDockIcon: false,
  hideOnClose: null,
  activationShortcut: "",
  multiWindow: false,
  multiInstance: false,
  newWindow: false,
  enableFind: false,
  disabledWebShortcuts: false,
  restoreLastUrl: true,
  safeDomain: "",
  internalUrlRegex: "",
  forceInternalNavigation: false,
  inject: [],
  runScriptsEarly: false,
  downloadDir: "",
  incognito: false,
  passwordAutosave: false,
  basicAuth: false,
  camera: false,
  microphone: false,
  blockAds: false,
  blockTrackers: false,
  blockCookieNotices: false,
  blockChina: false,
  blockingAllow: "",
  proxyUrl: "",
  userAgent: "",
  ignoreCertificateErrors: false,
  wasm: false,
  targets: "",
  multiArch: false,
  bundle: true,
  install: false,
  windowsToolchain: "",
  installerLanguage: "en-US",
  debug: false,
};

export type SourceKind = "web" | "local";
export type AppStatus = "draft" | "building" | "ready" | "failed" | "outdated";

export interface Artifact {
  path: string;
  sizeBytes: number;
  format: string;
}

export interface BuildFailure {
  code: string;
  message: string;
  hint: string | null;
}

export interface BuildRecord {
  startedAt: number;
  finishedAt: number | null;
  ok: boolean;
  cancelled: boolean;
  exitCode: number | null;
  warnings: string[];
  error: BuildFailure | null;
  command: string;
  /** Made from Nativy's runtime rather than built with pake-cli. */
  runtime?: boolean;
  /** That runtime's version. */
  runtimeVersion?: string;
}

/** Problems from the last start of an app made from the runtime. */
export interface AppProblems {
  error: string | null;
  warnings: string[];
}

/** What an unpacked extension may do, read from its manifest (`extensions.rs`). */
export interface ExtensionInfo {
  path: string;
  name: string;
  version: string;
  description: string;
  /** The sites it can read and change, in plain words. */
  sites: string[];
  /** What else it may do, in plain words. */
  permissions: string[];
}

/** A copy of the app still installed from an earlier pake-cli build. */
export interface OldCopy {
  /** What `removeOldCopy` takes. */
  id: string;
  kind: "msi" | "nsis" | "macApp" | "deb" | "rpm";
  name: string;
  location: string;
  /** Linux: the command that removes it, to run in a terminal. */
  command: string | null;
  needsAdmin: boolean;
}

export interface AppEntry {
  id: string;
  identifier: string;
  name: string;
  source: SourceKind;
  url: string;
  icon: string | null;
  iconOrigin: IconOrigin | null;
  options: AppOptions;
  customCss: string;
  customJs: string;
  status: AppStatus;
  lastBuild: BuildRecord | null;
  artifacts: Artifact[];
  outputDir: string | null;
  createdAt: number;
  updatedAt: number;
}

/** Where an app's icon comes from. `null` without an icon: the site's icon
 *  once a build fetches it, else the monogram. */
export type IconOrigin = "file" | "site" | "monogram";

/** A site's own icon, fetched from the site itself. */
export interface SiteIcon {
  path: string;
  /** Pixels; null for SVG (scales) or when the size is unknown. */
  size: number | null;
  host: string;
}

export interface AppInput {
  name: string;
  source: SourceKind;
  url: string;
  icon: string | null;
  iconOrigin: IconOrigin | null;
  options: AppOptions;
  customCss: string;
  customJs: string;
}

export type ThemePreference = "system" | "light" | "dark";
export type CliSource = "auto" | "global" | "npx" | "custom";

export interface Settings {
  theme: ThemePreference;
  outputDir: string | null;
  cliSource: CliSource;
  cliCustomPath: string;
  notifyOnComplete: boolean;
  useCnMirror: boolean;
  /** Give apps without an image the site's own icon. */
  siteIcons: boolean;
  /** Build every app with pake-cli instead of making it from the runtime. */
  buildWithPakeCli: boolean;
}

/** Whether Nativy makes `app` from its own runtime (no compiler) rather
 *  than building it with pake-cli. Mirrors `runtimeapp::pake_cli_reason`. */
export function madeFromRuntime(app: Pick<AppEntry, "source" | "options">, os: OS, settings: Settings): boolean {
  return ["windows", "macos", "linux"].includes(os) && !settings.buildWithPakeCli && !app.options.wasm && !app.options.debug;
}

/** Built with pake-cli, and made from the runtime when built again: Nativy
 *  offers to move it (REWRITE_PLAN.md section 9). Its sign-ins come along
 *  (`appdata::carry_over_profile`); its page then offers to remove the old copy. */
export function canMoveToRuntime(app: AppEntry, os: OS, settings: Settings): boolean {
  return !!app.lastBuild?.ok && !app.lastBuild.runtime && madeFromRuntime(app, os, settings);
}

export interface Snapshot {
  apps: AppEntry[];
  settings: Settings;
  platform: { os: OS; arch: string };
  defaultOutputDir: string;
  cacheDir: string;
  dataDir: string;
  version: string;
  pakeVersion: string;
  /** The runtime Nativy makes apps from. */
  runtimeVersion: string;
  building: { appId: string; startedAt: number } | null;
  /** Apps waiting to build, in order. */
  queue: string[];
}

export type Severity = "error" | "warning";

export interface FieldIssue {
  field: string;
  message: string;
  severity: Severity;
}

export interface BackendError {
  code: string;
  message: string;
  hint?: string;
  issues?: FieldIssue[];
}

export type CheckStatus = "ok" | "warning" | "missing";

export interface EnvCheck {
  id: string;
  label: string;
  status: CheckStatus;
  detail: string;
  hint: string | null;
  fix: string | null;
}

export interface EnvReport {
  checks: EnvCheck[];
  ready: boolean;
  cli: string;
}

export interface BuildLogEvent {
  appId: string;
  line: string;
}

export interface BuildFinishedEvent {
  app: AppEntry;
  ok: boolean;
  cancelled: boolean;
}

/** A build began, also one that waited in the queue. */
export interface BuildStartedEvent {
  app: AppEntry;
  startedAt: number;
}

export interface BuildQueueEvent {
  queue: string[];
}

export function isBackendError(value: unknown): value is BackendError {
  return typeof value === "object" && value !== null && "code" in value && "message" in value;
}

export function errorMessage(value: unknown): string {
  if (isBackendError(value)) return value.hint ? `${value.message} ${value.hint}` : value.message;
  if (value instanceof Error) return value.message;
  return String(value);
}
