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

version=$(node -p "require('./src-tauri/tauri.conf.json').version")
setup="target/release/bundle/nsis/Lantun_${version}_x64-setup.exe"
[ -f "$setup.sig" ] || { echo "no signature at $setup.sig" >&2; exit 1; }

node -e '
const fs = require("fs");
const [version, setup] = process.argv.slice(1);
const log = fs.readFileSync("CHANGELOG.md", "utf8").split(/^## /m);
const notes = (log.find((s) => s.startsWith(version + " ")) ?? "").split("\n").slice(1).join("\n").trim();
const url = `https://github.com/abdullpg/lantun/releases/download/lantun-v${version}/${setup.split("/").pop()}`;
const signature = fs.readFileSync(setup + ".sig", "utf8").trim();
fs.writeFileSync("target/release/bundle/latest.json", JSON.stringify({
  version, notes, pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": { signature, url } }
}, null, 2));
' "$version" "$setup"

echo "Ready. After CI has finished for this tag:"
echo "  gh release upload lantun-v$version $setup target/release/bundle/latest.json --clobber"
