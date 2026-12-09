// The catalogue of per-app options shown in the create/edit dialog. One
// entry per **Expose** row of FEATURES.md §11, with the platform limits of
// §7 and the security warnings of §8 attached where they apply.

import type { AppOptions, OS } from "./types";
import { INSTALLER_LANGUAGES } from "./validation";

export type GroupId = "window" | "behaviour" | "navigation" | "content" | "extensions" | "downloads" | "privacy" | "blocking" | "network" | "packaging";

export interface OptionGroup {
  id: GroupId;
  title: string;
  description: string;
}

export const GROUPS: OptionGroup[] = [
  { id: "window", title: "Window", description: "Size, start-up state and appearance." },
  { id: "behaviour", title: "Behaviour", description: "Tray, closing, shortcuts and windows." },
  { id: "navigation", title: "Links and navigation", description: "Which links stay inside the app." },
  { id: "content", title: "Custom CSS and JavaScript", description: "Restyle the site or add behaviour." },
  {
    id: "extensions", title: "Extensions",
    description: "Browser extensions from unpacked folders. Apps built with pake-cli have none, and Linux apps can't run them.",
  },
  { id: "downloads", title: "Downloads", description: "Where downloaded files go." },
  { id: "privacy", title: "Sessions and privacy", description: "Storage, passwords and device access." },
  {
    id: "blocking", title: "Content blocking",
    description: "Ads, trackers and cookie notices, with public filter lists Nativy keeps up to date. Apps built with pake-cli don't block.",
  },
  { id: "network", title: "Network", description: "Proxy, user agent and certificates." },
  { id: "packaging", title: "Packaging", description: "Installer formats and build options." },
];

interface Base {
  key: keyof AppOptions;
  label: string;
  help?: string;
  group: GroupId;
  /** Platforms where the option has an effect. Omitted = all. */
  platforms?: OS[];
  /** Shown whenever the option is on: a security or data-loss risk. */
  risk?: string;
  /** Hidden behind "Show advanced options" inside its group. */
  advanced?: boolean;
  /** Returns why the option is unavailable given the other options. */
  disabledWhen?: (o: AppOptions) => string | null;
}

export type OptionDef =
  | (Base & { kind: "bool" })
  | (Base & { kind: "tri"; trueLabel: string; falseLabel: string; defaultLabel: (os: OS) => string })
  | (Base & { kind: "number"; min: number; max: number; step?: number; unit?: string; zeroLabel?: string })
  | (Base & { kind: "text"; placeholder?: string; mono?: boolean; /** Fits half a row. */ short?: boolean })
  | (Base & { kind: "select"; choices: (os: OS) => { value: string; label: string }[] })
  | (Base & { kind: "files"; extensions: string[] })
  | (Base & { kind: "extensions" })
  | (Base & { kind: "folder"; placeholder?: string });

/** Number fields, dropdowns and short text share a row in the editor. */
export function isHalfWidth(def: OptionDef): boolean {
  return def.kind === "number" || def.kind === "select" || def.kind === "tri" || (def.kind === "text" && Boolean(def.short));
}

export const PLATFORM_LABEL: Record<OS, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };

export function platformBadge(platforms: OS[] | undefined): string | null {
  if (!platforms || platforms.length === 3) return null;
  return `${platforms.map((p) => PLATFORM_LABEL[p]).join(" and ")} only`;
}

