// In-browser stand-in for the Rust backend, so the UI runs in plain Vite
// (`npm run dev`). State lives in localStorage; builds are simulated.
// Add `?empty` to the URL to start with an empty library, `?reset` to clear,
// `?showcase` for the tidy library the README screenshots show.

import type { Backend, Unlisten } from "./backend";
import type {
  AppEntry,
  AppInput,
  BackendError,
  BuildFinishedEvent,
  BuildLogEvent,
  BuildQueueEvent,
  BuildStartedEvent,
  IconOrigin,
  OS,
  Settings,
  SiteIcon,
  Snapshot,
} from "./types";
import { DEFAULT_OPTIONS } from "./types";
import { checkInput, normalizeWebUrl } from "./validation";
import { version as NATIVY_VERSION } from "../../package.json";

const RUNTIME_VERSION = "0.1.0+bf5f7bf7";

const KEY = "nativy.mock.v1";
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

function detectOs(): OS {
  const p = navigator.userAgent.toLowerCase();
  if (p.includes("mac")) return "macos";
  if (p.includes("linux")) return "linux";
  return "windows";
}

const DEFAULT_SETTINGS: Settings = {
  theme: "system",
  notifyOnComplete: true,
  siteIcons: true,
};

/** Where an app's icon comes from, as the Rust backend works it out. */
function originOf(input: AppInput): IconOrigin | null {
  if (input.icon) return input.iconOrigin === "site" ? "site" : "file";
  return input.iconOrigin === "monogram" ? "monogram" : null;
}

/** A stand-in for a site's own icon: a coloured disc with the host's first
 *  letter. Hosts containing "noicon" or "example" have none. */
