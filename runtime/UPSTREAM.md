# Upstream: Pake

`runtime/` is Nativy's runtime: a fork of the Rust/Tauri runtime of [Pake](https://github.com/tw93/Pake) by tw93 and contributors, licensed GPL-3.0 (see [LICENSE](LICENSE)). Nativy itself, outside this folder, is MIT. See [REWRITE_PLAN.md](../REWRITE_PLAN.md) for why it exists and how it is used.

## Base

| | |
| --- | --- |
| **Upstream** | https://github.com/tw93/Pake |
| **Version** | V3.22.0 |
| **Commit** | `3e744f1` (2026-12-07) |
| **Merged** | 2026-12-08 |
| **First import** | V3.21.0, `705f738` (2026-11-23), the source audited in [FEATURE_AUDIT.md](../FEATURE_AUDIT.md) |

The layout mirrors upstream, so a diff against Pake maps one to one: `runtime/src-tauri/` is Pake's `src-tauri/`, and `runtime/filters/` is Pake's `filters/`.

## What was imported

The first commit that adds this folder ("Import Pake V3.21.0 runtime, unmodified") holds Pake's tracked files under `src-tauri/` and `filters/` exactly as upstream, plus Pake's `LICENSE`. Left out:

- `src-tauri/icons/` and `src-tauri/png/`: the default app icon (tw93's Weekly, a Pake mark) and icons of other companies' products (ChatGPT, Notion, YouTube and others). Nativy ships its own icon instead.
- `LICENSE-EXCEPTION`: Pake's output exception covers apps made by unmodified Pake only. This fork is modified, so the exception does not apply to it or to the apps made with it.
- Everything outside `src-tauri/` and `filters/` (the CLI, docs, tests, scripts).

## Changes

Every change after the import is a commit in this repository; `git log -- runtime/` lists them. The main ones are summarised in [NOTICE.md](NOTICE.md), as GPL-3.0 section 5(a) asks.

## Merging upstream fixes

Each release is imported unmodified on top of the previous unmodified import, then merged, so git applies only upstream's changes:

1. Check out the last unmodified import ("Import Pake V3.22.0 runtime, unmodified") on a branch, say `upstream-pake`, in a separate worktree.
2. Replace its `src-tauri/` and `filters/` with the new release's (leaving out what "What was imported" leaves out) and commit it as "Import Pake V3.x runtime, unmodified".
3. Merge that branch into the working branch and resolve the conflicts in favour of the fork's marked changes.

### V3.22.0 (merged 2026-12-08)

Taken whole, including `cookie` 0.18.3 (security), the Windows dark-mode fix (#1458), `local_site.rs`, the popup and proxy fixes and the localized macOS menus. Adapted:

- **IPC grant (#1457):** upstream pairs the apex and `www.` only. The fork keeps its site-and-subdomains grant and takes upstream's `psl` check to stop it at a public suffix, ICANN or private (`config.rs`, `site_origins`).
- **Local site folder:** upstream reads it from `pake-runtime/site` next to `pake.json`; here it is `nativy/site`, with the window set in `app.json`.
- **Menus:** upstream's localized labels, with "Made with Nativy" in place of "Built with Pake" and the About panel's credits and source link kept.


For each Pake release: diff its `src-tauri/` and `filters/` against the commit above, take what applies, update the table above, and note anything skipped and why. Security fixes first.
