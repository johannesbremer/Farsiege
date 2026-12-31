#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# A docs or promo-only push does not queue a replacement build. Allow it to advance
# main while the current game is shipping, but never publish a divergent ref.
git fetch --no-tags origin refs/heads/main
git merge-base --is-ancestor "$GITHUB_SHA" FETCH_HEAD
git diff --quiet "$GITHUB_SHA" FETCH_HEAD -- . \
  ':(exclude).github/workflows/promo.yml' ':(exclude)scripts/promo/**' \
  ':(exclude)docs/**' ':(exclude)*.md' ':(exclude).gitignore' ':(exclude)rustfmt.toml'
