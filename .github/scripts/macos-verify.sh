#!/usr/bin/env bash
# Check a built Nativy.app: the signature is valid, made with Nativy's
# certificate, and its designated requirement pins that certificate (so the
# next build is recognised as the same app).
# Usage: macos-verify.sh <path to Nativy.app>
set -euo pipefail
app="${1:?usage: macos-verify.sh <Nativy.app>}"

codesign --verify --deep --strict --verbose=2 "$app"
info=$(codesign -dvv "$app" 2>&1)
echo "$info" | grep -E "^(Identifier|Authority|TeamIdentifier|Signature|Runtime|Format)" || true
echo "$info" | grep -q "Authority=Nativy Code Signing" || { echo "::error::$app is not signed with Nativy Code Signing."; exit 1; }
requirement=$(codesign -d -r- "$app" 2>&1)
echo "$requirement"
echo "$requirement" | grep -q 'identifier "app.nativy.desktop"' || { echo "::error::Unexpected designated requirement."; exit 1; }
echo "$requirement" | grep -q 'certificate leaf = H"\|certificate root = H"' || { echo "::error::The designated requirement does not pin the certificate."; exit 1; }
echo "OK: signed with Nativy Code Signing."
