#!/bin/sh
# Use --universal to ship both Apple Silicon and Intel executables in one app.
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then
    echo "Build this bundle on macOS. Other platforms can use cargo run --release." >&2
    exit 1
fi
target=${CARGO_TARGET_DIR:-target}
app="$target/Riftward.app"
contents="$app/Contents"
cargo build --locked --release -p riftward --bin riftward
cargo run --locked --release -p riftward --example app_icon -- "$target/Riftward.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources"
arch=$(uname -m)
if [ "${1:-}" = --universal ]; then
    if [ "$arch" = arm64 ]; then other=x86_64; else other=aarch64; fi
    cargo build --locked --release -p riftward --bin riftward --target "$other-apple-darwin"
    lipo -create "$target/release/riftward" "$target/$other-apple-darwin/release/riftward" -output "$contents/MacOS/riftward"
    arch=universal
else
    cp "$target/release/riftward" "$contents/MacOS/riftward"
fi
cp assets/fonts/OFL.txt "$contents/Resources/Barlow-OFL.txt"
iconutil -c icns "$target/Riftward.iconset" -o "$contents/Resources/Riftward.icns"
cat > "$contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Riftward</string>
  <key>CFBundleIdentifier</key><string>io.github.johannesbremer.riftward</string>
  <key>CFBundleExecutable</key><string>riftward</string>
  <key>CFBundleIconFile</key><string>Riftward.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.action-games</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -replace CFBundleVersion -string "${GITHUB_RUN_NUMBER:-1}" "$contents/Info.plist"
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict --all-architectures "$app"

# Finder reads the custom icon flag from the volume itself. A source folder's
# flag is lost when hdiutil copies it, so populate the mounted volume directly.
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/riftward-image.XXXXXX")
mount="$stage/mount"
mkdir "$mount"
mounted=false
cleanup() {
    if [ "$mounted" = true ]; then hdiutil detach "$mount"; fi
    rmdir "$mount"
    rm -f "$stage/writable.dmg"
    rmdir "$stage"
}
trap cleanup EXIT
# Use the apparent size in MiB plus room for the HFS+ journal and metadata.
size=$(/usr/bin/du -smA "$app" | cut -f1)
hdiutil create -size "$((size + 32))m" -volname Riftward -fs HFS+ "$stage/writable.dmg"
hdiutil attach -nobrowse -mountpoint "$mount" "$stage/writable.dmg"
mounted=true
ditto "$app" "$mount/Riftward.app"
ln -s /Applications "$mount/Applications"
cp "$contents/Resources/Riftward.icns" "$mount/.VolumeIcon.icns"
SetFile -a C "$mount"
hdiutil detach "$mount"
mounted=false
mkdir -p dist
image="dist/Riftward-macos-$arch.dmg"
hdiutil convert -ov "$stage/writable.dmg" -format UDZO -o "$image"
scripts/test-dmg.sh "$image" "$arch"
echo "Ready to open $image"
