#!/bin/sh
# Builds for the PSP with the real `std`, its platform lists extended by `real-std.py`. Extra arguments go to `cargo psp`.
set -e
cd "$(dirname "$0")"
toolchain=nightly-2026-10-08
library=$(rustc +$toolchain --print sysroot)/lib/rustlib/src/rust/library
copy=$PWD/target/real-std-library
if [ ! -d "$copy" ]; then
    mkdir -p target
    cp -r "$library" "$copy"
    python3 -I real-std.py "$copy"
fi
# Its own build directory, whatever the machine configures, so it can be thrown away.
export CARGO_BUILD_BUILD_DIR="$PWD/target/std-real-build"
stamp=$(sha256sum real-std.py std-fs.rs stable-rustc.py)
if [ "$stamp" != "$(cat target/std-real.stamp 2>/dev/null)" ]; then
    rm -rf "$CARGO_BUILD_BUILD_DIR" "$copy"
    echo "$stamp" >target/std-real.stamp
    exec "$0" "$@"
fi
# Crates named alike in every folder, through the wrapper the machine has set up, if any.
if [ -z "$PSP_RUSTC_WRAPPER" ]; then
    PSP_RUSTC_WRAPPER=${RUSTC_WRAPPER:-$(cargo +$toolchain -Z unstable-options config get --format json-value build.rustc-wrapper 2>/dev/null | tr -d '"')}
fi
export PSP_RUSTC_WRAPPER RUSTC_WRAPPER="$PWD/stable-rustc.py"
export __CARGO_TESTS_ONLY_SRC_ROOT="$copy" RUST_PSP_BUILD_STD=1
exec cargo +$toolchain psp --release -j6 -Z build-std=std,panic_unwind,panic_abort "$@"
