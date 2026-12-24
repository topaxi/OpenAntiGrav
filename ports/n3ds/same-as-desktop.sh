#!/usr/bin/env bash
# The console's race beside oag-game's own, by state hash, for a few choices: seed 1, thrust
# held, the example gameplay mods off. Usage: same-as-desktop.sh <pulse-psp image> [oag-game]
# Needs `cargo build --release -p n3ds-check` and an oag-game build (`--profile quick`).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
image=$1
game=${2:-$here/../../target/quick/oag-game}
out=$here/target/same-desk
mkdir -p "$out/config/oag" "$out/data" "$out/state" "$out/cache"
printf '[mods]\ndisabled = ["oag.energy-turbo", "oag.wall-penalty"]\n' >"$out/config/oag/settings.toml"
export XDG_CONFIG_HOME=$out/config XDG_DATA_HOME=$out/data XDG_STATE_HOME=$out/state XDG_CACHE_HOME=$out/cache
failed=0
while read -r ticks track team class driver; do
    entry="Data\\Environments\\$track\\track.vex"
    ours=$("$here/target/release/hash" "$image" "$ticks" "$entry" "$team" "$class" $driver 2>/dev/null |
        grep -o 'final_state_hash .*')
    theirs=$("$game" "$image" --race --mode single_race --opponents --seed 1 --track "$entry" \
        --team "$team" --class "$class" ${driver:+--ai ours} --hold cross --ticks "$ticks" --size 64x64 \
        --screenshot "$out/shot.png" --no-audio 2>&1 | grep -o 'final_state_hash .*')
    if [ "$ours" = "$theirs" ]; then verdict=SAME; else verdict=DIFFERS failed=1; fi
    echo "$verdict $track $team $class ${driver:-original} $ticks ticks: console $ours, desktop $theirs"
done <<'CHOICES'
400 16_Track Assegai VENOM
900 16_Track Feisar FLASH
900 03_Track Assegai VENOM
900 05_Track Assegai VENOM
900 16_Track Assegai VENOM ours
1800 16_Track Feisar FLASH ours
900 03_Track Assegai VENOM ours
CHOICES
exit $failed
