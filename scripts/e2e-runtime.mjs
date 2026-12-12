// End-to-end check of apps made from Nativy's runtime (REWRITE_PLAN.md
// phases 2 and 3; the checks of FEATURE_AUDIT 13.3), on Windows, macOS and
// Linux.
//
//   node scripts/e2e-runtime.mjs [path to the runtime binary]
//
// It serves a test page on app.localhost, makes an app for it the way Nativy
// does (the ignored `e2e_runtime_app` test), leaves saved state from "older
// settings" behind and starts the app. The page runs the checks itself and
// posts what it finds back to this server, so no browser debugging protocol
// is needed (macOS and Linux webviews have none):
//   - functions (IPC) work on www.app.localhost, a subdomain of the address;
//   - custom CSS is there before the page's first script, under a strict
//     Content-Security-Policy, and its @import rules load;
//   - the window opens at the configured size in logical pixels;
//   - a changed address and size win over the saved last page and window;
//   - a changed Zoom setting wins over the remembered zoom, once.
// Then it makes an app from a local folder and checks that it opens its own
// copy of the pages, with the files next to them, custom CSS and functions.
//
// macOS and Linux may need `app.localhost` and `www.app.localhost` in
// /etc/hosts (CI adds them); Linux needs a display (CI uses xvfb-run).
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { gzipSync } from "node:zlib";
import { homedir, tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const os = process.platform === "win32" ? "windows" : process.platform === "darwin" ? "macos" : "linux";
/** Whether this Mac runs macOS `major.minor` or later. */
const macosAtLeast = (major, minor) => {
  const [a = 0, b = 0] = String(spawnSync("sw_vers", ["-productVersion"]).stdout ?? "").trim().split(".").map(Number);
  return a > major || (a === major && b >= minor);
};
const runtime = resolve(process.argv[2] ?? join(root, "src-tauri", "resources", "runtime", os === "windows" ? "nativy-runtime.exe" : "nativy-runtime"));
const PORT = 47613;
const address = `http://app.localhost:${PORT}/start`;
const report = `http://127.0.0.1:${PORT}/report`;

// Where the runtime keeps an app's saved state (`saved_state.rs`, the `dirs`
// crate): the data folder and the config folder.
const home = homedir();
const dataBase = { windows: process.env.APPDATA, macos: join(home, "Library", "Application Support"), linux: process.env.XDG_DATA_HOME || join(home, ".local", "share") }[os];
const configBase = { windows: process.env.APPDATA, macos: dataBase, linux: process.env.XDG_CONFIG_HOME || join(home, ".config") }[os];
// Every folder an app's data can end up in, for the clean-up. Built for this
// platform only: the others' variables (APPDATA) are not set here.
const dataFolders = (id) =>
  ({
    windows: () => [join(process.env.APPDATA, id), join(process.env.LOCALAPPDATA, id)],
    macos: () => ["Application Support", "Caches", "WebKit", "HTTPStorages", "Saved Application State"].map((f) => join(home, "Library", f, f === "Saved Application State" ? `${id}.savedState` : id)),
    linux: () => [join(dataBase, id), join(configBase, id), join(process.env.XDG_CACHE_HOME || join(home, ".cache"), id)],
  })[os]();

// The test page. `/start` sends the app on to www., as many sites do. Its
// first script sets a strict policy (styles only from the site's own files)
// and reads the custom CSS before anything else of the page's own runs.
// Then it checks, reports to /report and reloads itself through the steps.
// Blocking is tried on scripts from 127.0.0.1: an app on Windows never
// blocks *.localhost, which Tauri and Wry answer themselves.
const CSP = `default-src 'self'; style-src 'self'; script-src 'self' 'unsafe-inline' http://127.0.0.1:${PORT}`;
const page = `<!doctype html><html><head><title>Nativy E2E</title>
<script>
{ const meta = document.createElement("meta"); meta.httpEquiv = "Content-Security-Policy"; meta.content = ${JSON.stringify(CSP)}; document.head.append(meta); }
const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const probeAtHead = css("--nativy-probe");
// A second into the page, while a slow script still holds it up: an app
// made from the runtime shows its window at once, not when the page is done.
let whileLoading = null;
setTimeout(() => { whileLoading = { visibility: document.visibilityState, readyState: document.readyState }; }, 1000);
const violations = [];
document.addEventListener("securitypolicyviolation", (e) => violations.push(e.violatedDirective + " " + (e.blockedURI || "inline")));
let pageStyleBlocked = null;
document.addEventListener("DOMContentLoaded", () => {
  const s = document.createElement("style");
  s.textContent = ":root { --page-style: 1 }";
  document.head.append(s);
  pageStyleBlocked = !s.sheet;
});
const send = (data) => fetch("/report", { method: "POST", body: JSON.stringify(data) });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
window.addEventListener("load", async () => {
  const step = Number(sessionStorage.getItem("nativy-e2e-step") || "0");
  try {
    if (step === 0) {
      let imported = false;
      for (let i = 0; i < 40 && !(imported = css("--nativy-import") === "1"); i++) await sleep(250);
      const invoke = window.__PAKE_NATIVE__ && window.__PAKE_NATIVE__.core && window.__PAKE_NATIVE__.core.invoke;
      const ipc = invoke ? await invoke("set_zoom", { percent: 100 }).then(() => "ok", (e) => String(e)) : "no __PAKE_NATIVE__";
      // WebKitGTK can report no size at load, before the window is laid out.
      for (let i = 0; i < 40 && !(innerWidth > 0 && innerHeight > 0); i++) await sleep(250);
      const blocking = { ad: window.__nativyAd === true, control: window.__nativyControl === true, hidden: getComputedStyle(document.querySelector(".nativy-e2e-ad")).display === "none" };
      // The test extension's content script marks the page (Windows, and macOS 15.4 or later).
      let extension = false;
      for (let i = 0; i < 24 && !(extension = document.documentElement.dataset.nativyExtension === "1"); i++) await sleep(250);
      await send({ step, href: location.href, pageStyleBlocked, violations, probeAtHead, size: [innerWidth, innerHeight], screen: [screen.availWidth, screen.availHeight], imported, ipc, blocking, whileLoading, extension, sharedMemory: typeof SharedArrayBuffer === "function" });
      // The setting is 100. A remembered zoom from an older setting (90)
      // gives way once; a zoom chosen since then is kept.
      localStorage.setItem("nativyZoomSetting", "90");
      localStorage.setItem("htmlZoom", "70%");
    } else if (step === 1) {
      await send({ step, zoom: localStorage.getItem("htmlZoom") });
      localStorage.setItem("htmlZoom", "80%");
    } else {
      await send({ step, zoom: localStorage.getItem("htmlZoom") });
      return;
    }
    sessionStorage.setItem("nativy-e2e-step", String(step + 1));
    location.reload();
  } catch (error) {
    send({ step, error: String(error) });
  }
});
</script>
<script src="http://127.0.0.1:${PORT}/nativy-e2e-ad.js"></script>
<script src="http://127.0.0.1:${PORT}/nativy-e2e-control.js"></script>
</head><body><p>Nativy end-to-end page</p><div class="nativy-e2e-ad">ad</div></body></html>`;

const reports = [];
let reported = () => {};
const server = createServer((req, res) => {
  if (req.url === "/start") {
    res.writeHead(302, { Location: `http://www.app.localhost:${PORT}/page` });
    return res.end();
  }
  if (req.url === "/nativy-e2e-ad.js" || req.url === "/nativy-e2e-control.js") {
    // The control script takes 2 seconds, so the page is still loading when
    // it checks whether its window shows.
    const delay = req.url === "/nativy-e2e-control.js" ? 2000 : 0;
    setTimeout(() => {
      res.writeHead(200, { "Content-Type": "text/javascript" });
      res.end(req.url === "/nativy-e2e-ad.js" ? "window.__nativyAd = true;" : "window.__nativyControl = true;");
    }, delay);
    return;
  }
  if (req.url === "/extra.css") {
    res.writeHead(200, { "Content-Type": "text/css" });
    return res.end(":root { --nativy-import: 1; }");
  }
  if (req.url === "/report" && req.method === "POST") {
    let body = "";
    req.on("data", (chunk) => (body += chunk));
    req.on("end", () => {
      try {
        reports.push(JSON.parse(body));
        reported();
      } catch (_) {}
      res.writeHead(204, { "Access-Control-Allow-Origin": "*" });
      res.end();
    });
    return;
  }
  // As a header too. Filtering proxies such as AdGuard rewrite the header
  // (and any <meta> policy) to allow inline styles, but not the policy the
  // page's script adds.
  res.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Content-Security-Policy": CSP });
  res.end(page);
});
await new Promise((r) => server.listen(PORT, "127.0.0.1", r));

let failures = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};
const made = [];

