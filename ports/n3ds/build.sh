#!/usr/bin/env bash
# Builds the .3dsx files. Needs DEVKITPRO pointing at a devkitPro tree (the contents of
# /opt/devkitpro of the `devkitpro/devkitarm` container image) and the pinned nightly with
# rust-src. Nothing is installed system-wide. `ROMFS=<folder>` puts that folder inside
# `circuit.3dsx`, `drive.3dsx`, `race.3dsx` and `soundtest.3dsx` (game content, so such a `.3dsx` is never committed).
set -euo pipefail
cd "$(dirname "$0")"
: "${DEVKITPRO:?set DEVKITPRO}"
export DEVKITARM=$DEVKITPRO/devkitARM
export PATH=$DEVKITARM/bin:$DEVKITPRO/tools/bin:$PATH
export CARGO_TARGET_ARMV6K_NINTENDO_3DS_LINKER=arm-none-eabi-gcc
export CARGO_TARGET_ARMV6K_NINTENDO_3DS_RUSTFLAGS="-L native=$DEVKITPRO/libctru/lib -C link-arg=-lctru"
toolchain=${OAG_CONSOLE_TOOLCHAIN:-nightly-2026-10-08}
# `oag_raceplay`'s `zip` does not build for Horizon (`docs/architecture/console-targets.md`):
# three libc constants are missing. A copy of the crate cargo already holds, with stand-ins.
. ./zip-horizon.sh "$toolchain"
export OAG_VERSION=${OAG_VERSION:-$(git rev-parse --short=10 HEAD)}
cargo "+$toolchain" build -j6 --release -p n3ds-app --target armv6k-nintendo-3ds \
    -Z build-std=std,panic_abort --config "patch.crates-io.zip.path='$ZIP_HORIZON'" "$@"
out=${CARGO_TARGET_DIR:-target}/armv6k-nintendo-3ds/release
for elf in "$out"/*.elf; do
    extra=()
    name=$(basename "$elf")
    if [[ -n ${ROMFS:-} && ($name == circuit.elf || $name == drive.elf || $name == race.elf || $name == soundtest.elf) ]]; then
        # 3dsxtool refuses a RomFS without the title and icon block (SMDH).
        smdhtool --create "OAG ${TITLE:-${name%.elf}} $OAG_VERSION" \
            "prototype $OAG_VERSION" "OpenAntiGrav" \
            "$DEVKITPRO/libctru/default_icon.png" "${elf%.elf}.smdh"
        extra=(--smdh="${elf%.elf}.smdh" --romfs="$ROMFS")
    fi
    3dsxtool "$elf" "${elf%.elf}.3dsx" "${extra[@]}"
done
ls -l "$out"/*.3dsx
