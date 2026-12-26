#!/usr/bin/env bash
# Linux x86_64 runner tools. Fail closed on unexpected downloads.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/tools
cd target/tools
case "$1" in
  actionlint)
    url=https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz
    digest=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
    ;;
  wasm-bindgen)
    url=https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.131/wasm-bindgen-0.2.131-x86_64-unknown-linux-musl.tar.gz
    digest=98086fb6ceb07d67906c476c7d1ea86fa1a0c6b8ccf5d1023acdaf7088fec862
    ;;
  *) exit 2 ;;
esac
curl -fsSL --retry 4 "$url" -o "$1.tar.gz"
echo "$digest  $1.tar.gz" | sha256sum --check
if [[ $1 == actionlint ]]; then
  tar -xzf "$1.tar.gz" actionlint
else
  tar -xzf "$1.tar.gz" --strip-components=1 wasm-bindgen-0.2.131-x86_64-unknown-linux-musl/wasm-bindgen
fi
./"$1" --version
