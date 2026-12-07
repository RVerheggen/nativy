// Client-side mirror of src-tauri/src/validate.rs for instant feedback.
// The backend re-validates on save and before every build and is authoritative
// (it also checks files on disk and compiles the regex with Node).

import type { AppEntry, AppInput, FieldIssue, OS } from "./types";

export const INSTALLER_LANGUAGES = [
  "en-US", "zh-CN", "zh-TW", "ja-JP", "ko-KR", "de-DE", "fr-FR", "es-ES", "it-IT", "nl-NL",
  "pt-BR", "pt-PT", "ru-RU", "pl-PL", "sv-SE", "da-DK", "nb-NO", "fi-FI", "cs-CZ", "tr-TR",
] as const;

const CJK = "\\u4e00-\\u9fff";
const NAME_RE = new RegExp(`^[a-zA-Z0-9${CJK}][a-zA-Z0-9${CJK} .-]*$`);
const WINDOWS_RESERVED = new Set([
  "con", "prn", "aux", "nul",
  ...Array.from({ length: 9 }, (_, i) => `com${i + 1}`),
  ...Array.from({ length: 9 }, (_, i) => `lpt${i + 1}`),
]);

/** pake-cli's generateLinuxPackageName. */
export function linuxPackageName(name: string): string {
  return name
    .toLowerCase()
    .replace(new RegExp(`[^a-z0-9${CJK}]+`, "g"), "-")
    .replace(/^-+|-+$/g, "")
    .replace(/-+/g, "-");
}

export function profileKeys(name: string): string[] {
  return [name.trim().toLowerCase(), linuxPackageName(name)];
}

export function checkName(name: string): string | null {
  if (!name.trim()) return "Enter a name for the application.";
  if (name !== name.trim()) return "The name cannot start or end with a space.";
  if ([...name].length > 64) return "Use at most 64 characters.";
  if (!NAME_RE.test(name))
    return "Use letters, numbers, spaces, dots and dashes only, starting with a letter or number. Accented letters, &, ' and _ are not accepted by pake-cli.";
  if (name.endsWith(".")) return "The name cannot end with a dot.";
  if (WINDOWS_RESERVED.has(name.toLowerCase())) return "This name is reserved by Windows.";
  if (!linuxPackageName(name)) return "The name needs at least one letter or number.";
  return null;
}

export function normalizeWebUrl(raw: string): { url: string } | { error: string } {
  const value = raw.trim();
  if (!value) return { error: "Enter the website address." };
  const withScheme = value.includes("://") ? value : `https://${value}`;
  let url: URL;
  try {
    url = new URL(withScheme);
  } catch {
    return { error: "This is not a valid web address." };
  }
  if (url.protocol !== "http:" && url.protocol !== "https:")
    return { error: "Only http:// and https:// addresses can be packaged." };
  if (!url.hostname) return { error: "The address needs a host name, for example example.com." };
  return { url: url.toString() };
}

export function checkAppVersion(v: string): string | null {
  const parts = v.split(".");
  if (parts.length !== 3 || parts.some((p) => !/^\d{1,5}$/.test(p))) return "Use three numbers, for example 1.0.0.";
  const [a, b, c] = parts.map(Number) as [number, number, number];
  if (a > 255 || b > 255 || c > 65535) return "Windows installers need major and minor ≤ 255 and patch ≤ 65535.";
  return null;
}

export function checkProxy(v: string): string | null {
  let url: URL;
  try {
    url = new URL(v.trim());
  } catch {
    return "Use a full proxy address, for example http://127.0.0.1:7890.";
  }
  if (url.protocol !== "http:" && url.protocol !== "socks5:")
    return "Only http:// and socks5:// proxies are supported by the packaged app.";
  if (!url.hostname) return "The proxy address needs a host.";
  if (!url.port) return "Include the proxy port, for example :7890.";
  return null;
}

