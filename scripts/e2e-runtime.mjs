// End-to-end check of an app made from Nativy's runtime (REWRITE_PLAN.md
// phase 2; the checks of FEATURE_AUDIT 13.3). Windows only for now.
//
//   node scripts/e2e-runtime.mjs [path to nativy-runtime.exe]
//
// It serves a test page on app.localhost, makes an app for it the way Nativy
// does (the ignored `e2e_runtime_app` test), leaves saved state from "older
// settings" behind, starts the app with WebView2's DevTools port open, and
// checks in the running page:
//   - functions (IPC) work on www.app.localhost, a subdomain of the address;
//   - custom CSS is there before the page's first script, under a strict
//     Content-Security-Policy, and its @import rules load;
//   - the window opens at the configured size in logical pixels;
//   - a changed address and size win over the saved last page and window;
//   - a changed Zoom setting wins over the remembered zoom, once;
// then makes an app from a local folder and checks that it opens its own
// copy of the pages, with the files next to them, custom CSS and functions.
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const runtime = resolve(process.argv[2] ?? join(root, "src-tauri", "resources", "runtime", "nativy-runtime.exe"));
const PORT = 47613;
const DEVTOOLS = 9333;
const address = `http://app.localhost:${PORT}/start`;

if (process.platform !== "win32") {
  console.log("e2e-runtime: Windows only for now; skipped.");
  process.exit(0);
}

