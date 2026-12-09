#!/usr/bin/env bash
# Sign and notarize Synaplan Desktop for distribution outside the Mac App Store.
#
# Run this on a Mac, after `npm run tauri build`. Windows cannot sign a Mac
# app, and neither can Linux. The certificate and the App Store Connect API
# key stay in .signing/ (see .signing/README.md) and are never printed.
#
#   scripts/sign-macos.sh
#   scripts/sign-macos.sh src-tauri/target/release/bundle/macos/Synaplan\ Desktop.app
#
# The result is a notarized, stapled .dmg next to the .app. Gatekeeper accepts
# a stapled image without the person having to be online.

set -euo pipefail

# list-keychains indents each quoted path. Drop that padding one character at a
# time, then one pair of surrounding quotes. A space inside the path is not
# indent, so it stays.
normalize_keychain_path() {
  local chain="$1"
  while [ -n "$chain" ] && { [ "${chain:0:1}" = " " ] || [ "${chain:0:1}" = $'\t' ]; }; do
    chain="${chain:1}"
  done
  while [ -n "$chain" ] && { [ "${chain: -1}" = " " ] || [ "${chain: -1}" = $'\t' ]; }; do
    chain="${chain:0:${#chain}-1}"
  done
  chain="${chain#\"}"
  chain="${chain%\"}"
  printf '%s' "$chain"
}

# Tests source this file and stop here. A normal run falls through.
if [ "${SIGN_MACOS_SOURCE_ONLY:-}" = 1 ]; then
  return 0
fi

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "This script signs a Mac app, so it has to run on a Mac." >&2
  echo "Build the app there (npm run tauri build), then run scripts/sign-macos.sh." >&2
  exit 1
fi

SECRETS="$ROOT/.signing/secrets.env"
if [ ! -f "$SECRETS" ]; then
  echo "Missing $SECRETS. Copy .signing/secrets.env.example and fill in the Apple values." >&2
  exit 1
fi

set -a
# shellcheck disable=SC1090,SC1091
. "$SECRETS"
set +a

missing=()
for name in APPLE_TEAM_ID APPLE_SIGNING_IDENTITY APPLE_CERTIFICATE_PASSWORD APPLE_API_KEY_ID APPLE_API_ISSUER_ID APPLE_API_KEY_PATH; do
  if [ -z "${!name:-}" ]; then
    missing+=("$name")
  fi
done
if [ "${#missing[@]}" -gt 0 ]; then
  echo "Empty in .signing/secrets.env: ${missing[*]}" >&2
  echo "A Developer ID Application certificate and an App Store Connect API key are both required. This script will not sign ad-hoc: Gatekeeper rejects that." >&2
  exit 1
fi

P12="$ROOT/.signing/macos/developer_id_application.p12"
KEY_PATH="$APPLE_API_KEY_PATH"
if [ "${KEY_PATH#/}" = "$KEY_PATH" ]; then
  KEY_PATH="$ROOT/$KEY_PATH"
fi
if [ ! -f "$P12" ]; then
  echo "Missing $P12. Export the Developer ID Application certificate from Keychain Access." >&2
  exit 1
fi
if [ ! -f "$KEY_PATH" ]; then
  echo "Missing the App Store Connect API key at $KEY_PATH." >&2
  exit 1
fi

ENTITLEMENTS="$ROOT/src-tauri/Entitlements.plist"
if [ ! -f "$ENTITLEMENTS" ]; then
  echo "Missing $ENTITLEMENTS." >&2
  exit 1
fi

APP="${1:-}"
if [ -z "$APP" ]; then
  APP="$(find "$ROOT/src-tauri/target/release/bundle/macos" -maxdepth 1 -name '*.app' -print 2>/dev/null | head -n 1)"
fi
if [ -z "$APP" ] || [ ! -d "$APP" ]; then
  echo "No .app found. Build first: npm run tauri build" >&2
  echo "Or pass the .app path as the first argument." >&2
  exit 1
fi
APP="$(cd "$(dirname "$APP")" && pwd)/$(basename "$APP")"

WORKDIR="$(mktemp -d)"
KEYCHAIN="$WORKDIR/build.keychain-db"
CHAIN_PASS="$(openssl rand -base64 24)"
PREVIOUS=()
while IFS= read -r chain; do
  chain="$(normalize_keychain_path "$chain")"
  [ -n "$chain" ] && PREVIOUS+=("$chain")
done < <(security list-keychains -d user)

cleanup() {
  if [ "${#PREVIOUS[@]}" -gt 0 ]; then
    security list-keychains -d user -s "${PREVIOUS[@]}" >/dev/null 2>&1 || true
  fi
  security delete-keychain "$KEYCHAIN" >/dev/null 2>&1 || true
  rm -rf "$WORKDIR"
}
trap cleanup EXIT

security create-keychain -p "$CHAIN_PASS" "$KEYCHAIN"
security set-keychain-settings -lut 21600 "$KEYCHAIN"
security unlock-keychain -p "$CHAIN_PASS" "$KEYCHAIN"
security import "$P12" -k "$KEYCHAIN" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign -T /usr/bin/security >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$CHAIN_PASS" "$KEYCHAIN" >/dev/null
security list-keychains -d user -s "$KEYCHAIN" "${PREVIOUS[@]}" >/dev/null

# Sign the included Python inside-out, then the app. A hardened-runtime app
# will not launch an interpreter in Resources that still carries someone
# else's signature.
RUNTIME="$APP/Contents/Resources/runtime"
if [ -d "$RUNTIME" ]; then
  echo "Signing the included Python"
  while IFS= read -r -d '' bin; do
    if file -b "$bin" | grep -q 'Mach-O'; then
      codesign --force --options runtime --timestamp \
        --sign "$APPLE_SIGNING_IDENTITY" \
        --keychain "$KEYCHAIN" \
        "$bin"
    fi
  done < <(find "$RUNTIME" -type f -print0)
fi

echo "Signing $(basename "$APP")"
codesign --force --options runtime --timestamp \
  --entitlements "$ENTITLEMENTS" \
  --sign "$APPLE_SIGNING_IDENTITY" \
  --keychain "$KEYCHAIN" \
  "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

STAGE="$WORKDIR/dmg"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
DMG="$WORKDIR/$(basename "$APP" .app).dmg"
hdiutil create -volname "Synaplan Desktop" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" --keychain "$KEYCHAIN" "$DMG"

echo "Sending the image to Apple for notarization. This waits until Apple has finished."
xcrun notarytool submit "$DMG" \
  --key "$KEY_PATH" \
  --key-id "$APPLE_API_KEY_ID" \
  --issuer "$APPLE_API_ISSUER_ID" \
  --wait
xcrun stapler staple "$DMG"
xcrun stapler validate "$DMG"
spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"

OUT="$(dirname "$APP")/$(basename "$DMG")"
cp "$DMG" "$OUT"
echo "Notarized and stapled: $OUT"
echo "Distribute this image. The .app on its own is signed but not stapled."
