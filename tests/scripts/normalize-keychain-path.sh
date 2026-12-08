#!/usr/bin/env bash
# The Mac signing script restores the keychain search list from
# `security list-keychains`. That command indents each quoted path. These
# cases are the shapes it prints, including a path that contains spaces.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SIGN_MACOS_SOURCE_ONLY=1
# shellcheck disable=SC1091
source "$ROOT/scripts/sign-macos.sh"

expect() {
  local got="$1"
  local want="$2"
  if [ "$got" != "$want" ]; then
    printf 'expected [%s]\n     got [%s]\n' "$want" "$got" >&2
    exit 1
  fi
}

expect \
  "$(normalize_keychain_path '    "/Users/me/Library/Keychains/login.keychain-db"')" \
  "/Users/me/Library/Keychains/login.keychain-db"

expect \
  "$(normalize_keychain_path '    "/Users/me/Library/Application Support/login.keychain-db"')" \
  "/Users/me/Library/Application Support/login.keychain-db"

expect \
  "$(normalize_keychain_path $'\t"/tmp/My Keys/login.keychain-db"')" \
  "/tmp/My Keys/login.keychain-db"

expect \
  "$(normalize_keychain_path '    "/Users/me/Library/Keychains/login.keychain-db"   ')" \
  "/Users/me/Library/Keychains/login.keychain-db"

echo "keychain path tests passed"
