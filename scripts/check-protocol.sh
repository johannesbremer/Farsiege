#!/usr/bin/env bash
# The Rust test checks current types. This comparison also prevents overwriting
# an already published version to make that test pass.
set -euo pipefail
cd "$(dirname "$0")/.."
base="${1:-}"
if [[ -z "$base" || "$base" =~ ^0+$ ]]; then
  exit 0
fi
git rev-parse --verify "$base^{commit}" >/dev/null
git diff --exit-code --no-renames --diff-filter=DMT "$base" HEAD -- 'protocol/v*.json' || {
  echo 'Published protocol versions are immutable. Add a new version.' >&2
  exit 1
}
