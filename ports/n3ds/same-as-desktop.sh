#!/usr/bin/env bash
# The console's race beside oag-game's own, by state hash, for a few choices: seed 1, thrust
# held, the example gameplay mods off. Each choice is flown with its speed plans learned, then
# (where it reads them) with them taken from a saved file; the file is shared by the choices of
# one circuit, class, team and weapons, whatever the driver and the difficulty.
# Usage: same-as-desktop.sh <pulse-psp image> [oag-game]
# Needs `cargo build --release -p n3ds-check` and an oag-game build (`--profile quick`).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
image=$1
game=${2:-$here/../../target/quick/oag-game}
out=$here/target/same-desk
mkdir -p "$out/config/oag" "$out/data" "$out/state" "$out/cache"
export XDG_CONFIG_HOME=$out/config XDG_DATA_HOME=$out/data XDG_STATE_HOME=$out/state XDG_CACHE_HOME=$out/cache
rm -rf "$out/learned"
mkdir -p "$out/learned"
failed=0
while read -r ticks track team class difficulty driver; do
    entry="Data\\Environments\\$track\\track.vex"
    printf '[mods]\ndisabled = ["oag.energy-turbo", "oag.wall-penalty"]\n[ai]\ndifficulty = "%s"\n' \
        "$difficulty" >"$out/config/oag/settings.toml"
    console() {
        "$here/target/release/hash" "$image" "$ticks" "$entry" "$team" "$class" "$difficulty" $driver "$@" 2>/dev/null
    }
    ours=$(console | grep -o 'final_state_hash .*')
    file=$out/learned/$track-$class-$team.bin
    console "saved=$file" >/dev/null
    again=$(console "saved=$file")
    saved=$(grep -o 'final_state_hash .*' <<<"$again")
    from=$(grep -o '^plans .*' <<<"$again")
    theirs=$("$game" "$image" --race --mode single_race --opponents --seed 1 --track "$entry" \
        --team "$team" --class "$class" ${driver:+--ai ours} --hold cross --ticks "$ticks" --size 64x64 \
        --screenshot "$out/shot.png" --no-audio 2>&1 | grep -o 'final_state_hash .*')
    if [ "$ours" = "$theirs" ] && [ "$saved" = "$theirs" ] && [ "$from" != "plans learned" ]; then
        verdict=SAME
    else
        verdict=DIFFERS failed=1
    fi
    echo "$verdict $track $team $class $difficulty ${driver:-original} $ticks ticks: console $ours, then $saved ($from), desktop $theirs"
done <<'CHOICES'
400 16_Track Assegai VENOM elite
900 16_Track Feisar FLASH elite
900 03_Track Assegai VENOM elite
900 05_Track Assegai VENOM elite
900 16_Track Assegai VENOM elite ours
1800 16_Track Feisar FLASH elite ours
900 03_Track Assegai VENOM elite ours
900 16_Track Assegai VENOM novice
900 16_Track Assegai VENOM novice ours
900 16_Track Assegai VENOM ace
900 16_Track Assegai VENOM ace ours
900 05_Track Assegai VENOM novice
900 05_Track Assegai VENOM novice ours
900 05_Track Assegai VENOM ace ours
CHOICES
exit $failed
