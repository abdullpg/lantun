#!/usr/bin/env bash
# Install what building Lantun needs on Ubuntu, Debian or Fedora. Asks for sudo.
# Same package list as .github/workflows/lantun-release.yml.
# Usage: scripts/linux/setup.sh
set -euo pipefail

if command -v apt-get >/dev/null; then
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends \
    libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
    libssl-dev libdbus-1-dev libmpv-dev patchelf file build-essential curl
elif command -v dnf >/dev/null; then
  sudo dnf -y install gcc gcc-c++ make pkgconf-pkg-config openssl-devel webkit2gtk4.1-devel \
    librsvg2-devel mpv-libs-devel libappindicator-gtk3-devel rpm-build curl
else
  echo "No apt-get or dnf here. Install the WebKitGTK 4.1, GTK 3 and libmpv headers by hand." >&2
  exit 1
fi

missing=()
command -v cargo >/dev/null || missing+=("rustup: https://rustup.rs")
command -v node >/dev/null || missing+=("Node.js 22 or newer")
command -v pnpm >/dev/null || missing+=("pnpm: npm install -g pnpm@10")
if [ "${#missing[@]}" -gt 0 ]; then
  printf 'Still needed:\n'
  printf '  %s\n' "${missing[@]}"
  exit 1
fi
command -v cargo-tauri >/dev/null || cargo install tauri-cli
echo "Ready. Build with scripts/linux/build.sh"
