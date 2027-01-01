#!/usr/bin/env bash
# Build the signed Windows installer and the latest.json the in-app updater reads.
# Run from anywhere in Git Bash. Uploads nothing: it prints the command that does.
set -euo pipefail
cd "$(dirname "$0")/.."

key="${TAURI_SIGNING_PRIVATE_KEY:-$HOME/.lantun/updater.key}"
[ -f "$key" ] || [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ] || { echo "no signing key at $key" >&2; exit 1; }
export TAURI_SIGNING_PRIVATE_KEY="$key"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
export RUSTFLAGS="-L native=$(pwd -W)/.libmpv"
export STATIC_VCRUNTIME=true

cargo tauri build --config '{"bundle":{"createUpdaterArtifacts":true}}'

node scripts/latest-json.mjs
version=$(node -p "require('./src-tauri/tauri.conf.json').version")

echo "Ready. Only needed when the workflow has no signing secret. After CI has finished for this tag:"
echo "  gh release upload lantun-v$version target/release/bundle/nsis/Lantun_${version}_x64-setup.exe \\"
echo "    target/release/bundle/msi/Lantun_${version}_x64_en-US.msi target/release/bundle/latest.json --clobber"