try {
  await webApp();
} catch (error) {
  check(`web app: ${error.message}`, false);
}
try {
  await localApp();
} catch (error) {
  check(`local app: ${error.message}`, false);
} finally {
  server.close();
  for (const app of made) await removeApp(app);
}
console.log(failures ? `${failures} check(s) failed.` : "All checks passed.");
process.exit(failures ? 1 : 0);

// An app for the test page, with saved state from older settings.
async function webApp() {
  // Nativy's list cache, checked today, its ads list a test one: blocking
  // reads the lists from here, not from the runtime.
  const filters = mkdtempSync(join(tmpdir(), "nativy-e2e-filters-"));
  for (const group of ["ads", "trackers", "cookies", "china", "unbreak"]) writeFileSync(join(filters, `${group}.txt.gz`), "");
  writeFileSync(join(filters, "ads.txt.gz"), gzipSync(["! Title: Nativy e2e", "/nativy-e2e-ad.js", "##.nativy-e2e-ad", ""].join("\n")));
  writeFileSync(join(filters, "state.json"), JSON.stringify({ checked: Math.floor(Date.now() / 1000), lists: {} }));
  // An unpacked extension whose content script marks every page. WebView2
  // runs extensions, WebKit from macOS 15.4 (`WKWebExtensionController`);
  // Linux has none.
  const extension = mkdtempSync(join(tmpdir(), "nativy-e2e-extension-"));
  writeFileSync(join(extension, "manifest.json"), JSON.stringify({
    manifest_version: 3, name: "Nativy e2e marker", version: "1.0",
    content_scripts: [{ matches: ["*://*/*"], js: ["mark.js"], run_at: "document_start" }],
  }));
  writeFileSync(join(extension, "mark.js"), 'document.documentElement.dataset.nativyExtension = "1";');
  const withExtension = os === "windows" || (os === "macos" && macosAtLeast(15, 4));
  // WebAssembly threads are a WebView2 switch; WebKit ignores it.
  const withWasm = os === "windows";
  const app = makeApp({
    NATIVY_E2E_URL: address,
    NATIVY_E2E_FILTERS: filters,
    ...(withExtension ? { NATIVY_E2E_EXTENSION: extension } : {}),
    ...(withWasm ? { NATIVY_E2E_WASM: "1" } : {}),
  });
  if (os === "macos" && !withExtension) console.log("skip an added extension runs on the page: this macOS is older than 15.4");
  app.extra = [filters, extension];

  // State an older version of the app's settings left: another address, a
  // last page there, and a 500 x 400 window.
  mkdirSync(join(dataBase, app.identifier), { recursive: true });
  mkdirSync(join(configBase, app.identifier), { recursive: true });
  writeFileSync(
    join(dataBase, app.identifier, "nativy-settings.json"),
    JSON.stringify({ url: `http://app.localhost:${PORT}/old`, width: 500, height: 400, maximize: false, decorated: true }),
  );
  writeFileSync(join(dataBase, app.identifier, "last-url.txt"), `http://www.app.localhost:${PORT}/old-page`);
  writeFileSync(
    join(configBase, app.identifier, ".window-state.json"),
    JSON.stringify({ pake: { width: 500, height: 400, x: 40, y: 40, prev_x: 40, prev_y: 40, maximized: false, visible: true, decorated: true, fullscreen: false } }),
  );

  launch(app);
  const first = await waitForReport(app, (r) => r.step === 0, "the page's checks");
  if (first.error) throw new Error(`the page failed: ${first.error}`);
  check("opens the configured address, not the old last page", first.href === `http://www.app.localhost:${PORT}/page`, first.href);
  // The page's own <style> elements must be blocked, or the CSP checks prove nothing.
  check("the page's Content-Security-Policy is in force", first.pageStyleBlocked === true, JSON.stringify(first.violations));
  check("custom CSS is there before the page's first script", first.probeAtHead === "1", JSON.stringify(first.probeAtHead));
  // A window taller than the screen's work area is shrunk to fit it, with
  // 40 pixels left for the title bar (the runtime's fit_to_work_area); CI's
  // macOS display is that small. On a display with room, exactly 640. The
  // page's screen.availHeight is 3 points more than the work area AppKit
  // gives the runtime (677 against 674 on CI), hence the margin. (The page
  // on macOS used to be 32 short: Tauri's normal title bar counted in the
  // size, FEATURE_AUDIT 13.4.)
  const [w, h] = first.size;
  const [, available] = first.screen;
  const tall = Math.min(640, available - 40);
  check(
    "opens at 900 x 640 logical pixels, not the old saved size",
    Math.abs(w - 900) <= 1 && h <= tall + 1 && h >= tall - 4,
    `${w} x ${h} (expected 900 x ${tall}; work area ${first.screen.join(" x ")})`,
  );
  check("custom CSS's @import rules load", first.imported === true);
  check("functions work on www., a subdomain of the address", first.ipc === "ok", first.ipc);
  const b = first.blocking;
  check("blocking uses Nativy's cached lists: the ad script is blocked, the other loads", !b.ad && b.control, JSON.stringify(b));
  check("blocking hides elements, under a strict Content-Security-Policy", b.hidden, JSON.stringify(b));
  if (withExtension) check("an added extension runs on the page", first.extension === true, String(first.extension));
  // The page sends no COOP/COEP headers, so only the runtime's switch makes it there.
  if (withWasm) check("WebAssembly threads: SharedArrayBuffer is there", first.sharedMemory === true, String(first.sharedMemory));
  const w8 = first.whileLoading;
  check("the window shows while the page is still loading", w8?.visibility === "visible" && w8?.readyState === "loading", JSON.stringify(w8));
  const reset = await waitForReport(app, (r) => r.step === 1, "the reload after a changed Zoom setting");
  check("a changed Zoom setting wins over the remembered zoom", reset.zoom === "100%", reset.zoom ?? reset.error);
  const kept = await waitForReport(app, (r) => r.step === 2, "the reload after zooming");
  check("zoom chosen since the setting changed is kept", kept.zoom === "80%", kept.zoom ?? kept.error);
  // The page's background (its custom CSS) is remembered a moment after
  // load, so the next start opens the window in it.
  const colourFile = join(dataBase, app.identifier, "page-background.txt");
  let colour = "";
  for (let i = 0; i < 20 && colour !== "18,52,86"; i++) {
    await new Promise((r) => setTimeout(r, 250));
    colour = existsSync(colourFile) ? readFileSync(colourFile, "utf8").trim() : "";
  }
  check("the page's background colour is remembered for the next start", colour === "18,52,86", colour || "no page-background.txt");
  await stop(app);
}

