#!/bin/sh
# Test the shipped app directly from the read-only disk image.
set -eu
image=${1:?Pass a Riftward DMG}
arch=${2:-universal}
mount=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/riftward-mount.XXXXXX")
mounted=false
cleanup() {
    if [ "$mounted" = true ]; then hdiutil detach "$mount"; fi
    rmdir "$mount"
}
trap cleanup EXIT
hdiutil verify "$image"
hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$image"
mounted=true
app="$mount/Riftward.app"
exe="$app/Contents/MacOS/riftward"
test "$(readlink "$mount/Applications")" = /Applications
test "$(GetFileInfo -aC "$mount")" = 1
cmp "$mount/.VolumeIcon.icns" "$app/Contents/Resources/Riftward.icns"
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
