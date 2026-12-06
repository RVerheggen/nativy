#!/usr/bin/env bash
# Put Nativy's self-signed code signing certificate in a temporary keychain
# and hand its name to the Tauri bundler (APPLE_SIGNING_IDENTITY).
#
# Why not APPLE_CERTIFICATE: Tauri's own import only recognises Apple-issued
# certificates ("Developer ID Application: …" with a team ID). A stable
# self-signed certificate is enough for macOS to treat every build as the
# same app (keychain items and privacy permissions survive updates); it does
# not remove the Gatekeeper warning, which needs Apple's notarization.
#
# Env: MACOS_CERTIFICATE (base64 .p12), MACOS_CERTIFICATE_PASSWORD,
#      REQUIRED=true to fail when the certificate is missing.
set -euo pipefail

IDENTITY="Nativy Code Signing"

if [[ -z "${MACOS_CERTIFICATE:-}" ]]; then
  if [[ "${REQUIRED:-false}" == "true" ]]; then
    echo "::error::Add the MACOS_CERTIFICATE and MACOS_CERTIFICATE_PASSWORD secrets (see README, Releases)."; exit 1
  fi
  echo "::notice::No MACOS_CERTIFICATE secret: the macOS build stays unsigned."; exit 0
fi

keychain="$RUNNER_TEMP/nativy-signing.keychain-db"
keychain_password=$(openssl rand -hex 24)
p12="$RUNNER_TEMP/nativy-signing.p12"
trap 'rm -f "$p12"' EXIT

printf '%s' "$MACOS_CERTIFICATE" | base64 --decode > "$p12"
security create-keychain -p "$keychain_password" "$keychain"
security set-keychain-settings -lut 21600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
security import "$p12" -k "$keychain" -f pkcs12 -P "${MACOS_CERTIFICATE_PASSWORD:?}" -T /usr/bin/codesign -T /usr/bin/security
# Let codesign use the key without a confirmation dialog.
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$keychain_password" "$keychain" > /dev/null
# Add the keychain to the search list, keeping the existing ones.
existing=$(security list-keychains -d user | tr -d '"' | xargs)
# shellcheck disable=SC2086
security list-keychains -d user -s "$keychain" $existing

# Self-signed identities are listed as not trusted; codesign can still use them.
security find-identity -p codesigning "$keychain"
echo "APPLE_SIGNING_IDENTITY=$IDENTITY" >> "$GITHUB_ENV"
echo "Signing as \"$IDENTITY\"."
