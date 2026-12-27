#!/usr/bin/env bash
# Use only the export declarations. Each Durable Object still instantiates an
# independent copy of the original Rust module, without generated JS glue.
set -euo pipefail
cd "$(dirname "$0")/.."
bindgen=$(scripts/find-wasm-bindgen.sh)
scripts/build-room.sh
stage="${CARGO_TARGET_DIR:-target}/room-bindings"
mkdir -p "$stage"
"$bindgen" --target web --out-dir "$stage" --out-name engine worker/src/arena.wasm
{
  echo '// Generated from the Rust room by scripts/room-bindings.sh. Do not edit by hand.'
  cat "$stage/engine_bg.wasm.d.ts"
} >"$stage/engine.d.ts"
if [[ ${1:-} == --check ]]; then
  diff -u worker/src/engine.d.ts "$stage/engine.d.ts"
else
  cp "$stage/engine.d.ts" worker/src/engine.d.ts
fi
