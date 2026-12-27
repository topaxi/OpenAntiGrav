#!/usr/bin/env python3
"""Writes `original.advert_seed` into Pure compare pairs, read out of each pair's save state.

    uv run --with zstandard python3 scripts/pure-advert-seeds.py <pairs dir>...

For a pair captured before `psp-pure-pair.py` read the seed itself: the state the original was
restored from still holds it at `0x08a8e7d0`, so nothing is captured again.
`compare-rerender-ours.py` then passes it to ours as `--advert-seed`. A menu pair has no race and
is left alone; a pair whose state is missing, ambiguous or newer than its picture is named and left.
"""
import argparse
import json
import struct
import sys
from pathlib import Path

import zstandard

ROOT = Path(__file__).resolve().parent.parent
#: `g_billboard_seed` (docs/ghidra/functions/psp-pure-usa/billboards.md).
ADVERT_SEED = 0x08A8E7D0
#: PSP RAM's base, and where a PPSSPP state's decompressed stream holds it: after the header of
#: its first section, `Memory`.
RAM_BASE = 0x08000000
STATE_RAM_AT = 0x48
STATE_SECTION_AT = 0x28
ZSTD_MAGIC = b"\x28\xb5\x2f\xfd"


def seed_of(state):
    raw = state.read_bytes()
    ram = zstandard.ZstdDecompressor().decompressobj().decompress(raw[raw.index(ZSTD_MAGIC):])
    if ram[STATE_SECTION_AT:STATE_SECTION_AT + 6] != b"Memory":
        sys.exit("%s: not the state layout this reads (no Memory section at %#x)" % (state, STATE_SECTION_AT))
    return "0x%08x" % struct.unpack_from("<I", ram, STATE_RAM_AT + ADVERT_SEED - RAM_BASE)[0]


def states_named(name):
    """The files a record's state path can be: a repository path, or a reaped scratch directory's."""
    if name.startswith("{scratch}/"):
        return sorted(ROOT.glob("data/scratch/*/" + name[len("{scratch}/"):]))
    path = Path(name) if Path(name).is_absolute() else ROOT / name
    return [path] if path.exists() else []


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("dirs", nargs="+", type=Path, help="directories searched for pure-psp pair.json files")
    args = ap.parse_args()
    wrote, left, cache = 0, [], {}
    for pj in sorted(p for d in args.dirs for p in d.rglob("pair.json")):
        rec = json.loads(pj.read_text())
        state = (rec.get("original") or {}).get("state", {}).get("file")
        if rec.get("profile") != "pure-psp" or state is None:
            continue
        found = states_named(state)
        picture = pj.parent / "theirs.png"
        if len(found) != 1:
            left.append("%s: %d states named %s" % (pj.parent, len(found), state))
        elif picture.exists() and found[0].stat().st_mtime > picture.stat().st_mtime:
            left.append("%s: %s was written after the pair's picture" % (pj.parent, found[0]))
        else:
            if found[0] not in cache:
                cache[found[0]] = seed_of(found[0])
            rec["original"]["advert_seed"] = cache[found[0]]
            pj.write_text(json.dumps(rec, indent=2) + "\n")
            wrote += 1
    print("%d pairs given a seed from %d states" % (wrote, len(cache)))
    for line in left:
        print("left: " + line)


if __name__ == "__main__":
    main()