const targetChoices = (os: OS) => {
  if (os === "windows")
    return [
      { value: "", label: "Default (MSI, this machine's architecture)" },
      { value: "x64", label: "MSI, x64" },
      { value: "arm64", label: "MSI, arm64" },
    ];
  if (os === "macos")
    return [
      { value: "", label: "Default (DMG for this Mac)" },
      { value: "dmg", label: "DMG" },
      { value: "app", label: ".app only" },
      { value: "apple", label: "DMG, Apple silicon" },
      { value: "intel", label: "DMG, Intel" },
      { value: "universal", label: "DMG, universal" },
    ];
  return [
    { value: "", label: "Default for this distribution" },
    { value: "deb", label: "deb" },
    { value: "appimage", label: "AppImage" },
    { value: "rpm", label: "rpm" },
    { value: "zst", label: "Arch (.pkg.tar.zst)" },
    { value: "deb,appimage", label: "deb and AppImage" },
    { value: "deb,rpm", label: "deb and rpm" },
    { value: "deb-arm64", label: "deb, arm64" },
    { value: "appimage-arm64", label: "AppImage, arm64" },
    { value: "rpm-arm64", label: "rpm, arm64" },
  ];
};

const LANGUAGE_NAMES: Record<string, string> = {
  "en-US": "English (US)", "zh-CN": "Chinese (Simplified)", "zh-TW": "Chinese (Traditional)", "ja-JP": "Japanese",
  "ko-KR": "Korean", "de-DE": "German", "fr-FR": "French", "es-ES": "Spanish", "it-IT": "Italian", "nl-NL": "Dutch",
  "pt-BR": "Portuguese (Brazil)", "pt-PT": "Portuguese (Portugal)", "ru-RU": "Russian", "pl-PL": "Polish",
  "sv-SE": "Swedish", "da-DK": "Danish", "nb-NO": "Norwegian", "fi-FI": "Finnish", "cs-CZ": "Czech", "tr-TR": "Turkish",
};

