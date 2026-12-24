#!/bin/sh
# Builds for the PSP with `std-shim/` in place of `std`, so that the engine's crates compile
# unchanged. Extra arguments go to `cargo psp`.
set -e
cd "$(dirname "$0")"
toolchain=nightly-2026-10-08
library=$(rustc +$toolchain --print sysroot)/lib/rustlib/src/rust/library
copy=$PWD/target/std-shim-library
if [ ! -d "$copy" ]; then
    mkdir -p target
    cp -r "$library" "$copy"
    rm -rf "$copy/std/src" "$copy/std/build.rs"
    mkdir -p "$copy/std/src/num_std" "$copy/std/src/sys" "$copy/std/src/prelude"
    cp "$library/std/src/num/f32.rs" "$library/std/src/num/f64.rs" "$copy/std/src/num_std/"
    cp "$library/std/src/sys/cmath.rs" "$copy/std/src/sys/"
    cp "$library/std/src/prelude/"*.rs "$copy/std/src/prelude/"
    sed -i 's/    dbg, eprint, eprintln, format,.*thread_local$/    format/' "$copy/std/src/prelude/v1.rs"
fi
# `proc_macro` and `test` come with `std` and want a whole one: empty stand-ins.
for name in proc_macro test; do
    printf '[package]\nname = "%s"\nversion = "0.0.0"\nedition = "2024"\n[dependencies]\nstd = { path = "../std" }\ncore = { path = "../core" }\n' $name >"$copy/$name/Cargo.toml"
    : >"$copy/$name/src/lib.rs"
    rm -f "$copy/$name/build.rs"
done
cp std-shim/Cargo.toml "$copy/std/Cargo.toml"
cp std-shim/*.rs "$copy/std/src/"
# Its own build directory, whatever the machine configures, so it can be thrown away.
export CARGO_BUILD_BUILD_DIR="$PWD/target/std-shim-build"
# cargo does not fingerprint the library's sources: rebuild `std` when the stand-in changes.
stamp=$(cat std-shim/* | sha256sum)
if [ "$stamp" != "$(cat target/std-shim.stamp 2>/dev/null)" ]; then
    rm -rf "$CARGO_BUILD_BUILD_DIR"
    echo "$stamp" >target/std-shim.stamp
fi
export __CARGO_TESTS_ONLY_SRC_ROOT="$copy" RUST_PSP_BUILD_STD=1
exec cargo +$toolchain psp --release -j6 -Z build-std=std,panic_unwind,panic_abort "$@"
