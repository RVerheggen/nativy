# Upstream: Pake

`runtime/` is Nativy's runtime: a fork of the Rust/Tauri runtime of [Pake](https://github.com/tw93/Pake) by tw93 and contributors, licensed GPL-3.0 (see [LICENSE](LICENSE)). Nativy itself, outside this folder, is MIT. See [REWRITE_PLAN.md](../REWRITE_PLAN.md) for why it exists and how it is used.

## Base

| | |
| --- | --- |
| **Upstream** | https://github.com/tw93/Pake |
| **Version** | V3.21.0 |
| **Commit** | `705f738` (2026-11-23), the source audited in [FEATURE_AUDIT.md](../FEATURE_AUDIT.md) |
| **Imported** | 2026-12-08 |

The layout mirrors upstream, so a diff against Pake maps one to one: `runtime/src-tauri/` is Pake's `src-tauri/`, and `runtime/filters/` is Pake's `filters/`.

## What was imported

The first commit that adds this folder ("Import Pake V3.21.0 runtime, unmodified") holds Pake's tracked files under `src-tauri/` and `filters/` exactly as upstream, plus Pake's `LICENSE`. Left out:

- `src-tauri/icons/` and `src-tauri/png/`: the default app icon (tw93's Weekly, a Pake mark) and icons of other companies' products (ChatGPT, Notion, YouTube and others). Nativy ships its own icon instead.
- `LICENSE-EXCEPTION`: Pake's output exception covers apps made by unmodified Pake only. This fork is modified, so the exception does not apply to it or to the apps made with it.
- Everything outside `src-tauri/` and `filters/` (the CLI, docs, tests, scripts).

## Changes

Every change after the import is a commit in this repository; `git log -- runtime/` lists them. The main ones are summarised in [NOTICE.md](NOTICE.md), as GPL-3.0 section 5(a) asks.

## Merging upstream fixes

For each Pake release: diff its `src-tauri/` and `filters/` against the commit above, take what applies, update the table above, and note anything skipped and why. Security fixes first.
