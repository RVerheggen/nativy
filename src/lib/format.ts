import type { AppEntry, OS } from "./types";

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = bytes / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 10 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
}

const rtf = new Intl.RelativeTimeFormat("en", { numeric: "auto" });

export function formatRelative(ms: number, now = Date.now()): string {
  const diff = (ms - now) / 1000;
  const abs = Math.abs(diff);
  if (abs < 45) return "just now";
  if (abs < 3600) return rtf.format(Math.round(diff / 60), "minute");
  if (abs < 86_400) return rtf.format(Math.round(diff / 3600), "hour");
  if (abs < 86_400 * 30) return rtf.format(Math.round(diff / 86_400), "day");
  return new Date(ms).toLocaleDateString("en", { dateStyle: "medium" });
}

export function formatDuration(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s}s`;
  return `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, "0")}s`;
}

/** Host (or file name) for display. */
export function displayUrl(app: Pick<AppEntry, "url" | "source">): string {
  if (app.source === "local") return app.url.split(/[\\/]/).filter(Boolean).pop() ?? app.url;
  try {
    const u = new URL(app.url);
    return u.host + (u.pathname === "/" ? "" : u.pathname);
  } catch {
    return app.url;
  }
}

/** Suggest an app name from a URL: the registrable domain label, capitalised. */
export function suggestName(url: string): string {
  try {
    const host = new URL(url.includes("://") ? url : `https://${url}`).hostname.replace(/^www\./, "");
    const parts = host.split(".");
    const label = parts.length >= 2 ? parts[parts.length - 2]! : parts[0]!;
    if (!label || /^\d+$/.test(label)) return "";
    return label.charAt(0).toUpperCase() + label.slice(1);
  } catch {
    return "";
  }
}

export const modKey = (os: OS) => (os === "macos" ? "⌘" : "Ctrl");
