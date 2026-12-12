import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import type { Backend } from "./backend";
import type { BuildFinishedEvent, BuildLogEvent, BuildQueueEvent, BuildStartedEvent } from "./types";

export function createTauriBackend(): Backend {
  // The update found by the last check; installUpdate acts on it.
  let pending: Update | null = null;

  return {
    kind: "tauri",
    getSnapshot: () => invoke("get_snapshot"),
    validateApp: (input, id) => invoke("validate_app", { input, id }),
    createApp: (input) => invoke("create_app", { input }),
    updateApp: (id, input) => invoke("update_app", { id, input }),
    deleteApp: (id, removeOutputs, resetData) => invoke("delete_app", { id, removeOutputs, resetData }),
    buildApp: (id, monogram) => invoke("build_app", { id, monogram: monogram ?? null }),
    fetchSiteIcon: (url) => invoke("fetch_site_icon", { url }),
    cancelBuild: (id) => invoke("cancel_build", { id }),
    launchApp: (id) => invoke("launch_app", { id }),
    revealApp: (id) => invoke("reveal_app", { id }),
    revealPath: (which) => invoke("reveal_path", { which }),
    readBuildLog: (id) => invoke("read_build_log", { id }),
    updateSettings: (settings) => invoke("update_settings", { settings }),
    getCacheSize: () => invoke("get_cache_size"),
    clearBuildCache: () => invoke("clear_build_cache"),
    appDataPaths: (id) => invoke("app_data_paths", { id }),
    appProblems: (id) => invoke("app_problems", { id }),
    oldCopies: (id) => invoke("old_copies", { id }),
    readExtension: (path) => invoke("read_extension", { path }),
    removeOldCopy: (id, copy) => invoke("remove_old_copy", { id, copy }),
    resetAppData: (id) => invoke("reset_app_data", { id }),
    readIconPreview: (path) => invoke("read_icon_preview", { path }),
    exportApp: (id, path) => invoke("export_app", { id, path }),
    importAppFile: (path) => invoke("import_app_file", { path }),
    takeOpenedFile: () => invoke("take_opened_file"),
    onAppFileOpened: (cb) => listen("app-file-opened", () => cb()),
    iconUrl: (path) => convertFileSrc(path),
    async pickFile(filters, title) {
      const result = await open({ multiple: false, directory: false, filters, title });
      return typeof result === "string" ? result : null;
    },
    async pickFiles(filters, title) {
      const result = await open({ multiple: true, directory: false, filters, title });
      return Array.isArray(result) ? result : result ? [result] : [];
    },
    async pickFolder(title) {
      const result = await open({ multiple: false, directory: true, title });
      return typeof result === "string" ? result : null;
    },
    async pickSaveFile(filters, title, defaultName) {
      return (await save({ filters, title, defaultPath: defaultName })) ?? null;
    },
    openUrl: (url) => openUrl(url),
    setWindowTheme: (theme) => getCurrentWindow().setTheme(theme),
    async checkForUpdate() {
      const update = await check({ timeout: 30_000 });
      if (pending && pending !== update) void pending.close().catch(() => {});
      pending = update;
      return update ? { version: update.version, currentVersion: update.currentVersion, date: update.date ?? null } : null;
    },
    async installUpdate(onProgress) {
      if (!pending) throw new Error("Check for updates first.");
      let total = 0;
      let done = 0;
      // Download and verify the signature first: if either fails, the
      // running app is untouched.
      await pending.download((e) => {
        if (e.event === "Started") total = e.data.contentLength ?? 0;
        if (e.event === "Progress") done += e.data.chunkLength;
        onProgress(total ? Math.min(100, (done / total) * 100) : null, "download");
      });
      onProgress(100, "install");
      await pending.install();
      // On Windows the installer restarts the app itself; elsewhere we do.
      await relaunch();
    },
    appChangelog: (version) => invoke("app_changelog", { version }),
    async bringToFront() {
      const w = getCurrentWindow();
      await w.unminimize();
      await w.show();
      await w.setAlwaysOnTop(true);
      await w.setFocus();
      setTimeout(() => void w.setAlwaysOnTop(false).catch(() => {}), 400);
    },
    onBuildLog: (cb) => listen<BuildLogEvent>("build://log", (e) => cb(e.payload)),
    onBuildFinished: (cb) => listen<BuildFinishedEvent>("build://finished", (e) => cb(e.payload)),
    onBuildStarted: (cb) => listen<BuildStartedEvent>("build://started", (e) => cb(e.payload)),
    onBuildQueue: (cb) => listen<BuildQueueEvent>("build://queue", (e) => cb(e.payload)),
    onQuitRequested: (cb) => listen("app://quit-requested", () => cb()),
    quitApp: () => invoke("quit_app"),
  };
}
