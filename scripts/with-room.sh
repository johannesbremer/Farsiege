#!/usr/bin/env bash
# Start a single isolated local server, wait for the real Worker and clean up on failure.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} == --prebuilt ]]; then
  shift
  test -s worker/src/arena.wasm
  test -s target/snapshot_observer.wasm
else
  npm --prefix worker run build
fi
mkdir -p target
(cd worker && exec node_modules/.bin/wrangler dev --local --ip 127.0.0.1 --port 8787 --show-interactive-dev-session=false) >target/room.log 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for _ in {1..60}; do
  if ! kill -0 "$pid"; then break; fi
  if curl -fs http://127.0.0.1:8787/health | grep farsiege >/dev/null; then
    "$@"
    exit 0
  fi
  sleep 1
done
cat target/room.log >&2
exit 1
