#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-dist/web}"
mkdir -p "$out"
cargo build --locked --profile web --target wasm32-unknown-unknown -p riftward --bin riftward
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" --out-name riftward \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/riftward.wasm"
cp clients/web/index.html clients/web/start.js assets/riftward.png assets/fonts/{BarlowCondensed-ExtraBoldItalic.ttf,OFL.txt} "$out/"
