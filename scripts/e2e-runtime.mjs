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
//   - a changed Zoom setting wins over the remembered zoom, once.
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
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

const work = mkdtempSync(join(tmpdir(), "nativy-e2e-"));
let app;
let identifier;
let failures = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};

try {
  // Make the app as Nativy does.
  const made = spawnSync(
    "cargo",
    ["test", "--manifest-path", join(root, "src-tauri", "Cargo.toml"), "--no-default-features", "--lib", "runtimeapp::tests::e2e_runtime_app", "--", "--exact", "--ignored", "--nocapture"],
    { stdio: "inherit", shell: true, env: { ...process.env, NATIVY_RUNTIME: runtime, NATIVY_E2E_URL: address, NATIVY_E2E_DIR: work } },
  );
  if (made.status !== 0) throw new Error("making the app failed");
  let exe;
  ({ exe, identifier } = JSON.parse(readFileSync(join(work, "app.json"), "utf8")));

  // State an older version of the app's settings left: another address, a
  // last page there, and a 500 x 400 window.
  const appData = join(process.env.APPDATA, identifier);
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

  app = spawn(exe, [], {
    stdio: "ignore",
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${DEVTOOLS}` },
  });

  const cdp = await connect();
  const run = (expression) => cdp.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }).then((r) => r.result?.value);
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
  cdp.close();
} catch (error) {
  console.log(`FAIL ${error.message}`);
  failures++;
} finally {
  app?.kill();
  server.close();
  await new Promise((r) => setTimeout(r, 1000));
  // Nativy's own removal: folder, shortcut, uninstall entry.
  spawnSync(
    "cargo",
    ["test", "--manifest-path", join(root, "src-tauri", "Cargo.toml"), "--no-default-features", "--lib", "runtimeapp::tests::e2e_runtime_app_removed", "--", "--exact", "--ignored"],
    { stdio: "ignore", shell: true, env: { ...process.env, NATIVY_E2E_DIR: work } },
  );
  rmSync(work, { recursive: true, force: true });
  // The app's own data: saved state, and the WebView2 profile.
  for (const base of identifier ? [process.env.APPDATA, process.env.LOCALAPPDATA] : []) {
    rmSync(join(base, identifier), { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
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
async function connect() {
  let target;
  await waitFor(async () => {
    const targets = await (await fetch(`http://127.0.0.1:${DEVTOOLS}/json`)).json();
    target = targets.find((t) => t.type === "page" && t.url.startsWith("http"));
    return target;
  }, "the app's DevTools port");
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
