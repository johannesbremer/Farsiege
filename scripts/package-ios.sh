#!/usr/bin/env bash
# Package the same Bevy binary for Apple Silicon simulators and physical devices.
set -euo pipefail
cd "$(dirname "$0")/.."
export IPHONEOS_DEPLOYMENT_TARGET=15.0
target="${CARGO_TARGET_DIR:-target}"
mkdir -p "$target" dist
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/farsiege-ios.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
for kind in simulator device; do
  if [[ $kind == simulator ]]; then
    triple=aarch64-apple-ios-sim
    platform=IOSSIMULATOR
    app="$stage/simulator/Farsiege.app"
  else
    triple=aarch64-apple-ios
    platform=IOS
    app="$stage/Payload/Farsiege.app"
  fi
  cargo build --locked --release -p farsiege --bin farsiege --target "$triple"
  mkdir -p "$app"
  cp "$target/$triple/release/farsiege" "$app/Farsiege"
  xcrun vtool -show-build "$app/Farsiege" | grep -E "platform +$platform$"
  [[ $(xcrun lipo -archs "$app/Farsiege") == arm64 ]]
  cp clients/ios/Info.plist "$app/"
  cp assets/fonts/OFL.txt "$app/Barlow-OFL.txt"
  plutil -replace CFBundleVersion -string "${GITHUB_RUN_NUMBER:-1}" "$app/Info.plist"
  if [[ -n "${RELEASE_VERSION:-}" ]]; then
    plutil -replace CFBundleShortVersionString -string "$RELEASE_VERSION" "$app/Info.plist"
  fi
  for pair in 120:60@2x 180:60@3x 152:76@2x 167:83.5@2x; do
    sips -Z "${pair%:*}" assets/farsiege.png --out "$app/Icon-${pair#*:}.png" >/dev/null
  done
  if [[ $kind == simulator ]]; then
    plutil -replace CFBundleSupportedPlatforms.0 -string iPhoneSimulator "$app/Info.plist"
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    ditto -c -k --norsrc --keepParent "$app" dist/Farsiege-ios-simulator-arm64.zip
  else
    # The linker can apply an ad hoc signature. Ship a clean app for local provisioning.
    if codesign -d "$app/Farsiege" 2>/dev/null; then
      codesign --remove-signature "$app/Farsiege"
    fi
    ditto -c -k --norsrc --keepParent "$stage/Payload" dist/Farsiege-ios-unsigned.ipa
  fi
  plutil -lint "$app/Info.plist"
done
unzip -tq dist/Farsiege-ios-simulator-arm64.zip
unzip -tq dist/Farsiege-ios-unsigned.ipa
