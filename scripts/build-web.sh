#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "error: wasm-bindgen CLI not found (install matching version from Cargo.lock)" >&2
  exit 1
fi

cargo build --lib --target wasm32-unknown-unknown --profile web
rm -rf web/pkg
mkdir -p web/pkg
wasm-bindgen \
  --target web \
  --no-typescript \
  --remove-name-section \
  --out-dir web/pkg \
  target/wasm32-unknown-unknown/web/gpui_canvas.wasm

WASM_OUT="web/pkg/gpui_canvas_bg.wasm"
if command -v wasmshake >/dev/null 2>&1; then
  echo "Running static wasmshake on $WASM_OUT..."
  wasmshake shake "$WASM_OUT" -o "${WASM_OUT}.shaken" \
    --strip-custom \
    --trim-data-zeros \
    --icf=safe \
    --prune-indirect-by-sig \
    --opt
  wasmshake check "${WASM_OUT}.shaken"
  mv "${WASM_OUT}.shaken" "$WASM_OUT"
else
  echo "note: wasmshake not found; skipping post-link Wasm optimization"
fi

cp assets/fonts/Excalifont-Regular.ttf web/Excalifont-Regular.ttf

echo "Built web app in web/ (serve with e.g. python3 -m http.server 8080 -d web)"
ls -lh "$WASM_OUT" web/pkg/gpui_canvas.js
