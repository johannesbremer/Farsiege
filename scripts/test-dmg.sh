#!/bin/sh
# Check the Finder layout and compare the mounted bundle to the ZIP source.
set -eu
image=${1:?Pass a Farsiege DMG}
source_app=${2:?Pass the packaged app}
mount=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/farsiege-mount.XXXXXX")
mounted=false
cleanup() {
    if [ "$mounted" = true ]; then hdiutil detach "$mount"; fi
    rmdir "$mount"
}
trap cleanup EXIT
hdiutil verify "$image"
hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$image"
mounted=true
app="$mount/Farsiege.app"
test "$(readlink "$mount/Applications")" = /Applications
test -s "$mount/.DS_Store"
test -s "$mount/.background.tiff"
test "$(GetFileInfo -aC "$mount")" = 1
cmp "$mount/.VolumeIcon.icns" "$app/Contents/Resources/Farsiege.icns"
diff -qr "$source_app" "$app"
codesign --verify --strict --all-architectures "$app"
"$app/Contents/MacOS/farsiege" --help
