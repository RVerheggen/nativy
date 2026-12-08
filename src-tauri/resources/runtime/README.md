# Bundled runtime

`npm run runtime:build` puts Nativy's runtime here (`nativy-runtime.exe` on Windows, `nativy-runtime` elsewhere). `npm run app:build` does that first. The installer ships this folder, and Nativy creates each app by copying the runtime (see REWRITE_PLAN.md).

The runtime is built from `runtime/` in this repository and is licensed GPL-3.0 (see `runtime/LICENSE` and `runtime/NOTICE.md`). This README is committed so the folder exists before the first runtime build; the binary itself is not committed.
