#!/usr/bin/env bash
# Builds `oag-site` for the browser into OUT (the website's public/oag-site/):
# oag_site.js and oag_site_bg.wasm. Unthreaded, stable toolchain, so the page
# needs no COOP/COEP headers. Needs the wasm32-unknown-unknown target,
# wasm-bindgen matching Cargo.lock, and wasm-opt unless --dev.
#
#   scripts/build-site-wasm.sh OUT [--dev]
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:?usage: scripts/build-site-wasm.sh OUT [--dev]}
profile=release
[[ ${2:-} == --dev ]] && profile=dev
target_dir=${CARGO_TARGET_DIR:-target}/site-wasm
cargo build --target wasm32-unknown-unknown -p oag-site --lib --profile "$profile" \
  --target-dir "$target_dir"
dir=$([[ $profile == dev ]] && echo debug || echo release)
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
  "$target_dir/wasm32-unknown-unknown/$dir/oag_site.wasm"
if [[ $profile != dev ]]; then
  wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types \
    -o "$out/oag_site_bg.wasm" "$out/oag_site_bg.wasm"
fi
ls -l "$out"
