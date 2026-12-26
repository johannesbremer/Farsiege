#!/usr/bin/env bash
# Validate the actual public archive in an installed iOS simulator runtime.
set -euo pipefail
cd "$(dirname "$0")/.."
phone=$(xcrun simctl list devices available --json | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
print(next(d["udid"] for runtime, entries in devices.items() if ".iOS-" in runtime
           for d in entries if d["name"].startswith("iPhone")))
')
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/riftward.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
ditto -x -k dist/Riftward-ios-simulator-arm64.zip "$stage"
codesign --verify --strict "$stage/Riftward.app"
xcrun simctl bootstatus "$phone" -b
xcrun simctl install "$phone" "$stage/Riftward.app"
xcrun simctl get_app_container "$phone" io.github.johannesbremer.riftward app
xcrun simctl launch "$phone" io.github.johannesbremer.riftward