// An app that opens a local folder: index.html, a script and an image next
// to it, served from the app's own copy in nativy/site.
async function localApp() {
  const pages = mkdtempSync(join(tmpdir(), "nativy-e2e-pages-"));
  mkdirSync(join(pages, "img"));
  writeFileSync(
    join(pages, "index.html"),
    `<!doctype html><html><head><title>Local</title>
<script>window.__probeAtHead = getComputedStyle(document.documentElement).getPropertyValue("--nativy-probe").trim();</script>
<script src="app.js"></script></head><body><img id="pic" src="img/dot.svg">
<script>
window.addEventListener("load", async () => {
  const invoke = window.__PAKE_NATIVE__ && window.__PAKE_NATIVE__.core && window.__PAKE_NATIVE__.core.invoke;
  const ipc = invoke ? await invoke("set_zoom", { percent: 100 }).then(() => "ok", (e) => String(e)) : "no __PAKE_NATIVE__";
  const data = { local: true, href: location.href, script: window.__scriptNextToPage === true, image: document.getElementById("pic").naturalWidth, probe: window.__probeAtHead, ipc };
  fetch(${JSON.stringify(report)}, { method: "POST", mode: "no-cors", body: JSON.stringify(data) });
});
</script></body></html>`,
  );
  writeFileSync(join(pages, "app.js"), "window.__scriptNextToPage = true;");
  writeFileSync(join(pages, "img", "dot.svg"), `<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>`);
  const app = makeApp({ NATIVY_E2E_LOCAL: pages });
  // The app has its own copy: the original can go.
  rmSync(pages, { recursive: true, force: true });

  launch(app);
  const found = await waitForReport(app, (r) => r.local, "the local page's checks");
  // Tauri opens index.html as the site's root: http://tauri.localhost/ on
  // Windows, tauri://localhost elsewhere (WebKitGTK leaves out the slash).
  check("a local app opens its entry page from its own folder", /^(https?:\/\/tauri\.localhost|tauri:\/\/localhost)(\/(index\.html)?)?$/.test(found.href), found.href);
  check("files next to the page load", found.script === true && found.image === 8, JSON.stringify([found.script, found.image]));
  check("custom CSS is there before a local page's first script", found.probe === "1", JSON.stringify(found.probe));
  check("functions work on a local page", found.ipc === "ok", found.ipc);
  await stop(app);
}

