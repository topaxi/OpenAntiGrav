#!/bin/sh
# Builds the race prototype (`race/`): `sqrt.s` in a patched `libm`, and this folder's
# allocator in a patched `psp`. The copies stay under `target/`.
set -e
cd "$(dirname "$0")"
# A `.cargo/config.toml` above the checkout may set these for every build under it, and the
# program then takes more of a race's memory (`check-memory.py`).
export CARGO_PROFILE_RELEASE_DEBUG=false CARGO_PROFILE_RELEASE_INCREMENTAL=false
registry() {
    cargo +nightly-2026-10-08 metadata --format-version 1 |
        jq -r ".packages[] | select(.name == \"$1\" and .source != null) | .manifest_path" |
        head -n1 | xargs dirname
}
libm=$PWD/target/libm-psp
psp=$PWD/target/psp-patched
rm -rf "$libm" "$psp"
mkdir -p target
cp -a "$(registry libm)" "$libm"
cp -a "$(registry psp)" "$psp"
patch -s -d "$libm" -p1 <libm-sqrt.patch
patch -s -d "$libm" -p1 <libm-sincos.patch
cp sincos.rs "$libm/src/math/sincosf_fixed.rs"
# The debug screen's font, for the figures drawn over the race.
sed -i 's/^const MSX_FONT/pub const MSX_FONT/' "$psp/src/debug.rs"
# `sceSas`, which the crate does not declare.
cp sascore.rs "$psp/src/sys/sascore.rs"
printf 'mod sascore;\npub use sascore::*;\n' >>"$psp/src/sys/mod.rs"
cp alloc_impl.rs "$psp/src/alloc_impl.rs"
cp mem.rs "$psp/src/mem.rs"
python3 -I psp-std.py "$psp"
# The crate's own `truncf` and `fmaxf` give other values than a PC's.
python3 -I psp-maths.py "$psp"
# Its `sinf` and `cosf` are the VFPU's and not a PC's bits, so no simulation crate may call them.
python3 -I ../../scripts/check-transcendentals.py
# `cargo psp` reads the title from the folder it runs in.
cp race/Psp.toml Psp.toml
trap 'rm -f Psp.toml' EXIT
# Two crates that name no PSP: no user folders, and no randomness (nothing here draws any).
rm -rf target/dirs-psp target/getrandom-psp
cp -a "$(registry dirs)" target/dirs-psp
sed -i 's/target_arch = "wasm32"/any(target_arch = "wasm32", target_os = "psp")/g' target/dirs-psp/src/lib.rs
cp -a "$(registry getrandom)" target/getrandom-psp
sed -i 's/if #\[cfg(getrandom_backend = "unsupported")\]/if #[cfg(any(target_os = "psp", getrandom_backend = "unsupported"))]/' target/getrandom-psp/src/backends.rs
build() {
    ./build-real-std.sh -p psp-race \
        --config "patch.crates-io.dirs.path='$PWD/target/dirs-psp'" \
        --config "patch.crates-io.getrandom.path='$PWD/target/getrandom-psp'" \
        --config "patch.crates-io.libm.path='$libm'" \
        --config "patch.crates-io.psp.path='$psp'" "$@"
}
out=target/mipsel-sony-psp/release
mkdir -p "$out"
export OAG_PSP_MAP="$PWD/$out/psp-race.map"
build "$@"
# Again with the hot functions placed in the instruction cache, which takes their sizes.
mkdir -p target/order
PSP_ORDER=$(python3 -I order.py "$out/psp-race" race/places.txt target/order)
export PSP_ORDER
build "$@"
# cargo writes the patched paths into the lock file.
git checkout -q -- Cargo.lock 2>/dev/null || true
# PPSSPP gives a program its small memory unless the file asks for the large one.
tools=$(dirname "$(command -v cargo-psp)")
python3 -I memsize.py "$out/psp-race.PARAM.SFO"
python3 -I fix-prx.py "$out/psp-race.prx"
"$tools/pack-pbp" "$out/psp-race.EBOOT.PBP" "$out/psp-race.PARAM.SFO" NULL NULL NULL NULL NULL "$out/psp-race.prx" NULL
# The program may not grow past its row (`README.md`, "The memory ratchet").
python3 -I check-memory.py --program "$out/psp-race.EBOOT.PBP"
# Nothing is linked that the LICENCES page does not name (`docs/tools/licences.md`).
python3 -I ../../scripts/check-link-licences.py psp "$out/psp-race" "$out/psp-race.map"
# The program is whole by now: the search that repairs this needs it.
python3 -I order.py --check "$out/psp-race" race/places.txt
