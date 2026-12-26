#!/usr/bin/env bash
# Build the native Wayland client, then export a single-file Flatpak.
set -euo pipefail
cd "$(dirname "$0")/.."
app=io.github.johannesbremer.riftward
branch=26.08
target="${CARGO_TARGET_DIR:-target}"
arch=$(uname -m)
case "$(uname -s)/$arch" in
  Linux/x86_64|Linux/aarch64) ;;
  *) echo "Build on an x86-64 or ARM64 Linux host." >&2; exit 1 ;;
esac
[[ $(flatpak --default-arch) == "$arch" ]]
bundle="dist/Riftward-linux-$arch.flatpak"
cargo build --locked --release -p riftward --bin riftward
mkdir -p dist
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/riftward-flatpak.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
build="$stage/build"
flatpak build-init --arch="$arch" "$build" "$app" org.freedesktop.Sdk org.freedesktop.Platform "$branch"
install -Dm755 "$target/release/riftward" "$build/files/bin/riftward"
install -Dm644 assets/fonts/OFL.txt "$build/files/share/licenses/$app/Barlow-OFL.txt"
install -Dm644 "clients/linux/$app.desktop" "$build/files/share/applications/$app.desktop"
install -Dm644 assets/riftward.png "$build/files/share/icons/hicolor/256x256/apps/$app.png"
desktop-file-validate "$build/files/share/applications/$app.desktop"
# No X11 fallback, shared IPC, host filesystem, audio capture or general device access.
flatpak build-finish --command=riftward --socket=wayland --device=dri --share=network "$build"
flatpak build-export --arch="$arch" "$stage/repo" "$build" stable
flatpak build-bundle --arch="$arch" --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  "$stage/repo" "$bundle" "$app" stable
test -s "$bundle"
