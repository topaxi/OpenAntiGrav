#!/usr/bin/env bash
# Installs the wasm-bindgen CLI matching the lockfile passed as $1 and
# binaryen's wasm-opt into ~/.local/bin, adding it to GITHUB_PATH when set.
set -euo pipefail

lockfile=${1:?usage: $0 <Cargo.lock>}
bin="$HOME/.local/bin"
mkdir -p "$bin"
want=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3; exit }' "$lockfile")
if [[ -z "$want" ]]; then
  echo "install-wasm-tools: no wasm-bindgen entry in $lockfile" >&2
  exit 1
fi
curl -sSfL "https://github.com/rustwasm/wasm-bindgen/releases/download/${want}/wasm-bindgen-${want}-x86_64-unknown-linux-musl.tar.gz" \
  | tar -xz --strip-components=1 -C "$bin" "wasm-bindgen-${want}-x86_64-unknown-linux-musl/wasm-bindgen"
curl -sSfL "https://github.com/WebAssembly/binaryen/releases/download/version_134.a/binaryen-version_134.a-x86_64-linux.tar.gz" \
  | tar -xz --strip-components=2 -C "$bin" binaryen-version_134.a/bin/wasm-opt
if [[ -n "${GITHUB_PATH:-}" ]]; then
  echo "$bin" >> "$GITHUB_PATH"
fi
"$bin/wasm-bindgen" --version
"$bin/wasm-opt" --version
