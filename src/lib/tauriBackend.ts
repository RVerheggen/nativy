import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Backend } from "./backend";
import type { BuildFinishedEvent, BuildLogEvent } from "./types";

export function createTauriBackend(): Backend {
  return {
    kind: "tauri",
    getSnapshot: () => invoke("get_snapshot"),
    validateApp: (input, id) => invoke("validate_app", { input, id }),
    createApp: (input) => invoke("create_app", { input }),
    updateApp: (id, input) => invoke("update_app", { id, input }),
    deleteApp: (id, removeOutputs, resetData) => invoke("delete_app", { id, removeOutputs, resetData }),
    buildApp: (id) => invoke("build_app", { id }),
    cancelBuild: () => invoke("cancel_build"),
    launchApp: (id) => invoke("launch_app", { id }),
    revealApp: (id) => invoke("reveal_app", { id }),
    revealPath: (which) => invoke("reveal_path", { which }),
    readBuildLog: (id) => invoke("read_build_log", { id }),
    updateSettings: (settings) => invoke("update_settings", { settings }),
    checkEnvironment: () => invoke("check_environment"),
    clearBuildLock: () => invoke("clear_build_lock"),
    getCacheSize: () => invoke("get_cache_size"),
    clearBuildCache: () => invoke("clear_build_cache"),
    appDataPaths: (id) => invoke("app_data_paths", { id }),
    resetAppData: (id) => invoke("reset_app_data", { id }),
    readIconPreview: (path) => invoke("read_icon_preview", { path }),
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
    openUrl: (url) => openUrl(url),
    setWindowTheme: (theme) => getCurrentWindow().setTheme(theme),
    onBuildLog: (cb) => listen<BuildLogEvent>("build://log", (e) => cb(e.payload)),
    onBuildFinished: (cb) => listen<BuildFinishedEvent>("build://finished", (e) => cb(e.payload)),
  };
}
