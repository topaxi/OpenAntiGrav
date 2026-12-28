#!/usr/bin/env bash
# Fails when a program's link map names devkitARM's `libsysbase`, which states no licence we
# found (`n3ds-sys/README.md`). Takes the folder `build.sh` leaves the programs and maps in.
set -euo pipefail
dir=${1:?the folder of the .elf files and their maps}
found=0
checked=0
for elf in "$dir"/*.elf; do
    map=${elf%.elf}.map
    if [[ ! -f $map ]]; then
        echo "check-link: $(basename "$elf") has no link map" >&2
        exit 1
    fi
    checked=$((checked + 1))
    if grep -q 'libsysbase' "$map"; then
        echo "check-link: $(basename "$map") names libsysbase:" >&2
        grep -o 'libsysbase\.a([^)]*)' "$map" | sort -u >&2
        found=1
    fi
done
[[ $checked -gt 0 ]] || { echo "check-link: no program in $dir" >&2; exit 1; }
[[ $found == 0 ]] && echo "check-link: $checked link maps name no libsysbase"
exit $found
