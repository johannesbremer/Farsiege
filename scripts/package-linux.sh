#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release -p riftward --bin riftward
stage="${CARGO_TARGET_DIR:-target}/package-linux"
mkdir -p "$stage/Riftward" dist
install -m 755 "${CARGO_TARGET_DIR:-target}/release/riftward" "$stage/Riftward/riftward"
cp assets/fonts/OFL.txt "$stage/Riftward/Barlow-OFL.txt"
"$stage/Riftward/riftward" --help
tar -C "$stage" -czf dist/Riftward-linux-x86_64.tar.gz Riftward
tar -tzf dist/Riftward-linux-x86_64.tar.gz
