// Build Nativy's runtime (runtime/src-tauri, GPL-3.0) and copy it to
// src-tauri/resources/runtime/, which Nativy's installer bundles. Nativy
// creates apps by copying this binary (REWRITE_PLAN.md).
//
// Windows and Linux build with panic=abort, as pake-cli does: 4.5 MB smaller
// on Windows (16.4 to 11.9 MB). macOS keeps unwind, which WKWebView needs
// (see the release profile in runtime/src-tauri/Cargo.toml).
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const manifest = join(root, "runtime", "src-tauri", "Cargo.toml");
const binary = process.platform === "win32" ? "nativy-runtime.exe" : "nativy-runtime";
const env = { ...process.env };
if (process.platform !== "darwin") env.CARGO_PROFILE_RELEASE_PANIC = "abort";

const build = spawnSync("cargo", ["build", "--release", "--locked", "--manifest-path", manifest], {
  stdio: "inherit",
  env,
  shell: process.platform === "win32",
});
if (build.status !== 0) process.exit(build.status ?? 1);

const built = join(root, "runtime", "src-tauri", "target", "release", binary);
const target = join(root, "src-tauri", "resources", "runtime", binary);
mkdirSync(dirname(target), { recursive: true });
copyFileSync(built, target);
// GPL-3.0: the licence and the notice of changes travel with the binary.
copyFileSync(join(root, "runtime", "LICENSE"), join(dirname(target), "LICENSE.txt"));
copyFileSync(join(root, "runtime", "NOTICE.md"), join(dirname(target), "NOTICE.md"));
console.log(`Runtime: ${target} (${(statSync(target).size / 1048576).toFixed(1)} MB)`);
