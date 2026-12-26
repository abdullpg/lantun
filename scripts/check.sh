#!/usr/bin/env bash
# Everything CI checks, on Linux or macOS: format, UI types and self-checks, Rust tests.
# Usage: scripts/check.sh
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== rustfmt"
cargo fmt --all --check
echo "== UI"
(cd ui && pnpm install --frozen-lockfile && pnpm check && pnpm test && pnpm build)
echo "== cargo test"
if [ "$(uname -s)" = Darwin ]; then
  export LIBRARY_PATH="$(brew --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
fi
cargo test --workspace
echo "All checks passed."