// Make an app as Nativy does (the ignored `e2e_runtime_app` test).
function makeApp(env) {
  const work = mkdtempSync(join(tmpdir(), "nativy-e2e-"));
  const app = { work };
  made.push(app);
  const result = spawnSync(
    "cargo",
    ["test", "--manifest-path", join(root, "src-tauri", "Cargo.toml"), "--no-default-features", "--lib", "runtimeapp::tests::e2e_runtime_app", "--", "--exact", "--ignored", "--nocapture"],
    { stdio: "inherit", shell: os === "windows", env: { ...process.env, NATIVY_RUNTIME: runtime, NATIVY_E2E_DIR: work, ...env } },
  );
  if (result.status !== 0) throw new Error("making the app failed");
  Object.assign(app, JSON.parse(readFileSync(join(work, "app.json"), "utf8")));
  // A macOS bundle's program, started directly so it can be stopped.
  if (os === "macos") {
    const programs = join(app.exe, "Contents", "MacOS");
    app.program = join(programs, readdirSync(programs)[0]);
  } else {
    app.program = app.exe;
  }
  return app;
}

function launch(app) {
  app.exited = null;
  app.process = spawn(app.program, [], { stdio: "ignore" });
  app.process.on("exit", (code) => (app.exited = code));
}

// The first report `test` accepts, waiting up to `seconds` (WebView2 and
// WebKit can be slow to start the first time on a fresh machine).
async function waitForReport(app, test, what, seconds = 60) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const found = reports.find(test);
    if (found) return found;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}. ${diagnose(app)}`);
    await new Promise((r) => {
      reported = r;
      setTimeout(r, 500);
    });
  }
}

// Why an app never reported: an exit, a start-up error (on Windows also in
// a message box, which waits), or the windows it has.
function diagnose(app) {
  const lines = [app.exited === null ? "The app is still running." : `The app exited with code ${app.exited}.`];
  // `last-error.txt` sits next to app.json, but in the data folder for a
  // macOS bundle (the runtime's `report_dir`).
  const reportDir = os === "macos" ? join(dataBase, app.identifier, "nativy") : join(dirname(app.exe), "nativy");
  for (const file of ["last-error.txt", "last-warnings.txt"]) {
    if (existsSync(join(reportDir, file))) lines.push(`${file}: ${readFileSync(join(reportDir, file), "utf8").trim()}`);
  }
  if (os === "windows") {
    const tasks = spawnSync("tasklist", ["/v", "/fo", "csv", "/fi", `IMAGENAME eq ${basename(app.exe)}`], { encoding: "utf8" });
    const rows = (out) => out.trim().split(/\r?\n/).slice(1);
    const titles = rows(tasks.stdout).map((row) => row.split('","').pop()?.replace(/"\s*$/, ""));
    lines.push(`Its windows: ${titles.join("; ") || "none"}`);
    const webviews = spawnSync("tasklist", ["/fo", "csv", "/fi", "IMAGENAME eq msedgewebview2.exe"], { encoding: "utf8" });
    lines.push(`WebView2 processes: ${rows(webviews.stdout).filter((row) => row.startsWith('"')).length}`);
  }
  lines.push(`Reports so far: ${JSON.stringify(reports)}`);
  return lines.join(" ");
}

async function stop(app) {
  if (app.process) {
    app.process.kill();
    app.process = null;
    await new Promise((r) => setTimeout(r, 1000));
  }
}

// Nativy's own removal (folder or bundle, shortcut or menu entry, uninstall
// entry), then the app's data: saved state and the webview's profile.
async function removeApp(app) {
  await stop(app);
  spawnSync(
    "cargo",
    ["test", "--manifest-path", join(root, "src-tauri", "Cargo.toml"), "--no-default-features", "--lib", "runtimeapp::tests::e2e_runtime_app_removed", "--", "--exact", "--ignored"],
    { stdio: "ignore", shell: os === "windows", env: { ...process.env, NATIVY_E2E_DIR: app.work } },
  );
  rmSync(app.work, { recursive: true, force: true });
  for (const folder of app.extra ?? []) rmSync(folder, { recursive: true, force: true });
  for (const folder of app.identifier ? dataFolders(app.identifier) : []) {
    rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
  }
}
