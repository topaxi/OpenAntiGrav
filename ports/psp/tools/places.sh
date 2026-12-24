#!/bin/sh
# places.sh <EBOOT.PBP> <folder>: searches race/places.txt again, for the functions of this
# EBOOT as they run in the race <folder> holds. About two minutes. Build again afterwards.
set -e
[ $# = 2 ] || { sed -n '2,3s/^# //p' "$0" >&2; exit 1; }
eboot=$(realpath "$1")
folder=$(realpath "$2")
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
# Six pictures of the first lap, from the start to the line.
"$target/release/psp-model" "$eboot" "$stick" "$target/places" \
    leave=2400 trace=300,700,1100,1500,1900,2100
cp "$target/places.places" ../race/places.txt
