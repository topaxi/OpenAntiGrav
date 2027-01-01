#!/usr/bin/env bash
# The console's race beside oag-game's own, by state hash, for every mode of the race page:
# seed 1, thrust held or the autopilot flying, weapons on and off where the mode lets the
# player pick, the example gameplay mods off. Each choice is flown with its speed plans learned, then
# (where it reads them) with them taken from a saved file; the file is shared by the choices of
# one circuit, class, team and weapons, whatever the driver and the difficulty.
# The project's official mods are as a player has them, so `oag.rebalance` is on; a row ending
# in `stock` has it off on both sides.
# Usage: same-as-desktop.sh <pulse-psp image> [oag-game]
# Needs `cargo build --release -p n3ds-check -p n3ds-packer` and an oag-game build
# (`--profile quick`).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
image=$1
game=${2:-$here/../../target/quick/oag-game}
out=$here/target/same-desk
mkdir -p "$out/config/oag" "$out/data" "$out/state" "$out/cache"
export XDG_CONFIG_HOME=$out/config XDG_DATA_HOME=$out/data XDG_STATE_HOME=$out/state XDG_CACHE_HOME=$out/cache
rm -rf "$out/learned"
mkdir -p "$out/learned"
"$here/target/release/convert" tuning "$image" "$out/weapon-mods.txt"
failed=0
# mode ticks track team class difficulty driver(- is the original's) weapons(on or off) pilot
while read -r mode ticks track team class difficulty driver weapons pilot stock; do
    entry="Data\\Environments\\$track\\track.vex"
    off='"oag.energy-turbo", "oag.wall-penalty"'
    tuned=("tuning=$out/weapon-mods.txt")
    [ -z "$stock" ] || { off+=', "oag.rebalance"' tuned=(); }
    printf '[mods]\ndisabled = [%s]\n[ai]\ndifficulty = "%s"\n[race]\nweapons = "%s"\nkill_target = "5"\n' \
        "$off" "$difficulty" "${weapons^}" >"$out/config/oag/settings.toml"
    words=("mode=$mode" "$difficulty" "weapons=$weapons" kills=5 "${tuned[@]}")
    flags=()
    [ "$driver" = - ] || { words+=(ours); flags+=(--ai ours); }
    if [ "$pilot" = autopilot ]; then
        words+=(autopilot)
        flags+=(--autopilot)
    else
        flags+=(--hold cross)
    fi
    console() {
        "$here/target/release/hash" "$image" "$ticks" "$entry" "$team" "$class" "${words[@]}" "$@" 2>/dev/null
    }
    mine=$(console)
    ours=$(grep -o 'final_state_hash .*' <<<"$mine")
    ships=$(grep -o '^ships .*' <<<"$mine")
    file=$out/learned/$mode-$track-$class-$team-$weapons.bin
    console "saved=$file" >/dev/null
    again=$(console "saved=$file")
    saved=$(grep -o 'final_state_hash .*' <<<"$again")
    from=$(grep -o '^plans .*' <<<"$again")
    theirs=$("$game" "$image" --race --mode "$mode" --seed 1 --track "$entry" \
        --team "$team" --class "$class" "${flags[@]}" --ticks "$ticks" --size 64x64 \
        --screenshot "$out/shot.png" --no-audio 2>&1 | grep -o 'final_state_hash .*')
    if [ "$ours" = "$theirs" ] && [ "$saved" = "$theirs" ] && [ "$from" != "plans learned" ]; then
        verdict=SAME
    else
        verdict=DIFFERS failed=1
    fi
    echo "$verdict $mode $track $team $class $difficulty $driver weapons $weapons $pilot ${stock:+$stock }$ticks ticks, $ships: console $ours, then $saved ($from), desktop $theirs"
done <<'CHOICES'
single_race 400 16_Track Assegai VENOM elite - on hold
single_race 900 16_Track Feisar FLASH elite - on hold
single_race 900 03_Track Assegai VENOM elite - on hold
single_race 900 05_Track Assegai VENOM elite - on hold
single_race 900 16_Track Assegai VENOM elite ours on hold
single_race 1800 16_Track Feisar FLASH elite ours on hold
single_race 900 03_Track Assegai VENOM elite ours on hold
single_race 900 16_Track Assegai VENOM novice - on hold
single_race 900 16_Track Assegai VENOM novice ours on hold
single_race 900 16_Track Assegai VENOM ace - on hold
single_race 900 16_Track Assegai VENOM ace ours on hold
single_race 900 05_Track Assegai VENOM novice - on hold
single_race 900 05_Track Assegai VENOM novice ours on hold
single_race 900 05_Track Assegai VENOM ace ours on hold
single_race 1800 16_Track Assegai VENOM elite - off hold
single_race 1800 16_Track Assegai VENOM elite - on autopilot
single_race 1800 16_Track Assegai VENOM elite - off autopilot
time_trial 1800 16_Track Assegai VENOM elite - on hold
time_trial 3600 16_Track Assegai VENOM elite - on autopilot
speed_lap 1800 16_Track Assegai VENOM elite - on hold
speed_lap 3600 16_Track Assegai VENOM elite - on autopilot
head_to_head 1800 16_Track Assegai VENOM elite - on hold
head_to_head 1800 16_Track Assegai VENOM elite - on autopilot
head_to_head 900 16_Track Assegai VENOM elite ours on hold
eliminator 1800 16_Track Assegai VENOM elite - on hold
eliminator 1800 16_Track Assegai VENOM elite - on autopilot
eliminator 900 16_Track Assegai VENOM elite ours on hold
eliminator 1800 16_Track Assegai VENOM elite - on autopilot stock
zone 1800 16_Track Assegai VENOM elite - on hold
zone 3600 16_Track Assegai VENOM elite - on autopilot
CHOICES
exit $failed
