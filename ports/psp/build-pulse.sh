#!/bin/sh
# Builds the game prototype (`pulse/`): the stand-in `std`, `sqrt.s` in a patched `libm`, and
# this folder's allocator in a patched `psp`. Both copies stay under `target/`.
set -e
cd "$(dirname "$0")"
registry() {
    cargo +nightly-2026-10-08 metadata --format-version 1 |
        jq -r ".packages[] | select(.name == \"$1\" and .source != null) | .manifest_path" |
        head -n1 | xargs dirname
}
libm=$PWD/target/libm-psp
psp=$PWD/target/psp-patched
rm -rf "$libm" "$psp"
mkdir -p target
cp -r "$(registry libm)" "$libm"
cp -r "$(registry psp)" "$psp"
patch -s -d "$libm" -p1 <libm-sqrt.patch
# The debug screen's font, for the figures drawn over the race.
sed -i 's/^const MSX_FONT/pub const MSX_FONT/' "$psp/src/debug.rs"
cp alloc_impl.rs "$psp/src/alloc_impl.rs"
cp mem.rs "$psp/src/mem.rs"
# `cargo psp` reads the title from the folder it runs in.
cp pulse/Psp.toml Psp.toml
trap 'rm -f Psp.toml' EXIT
./build-psp-std.sh -p psp-pulse --features hw-sqrt \
    --config "patch.crates-io.libm.path='$libm'" \
    --config "patch.crates-io.psp.path='$psp'" "$@"
# cargo writes the patched paths into the lock file.
git checkout -q -- Cargo.lock 2>/dev/null || true
