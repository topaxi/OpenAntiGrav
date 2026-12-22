#!/usr/bin/env bash
# `producer | grep -q` under `set -o pipefail`: grep exits at the first match, the producer dies
# of SIGPIPE and the pipeline reads as no match, so a good artefact or an installed tool is
# reported missing. Write `grep ... >/dev/null`, which reads all of its input, or match a
# here-string or a file.
set -euo pipefail

pattern='(^|[^|])\|[[:space:]]*grep[[:space:]]+(-[A-Za-z]+[[:space:]]+)*-[A-Za-z]*q'
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# The pattern itself: what it must catch and what it must not.
# The samples are split so that this file does not match itself.
q='grep -''q'
for bad in "unzip -l a.apk | $q x" "    | $q x" "a | grep -i -q x" "a | grep -''xqF x"; do
    printf '%s\n' "${bad//\'\'/}" | grep -E "$pattern" >/dev/null \
        || { echo "check-pipefail-grep: the pattern misses: $bad" >&2; exit 1; }
done
for good in "a || $q x f" "$q x <<<\"\$out\"" "a | grep x >/dev/null"; do
    if printf '%s\n' "$good" | grep -E "$pattern" >/dev/null; then
        echo "check-pipefail-grep: the pattern catches: $good" >&2
        exit 1
    fi
done

found=0
for f in "$root"/justfile "$root"/scripts/*.sh "$root"/scripts/*/*.sh; do
    [[ $f -ef ${BASH_SOURCE[0]} ]] && continue
    grep pipefail "$f" >/dev/null || continue
    if grep -nE "$pattern" "$f" /dev/null; then found=1; fi
done
if (( found )); then
    echo "check-pipefail-grep: \`| grep -q\` under pipefail; use \`| grep ... >/dev/null\`" >&2
    exit 1
fi