// The test page. `/start` sends the app on to www., as many sites do. The
// head script runs before anything else of the page's own.
const CSP = "default-src 'self'; style-src 'self'; script-src 'self' 'unsafe-inline'";
const page = `<!doctype html><html><head><title>Nativy E2E</title>
<script>{ const meta = document.createElement("meta"); meta.httpEquiv = "Content-Security-Policy"; meta.content = ${JSON.stringify(CSP)}; document.head.append(meta); }
window.__probeAtHead = getComputedStyle(document.documentElement).getPropertyValue("--nativy-probe").trim();
window.__violations = [];
document.addEventListener("securitypolicyviolation", (e) => window.__violations.push(e.violatedDirective + " " + (e.blockedURI || "inline")));
document.addEventListener("DOMContentLoaded", () => {
  const s = document.createElement("style");
  s.textContent = ":root { --page-style: 1 }";
  document.head.append(s);
  window.__pageStyleBlocked = !s.sheet;
});</script>
</head><body><p>Nativy end-to-end page</p></body></html>`;
const server = createServer((req, res) => {
  if (req.url === "/start") {
    res.writeHead(302, { Location: `http://www.app.localhost:${PORT}/page` });
    return res.end();
  }
  if (req.url === "/extra.css") {
    res.writeHead(200, { "Content-Type": "text/css" });
    return res.end(":root { --nativy-import: 1; }");
  }
  // Styles only from the site's own files: no <style> elements. As a header,
  // and again from the page's first script, because filtering proxies such
  // as AdGuard rewrite the header and any <meta> policy to allow inline
  // styles; one built by a script they do not see.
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

// An app for the test page, with saved state from older settings.
async function webApp() {
  const app = makeApp({ NATIVY_E2E_URL: address });

  // State an older version of the app's settings left: another address, a
  // last page there, and a 500 x 400 window.
  const appData = join(process.env.APPDATA, app.identifier);
  mkdirSync(appData, { recursive: true });
  writeFileSync(
    join(appData, "nativy-settings.json"),
    JSON.stringify({ url: `http://app.localhost:${PORT}/old`, width: 500, height: 400, maximize: false, decorated: true }),
  );
  writeFileSync(join(appData, "last-url.txt"), `http://www.app.localhost:${PORT}/old-page`);
  writeFileSync(
    join(appData, ".window-state.json"),
    JSON.stringify({ pake: { width: 500, height: 400, x: 40, y: 40, prev_x: 40, prev_y: 40, maximized: false, visible: true, decorated: true, fullscreen: false } }),
  );

  const { cdp, run } = await launch(app, DEVTOOLS);
  await waitFor(() => run(`document.readyState === "complete" && location.pathname === "/page"`), "the page to load");

  const href = await run("location.href");
  check("opens the configured address, not the old last page", href === `http://www.app.localhost:${PORT}/page`, href);
  // The page's own <style> elements must be blocked, or the CSP checks prove nothing.
  const blocked = await run("window.__pageStyleBlocked");
  check("the page's Content-Security-Policy is in force", blocked === true, JSON.stringify(await run("window.__violations")));
  const probe = await run("window.__probeAtHead");
  check("custom CSS is there before the page's first script", probe === "1", JSON.stringify(probe));
  const size = await run("[innerWidth, innerHeight]");
  check("opens at 900 x 640 logical pixels, not the old saved size", Math.abs(size[0] - 900) <= 1 && Math.abs(size[1] - 640) <= 1, size.join(" x "));
  await waitFor(
    () => run(`getComputedStyle(document.documentElement).getPropertyValue("--nativy-import").trim() === "1"`),
    "the custom CSS's @import",
    10,
  ).then(() => check("custom CSS's @import rules load", true), (e) => check("custom CSS's @import rules load", false, e.message));
  const ipc = await run(`window.__PAKE_NATIVE__.core.invoke("set_zoom", { percent: 100 }).then(() => "ok", (e) => String(e))`);
  check("functions work on www., a subdomain of the address", ipc === "ok", ipc);

  // The setting is 100. A remembered zoom from an older setting (90) gives
  // way once; a zoom chosen since then is kept.
  await run(`localStorage.setItem("nativyZoomSetting", "90"); localStorage.setItem("htmlZoom", "70%")`);
  await reload(cdp, run);
  const reset = await run(`localStorage.getItem("htmlZoom")`);
  check("a changed Zoom setting wins over the remembered zoom", reset === "100%", reset);
  await run(`localStorage.setItem("htmlZoom", "80%")`);
  await reload(cdp, run);
  const kept = await run(`localStorage.getItem("htmlZoom")`);
  check("zoom chosen since the setting changed is kept", kept === "80%", kept);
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
<script src="app.js"></script></head><body><img id="pic" src="img/dot.svg"></body></html>`,
  );
  writeFileSync(join(pages, "app.js"), "window.__scriptNextToPage = true;");
  writeFileSync(join(pages, "img", "dot.svg"), `<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>`);
  const app = makeApp({ NATIVY_E2E_LOCAL: pages });
  // The app has its own copy: the original can go.
  rmSync(pages, { recursive: true, force: true });

  const { run } = await launch(app, DEVTOOLS + 1);
  await waitFor(() => run(`document.readyState === "complete"`), "the local page to load");
  const href = await run("location.href");
  // Tauri opens index.html as the site's root.
  check("a local app opens its entry page from its own folder", /^https?:\/\/tauri\.localhost\/(index\.html)?$/.test(href), href);
  const loaded = await run(`[window.__scriptNextToPage === true, document.getElementById("pic").naturalWidth]`);
  check("files next to the page load", loaded[0] === true && loaded[1] === 8, JSON.stringify(loaded));
  const probe = await run("window.__probeAtHead");
  check("custom CSS is there before a local page's first script", probe === "1", JSON.stringify(probe));
  const ipc = await run(`window.__PAKE_NATIVE__.core.invoke("set_zoom", { percent: 100 }).then(() => "ok", (e) => String(e))`);
  check("functions work on a local page", ipc === "ok", ipc);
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
    { stdio: "inherit", shell: true, env: { ...process.env, NATIVY_RUNTIME: runtime, NATIVY_E2E_DIR: work, ...env } },
  );
  if (result.status !== 0) throw new Error("making the app failed");
  return Object.assign(app, JSON.parse(readFileSync(join(work, "app.json"), "utf8")));
}

// Start the app with its DevTools port open, and connect to its page.
async function launch(app, port) {
  app.process = spawn(app.exe, [], {
    stdio: "ignore",
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
  });
  let exited = null;
  app.process.on("exit", (code) => (exited = code));
  let cdp;
  try {
    cdp = app.cdp = await connect(port);
  } catch (error) {
    throw new Error(`${error.message}. ${diagnose(app, exited)}`);
  }
  const run = (expression) => cdp.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }).then((r) => r.result?.value);
  return { cdp, run };
}

// Why an app never showed its page: an exit, a start-up error (the runtime
// also shows it in a message box, which waits), or the windows it has.
function diagnose(app, exited) {
  const lines = [exited === null ? "The app is still running." : `The app exited with code ${exited}.`];
  for (const file of ["last-error.txt", "last-warnings.txt"]) {
    try {
      lines.push(`${file}: ${readFileSync(join(dirname(app.exe), "nativy", file), "utf8").trim()}`);
    } catch (_) {}
  }
  const tasks = spawnSync("tasklist", ["/v", "/fo", "csv", "/fi", `IMAGENAME eq ${basename(app.exe)}`], { encoding: "utf8" });
  const rows = (out) => out.trim().split(/\r?\n/).slice(1);
  const titles = rows(tasks.stdout).map((row) => row.split('","').pop()?.replace(/"\s*$/, ""));
  lines.push(`Its windows: ${titles.join("; ") || "none"}`);
  const webviews = spawnSync("tasklist", ["/fo", "csv", "/fi", "IMAGENAME eq msedgewebview2.exe"], { encoding: "utf8" });
  lines.push(`WebView2 processes: ${rows(webviews.stdout).filter((row) => row.startsWith('"')).length}`);
  return lines.join(" ");
}

async function stop(app) {
  app.cdp?.close();
  app.cdp = null;
  if (app.process) {
    app.process.kill();
    app.process = null;
    await new Promise((r) => setTimeout(r, 1000));
  }
}

// Nativy's own removal (folder, shortcut, uninstall entry), then the app's
// data: saved state, and the WebView2 profile.
async function removeApp(app) {
  await stop(app);
  spawnSync(
    "cargo",
    ["test", "--manifest-path", join(root, "src-tauri", "Cargo.toml"), "--no-default-features", "--lib", "runtimeapp::tests::e2e_runtime_app_removed", "--", "--exact", "--ignored"],
    { stdio: "ignore", shell: true, env: { ...process.env, NATIVY_E2E_DIR: app.work } },
  );
  rmSync(app.work, { recursive: true, force: true });
  for (const base of app.identifier ? [process.env.APPDATA, process.env.LOCALAPPDATA] : []) {
    rmSync(join(base, app.identifier), { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
  }
}

console.log(failures ? `${failures} check(s) failed.` : "All checks passed.");
process.exit(failures ? 1 : 0);

async function waitFor(test, what, seconds = 30) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    try {
      if (await test()) return;
    } catch (_) {}
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
    await new Promise((r) => setTimeout(r, 250));
  }
}

async function reload(cdp, run) {
  await cdp.send("Page.reload", {});
  await new Promise((r) => setTimeout(r, 500));
  await waitFor(() => run(`document.readyState === "complete"`), "the reload");
}

// A minimal DevTools client for the app's page.
async function connect(port) {
  let target;
  await waitFor(async () => {
    const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
    target = targets.find((t) => t.type === "page" && t.url.startsWith("http"));
    return target;
  }, "the app's DevTools port", 60);
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r, j) => {
    ws.addEventListener("open", r, { once: true });
    ws.addEventListener("error", j, { once: true });
  });
  let next = 1;
  const pending = new Map();
  ws.addEventListener("message", (m) => {
    const data = JSON.parse(m.data);
    if (pending.has(data.id)) {
      pending.get(data.id)(data.result ?? {});
      pending.delete(data.id);
    }
  });
  return {
    send(method, params) {
      const id = next++;
      ws.send(JSON.stringify({ id, method, params }));
      return new Promise((r) => pending.set(id, r));
    },
    close: () => ws.close(),
  };
}