async function mockSiteIcon(url: string): Promise<SiteIcon | null> {
  await delay(700);
  let host = "";
  try {
    host = new URL(/^https?:/i.test(url) ? url : `https://${url}`).hostname.replace(/^www\./, "");
  } catch {
    return null;
  }
  if (!host || /noicon|example/.test(host)) return null;
  let h = 0;
  for (const ch of host) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  const hue = h % 360;
  const letter = (host[0] ?? "?").toUpperCase();
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="30" fill="hsl(${hue} 70% 45%)"/><text x="32" y="43" font-family="system-ui,sans-serif" font-size="30" font-weight="700" text-anchor="middle" fill="#fff">${letter}</text></svg>`;
  return { path: `data:image/svg+xml;base64,${btoa(svg)}`, size: null, host };
}

function demoApps(os: OS): AppEntry[] {
  const now = Date.now();
  const ext = os === "windows" ? "msi" : os === "macos" ? "dmg" : "deb";
  const base = (name: string, url: string, i: number): AppEntry => ({
    id: `demo${i}0000000000000`.slice(0, 16),
    identifier: `app.nativy.a${(0xabc000 + i).toString(16)}`,
    name,
    source: "web",
    url,
    icon: null,
    iconOrigin: null,
    options: { ...DEFAULT_OPTIONS },
    customCss: "",
    customJs: "",
    status: "draft",
    lastBuild: null,
    artifacts: [],
    outputDir: null,
    createdAt: now - i * 86_400_000,
    updatedAt: now - i * 86_400_000,
  });
  const ready = (a: AppEntry): AppEntry => ({
    ...a,
    status: "ready",
    outputDir: `~/Documents/Nativy/${a.name.toLowerCase()}-${a.id.slice(0, 6)}/build-${now}`,
    artifacts: [
      { path: `${a.name}.${ext}`, sizeBytes: 3_900_000, format: ext },
      { path: os === "windows" ? `${a.name}.exe` : `${a.name}-binary`, sizeBytes: 9_200_000, format: "binary" },
    ],
    lastBuild: { startedAt: now - 3_600_000, finishedAt: now - 3_480_000, ok: true, cancelled: false, exitCode: 0, warnings: [], error: null, command: "npx --yes pake-cli@3.21.0 --config … --json" },
  });
  return [
    ready(base("Tasks", "https://tasks.example.com/", 1)),
    { ...ready(base("Whiteboard", "https://board.example.net/", 2)), status: "outdated" },
    // Made from an older runtime: the Applications page offers Update apps.
    (() => {
      const app = ready(base("Mail", "https://mail.example.org/", 5));
      return { ...app, lastBuild: app.lastBuild && { ...app.lastBuild, command: "nativy-runtime", runtime: true, runtimeVersion: "0.1.0+3c9d01ae" } };
    })(),
    {
      ...base("Notes", "https://notes.example.com/", 3),
      status: "failed",
      lastBuild: {
        startedAt: now - 7_200_000, finishedAt: now - 7_199_600, ok: false, cancelled: false, exitCode: 1, warnings: [],
        error: { code: "RUNTIME_APP_FAILED", message: "cannot install Notes: Access is denied. (os error 5)", hint: null },
        command: "Made from Nativy's runtime", runtime: true, runtimeVersion: RUNTIME_VERSION,
      },
    },
    base("Calendar", "https://calendar.example.com/", 4),
  ];
}

/** The README screenshots' library (`?showcase`, `npm run screenshots`):
 *  every app made from the current runtime, each with a simple drawn icon. */
function showcaseApps(os: OS): AppEntry[] {
  const now = Date.now();
  const icon = (fill: string, body: string) =>
    `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="4" y="4" width="56" height="56" rx="15" fill="${fill}"/><g fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round">${body}</g></svg>`)}`;
  const apps: [string, string, string, string][] = [
    ["Mail", "https://mail.example.org/", "#2563eb", `<rect x="16" y="20" width="32" height="24" rx="3"/><path d="M17 22l15 11 15-11"/>`],
    ["Calendar", "https://calendar.example.com/", "#e5484d", `<rect x="16" y="18" width="32" height="28" rx="3"/><path d="M16 27h32M25 14v8M39 14v8"/>`],
    ["Tasks", "https://tasks.example.com/", "#16a34a", `<path d="M20 33l8 8 16-17"/>`],
    ["Notes", "https://notes.example.com/", "#f59e0b", `<path d="M21 22h22M21 32h22M21 42h13"/>`],
    ["Music", "https://music.example.net/", "#f97316", `<path d="M28 42V21l16-4v21"/><circle cx="24" cy="42" r="4"/><circle cx="40" cy="38" r="4"/>`],
    ["Whiteboard", "https://board.example.net/", "#0d9488", `<path d="M17 40c5-9 9-13 13-7s8 3 17-9"/>`],
  ];
  return apps.map(([name, url, fill, body], i) => {
    const identifier = `app.nativy.a${(0xabc100 + i).toString(16)}`;
    const exe = os === "windows" ? `C:\\Users\\you\\AppData\\Local\\Programs\\${identifier}\\${name}.exe` : os === "macos" ? `/Users/you/Applications/${name}.app` : `/home/you/.local/share/nativy/apps/${identifier}/${name}`;
    const made = now - (i + 1) * 5_400_000;
    return {
      id: `show${i}000000000000`.slice(0, 16),
      identifier,
      name,
      source: "web",
      url,
      icon: icon(fill, body),
      iconOrigin: "file",
      options: { ...DEFAULT_OPTIONS, blockAds: i < 2 },
      customCss: "",
      customJs: "",
      status: "ready",
      lastBuild: { startedAt: made, finishedAt: made + 412, ok: true, cancelled: false, exitCode: 0, warnings: [], error: null, command: "Made from Nativy's runtime", runtime: true, runtimeVersion: RUNTIME_VERSION },
      artifacts: [{ path: exe, sizeBytes: 11_307_008, format: "binary" }],
      outputDir: exe.replace(/[\\/][^\\/]*$/, ""),
      createdAt: now - (i + 2) * 86_400_000,
      updatedAt: made,
    };
  });
}

interface MockState {
  apps: AppEntry[];
  settings: Settings;
  logs: Record<string, string>;
}

