#!/usr/bin/env bash
set -euo pipefail

DEV=0
if [[ "${1:-}" == "--dev" || "${1:-}" == "-d" ]]; then
  DEV=1
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

for tool in node npm cargo; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Missing $tool. Install Node.js (>=22.12), Rust, and Tauri system prerequisites." >&2
    exit 1
  fi
done

cd "$ROOT"

npm ci
npm run build
npm test

(cd src-tauri && cargo test --release)

if [[ "$DEV" -eq 1 ]]; then
  npm run tauri dev
fi

npm run tauri build

echo "Installers/bundles available in $ROOT/src-tauri/target/release/bundle"
