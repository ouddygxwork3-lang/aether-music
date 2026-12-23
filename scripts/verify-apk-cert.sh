#!/usr/bin/env bash
# Usage: verify-apk-cert.sh <apk>
# Fails unless the APK is signed by the pinned release certificate (android/signing-cert.sha256).
# Android refuses to update an installed app when the signing certificate changes.
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: verify-apk-cert.sh <apk> (exactly one)" >&2; exit 2; }
apk="$1"
expected="$(tr -d '[:space:]' < "$(dirname "$0")/../android/signing-cert.sha256")"
apksigner="$(command -v apksigner || ls "${ANDROID_HOME:-/nonexistent}"/build-tools/*/apksigner 2>/dev/null | sort -V | tail -n1 || true)"
[ -n "$apksigner" ] || { echo "apksigner not found (PATH or ANDROID_HOME/build-tools)" >&2; exit 2; }
actual="$("$apksigner" verify --print-certs "$apk" 2>/dev/null | sed -n 's/.*certificate SHA-256 digest: //p' | sort -u || true)"
if [ "$actual" != "$expected" ]; then
  echo "APK signing certificate mismatch: expected $expected, got ${actual:-none}" >&2
  exit 1
fi
echo "APK signing certificate OK: $actual"
