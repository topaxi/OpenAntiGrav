#!/usr/bin/env bash
# The physics rows with the Allegrex's `sqrt.s` in place of `libm`'s software `sqrtf`, which
# `glam` and `oag-core` call. A copy of `libm` is patched outside the tree and used by this
# build alone. As `build.sh`: needs `cargo-psp` on PATH.
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
copy=$here/target/libm-psp
source=$(cargo metadata --offline --format-version 1 |
    python3 -I -c 'import json,sys,os; print(os.path.dirname(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "libm")))')
rm -rf "$copy"
mkdir -p "$here/target"
cp -r "$source" "$copy"
patch -s -p1 -d "$copy" <libm-sqrt.patch
toolchain=${OAG_CONSOLE_TOOLCHAIN:-nightly-2026-10-08}
CARGO_TARGET_DIR=$here/target/hw-sqrt cargo "+$toolchain" psp --release -j6 -p psp-physics \
    --features hw-sqrt --config "patch.crates-io.libm.path='$copy'"
# The patched build rewrote the lockfile's libm entry; the ordinary one is committed.
git checkout -q -- Cargo.lock