export const OPTIONS: OptionDef[] = [
  // Window
  { key: "width", label: "Width", group: "window", kind: "number", min: 200, max: 10000, unit: "px", help: "The size on first start, and again after you change it. Otherwise the app opens at the size you left it. Apps built with pake-cli on Windows read it in screen pixels, so on a display scaled to 125 % they open smaller." },
  { key: "height", label: "Height", group: "window", kind: "number", min: 200, max: 10000, unit: "px" },
  {
    key: "minWidth", label: "Minimum width", group: "window", kind: "number", min: 0, max: 10000, unit: "px",
    zeroLabel: "No minimum", help: "If you set only one minimum, Nativy fills in a small value for the other.",
  },
  { key: "minHeight", label: "Minimum height", group: "window", kind: "number", min: 0, max: 10000, unit: "px", zeroLabel: "No minimum" },
  { key: "zoom", label: "Initial zoom", group: "window", kind: "number", min: 50, max: 200, step: 10, unit: "%", help: "Users can still zoom with Ctrl/⌘ + and −; the app remembers that until you change this setting." },
  { key: "title", label: "Window title", group: "window", kind: "text", short: true, placeholder: "Same as the app name" },
  { key: "maximize", label: "Maximize on start", group: "window", kind: "bool" },
  { key: "fullscreen", label: "Fullscreen on start", group: "window", kind: "bool", help: "Linux: secondary windows do not open fullscreen." },
  { key: "alwaysOnTop", label: "Always on top", group: "window", kind: "bool" },
  { key: "darkMode", label: "Force dark appearance", group: "window", kind: "bool", help: "Otherwise the app follows the system and the page's own theme." },
  {
    key: "hideTitleBar", label: "Hidden title bar", group: "window", kind: "bool", platforms: ["macos"],
    help: "Overlay title bar with a 20 px drag strip at the top of the page. Windows and Linux use a frameless window instead.",
  },
  {
    key: "titleBarFollowsPage", label: "Title bar in the page's colour", group: "window", kind: "bool", platforms: ["macos"],
    help: "The title bar takes the colour along the top of the page, so it reads as part of it. Apps built with pake-cli keep a standard title bar.",
    disabledWhen: (o) => (o.hideTitleBar ? "The hidden title bar already shows the page up to the top." : null),
  },
  {
    key: "navigationButtons", label: "Back and Forward buttons", group: "window", kind: "bool", platforms: ["macos"],
    help: "In the title bar, beside the window buttons, for going back without a trackpad swipe or Cmd-[. Apps built with pake-cli have none.",
  },
  {
    key: "hideWindowDecorations", label: "Frameless window", group: "window", kind: "bool", platforms: ["windows", "linux"],
    help: "No title bar or border; drag the 20 px strip at the top. Close with Ctrl+W or Alt+F4, quit with Ctrl+Q. There is no resize border. macOS uses a hidden title bar instead.",
  },

  // Behaviour
  {
    key: "showSystemTray", label: "System tray icon", group: "behaviour", kind: "bool",
    help: "Menu with Show, Hide and Quit. Linux shows the menu only; clicking the icon does nothing there.",
  },
  {
    key: "startToTray", label: "Start hidden in the tray", group: "behaviour", kind: "bool",
    disabledWhen: (o) => (o.showSystemTray ? null : "Needs the system tray icon."),
  },
  {
    key: "hideDockIcon", label: "No Dock icon", group: "behaviour", kind: "bool", platforms: ["macos"],
    help: "The app lives in its menu bar icon, like a music player left playing, and stays out of the Dock and Cmd-Tab. Apps built with pake-cli keep their Dock icon.",
    disabledWhen: (o) => (o.showSystemTray ? null : "Needs the system tray icon, to open the app again."),
  },
  {
    key: "launchAtLogin", label: "Open at sign-in", group: "behaviour", kind: "bool",
    help: "The app opens when you sign in to your computer, hidden in the tray if Start hidden in the tray is on. It takes effect the next time the app starts. Apps built with pake-cli don't open at sign-in.",
  },
  {
    key: "hideOnClose", label: "When the window closes", group: "behaviour", kind: "tri",
    trueLabel: "Hide it, keep running", falseLabel: "Quit the app",
    defaultLabel: (os) => (os === "macos" ? "Platform default (hide)" : "Platform default (quit)"),
    help: "On Windows and Linux, hiding needs the tray icon or an activation shortcut to bring the app back.",
  },
  {
    key: "activationShortcut", label: "Activation shortcut", group: "behaviour", kind: "text", mono: true, short: true,
    placeholder: "e.g. CmdOrCtrl+Shift+K", help: "A global shortcut that shows or hides the app. Unreliable on Wayland.",
  },
  {
    key: "multiWindow", label: "Multiple windows", group: "behaviour", kind: "bool",
    help: "New windows from the tray or a second launch. macOS also adds ⌘N and native tabs.",
  },
  { key: "enableFind", label: "Find in page", group: "behaviour", kind: "bool", help: "Ctrl/⌘+F, G and Shift+G. Does not search iframes or inputs." },
  {
    key: "disabledWebShortcuts", label: "Turn off the app's keyboard shortcuts", group: "behaviour", kind: "bool",
    help: "For sites whose own shortcuts clash with back/forward, zoom or reload. Clipboard keys keep working.",
  },
  { key: "restoreLastUrl", label: "Reopen the last page", group: "behaviour", kind: "bool", help: "Off for incognito and local apps." },
  {
    key: "multiInstance", label: "Allow several instances", group: "behaviour", kind: "bool", advanced: true,
    help: "Instances share one profile and one window-state file. Normally a relaunch focuses the running app.",
  },

  // Navigation
  {
    key: "newWindow", label: "Open new-window links in the app", group: "navigation", kind: "bool",
    help: "Links that open a new window get an app window instead of the browser.",
  },
  {
    key: "safeDomain", label: "Domains kept in the app", group: "navigation", kind: "text", placeholder: "auth.example.com, cdn.example.com",
    help: "Comma-separated. Other domains open in your browser. Sign-in pages are recognised automatically.",
  },
  {
    key: "internalUrlRegex", label: "Internal URL pattern", group: "navigation", kind: "text", mono: true, advanced: true,
    placeholder: "^https://(www\\.)?example\\.com/", help: "A JavaScript regular expression. Overrides the domain list.",
  },
  {
    key: "forceInternalNavigation", label: "Keep every link inside the app", group: "navigation", kind: "bool", advanced: true,
    risk: "Every site then opens in a window without an address bar, which makes look-alike pages hard to spot.",
  },

  // Content
  {
    key: "inject", label: "Extra CSS and JS files", group: "content", kind: "files", extensions: ["css", "js"], advanced: true,
    help: "Local files, added after the CSS and JavaScript above.",
  },
  {
    key: "runScriptsEarly", label: "Run custom JavaScript early", group: "content", kind: "bool", advanced: true,
    help: "Runs it as each page starts, before the site's own scripts, instead of once the page has loaded. The page is still empty then. Apps built with pake-cli always wait.",
  },

  // Extensions
  {
    key: "extensions", label: "Extensions", group: "extensions", kind: "extensions", platforms: ["windows", "macos"],
    help: "Choose the folder that holds an extension's manifest.json. Nativy copies it into the app when the app is made; on macOS it needs macOS 15.4 or later.",
  },

  // Downloads
  {
    key: "downloadDir", label: "Download folder", group: "downloads", kind: "folder", placeholder: "System Downloads folder",
    help: "An absolute path, or ~/… relative to the user's home when the app runs.",
  },

  // Privacy
  { key: "incognito", label: "Incognito", group: "privacy", kind: "bool", help: "Nothing is stored between launches. Also turns off reopening the last page and saved passwords." },
  { key: "passwordAutosave", label: "Offer to save passwords", group: "privacy", kind: "bool", platforms: ["windows"], help: "The WebView2 password manager." },
  { key: "basicAuth", label: "HTTP Basic sign-in prompt", group: "privacy", kind: "bool", platforms: ["macos"], help: "Other platforms show the engine's own prompt." },
  {
    key: "blockAds", label: "Block ads", group: "blocking", kind: "bool",
    help: "EasyList. Ads played inside a video (YouTube, Twitch) are not blocked. On Windows a page or frame itself is never blocked, only what it loads.",
  },
  { key: "blockTrackers", label: "Block trackers", group: "blocking", kind: "bool", help: "EasyPrivacy: analytics and tracking requests." },
  {
    key: "blockCookieNotices", label: "Hide cookie notices", group: "blocking", kind: "bool",
    help: "AdGuard's Cookie Notices list. Covers many sites, not all. Hiding a notice neither accepts nor refuses cookies.",
  },
  { key: "blockChina", label: "Block ads on Chinese sites", group: "blocking", kind: "bool", advanced: true, help: "EasyList China." },
  {
    key: "blockingAllow", label: "Don't block on these sites", group: "blocking", kind: "text", mono: true,
    placeholder: "shop.example, bank.example",
    help: "Nothing is blocked or hidden on these sites or their subdomains. Add a site that breaks.",
    disabledWhen: (o) => (o.blockAds || o.blockTrackers || o.blockCookieNotices || o.blockChina ? null : "Turn on a list above first."),
  },
  {
    key: "camera", label: "Camera access", group: "privacy", kind: "bool", platforms: ["macos"],
    risk: "macOS WebKit then grants the camera to every site the app opens, without asking.",
    help: "Windows and Linux always ask per site.",
  },
  {
    key: "microphone", label: "Microphone access", group: "privacy", kind: "bool", platforms: ["macos"],
    risk: "macOS WebKit then grants the microphone to every site the app opens, without asking.",
    help: "Windows and Linux always ask per site.",
  },

  // Network
  {
    key: "proxyUrl", label: "Proxy", group: "network", kind: "text", mono: true, placeholder: "http://127.0.0.1:7890",
    help: "http:// or socks5:// only. On macOS it works only when built on macOS 14 or later.",
  },
  { key: "userAgent", label: "User agent", group: "network", kind: "text", mono: true, placeholder: "Built-in browser user agent", advanced: true },
  {
    key: "ignoreCertificateErrors", label: "Ignore certificate errors", group: "network", kind: "bool", advanced: true,
    help: "Windows: every site. macOS: the app's main host. Linux: no effect.",
    risk: "Anyone on the network can then read and change what the app loads. Use only for local test servers.",
  },
  {
    key: "wasm", label: "WebAssembly threads (SharedArrayBuffer)", group: "network", kind: "bool", advanced: true, platforms: ["windows"],
    help: "On macOS and Linux it only covers local apps, so it has no effect on websites there.",
  },

  // Packaging
  { key: "appVersion", label: "Version", group: "packaging", kind: "text", mono: true, short: true, placeholder: "1.0.0" },
  { key: "targets", label: "Format", group: "packaging", kind: "select", choices: targetChoices },
  {
    key: "installerLanguage", label: "Installer language", group: "packaging", kind: "select", platforms: ["windows"],
    choices: () => INSTALLER_LANGUAGES.map((l) => ({ value: l, label: `${LANGUAGE_NAMES[l] ?? l} (${l})` })),
  },
  {
    key: "install", label: "Install into /Applications", group: "packaging", kind: "bool", platforms: ["macos"],
    risk: "An existing copy with the same name is replaced without asking.",
  },
  { key: "multiArch", label: "Universal binary", group: "packaging", kind: "bool", platforms: ["macos"], advanced: true },
  {
    key: "bundle", label: "Make installer packages", group: "packaging", kind: "bool", platforms: ["linux"], advanced: true,
    help: "Turn off to build only the executable.",
  },
  {
    key: "windowsToolchain", label: "Toolchain", group: "packaging", kind: "select", platforms: ["windows"], advanced: true,
    choices: () => [
      { value: "", label: "MSVC (default)" },
      { value: "msvc", label: "MSVC" },
      { value: "gnu", label: "GNU (x64 only)" },
    ],
  },
  { key: "debug", label: "Debug build", group: "packaging", kind: "bool", advanced: true, help: "Slower, larger, with developer tools and verbose logs." },
];

