#!/usr/bin/env bash
# Install what building Lantun needs on macOS, through Homebrew.
# Usage: scripts/macos/setup.sh
set -euo pipefail

command -v brew >/dev/null || { echo "Install Homebrew first: https://brew.sh" >&2; exit 1; }
command -v cargo >/dev/null || { echo "Install Rust first: https://rustup.rs" >&2; exit 1; }
brew install mpv pkgconf node pnpm
command -v cargo-tauri >/dev/null || cargo install tauri-cli
echo "Ready. Build with scripts/macos/build.sh"
