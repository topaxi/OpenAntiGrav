#!/usr/bin/env bash
#
# Builds the 3DS game and sends it to a console on this network (New 3DS family).
# First on the console: the Homebrew Launcher, then Y.
#
# Usage:
#   scripts/deploy-to-n3ds.sh [ADDRESS] [--skip-build] [--3dsx FILE] [--test-words] [--no-data] [--dry-run]
#
#   ADDRESS       The console's address. Without one (and without $OAG_N3DS_HOST) 3dslink looks
#                 for the console by broadcast.
#   --skip-build  Send what ports/n3ds/build.sh built last.
#   --3dsx FILE   Send this file; build nothing.
#   --test-words  Build with the feature `test-words` (ports/n3ds/README.md).
#   --no-data     Build without game data: the game reads the memory card's own folder.
#   --dry-run     Say what would happen; build and send nothing.
#
# DEVKITPRO is the devkitPro folder; default data/tools/devkitpro, then /opt/devkitpro. The game
# data ports/n3ds's converter wrote goes inside from $ROMFS, default data/n3ds; without either
# the game reads the memory card's own folder. A .3dsx with data inside is game content.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
die() { echo "error: $*" >&2; exit 1; }

address="${OAG_N3DS_HOST:-}"
file=""
build=1
dry=0
data=1
features=()
while (($#)); do
    case "$1" in
        --skip-build) build=0 ;;
        --3dsx)
            file="${2:?--3dsx needs a file}"
            # An option taken for the file would be lost, `--dry-run` with it.
            [[ $file != -* ]] || die "--3dsx needs a file, not $file (just deploy n3ds takes the file alone)"
            build=0
            shift
            ;;
        --test-words) features=(--features test-words) ;;
        --no-data) data=0 ;;
        --dry-run) dry=1 ;;
        -*) die "unknown option $1" ;;
        *) address="$1" ;;
    esac
    shift
done

if [[ -z ${DEVKITPRO:-} ]]; then
    DEVKITPRO=/opt/devkitpro
    [[ -d $root/data/tools/devkitpro ]] && DEVKITPRO="$root/data/tools/devkitpro"
fi
export DEVKITPRO
link="$DEVKITPRO/tools/bin/3dslink"
[[ -x $link ]] || die "no 3dslink in $DEVKITPRO: set DEVKITPRO to a devkitPro folder"
((data)) || unset ROMFS
if ((data)) && [[ -z ${ROMFS:-} && -d $root/data/n3ds ]]; then ROMFS="$root/data/n3ds"; fi
[[ -n ${ROMFS:-} ]] && { ROMFS="$(realpath "$ROMFS")"; export ROMFS; }
target="${CARGO_TARGET_DIR:-$root/ports/n3ds/target}"
[[ -n $file ]] || file="$target/armv6k-nintendo-3ds/release/race.3dsx"
to="${address:-the console 3dslink finds}"

if ((dry)); then
    ((build)) && echo "would build ports/n3ds ${features[*]} with game data from ${ROMFS:-the memory card}"
    echo "would send $file to $to"
    exit 0
fi

if ((build)); then
    lock="$root/ports/n3ds/Cargo.lock"
    kept="$(cat "$lock"; echo .)"
    # The build adds std's own packages to the lock file; put it back either way.
    trap 'printf %s "${kept%.}" > "$lock"' EXIT
    TITLE=race "$root/ports/n3ds/build.sh" "${features[@]}"
fi
[[ -f $file ]] || die "no build at $file: leave --skip-build out"
[[ $(head -c4 "$file") == 3DSX ]] || die "$file is not a .3dsx"
echo "sending the build of $(date -r "$file" '+%Y-%m-%d %H:%M'), $(du -h --apparent-size "$file" | cut -f1), to $to"
"$link" ${address:+-a "$address"} -r 10 "$file"