/** FEATURES.md §7: limitations inherited from Pake, shown in About and on app details. */
export const PLATFORM_LIMITS: { limit: string; platforms: string }[] = [
  { limit: "Hidden title bar is macOS only; Windows and Linux use a frameless window instead.", platforms: "macOS" },
  { limit: "Tray icon has a menu but no click action; global shortcuts are unreliable on Wayland; sign-in popups open in the same window and do not close themselves.", platforms: "Linux" },
  { limit: "No taskbar badge. WebAssembly threads (--wasm) only take effect here.", platforms: "Windows" },
  { limit: "No native menu: shortcuts live in the page and stop working after navigating to another site.", platforms: "Windows, Linux" },
  { limit: "A proxy needs the app to be built on macOS 14 or later.", platforms: "macOS" },
  { limit: "Proxies can be http or socks5 only.", platforms: "All" },
  { limit: "Ignoring certificate errors affects every site on Windows, one host on macOS and nothing on Linux.", platforms: "All" },
  { limit: "Passkeys: app-bound on macOS, the engine's own on Windows, none on Linux.", platforms: "All" },
  { limit: "In-app cache clearing is macOS only; Nativy's Reset app data covers every platform.", platforms: "All" },
  { limit: "Builds are unsigned, so SmartScreen (Windows) and Gatekeeper (macOS) show a warning on first launch.", platforms: "Windows, macOS" },
];

export function optionsByGroup(group: GroupId): OptionDef[] {
  return OPTIONS.filter((o) => o.group === group);
}

/** How many options in a group differ from the defaults (for the group header). */
export function changedCount(group: GroupId, o: AppOptions, d: AppOptions): number {
  return optionsByGroup(group).filter((def) => JSON.stringify(o[def.key]) !== JSON.stringify(d[def.key])).length;
}
