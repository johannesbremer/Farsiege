#!/usr/bin/env bash
# Build the native Wayland client, then export a single-file Flatpak.
set -euo pipefail
cd "$(dirname "$0")/.."
app=io.github.johannesbremer.riftward
branch=26.08
target="${CARGO_TARGET_DIR:-target}"
bundle=dist/Riftward-linux-x86_64.flatpak
[[ $(uname -m) == x86_64 && $(uname -s) == Linux ]]
cargo build --locked --release -p riftward --bin riftward
mkdir -p dist
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/riftward-flatpak.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
build="$stage/build"
flatpak build-init --arch=x86_64 "$build" "$app" org.freedesktop.Sdk org.freedesktop.Platform "$branch"
install -Dm755 "$target/release/riftward" "$build/files/bin/riftward"
install -Dm644 assets/fonts/OFL.txt "$build/files/share/licenses/$app/Barlow-OFL.txt"
install -Dm644 "clients/linux/$app.desktop" "$build/files/share/applications/$app.desktop"
install -Dm644 assets/riftward.png "$build/files/share/icons/hicolor/256x256/apps/$app.png"
desktop-file-validate "$build/files/share/applications/$app.desktop"
# No X11 fallback, shared IPC, host filesystem, audio capture or general device access.
flatpak build-finish --command=riftward --socket=wayland --device=dri --share=network "$build"
flatpak build-export --arch=x86_64 "$stage/repo" "$build" stable
flatpak build-bundle --arch=x86_64 --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  "$stage/repo" "$bundle" "$app" stable
test -s "$bundle"
