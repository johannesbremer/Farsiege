#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bindgen=$(scripts/find-wasm-bindgen.sh)
# Homebrew's rustc can shadow the rustup compiler with the installed Wasm target.
target=wasm32-unknown-unknown
if [[ -z ${RUSTC:-} ]] && command -v rustup >/dev/null &&
  ! compgen -G "$(rustc --print target-libdir --target "$target")/libstd-*.rlib" >/dev/null; then
  RUSTC=$(rustup which rustc)
  export RUSTC
fi
out="${1:-dist/web}"
mkdir -p "$out"
cargo build --locked --profile web --target "$target" -p farsiege --bin farsiege
"$bindgen" --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" --out-name farsiege \
  "${CARGO_TARGET_DIR:-target}/$target/web/farsiege.wasm"
node clients/web/bundle.mjs "$out/start.js"
cp clients/web/index.html assets/farsiege.png assets/fonts/{BarlowCondensed-ExtraBoldItalic.ttf,OFL.txt} "$out/"
