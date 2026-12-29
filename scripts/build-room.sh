#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target=wasm32-unknown-unknown

# Homebrew's Rust and a rustup installation can coexist. Find a toolchain with the Wasm stdlib.
has_wasm() {
    libdir=$("$1" --print target-libdir --target "$target" 2>/dev/null) || return 1
    test -d "$libdir" && ls "$libdir"/libstd-*.rlib >/dev/null 2>&1
}
compiler=${RUSTC:-rustc}
if ! has_wasm "$compiler" && command -v rustup >/dev/null; then
    for toolchain in $(rustup toolchain list | cut -d ' ' -f 1); do
        candidate=$(rustup which --toolchain "$toolchain" rustc) || continue
        if has_wasm "$candidate"; then
            compiler=$candidate
            break
        fi
    done
fi
if ! has_wasm "$compiler"; then
    echo "Install the Rust Wasm standard library with rustup target add wasm32-unknown-unknown" >&2
    exit 1
fi
echo "Building rooms with $("$compiler" --version)"
RUSTC="$compiler" cargo build --locked --profile room --target "$target" -p rift-room
# Leave the watched file alone when another local command builds the same engine.
wasm="${CARGO_TARGET_DIR:-target}/$target/room/rift_room.wasm"
if ! cmp -s "$wasm" worker/src/arena.wasm; then
    cp "$wasm" worker/src/arena.wasm
fi

# Integration tests read the binary protocol through the same Rust parser as clients.
RUSTC="$compiler" cargo build --locked --profile room --target "$target" -p rift-room --example snapshot_observer
mkdir -p target
cp "${CARGO_TARGET_DIR:-target}/$target/room/examples/snapshot_observer.wasm" target/snapshot_observer.wasm
