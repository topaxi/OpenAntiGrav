#!/usr/bin/env bash
# Builds the EBOOT.PBP files. Needs `cargo-psp` and its helper tools on PATH (built from the
# `rust-psp` revision `hello/Cargo.toml` pins, `cargo install --path cargo-psp --root <dir>`)
# and the pinned nightly with rust-src. Nothing is installed system-wide.
set -euo pipefail
cd "$(dirname "$0")"
command -v cargo-psp >/dev/null || { echo "put cargo-psp on PATH" >&2; exit 1; }
toolchain=${OAG_CONSOLE_TOOLCHAIN:-nightly-2026-10-08}
cargo "+$toolchain" psp --release -j6 "$@"
find "${CARGO_TARGET_DIR:-target}/mipsel-sony-psp/release" -maxdepth 1 -name '*.PBP' -exec ls -l {} +
