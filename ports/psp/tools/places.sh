#!/bin/sh
# places.sh <EBOOT.PBP> <folder>: searches race/places.txt again, for the functions of this
# EBOOT as they run in seven races on Pulse, whose image is in <folder>/ISO: in the middle of
# the field, in the lead and with three Cannons. Ten minutes and seven processors. Build again
# afterwards.
set -e
[ $# = 2 ] || { sed -n '2,5s/^# //p' "$0" >&2; exit 1; }
eboot=$(realpath "$1")
folder=$(realpath "$2")
# `n3ds_drive::words::MARK`: a player's build would leave `quick.txt` unread.
grep -aq 'test words: taken' "$eboot" ||
    { echo "$eboot: build it with ./build-race.sh --features test-words" >&2; exit 1; }
cd "$(dirname "$0")"
target=$(realpath ..)/target/tools
(cd model && cargo build --release --target-dir "$target")
out=$target/places
rm -rf "$out"
# race <name> <every how many race steps one is taken down> <words of quick.txt>
race() {
    stick=$out/$1.stick
    mkdir -p "$stick"
    for file in "$folder"/*; do
        case $file in
        */EBOOT.PBP | */quick.txt | */result*.txt) ;;
        *) ln -s "$file" "$stick/" ;;
        esac
    done
    echo "front $3" >"$stick/quick.txt"
    "$target/release/psp-model" "$eboot" "$stick" "$out/$1" \
        trace="$(seq -s, 450 "$2" 8000)"
}
running=
for track in 07 03 16; do
    race "pack$track" 331 "race=${track}_Track pack=5" & running="$running $!"
    race "lead$track" 661 "race=${track}_Track" & running="$running $!"
done
race cannon 661 'race=16_Track autopilot give=cannon arm=2:cannon arm=3:cannon' & running="$running $!"
for one in $running; do
    wait "$one"
done
"$target/release/psp-model" places "$eboot" "$out/places.txt" "$out"/*.runs
cp "$out/places.txt" ../race/places.txt