// Exactly what the packaged app's shortcut parser (global-hotkey 0.8) accepts;
// anything else is ignored at run time without a word. Keep in step with validate.rs.
const MODIFIERS = new Set([
  "cmdorctrl", "cmdorcontrol", "commandorctrl", "commandorcontrol", "cmd", "command", "super", "ctrl", "control", "alt",
  "option", "shift",
]);
const NAMED_KEYS = new Set([
  "space", "enter", "tab", "escape", "esc", "backspace", "delete", "insert", "home", "end", "pageup", "pagedown",
  "up", "down", "left", "right", "arrowup", "arrowdown", "arrowleft", "arrowright", "minus", "equal", "comma", "period",
  "slash", "backslash", "semicolon", "quote", "backquote", "bracketleft", "bracketright", "printscreen", "scrolllock",
  "pause", "capslock", "numlock", "audiovolumeup", "audiovolumedown", "audiovolumemute",
]);

function keyOk(key: string): boolean {
  const k = key.toLowerCase();
  if ([...k].length === 1) return /^[a-z0-9,./\-=;'`[\]\\]$/.test(k);
  if (NAMED_KEYS.has(k)) return true;
  const f = /^f(\d{1,2})$/.exec(k);
  if (f && Number(f[1]) >= 1 && Number(f[1]) <= 24) return true;
  if (/^(digit|numpad)[0-9]$/.test(k)) return true;
  return /^key[a-z]$/.test(k);
}

export function checkShortcut(v: string): string | null {
  const tokens = v.split("+").map((t) => t.trim());
  if (tokens.some((t) => !t)) return "Write the shortcut as modifiers and a key joined by +, e.g. CmdOrCtrl+Shift+K.";
  const mods = tokens.filter((t) => MODIFIERS.has(t.toLowerCase()));
  const keys = tokens.filter((t) => !MODIFIERS.has(t.toLowerCase()));
  if (!mods.length) return "Add at least one modifier (CmdOrCtrl, Alt, Shift or Super).";
  if (keys.length !== 1) return "Use exactly one key after the modifiers.";
  if (!keyOk(keys[0]!)) return `"${keys[0]}" is not a key name the packaged app understands.`;
  return null;
}

export function checkSafeDomains(v: string): string | null {
  for (const d of v.split(",").map((s) => s.trim())) {
    if (!d || !d.includes(".") || d.startsWith(".") || d.endsWith(".") || !/^[a-zA-Z0-9.-]+$/.test(d))
      return `"${d}" is not a domain name. Separate domains with commas.`;
  }
  return null;
}

export function checkJsRegex(v: string): string | null {
  try {
    new RegExp(v);
    return null;
  } catch (e) {
    return `Not a valid JavaScript regular expression: ${e instanceof Error ? e.message : String(e)}`;
  }
}

function checkTargets(targets: string, os: OS, toolchain: string): string | null {
  const list = targets.split(",").map((t) => t.trim()).filter(Boolean);
  if (!list.length) return null;
  if (os === "windows") {
    if (list.length !== 1 || !["x64", "arm64"].includes(list[0]!)) return "Choose x64 or arm64.";
    if (list[0] === "arm64" && toolchain === "gnu") return "The GNU toolchain only builds x64.";
    return null;
  }
  if (os === "macos") {
    if (list.length !== 1 || !["intel", "apple", "universal", "app", "dmg"].includes(list[0]!))
      return "Choose one of intel, apple, universal, app or dmg.";
    return null;
  }
  if (list.some((t) => !["deb", "appimage", "rpm", "zst"].includes(t.replace(/-arm64$/, ""))))
    return "Linux formats are deb, appimage, rpm and zst.";
  if (list.some((t) => t.endsWith("-arm64")) && list.length > 1) return "Build arm64 packages one format at a time.";
  return null;
}

/** Same rules as `validate::check_input`, minus file-system checks. */
export function checkInput(input: AppInput, os: OS, others: AppEntry[], selfId: string | null): FieldIssue[] {
  const issues: FieldIssue[] = [];
  const error = (field: string, message: string) => issues.push({ field, message, severity: "error" });
  const warn = (field: string, message: string) => issues.push({ field, message, severity: "warning" });
  const o = input.options;
  const notMac = os !== "macos";

  const nameError = checkName(input.name);
  if (nameError) error("name", nameError);
  else {
    const keys = profileKeys(input.name);
    const clash = others.find((a) => a.id !== selfId && profileKeys(a.name).some((k) => keys.includes(k)));
    if (clash)
      error("name", `"${clash.name}" already uses this name. Apps with the same name would share logins and cookies.`);
    if (os === "linux" && linuxPackageName(input.name) !== input.name)
      warn("name", `On Linux pake-cli names the app "${linuxPackageName(input.name)}".`);
  }

  if (input.source === "web") {
    const r = normalizeWebUrl(input.url);
    if ("error" in r) error("url", r.error);
  } else if (!input.url.trim()) {
    error("url", "Choose an HTML file or a folder.");
  }

  const v = checkAppVersion(o.appVersion);
  if (v) error("appVersion", v);
  for (const field of ["width", "height"] as const) {
    if (!(o[field] >= 200 && o[field] <= 10000)) error(field, "Use a size between 200 and 10000 pixels.");
  }
  if (o.minWidth > o.width) error("minWidth", "The minimum width cannot exceed the width.");
  if (o.minHeight > o.height) error("minHeight", "The minimum height cannot exceed the height.");
  if (!(o.zoom >= 50 && o.zoom <= 200)) error("zoom", "Zoom must be between 50 and 200 %.");
  if (o.fullscreen && o.maximize) warn("maximize", "Fullscreen takes precedence over maximize.");

  if (o.startToTray && !o.showSystemTray) error("startToTray", "Starting in the tray needs the system tray icon.");
  if (notMac && o.hideOnClose === true && !o.showSystemTray && !o.activationShortcut.trim())
    error(
      "hideOnClose",
      "Turn on the system tray or set an activation shortcut, otherwise a closed app keeps running invisibly.",
    );
  if (o.activationShortcut.trim()) {
    const s = checkShortcut(o.activationShortcut);
    if (s) error("activationShortcut", s);
    else if (os === "linux") warn("activationShortcut", "Global shortcuts are unreliable on Wayland.");
  }
  if (o.safeDomain.trim()) {
    const s = checkSafeDomains(o.safeDomain);
    if (s) error("safeDomain", s);
  }
  if (o.internalUrlRegex.trim()) {
    const s = checkJsRegex(o.internalUrlRegex);
    if (s) error("internalUrlRegex", s);
  }
  if (o.forceInternalNavigation)
    warn("forceInternalNavigation", "Every link, on any site, opens inside the app without an address bar.");
  if (input.customJs.includes("__TAURI__"))
    warn("customJs", "This script mentions __TAURI__, which exposes the native bridge to every page the app opens.");
  const dl = o.downloadDir.trim();
  if (dl && !(dl.startsWith("/") || /^[a-zA-Z]:[\\/]/.test(dl) || dl.startsWith("~/")))
    error("downloadDir", "Use an absolute path or a path starting with ~/.");
  if (o.proxyUrl.trim()) {
    const p = checkProxy(o.proxyUrl);
    if (p) error("proxyUrl", p);
    else if (os === "macos") warn("proxyUrl", "The proxy only works when the app is built on macOS 14 or later.");
  }
  if (/[\r\n]/.test(o.userAgent)) error("userAgent", "The user agent cannot contain line breaks.");
  if (o.ignoreCertificateErrors)
    warn(
      "ignoreCertificateErrors",
      os === "windows"
        ? "TLS validation is turned off for every site this app loads."
        : os === "macos"
          ? "Certificate errors are ignored for the app's main host."
          : "This option has no effect on Linux.",
    );
  if ((o.camera || o.microphone) && os === "macos")
    warn("camera", "WebKit grants camera/microphone to every site the app opens once this is on.");
  const t = checkTargets(o.targets, os, o.windowsToolchain);
  if (t) error("targets", t);
  if (!(INSTALLER_LANGUAGES as readonly string[]).includes(o.installerLanguage))
    error("installerLanguage", "Choose a language from the list.");
  if (o.install && os === "macos") warn("install", "An existing copy in /Applications is replaced without asking.");
  return issues;
}
