#!/usr/bin/env bash
# A race built without `view` raises the effect cues a race built with it does, tick by tick.
#
# `view` is a compile-time feature and the raceplay test binaries do not build without it, so this
# is a script and not a cargo test. It needs the disc images and runs no audio.
#
# Run it after a change to the cues or to raceplay's `view` (not part of `just check`: two builds).
# It builds into the worktree's own target and writes under `target/`.
#
# `OPEN` names the cues still decided by the view, so a view-less race raises fewer of them
# (`LeachEnergy` off the drawn beam ribbon). An entry that no recording finds differing fails the
# check: remove it. `Message` (the HUD's message board) is view-only too and no recording loads a
# language, so none raises it.
set -euo pipefail
cd "$(dirname "$0")/.."
export OAG_NO_AUDIO=1
. scripts/oag-tmp.sh
out=$(oag_tmp_root)/cue-parity
mkdir -p "$out"
OPEN=(LeachEnergy)
failed=0
reached=
needed=

dump() { # features label source mode [track] [first_thrust]
    local features=$1 label=$2
    shift 2
    cargo run --offline -q --profile quick -p oag-raceplay $features --example cue_dump -- "$@" \
        >"$out/$label" 2>"$out/$label.err" || { cat "$out/$label.err" >&2; return 1; }
}

case_of() { # name source mode [track] [first_thrust]
    local name=$1
    shift
    dump "" "$name-view" "$@"
    dump "--no-default-features --features sound" "$name-noview" "$@"
    local pattern
    pattern=$(printf ' %s \n' "${OPEN[@]}")
    local cue
    for cue in "${OPEN[@]}"; do
        if ! diff <(grep " $cue " "$out/$name-view") <(grep " $cue " "$out/$name-noview") >/dev/null; then
            needed+=" $cue"
        fi
    done
    for side in view noview; do
        grep -v -F "$pattern" "$out/$name-$side" >"$out/$name-$side.kept" || true
    done
    if diff "$out/$name-view.kept" "$out/$name-noview.kept" >"$out/$name.diff"; then
        echo "$name: equal, $(wc -l <"$out/$name-view.kept") lines"
    else
        echo "$name: DIFFERENT, $out/$name.diff"
        head -10 "$out/$name.diff"
        failed=1
    fi
    reached+=" $(awk '{print $2}' "$out/$name-view.kept" | sed 's/[({].*//' | sort -u | tr '\n' ' ')"
}

case_of pulse-race data/images/pulse-psp-eu.chd single_race 'Data\Environments\16_Track\track.vex' 285
case_of pulse-elim data/images/pulse-psp-eu.chd eliminator 'Data\Environments\16_Track\track.vex'
case_of 2048-race data/extracted/vita/PCSF00007 single_race 'Data\art\published\environments\tower\track.vex'
case_of hd-zone-battle data/images/hdfury-ps3-eu-dec.iso zone_battle -

for cue in Absorb Turbo ShieldActive Magstrip MagstripStop FlapLeft FlapRight ShurikenHit \
    MissileHitWall; do
    case " $reached " in
    *" $cue "*) ;;
    *) echo "not reached by any recording: $cue" ;;
    esac
done
grep -q "^end Perfect" "$out/pulse-race-view" || echo "not reached by any recording: a perfect start"
for cue in "${OPEN[@]}"; do
    case " $needed " in
    *" $cue "*) ;;
    *)
        echo "open cue $cue no longer differs: remove it from OPEN"
        failed=1
        ;;
    esac
done
exit $failed