export function createMockBackend(): Backend {
  const os = detectOs();
  const params = new URLSearchParams(location.search);
  const removedCopies = new Set<string>();
  if (params.has("reset") || params.has("empty") || params.has("showcase")) localStorage.removeItem(KEY);
  let state: MockState = (() => {
    try {
      const raw = localStorage.getItem(KEY);
      if (raw) {
        const saved = JSON.parse(raw) as MockState;
        return { ...saved, settings: { ...DEFAULT_SETTINGS, ...saved.settings } };
      }
    } catch {
      /* fall through */
    }
    return { apps: params.has("empty") ? [] : params.has("showcase") ? showcaseApps(os) : demoApps(os), settings: DEFAULT_SETTINGS, logs: {} };
  })();
  const save = () => localStorage.setItem(KEY, JSON.stringify(state));
  save();

  const logListeners = new Set<(e: BuildLogEvent) => void>();
  const doneListeners = new Set<(e: BuildFinishedEvent) => void>();
  const startListeners = new Set<(e: BuildStartedEvent) => void>();
  const queueListeners = new Set<(e: BuildQueueEvent) => void>();
  let building: { appId: string; startedAt: number; cancelled: boolean } | null = null;
  // As the Rust backend: one build at a time, the rest wait in line.
  let queue: string[] = [];
  let pumping = false;
  const setQueue = (next: string[]) => {
    queue = next;
    queueListeners.forEach((l) => l({ queue }));
  };

  const fail = (code: string, message: string, extra: Partial<BackendError> = {}): never => {
    throw { code, message, ...extra } satisfies BackendError;
  };
  const find = (id: string) => state.apps.find((a) => a.id === id) ?? fail("NOT_FOUND", `No application with id "${id}" exists.`);
  const patch = (id: string, f: (a: AppEntry) => AppEntry) => {
    state = { ...state, apps: state.apps.map((a) => (a.id === id ? f(a) : a)) };
    save();
    return find(id);
  };
  const validate = (input: AppInput, id: string | null) => {
    const issues = checkInput(input, os, state.apps, id);
    const first = issues.find((i) => i.severity === "error");
    if (first) fail("INVALID_INPUT", first.message, { issues });
  };
  const normUrl = (input: AppInput) => {
    if (input.source !== "web") return input.url.trim();
    const r = normalizeWebUrl(input.url);
    return "url" in r ? r.url : input.url;
  };

  // Making an app from the runtime: a second, Nativy's own lines only.
  async function simulateRuntimeBuild(app: AppEntry) {
    const startedAt = building?.startedAt ?? Date.now();
    const fails = app.url.includes("fail");
    const exe = os === "windows" ? `C:\\Users\\you\\AppData\\Local\\Programs\\${app.identifier}\\${app.name}.exe` : os === "macos" ? `/Users/you/Applications/${app.name}.app` : `/home/you/.local/share/nativy/apps/${app.identifier}/${app.name}`;
    const lines = [
      `Nativy log for ${app.name}`,
      `Made from Nativy's runtime (nativy-runtime ${RUNTIME_VERSION})`,
      "",
      app.icon ? "[nativy] Icon: the site's own icon, from " + new URL(app.url).host + ", 192x192." : "[nativy] Icon: none found (the site has no icon), using the monogram.",
      ...(fails
        ? ["[nativy] Could not make the app: cannot install " + exe + ": Access is denied. (os error 5)"]
        : [
            os === "windows" ? `[nativy] Start menu: C:\\Users\\you\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\${app.name}.lnk` : os === "macos" ? `[nativy] Installed: ${exe}` : `[nativy] Menu entry: /home/you/.local/share/applications/${app.identifier}.desktop`,
            ...(os === "macos" ? ['[nativy] Signing as "Nativy Apps" (5D1C…, made today).'] : []),
            `[nativy] Output: ${exe} (binary, 11307008 bytes)`,
            "[nativy] Made in 412 ms.",
          ]),
    ];
    let log = "";
    for (const line of lines) {
      await delay(line.startsWith("[nativy]") ? 220 : 20);
      if (!building || building.cancelled) break;
      log += `${line}\n`;
      logListeners.forEach((l) => l({ appId: app.id, line }));
    }
    const cancelled = building?.cancelled ?? false;
    const ok = !cancelled && !fails;
    const prev = app.status;
    building = null;
    state.logs[app.id] = log;
    const updated = patch(app.id, (a) => ({
      ...a,
      status: ok ? "ready" : cancelled ? (prev === "building" ? "draft" : prev) : "failed",
      artifacts: ok ? [{ path: exe, sizeBytes: 11_307_008, format: "binary" }] : a.artifacts,
      outputDir: ok ? exe.replace(/[\\/][^\\/]*$/, "") : a.outputDir,
      lastBuild: {
        startedAt,
        finishedAt: Date.now(),
        ok,
        cancelled,
        exitCode: cancelled ? null : ok ? 0 : 1,
        warnings: [],
        error: ok || cancelled ? null : { code: "RUNTIME_APP_FAILED", message: `cannot install ${exe}: Access is denied. (os error 5)`, hint: null },
        command: "Made from Nativy's runtime",
        runtime: true,
        runtimeVersion: RUNTIME_VERSION,
      },
    }));
    doneListeners.forEach((l) => l({ app: updated, ok, cancelled }));
    void pump();
  }

  /** Start the next queued build when none runs. */
  async function pump() {
    if (pumping || building) return;
    pumping = true;
    try {
      while (!building && queue.length > 0) {
        const id = queue[0]!;
        let app = state.apps.find((a) => a.id === id);
        if (!app) {
          setQueue(queue.filter((q) => q !== id));
          continue;
        }
        // An app without an icon first gets the site's.
        if (!app.icon && app.iconOrigin !== "monogram" && app.source === "web" && state.settings.siteIcons) {
          const found = await mockSiteIcon(app.url);
          if (found) app = patch(id, (a) => ({ ...a, icon: found.path, iconOrigin: "site" }));
        }
        if (!queue.includes(id)) continue;
        setQueue(queue.filter((q) => q !== id));
        const startedAt = Date.now();
        building = { appId: id, startedAt, cancelled: false };
        const updated = patch(id, (a) => ({ ...a, status: "building" }));
        startListeners.forEach((l) => l({ app: updated, startedAt }));
        void simulateRuntimeBuild({ ...app });
      }
    } finally {
      pumping = false;
    }
  }

  const backend: Backend = {
    kind: "mock",
    async getSnapshot(): Promise<Snapshot> {
      await delay(80);
      return {
        apps: state.apps,
        settings: state.settings,
        platform: { os, arch: "x86_64" },
        cacheDir: os === "windows" ? "C:\\Users\\you\\AppData\\Local\\app.nativy.desktop\\cargo-target" : "~/.cache/app.nativy.desktop/cargo-target",
        dataDir: os === "windows" ? "C:\\Users\\you\\AppData\\Roaming\\app.nativy.desktop" : "~/.local/share/app.nativy.desktop",
        version: params.has("showcase") ? NATIVY_VERSION : `${NATIVY_VERSION} (browser preview)`,
        runtimeVersion: RUNTIME_VERSION,
        building: building ? { appId: building.appId, startedAt: building.startedAt } : null,
        queue,
      };
    },
    async validateApp(input, id) {
      return checkInput(input, os, state.apps, id);
    },
    async createApp(input) {
      validate(input, null);
      const id = Math.random().toString(16).slice(2, 10) + Date.now().toString(16).slice(-8);
      const now = Date.now();
      const app: AppEntry = {
        id,
        identifier: `app.nativy.a${Math.random().toString(16).slice(2, 14)}`,
        name: input.name.trim(),
        source: input.source,
        url: normUrl(input),
        icon: input.icon,
        iconOrigin: originOf(input),
        options: input.options,
        customCss: input.customCss,
        customJs: input.customJs,
        status: "draft",
        lastBuild: null,
        artifacts: [],
        outputDir: null,
        createdAt: now,
        updatedAt: now,
      };
      state = { ...state, apps: [...state.apps, app] };
      save();
      return app;
    },
    async updateApp(id, input) {
      if (building?.appId === id) fail("BUSY", "This app is building. Wait for the build or cancel it first.");
      validate(input, id);
      return patch(id, (a) => ({
        ...a,
        name: input.name.trim(),
        source: input.source,
        url: normUrl(input),
        icon: input.icon,
        iconOrigin: originOf(input),
        options: input.options,
        customCss: input.customCss,
        customJs: input.customJs,
        updatedAt: Date.now(),
        status: a.status === "ready" ? "outdated" : a.status,
      }));
    },
    async deleteApp(id) {
      if (building?.appId === id) fail("BUSY", "This app is building. Cancel the build first.");
      if (queue.includes(id)) setQueue(queue.filter((q) => q !== id));
      state = { ...state, apps: state.apps.filter((a) => a.id !== id) };
      save();
    },
    async buildApp(id) {
      const app = find(id);
      if (building?.appId === id || queue.includes(id)) return app;
      validate({ ...app }, id);
      setQueue([...queue, id]);
      void pump();
      return find(id);
    },
    async cancelBuild(id) {
      if (!queue.includes(id)) fail("NOT_RUNNING", "This app is not waiting to be made.");
      setQueue(queue.filter((q) => q !== id));
    },
    async launchApp(id) {
      const app = find(id);
      if (!app.artifacts.length) fail("NOT_BUILT", `${app.name} has no build to launch.`, { hint: "Build the app first." });
    },
    async revealApp(id) {
      if (!find(id).outputDir) fail("NOT_BUILT", "There is no build output to show yet.");
    },
    async revealPath() {},
    async readBuildLog(id) {
      return state.logs[id] ?? "";
    },
    async updateSettings(settings) {
      state = { ...state, settings };
      save();
      return settings;
    },
    async getCacheSize() {
      await delay(200);
      return 1_840_000_000;
    },
    async clearBuildCache() {
      await delay(300);
    },
    async appDataPaths(id) {
      const app = find(id);
      return os === "windows"
        ? [`C:\\Users\\you\\AppData\\Roaming\\${app.identifier}`, `C:\\Users\\you\\AppData\\Roaming\\${app.name}\\EBWebView`]
        : [`~/.config/${app.identifier}`, `~/.local/share/${app.identifier}`];
    },
    async appProblems() {
      return { error: null, warnings: [] };
    },
    async oldCopies(id) {
      // The sample app made from an older runtime still has its pake-cli copy.
      const app = state.apps.find((a) => a.id === id);
      if (!app?.lastBuild?.runtime || removedCopies.has(id) || params.has("showcase")) return [];
      const kind = os === "windows" ? "msi" : os === "macos" ? "macApp" : "deb";
      const location = os === "windows" ? `C:\\Program Files\\${app.name}` : os === "macos" ? `/Applications/${app.name}.app` : `/usr/bin/pake-${app.name.toLowerCase()}`;
      const command = os === "linux" ? `sudo apt remove ${app.name.toLowerCase()}` : null;
      return [{ id: `old-${id}`, kind, name: app.name, location, command, needsAdmin: os === "windows" }];
    },
    async readExtension(path) {
      await delay(150);
      const name = path.split(/[\\/]/).filter(Boolean).pop() ?? "extension";
      if (/empty|nothing/i.test(name)) fail("NOT_AN_EXTENSION", `${path} has no manifest.json: choose the folder of an unpacked extension.`);
      return {
        path,
        name: name.replace(/[-_]/g, " ").replace(/^./, (c) => c.toUpperCase()),
        version: "1.4.2",
        description: "Hides distractions and adds a reading mode.",
        sites: /all|every/i.test(name) ? ["Every site"] : ["example.com and its subdomains"],
        permissions: ["Read and change cookies, which keep you signed in", "Run scripts on pages", "Show notifications"].slice(0, /all|every/i.test(name) ? 3 : 1),
      };
    },
    async removeOldCopy(id) {
      await delay(900);
      removedCopies.add(id);
    },
    async resetAppData(id) {
      return backend.appDataPaths(id);
    },
    async readIconPreview(path) {
      return path;
    },
    // A `.nativy` file, as `appfile.rs` writes it, downloaded by the browser.
    async exportApp(id, path) {
      const app = state.apps.find((a) => a.id === id) ?? fail("NOT_FOUND", "No such app.");
      if (app.source !== "web") fail("INVALID_INPUT", "Only website apps can be exported: an app made from local files needs those files too.");
      const icon = app.icon?.match(/^data:image\/([a-z+]+);base64,(.*)$/);
      const file = {
        nativy: 1,
        exportedBy: NATIVY_VERSION,
        app: {
          name: app.name,
          url: app.url,
          options: { ...app.options, extensions: [], inject: [], downloadDir: "", useLocalFile: false },
          customCss: app.customCss,
          customJs: app.customJs,
          icon: icon ? { format: icon[1] === "svg+xml" ? "svg" : icon[1], data: icon[2] } : null,
        },
      };
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob([JSON.stringify(file, null, 2)], { type: "application/json" }));
      link.download = path.split(/[\\/]/).pop() || `${app.name}.nativy`;
      link.click();
      URL.revokeObjectURL(link.href);
    },
    async importAppFile(path) {
      await delay(150);
      let file: { nativy?: number; exportedBy?: string; app?: Partial<AppInput> & { icon?: { format: string; data: string } | null } };
      try {
        file = JSON.parse(pickedText.get(path) ?? "");
      } catch {
        return fail("INVALID_INPUT", "This is not a Nativy settings file.");
      }
      if (typeof file.nativy !== "number" || !file.app) return fail("INVALID_INPUT", "This is not a Nativy settings file.");
      if (file.nativy > 1) return fail("INVALID_INPUT", `This file was made by Nativy ${file.exportedBy ?? "(a newer version)"}, which this version can't read. Update Nativy first.`);
      const { icon, ...app } = file.app;
      const mime = icon ? (icon.format === "svg" ? "svg+xml" : icon.format) : null;
      return {
        name: app.name ?? "",
        source: "web",
        url: app.url ?? "",
        icon: icon && mime ? `data:image/${mime};base64,${icon.data}` : null,
        iconOrigin: icon ? "file" : null,
        options: { ...DEFAULT_OPTIONS, ...app.options, extensions: [], inject: [], downloadDir: "", useLocalFile: false },
        customCss: app.customCss ?? "",
        customJs: app.customJs ?? "",
      };
    },
    async fetchSiteIcon(url) {
      return (await mockSiteIcon(url)) ?? fail("NO_SITE_ICON", "This site doesn't offer an icon Nativy can use.");
    },
    iconUrl: (path) => (path.startsWith("data:") ? path : ""),
    pickFile(filters) {
      return pickViaInput(filters.flatMap((f) => f.extensions), false).then((r) => r[0] ?? null);
    },
    pickFiles(filters) {
      return pickViaInput(filters.flatMap((f) => f.extensions), true);
    },
    async pickFolder() {
      return window.prompt("Folder path (browser preview)") || null;
    },
    async pickSaveFile(_filters, _title, defaultName) {
      return defaultName;
    },
    async openUrl(url) {
      window.open(url, "_blank", "noopener,noreferrer");
    },
    async setWindowTheme() {},
    async onBuildLog(cb): Promise<Unlisten> {
      logListeners.add(cb);
      return () => logListeners.delete(cb);
    },
    async onBuildFinished(cb): Promise<Unlisten> {
      doneListeners.add(cb);
      return () => doneListeners.delete(cb);
    },

    async onBuildStarted(cb): Promise<Unlisten> {
      startListeners.add(cb);
      return () => startListeners.delete(cb);
    },

    async onBuildQueue(cb): Promise<Unlisten> {
      queueListeners.add(cb);
      return () => queueListeners.delete(cb);
    },
    async takeOpenedFile() {
      return openedFiles.shift() ?? null;
    },
    async onAppFileOpened(cb): Promise<Unlisten> {
      openedListeners.add(cb);
      return () => openedListeners.delete(cb);
    },
    // ?update simulates a newer release; ?update=fail makes installing fail.
    async checkForUpdate() {
      await delay(600);
      return params.has("update") ? { version: "0.3.0", currentVersion: "0.1.0", date: "2026-12-04" } : null;
    },
    async installUpdate(onProgress) {
      for (let p = 0; p <= 100; p += 5) {
        onProgress(p, "download");
        await delay(80);
      }
      if (params.get("update") === "fail") throw new Error("The download's signature did not match (simulated).");
      onProgress(100, "install");
      await delay(800);
      window.location.search = "";
    },
    async appChangelog() {
      await delay(400);
      return MOCK_CHANGELOG;
    },
    async bringToFront() {},
    // Simulate closing the window during a build with
    // window.dispatchEvent(new Event("nativy:quit-requested")).
    async onQuitRequested(cb): Promise<Unlisten> {
      const listener = () => cb();
      window.addEventListener("nativy:quit-requested", listener);
      return () => window.removeEventListener("nativy:quit-requested", listener);
    },
    async quitApp() {
      setQueue([]);
      while (building) await delay(100);
      await delay(300);
      document.body.textContent = "Nativy quit (simulated). Reload to start again.";
    },
  };
  return backend;
}

