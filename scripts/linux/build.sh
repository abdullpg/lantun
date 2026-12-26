#!/usr/bin/env bash
# Build the Lantun package for this distro: .deb on Debian and Ubuntu, .rpm on Fedora.
# For the AppImage, see the appimage job in .github/workflows/lantun-release.yml.
# Usage: scripts/linux/build.sh [deb|rpm]
set -euo pipefail
cd "$(dirname "$0")/../.."

kind="${1:-}"
if [ -z "$kind" ]; then
  if command -v dpkg >/dev/null; then kind=deb; else kind=rpm; fi
fi
(cd ui && pnpm install --frozen-lockfile)
cargo tauri build --bundles "$kind"
ls -1 target/release/bundle/"$kind"/*."$kind"
