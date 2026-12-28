#!/bin/sh
# Use --universal to ship both Apple Silicon and Intel executables in one app.
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then
    echo "Build this bundle on macOS. Other platforms can use cargo run --release." >&2
    exit 1
fi
target=${CARGO_TARGET_DIR:-target}
app="$target/Farsiege.app"
contents="$app/Contents"
cargo build --locked --release -p farsiege --bin farsiege
cargo run --locked --release -p farsiege --example app_icon -- "$target/Farsiege.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources"
arch=$(uname -m)
if [ "${1:-}" = --universal ]; then
    if [ "$arch" = arm64 ]; then other=x86_64; else other=aarch64; fi
    cargo build --locked --release -p farsiege --bin farsiege --target "$other-apple-darwin"
    lipo -create "$target/release/farsiege" "$target/$other-apple-darwin/release/farsiege" -output "$contents/MacOS/farsiege"
    arch=universal
else
    cp "$target/release/farsiege" "$contents/MacOS/farsiege"
fi
cp assets/fonts/OFL.txt "$contents/Resources/Barlow-OFL.txt"
iconutil -c icns "$target/Farsiege.iconset" -o "$contents/Resources/Farsiege.icns"
cat > "$contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Farsiege</string>
  <key>CFBundleIdentifier</key><string>io.github.johannesbremer.riftward</string>
  <key>CFBundleExecutable</key><string>farsiege</string>
  <key>CFBundleIconFile</key><string>Farsiege.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.action-games</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -replace CFBundleVersion -string "${GITHUB_RUN_NUMBER:-1}" "$contents/Info.plist"
if [ -n "${RIFTWARD_UPDATE_VERSION:-}" ]; then
    plutil -replace CFBundleShortVersionString -string "$RIFTWARD_UPDATE_VERSION" "$contents/Info.plist"
fi
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict --all-architectures "$app"

mkdir -p dist
archive="dist/Farsiege-macos-$arch.app.zip"
ditto -c -k --norsrc --keepParent "$app" "$archive"
scripts/test-macos.sh "$archive" "$arch"
echo "Ready to extract $archive"

# Finder handles first installs. The in-game updater consumes the same app as a ZIP.
image="dist/Farsiege-macos-$arch.dmg"
dmgbuild -s scripts/dmg-settings.py -D "app=$app" Farsiege "$image"
scripts/test-dmg.sh "$image" "$app"
echo "Ready to install $image"