/** Browser file picker. Images come back as data URLs (they stand in for
 *  paths in the preview); other files as their names. */
/** Double-clicked `.nativy` files, for the preview: from the console,
 *  `nativyOpenFile("Twitch.nativy", text)` acts as if one was opened. */
const openedFiles: string[] = [];
const openedListeners = new Set<() => void>();
if (typeof window !== "undefined") {
  (window as unknown as { nativyOpenFile: (name: string, text: string) => void }).nativyOpenFile = (name, text) => {
    const path = `/browser-preview/${name}`;
    pickedText.set(path, text);
    openedFiles.push(path);
    openedListeners.forEach((cb) => cb());
  };
}

/** The text of files picked in the preview that are not images, by the
 *  stand-in path `pickViaInput` gives them (for importing a `.nativy` file). */
const pickedText = new Map<string, string>();

function pickViaInput(extensions: string[], multiple: boolean): Promise<string[]> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = multiple;
    input.accept = extensions.map((e) => `.${e}`).join(",");
    input.onchange = async () => {
      const files = Array.from(input.files ?? []);
      const out = await Promise.all(
        files.map(
          (f) =>
            new Promise<string>((res) => {
              if (!f.type.startsWith("image/")) {
                const path = `/browser-preview/${f.name}`;
                void f.text().then((text) => {
                  pickedText.set(path, text);
                  res(path);
                });
                return;
              }
              const reader = new FileReader();
              reader.onload = () => res(String(reader.result));
              reader.readAsDataURL(f);
            }),
        ),
      );
      resolve(out);
    };
    input.oncancel = () => resolve([]);
    input.click();
  });
}

const MOCK_CHANGELOG = `# Changelog

## Unreleased

### Added
- Not shown: unreleased.

## 0.3.0 (2026-12-04)

### Added
- Apps can open in a **new window** from the menu.
- Search also matches an app's address.

### Fixed
- The build log keeps its place while you scroll.

### Releases
- Not shown: developer-only.

## 0.2.0 (2026-11-20)

### Changed
- Faster first build: the compile cache is shared between apps.

## 0.1.0 (2026-11-01)

### Added
- First release.
`;
