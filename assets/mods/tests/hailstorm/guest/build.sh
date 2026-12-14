#!/usr/bin/env bash
# Builds the module and copies it to ../ext/hailstorm.wasm.
# Needs `rustup target add wasm32-unknown-unknown`.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/hailstorm.wasm ../ext/hailstorm.wasm
ls -l ../ext/hailstorm.wasm
