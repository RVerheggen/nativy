#!/usr/bin/env bash
# Print the release-page text for a version: its CHANGELOG.md section without
# developer-only parts, then install instructions. Fails when nothing is left
# for users. --check only validates.
set -euo pipefail

check_only=false
if [[ "${1:-}" == "--check" ]]; then check_only=true; shift; fi
version="${1:?usage: release-notes.sh [--check] <version>}"

section=$(awk -v v="$version" '
  index($0, "## " v " ") == 1 || $0 == "## " v { found = 1; on = 1; next }
  /^## / { on = 0 }
  on { print }
  END { exit found ? 0 : 1 }' CHANGELOG.md) || {
  echo "::error::CHANGELOG.md has no \"## ${version} (date)\" section." >&2; exit 1; }

# Keep in sync with DEVELOPER_HEADINGS in src/lib/changelog.ts.
section=$(printf '%s\n' "$section" | awk '
  /^### / { h = tolower(substr($0, 5)); sub(/[ \t\r]+$/, "", h); skip = (h == "releases" || h == "development" || h == "internal") }
  !skip { print }' | cat -s | sed -e '/./,$!d')
section="${section%"${section##*[![:space:]]}"}"
[[ -n "$section" ]] || { echo "::error::No user-facing changes for ${version}." >&2; exit 1; }
$check_only && exit 0

cat <<NOTES
${section}

---

![Nativy's Applications page](https://raw.githubusercontent.com/RVerheggen/nativy/main/docs/screenshots/applications.png)

**New install**
- **Windows:** download the \`_x64-setup.exe\` file below and run it. SmartScreen may warn the first time, because the app is not code-signed: choose *More info → Run anyway*.
- **macOS:** download the \`.dmg\` (universal) and drag Nativy to Applications. The app is not notarized: the first time, right-click it and choose *Open*.
- **Linux:** download the \`.AppImage\` (updates itself), or the \`.deb\` / \`.rpm\`.

**Already installed:** Nativy shows "Update to ${version}" in the sidebar. Click it to see what's new and update.
NOTES
