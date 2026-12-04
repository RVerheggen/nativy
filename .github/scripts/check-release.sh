#!/usr/bin/env bash
# Stop a release early: not on main, versions out of step, or this version
# already has a release (drafts included: a draft has no tag yet, so a tag
# check would miss it).
# Env: REF, GH_REPO, GH_TOKEN
set -euo pipefail

version=$(jq -r .version src-tauri/tauri.conf.json)
npm_version=$(jq -r .version package.json)
cargo_version=$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)
tag="v${version}"

if [[ "${REF:?}" != "refs/heads/main" ]]; then
  echo "::error::Start releases from main (this run is on ${REF})."; exit 1
fi
if [[ "$version" != "$npm_version" || "$version" != "$cargo_version" ]]; then
  echo "::error::Versions differ: tauri.conf.json ${version}, package.json ${npm_version}, Cargo.toml ${cargo_version}."; exit 1
fi

existing=$(gh api "repos/${GH_REPO:?}/releases" --paginate \
  --jq ".[] | select(.tag_name == \"${tag}\") | if .draft then \"draft\" else \"published\" end")
case "$existing" in
  *published*) echo "::error::${tag} is already released. Bump the version first."; exit 1 ;;
  *draft*) echo "::error::A draft for ${tag} exists. Publish or delete it first."; exit 1 ;;
esac
echo "OK: no release for ${tag} yet."
