import { useEffect } from "react";
import type { Backend } from "./backend";
import type { ThemePreference } from "./types";

const media = () => window.matchMedia("(prefers-color-scheme: dark)");

/** Apply the theme to <html data-theme> and the native window: follow the
 *  system unless the user chose light or dark. */
export function useTheme(preference: ThemePreference, backend: Backend) {
  useEffect(() => {
    const apply = () => {
      const dark = preference === "dark" || (preference === "system" && media().matches);
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    };
    apply();
    void backend.setWindowTheme(preference === "system" ? null : preference).catch(() => {});
    if (preference !== "system") return;
    const m = media();
    m.addEventListener("change", apply);
    return () => m.removeEventListener("change", apply);
  }, [preference, backend]);
}

/** Before React mounts: avoid a light flash in dark mode. */
export function applyInitialTheme() {
  document.documentElement.dataset.theme = media().matches ? "dark" : "light";
}
