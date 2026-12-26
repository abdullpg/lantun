#!/usr/bin/env bash
# Build Lantun.app for this Mac. It uses Homebrew's libmpv, so it runs here but not on another Mac:
# bundling the libraries (and FFmpeg's rubberband filter, which Reverb with Speed or Pitch needs)
# is what the macos job in .github/workflows/lantun-release.yml does.
# Usage: scripts/macos/build.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

export LIBRARY_PATH="$(brew --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
(cd ui && pnpm install --frozen-lockfile)
cargo tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'
echo "target/release/bundle/macos/Lantun.app"
