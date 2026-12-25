#!/usr/bin/env bash
# The simulation crates, the readers and the data halves, type-checked for console targets
# rustc knows, so a change that only builds on a 64-bit desktop fails here. Nothing links
# and nothing runs on a device (docs/architecture/console-targets.md).
#
# Needs a nightly with `rust-src` (`-Z build-std`), the one `scripts/build-web.sh` pins
# unless OAG_CONSOLE_TOOLCHAIN names another. Without it the check is skipped and says so.
set -euo pipefail
cd "$(dirname "$0")/.."

toolchain=${OAG_CONSOLE_TOOLCHAIN:-nightly-2026-10-08}

# 32-bit ARM, both with `std`. The 64-bit Switch target has no `std` and is not listed.
targets=(armv7-sony-vita-newlibeabihf armv6k-nintendo-3ds)

# `oag-hud` is not listed: it reaches `zip` and C zstd through `oag-mod`.
crates=(
    core
    physics ai weapons race records gameplay vex tables
    bytes formats rcs pob texture disc assets
    mesh display fx
)

skip() {
    echo "check-consoles: SKIPPED, the console targets are NOT checked: $1" >&2
    echo "check-consoles: rustup toolchain install $toolchain --component rust-src" >&2
    exit 0
}

sysroot=$(rustup run "$toolchain" rustc --print sysroot 2>/dev/null) || skip "no $toolchain toolchain"
[ -f "$sysroot/lib/rustlib/src/rust/library/Cargo.lock" ] || skip "$toolchain has no rust-src"

packages=()
for crate in "${crates[@]}"; do
    packages+=(-p "oag-$crate")
done

# `cargo check` still runs build scripts, and `cc` falls back to the host compiler for a
# console it has no toolchain for. `false` turns a C dependency into a failure.
for target in "${targets[@]}"; do
    echo "check-consoles: $target"
    env "CC_${target//-/_}=false" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}/consoles" \
        cargo "+$toolchain" check -Z build-std=std,panic_abort --target "$target" \
        "${packages[@]}"
done
