#!/usr/bin/env bash
#
# Builds `OpenAntiGrav-<version>-3ds.zip`: the New 3DS program, its licences and nothing else.
# It unpacks onto the top folder of the memory card (docs/tools/releases.md, "The 3DS archive").
# release.yml runs it.
#
# Usage: scripts/package-n3ds.sh <version> <out-dir>
#
# Needs what ports/n3ds/build.sh needs: DEVKITPRO and the pinned nightly with rust-src.

set -euo pipefail

version="${1:?usage: package-n3ds.sh <version> <out-dir>}"
out="${2:?usage: package-n3ds.sh <version> <out-dir>}"
: "${DEVKITPRO:?set DEVKITPRO}"
# Data built into the program is game content, which no release carries.
unset ROMFS
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
cd "$root"

# shellcheck source=scripts/oag-tmp.sh
. scripts/oag-tmp.sh
tmp=$(mktemp -d -p "$(oag_tmp_root)")
trap 'rm -rf "$tmp"' EXIT

target="$(realpath -m "${CARGO_TARGET_DIR:-ports/n3ds/target}")"
# Keeps the build machine's directories out of the program (docs/tools/releases.md, "Build paths
# in the binaries").
export CARGO_PROFILE_RELEASE_TRIM_PATHS=object
CARGO_TARGET_DIR="$target" OAG_VERSION="$version" ports/n3ds/build.sh --bin race -Z trim-paths
built="$target/armv6k-nintendo-3ds/release"

stage="$tmp/stage"
app="$stage/3ds/OpenAntiGrav"
mkdir -p "$app"
# The Homebrew Launcher shows a program's name and icon from this block alone.
"$DEVKITPRO/tools/bin/smdhtool" --create "OpenAntiGrav" "OpenAntiGrav $version" "OpenAntiGrav" \
    "$built/icon.png" "$tmp/race.smdh"
"$DEVKITPRO/tools/bin/3dsxtool" "$built/race.elf" "$app/OpenAntiGrav.3dsx" --smdh="$tmp/race.smdh"
cp LICENSE-MIT LICENSE-APACHE "$app/"
python3 scripts/gen-licences.py --files "$tmp/licences"
cp "$tmp/licences/3ds/LICENCES.txt" "$app/"

python3 scripts/check-leakage.py --dir "$stage"
zip_file="$out/OpenAntiGrav-${version}-3ds.zip"
rm -f "$zip_file"
(cd "$stage" && zip -qr -X "$zip_file" 3ds)
echo "wrote $zip_file"
