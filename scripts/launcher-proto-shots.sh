#!/usr/bin/env bash
# Pictures of the card chooser in today's look and both prototypes, with a contact sheet.
#
#   scripts/launcher-proto-shots.sh <display> <outdir>
#
# <display> (":93") is what the game is given as DISPLAY so nothing can reach the desktop;
# `--drive` opens no window, so no X server has to be listening there. Needs a built
# `target/debug/oag-game`, the images under `data/`, and ImageMagick (`magick`).
# STYLES / SIZES / SCENES narrow a run, e.g. `STYLES=proto-a SIZES=1920x1080`.
set -euo pipefail

display=${1:?display number, such as :93}
out=$(mkdir -p "${2:?output directory}" && cd "$2" && pwd)
repo=$(cd "$(dirname "$0")/.." && pwd)
game=${GAME:-$repo/target/debug/oag-game}
styles=${STYLES:-cards proto-a proto-b}
sizes=${SIZES:-1920x1080 1280x800}
scenes=${SCENES:-early late variants single states add moving}

# A library is a working directory: the search path reads `data/` under it (`full` is below).
library() {
    local dir=$out/lib/$1
    mkdir -p "$dir/data/images" "$dir/data/extracted"
    case $1 in
    single)
        ln -sfn "$repo/data/images/hdfury-ps3-eu-dec.iso" "$dir/data/images/"
        ;;
    many)
        # More cards than one row holds: two that open and nine that do not.
        ln -sfn "$repo/data/images/pure-psp-eu.chd" "$dir/data/images/"
        ln -sfn "$repo/data/images/pulse-psp-eu.chd" "$dir/data/images/"
        for i in 1 2 3 4 5 6 7 8 9; do
            printf 'not a disc image\n' >"$dir/data/images/broken-$i.iso"
        done
        ;;
    states)
        # A card that cannot open (junk), and one without a picture (a 2048 package without its pic0.png).
        ln -sfn "$repo/data/images/pure-psp-eu.chd" "$dir/data/images/"
        ln -sfn "$repo/data/images/pulse-psp-eu.chd" "$dir/data/images/"
        printf 'not a disc image\n' >"$dir/data/images/broken.iso"
        # Hard links, not symlinks: a package folder of symlinks does not open. Removing the
        # copy's picture removes a link, never the checkout's file.
        local copy=$dir/data/extracted/vita/PCSF00007
        if [[ ! -d $copy ]]; then
            mkdir -p "$copy"
            cp -al "$(readlink -f "$repo/data/extracted/vita/PCSF00007/base")" "$copy/base"
            rm -- "$copy/base/sce_sys/pic0.png"
        fi
        ;;
    esac
}

# The full library keeps `data/extracted` as the checkout has it (2048 and Omega).
full_library() {
    local dir=$out/lib/full
    mkdir -p "$dir/data"
    ln -sfnT "$repo/data/images" "$dir/data/images"
    ln -sfnT "$repo/data/extracted" "$dir/data/extracted"
}

shoot() {
    local style=$1 size=$2 scene=$3 lib=full steps settle=60
    case $scene in
    early) steps="press left" ;; # Pure; the focus starts on Pulse PSP
    late) steps="press left; press left" ;; # wraps to Omega
    variants) steps="press square" ;; # Pulse PSP, second pressing
    add) steps="press left; press down" ;; # the add button holds the focus
    moving) steps="press left; ticks 60; press left" settle=${SETTLE:-4} ;; # mid-transition
    single) steps="press left" lib=single ;; # a press waits for the art
    many) steps="press left; press right" lib=many ;;
    states) steps="press left; press right" lib=states ;;
    esac
    local profile=$out/profile/$style-$size-$scene
    mkdir -p "$profile/config/oag" "$profile/data" "$profile/state" "$profile/home"
    printf '[display]\nwindow_size = "%s"\n[launcher]\nstyle = "%s"\n' "$size" "$style" \
        >"$profile/config/oag/settings.toml"
    local png=$out/$style-$size-$scene.png
    # HOME is scratch so no Steam install is found and no card wears a badge.
    (cd "$out/lib/$lib" && env -u WAYLAND_DISPLAY -u OAG_IMAGE WINIT_UNIX_BACKEND=x11 \
        DISPLAY="$display" HOME="$profile/home" XDG_CONFIG_HOME="$profile/config" \
        XDG_DATA_HOME="$profile/data" XDG_STATE_HOME="$profile/state" \
        timeout 300 "$game" --launcher --no-audio --state-log "$profile/state.jsonl" \
        --drive "ticks 2; $steps; ticks $settle; screenshot $png" >"$profile/run.log" 2>&1) || {
        tail -5 "$profile/run.log" >&2
        return 1
    }
    echo "$png"
}

full_library
library single
library states
library many
for size in $sizes; do
    for scene in $scenes; do
        for style in $styles; do
            shoot "$style" "$size" "$scene"
        done
    done
done

# One row per scene, today's look, A and B left to right, at the first size.
read -r first _ <<<"$sizes"
tiles=()
for scene in $scenes; do
    for style in cards proto-a proto-b; do
        png=$out/$style-$first-$scene.png
        if [[ -f $png ]]; then
            tiles+=(-label "$style $scene $first" "$png")
        else
            tiles+=(-label "$style $scene (not shot)" null:)
        fi
    done
done
magick montage -pointsize 24 "${tiles[@]}" -tile 3x -geometry 640x400+6+6 "$out/overview.png"
echo "$out/overview.png"
