#!/bin/sh
# places.sh <EBOOT.PBP> <folder>: searches race/places.txt again, for the functions of this
# EBOOT as they run in the race <folder> holds. About two minutes. Build again afterwards.
set -e
[ $# = 2 ] || { sed -n '2,3s/^# //p' "$0" >&2; exit 1; }
eboot=$(realpath "$1")
folder=$(realpath "$2")
# `n3ds_drive::words::MARK`: a player's build would leave `quick.txt` unread.
grep -aq 'test words: taken' "$eboot" ||
    { echo "$eboot: build it with ./build-race.sh --features test-words" >&2; exit 1; }
cd "$(dirname "$0")"
target=$(realpath ..)/target/tools
(cd model && cargo build --release --target-dir "$target")
# The same files, but a race that drives itself, a race step a picture.
stick=$target/stick
rm -rf "$stick"
mkdir -p "$stick"
for file in "$folder"/*; do
    case $file in
    */EBOOT.PBP | */quick.txt | */settings.toml | */result*.txt) ;;
    *) ln -s "$file" "$stick/" ;;
    esac
done
echo '1 iso' >"$stick/quick.txt"
# Six pictures of the first lap, from the start to the line. The first 3600 race steps
# are the two checks against the desktop's hash, which draw nothing.
"$target/release/psp-model" "$eboot" "$stick" "$target/places" \
    leave=6000 trace=3900,4300,4700,5100,5500,5700
cp "$target/places.places" ../race/places.txt
