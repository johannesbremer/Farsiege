#!/usr/bin/env bash
# Print the matching CLI path for callers in the repository root.
set -euo pipefail
version=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3; exit }' Cargo.lock)
if [[ -z "$version" ]]; then
  echo "Missing wasm-bindgen version in Cargo.lock" >&2
  exit 1
fi

candidates=("$(command -v wasm-bindgen || true)" "${CARGO_TARGET_DIR:-target}/tools/wasm-bindgen" target/tools/wasm-bindgen)
# Linked worktrees share the primary checkout's Git directory, but have their own target/.
if common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) && [[ $common == */.git ]]; then
  candidates+=("${common%/.git}/target/tools/wasm-bindgen")
fi
for cli in "${candidates[@]}"; do
  if [[ -x "$cli" ]] && [[ $("$cli" --version 2>/dev/null) == "wasm-bindgen $version" ]]; then
    printf '%s\n' "$cli"
    exit 0
  fi
done
echo "Install the matching CLI with cargo install --locked wasm-bindgen-cli --version $version" >&2
exit 1
