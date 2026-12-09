// Build Nativy's runtime (runtime/src-tauri, GPL-3.0) and copy it to
// src-tauri/resources/runtime/, which Nativy's installer bundles. Nativy
// creates apps by copying this binary (REWRITE_PLAN.md). Pass --universal on
// macOS for an Apple silicon and Intel binary.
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
// Without the TAURI_* variables `tauri build` sets for Nativy itself: the
// runtime's tauri-build would merge Nativy's TAURI_CONFIG (the release's
// --config) into the runtime's own config, and a changed value makes cargo
// rebuild the runtime from scratch. The target is read below, from
// process.env, and not passed on.
const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.toUpperCase().startsWith("TAURI_")));
if (process.platform !== "darwin") env.CARGO_PROFILE_RELEASE_PANIC = "abort";

// A universal Nativy (the macOS release, `tauri build --target
// universal-apple-darwin`) bundles a universal runtime, so the apps it makes
// run on both kinds of Mac. Tauri names the target in TAURI_ENV_TARGET_TRIPLE
// (and TAURI_ENV_ARCH); the release workflow checks the result with lipo.
const universal =
  process.platform === "darwin" &&
  (process.env.TAURI_ENV_TARGET_TRIPLE === "universal-apple-darwin" || process.env.TAURI_ENV_ARCH === "universal" || process.argv.includes("--universal"));
const triples = universal ? ["aarch64-apple-darwin", "x86_64-apple-darwin"] : [null];
const builtFor = (triple) => join(root, "runtime", "src-tauri", "target", ...(triple ? [triple] : []), "release", binary);
for (const triple of triples) {
  const build = spawnSync("cargo", ["build", "--release", "--locked", "--manifest-path", manifest, ...(triple ? ["--target", triple] : [])], {
    stdio: "inherit",
    env,
    shell: process.platform === "win32",
  });
  if (build.status !== 0) process.exit(build.status ?? 1);
}

let built = builtFor(triples[0]);
if (universal) {
  built = join(root, "runtime", "src-tauri", "target", "universal-apple-darwin", "release", binary);
  mkdirSync(dirname(built), { recursive: true });
  const lipo = spawnSync("lipo", ["-create", "-output", built, ...triples.map(builtFor)], { stdio: "inherit" });
  if (lipo.status !== 0) process.exit(lipo.status ?? 1);
}
const target = join(root, "src-tauri", "resources", "runtime", binary);
mkdirSync(dirname(target), { recursive: true });
copyFileSync(built, target);
// GPL-3.0: the licence and the notice of changes travel with the binary.
copyFileSync(join(root, "runtime", "LICENSE"), join(dirname(target), "LICENSE.txt"));
copyFileSync(join(root, "runtime", "NOTICE.md"), join(dirname(target), "NOTICE.md"));
console.log(`Runtime: ${target} (${(statSync(target).size / 1048576).toFixed(1)} MB)`);
