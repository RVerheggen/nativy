// The README screenshots: Nativy's own interface in the browser preview's
// showcase library (`?showcase`), photographed by a headless Edge or Chrome
// at the app's default window size and twice its pixel density. Nothing
// shows on screen.
//
//   npm run dev            (in another terminal: the preview on port 1420)
//   npm run screenshots    (writes docs/screenshots/*.png)
//
// Set BROWSER to a Chrome or Edge executable if neither is found.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "docs", "screenshots");
const PREVIEW = "http://localhost:1420/?showcase";
const [WIDTH, HEIGHT, SCALE] = [1120, 740, 2];

const SHOTS = [
  { file: "applications.png", scheme: "light", steps: [["click", "Grid view"]] },
  { file: "applications-dark.png", scheme: "dark", steps: [["click", "List view"]] },
  { file: "app-page.png", scheme: "light", steps: [["click", "List view"], ["click", "Mail, open details"], ["wait", "Launch"]] },
  { file: "editor.png", scheme: "light", steps: [["click", "List view"], ["click", "Mail, open details"], ["click", "Edit"], ["wait", "Save changes"]] },
];

function browserPath() {
  const candidates = [
    process.env.BROWSER,
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/microsoft-edge",
  ];
  const found = candidates.find((p) => p && existsSync(p));
  if (!found) throw new Error("No Chrome or Edge found: set BROWSER to one.");
  return found;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function until(what, test, timeoutMs = 10_000) {
  const end = Date.now() + timeoutMs;
  for (;;) {
    const value = await test().catch(() => null);
    if (value) return value;
    if (Date.now() > end) throw new Error(`Timed out waiting for ${what}`);
    await sleep(100);
  }
}

/** One DevTools protocol connection to a page. */
async function connect(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = () => reject(new Error("Cannot reach the browser"));
  });
  let next = 1;
  const pending = new Map();
  ws.onmessage = (event) => {
    const msg = JSON.parse(event.data);
    const waiter = pending.get(msg.id);
    if (!waiter) return;
    pending.delete(msg.id);
    if (msg.error) waiter.reject(new Error(msg.error.message));
    else waiter.resolve(msg.result);
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = next++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  return { send, close: () => ws.close() };
}

// A button by its accessible name: aria-label, else its text, else the
// title. Exact first, then a prefix ("Applications (Ctrl+1)").
const FIND = `(name) => {
  const buttons = [...document.querySelectorAll("button, [role=button]")];
  const label = (b) => (b.getAttribute("aria-label") || b.textContent || b.title || "").trim();
  return buttons.find((b) => label(b) === name) || buttons.find((b) => label(b).startsWith(name));
}`;

async function main() {
  try {
    await fetch(PREVIEW);
  } catch {
    throw new Error("The preview is not running: start it with `npm run dev` first.");
  }
  mkdirSync(OUT, { recursive: true });
  const profile = mkdtempSync(join(tmpdir(), "nativy-shots-"));
  const browser = spawn(
    browserPath(),
    ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "--hide-scrollbars", "--force-color-profile=srgb", "about:blank"],
    { stdio: "ignore" },
  );
  try {
    const port = await until("the browser", async () => readFileSync(join(profile, "DevToolsActivePort"), "utf8").split("\n")[0]);
    const page = await until("a page", async () => {
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      return targets.find((t) => t.type === "page");
    });
    const cdp = await connect(page.webSocketDebuggerUrl);
    const evaluate = async (expression) => (await cdp.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result.value;
    const has = (name) => evaluate(`!!(${FIND})(${JSON.stringify(name)})`);

    await cdp.send("Page.enable");
    await cdp.send("Emulation.setDeviceMetricsOverride", { width: WIDTH, height: HEIGHT, deviceScaleFactor: SCALE, mobile: false });
    for (const shot of SHOTS) {
      await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: shot.scheme }] });
      await cdp.send("Page.navigate", { url: PREVIEW });
      await until("the library", () => has("Grid view"));
      for (const [kind, name] of shot.steps) {
        await until(`"${name}"`, () => has(name));
        if (kind === "click") await evaluate(`(${FIND})(${JSON.stringify(name)}).click()`);
        await sleep(250);
      }
      // No focus ring or caret; let transitions and icons settle.
      await evaluate("document.activeElement && document.activeElement.blur()");
      await sleep(600);
      const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(OUT, shot.file), Buffer.from(data, "base64"));
      console.log(`docs/screenshots/${shot.file}`);
    }
    cdp.close();
  } finally {
    const exited = new Promise((r) => browser.once("exit", r));
    browser.kill();
    await Promise.race([exited, sleep(3000)]);
    try {
      rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
    } catch {
      // A helper process may still hold a file; the temp folder is the OS's to clear.
    }
  }
}

main().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
