#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "error: wasm-bindgen CLI not found (install matching version from Cargo.lock)" >&2
  exit 1
fi

cargo build --lib --target wasm32-unknown-unknown --release
rm -rf web/pkg
mkdir -p web/pkg
wasm-bindgen \
  --target web \
  --no-typescript \
  --out-dir web/pkg \
  target/wasm32-unknown-unknown/release/gpui_canvas.wasm
cp assets/fonts/Excalifont-Regular.ttf web/Excalifont-Regular.ttf

echo "Built web app in web/ (serve with e.g. python3 -m http.server 8080 -d web)"
