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
    # lipo's -verify_arch argument parsing differs between Xcode versions.
    architectures=$(lipo -archs "$contents/MacOS/riftward")
    case "$architectures" in
        "arm64 x86_64"|"x86_64 arm64") ;;
        *) echo "Unexpected Mac architectures: $architectures" >&2; exit 1 ;;
    esac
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
codesign --verify --strict "$app"
mkdir -p dist
ditto -c -k --norsrc --keepParent "$app" "dist/Riftward-macos-$arch.zip"
unzip -tq "dist/Riftward-macos-$arch.zip"
echo "Ready to open $app"
