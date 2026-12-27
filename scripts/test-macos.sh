#!/bin/sh
# Verify the extracted bundle, including the executable bit preserved by the ZIP.
set -eu
archive=${1:?Pass a Riftward app ZIP}
arch=${2:-universal}
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/riftward-zip.XXXXXX")
trap 'rm -rf "$stage"' EXIT
unzip -q "$archive" -d "$stage"
app="$stage/Riftward.app"
exe="$app/Contents/MacOS/riftward"
test -s "$app/Contents/Resources/Riftward.icns"
plutil -lint "$app/Contents/Info.plist"
codesign --verify --strict --all-architectures "$app"
# lipo's -verify_arch argument parsing differs between Xcode versions.
architectures=$(lipo -archs "$exe")
case "$arch/$architectures" in
    "universal/arm64 x86_64"|"universal/x86_64 arm64"|arm64/arm64|x86_64/x86_64) ;;
    *) echo "Unexpected Mac architectures for $arch: $architectures" >&2; exit 1 ;;
esac
echo "Verified $architectures"
"$exe" --help
"$exe" --font-license | cmp - "$app/Contents/Resources/Barlow-OFL.txt"
