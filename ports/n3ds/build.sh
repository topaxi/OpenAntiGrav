#!/usr/bin/env bash
# Builds the .3dsx files. Needs DEVKITPRO pointing at a devkitPro tree (the contents of
# /opt/devkitpro of the `devkitpro/devkitarm` container image) and the pinned nightly with
# rust-src. Nothing is installed system-wide.
set -euo pipefail
cd "$(dirname "$0")"
: "${DEVKITPRO:?set DEVKITPRO}"
export DEVKITARM=$DEVKITPRO/devkitARM
export PATH=$DEVKITARM/bin:$DEVKITPRO/tools/bin:$PATH
export CARGO_TARGET_ARMV6K_NINTENDO_3DS_LINKER=arm-none-eabi-gcc
export CARGO_TARGET_ARMV6K_NINTENDO_3DS_RUSTFLAGS="-L native=$DEVKITPRO/libctru/lib -C link-arg=-lctru"
toolchain=${OAG_CONSOLE_TOOLCHAIN:-nightly-2026-10-08}
cargo "+$toolchain" build -j6 --release -p n3ds-app --target armv6k-nintendo-3ds \
    -Z build-std=std,panic_abort "$@"
out=${CARGO_TARGET_DIR:-target}/armv6k-nintendo-3ds/release
for elf in "$out"/*.elf; do
    3dsxtool "$elf" "${elf%.elf}.3dsx"
done
ls -l "$out"/*.3dsx
