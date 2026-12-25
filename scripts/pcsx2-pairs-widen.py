#!/usr/bin/env python3
"""Rebuild stored Pulse PS2 race pairs' `theirs.png` from the raw grab, or carry the result into the page manifests.

    python3 scripts/pcsx2-pairs-widen.py PAIRDIR...
    python3 scripts/pcsx2-pairs-widen.py --manifests MANIFEST.toml...

A pair directory holds `pair.json` and `theirs-gs.png`: `theirs.png` is made again by `compare_env.ps2_race_picture` (no
emulator, no new capture), then `side.png`, the scores and the pair's note. Ours is not touched. Menu pairs, other
platforms and pairs with no recorded camera are refused. `--manifests` sets `rmse`, `edge_ncc`, `mean_grey` and the note
of every entry whose `original` is such a rebuilt pair, leaving every other line as it is (docs/tools/compare-page.md).
"""

import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402


def rebuild(pair_dir):
    pj = pair_dir / "pair.json"
    rec = json.loads(pj.read_text())
    camera = (rec.get("original") or {}).get("camera")
    if rec.get("profile") != "pulse-ps2" or rec.get("kind") == "menu" or rec.get("refused") or not camera:
        sys.exit("%s: not a Pulse PS2 race pair with a recorded camera" % pair_dir)
    plat = ce.platform(rec["profile"])
    ce.ps2_race_picture(pair_dir / "theirs-gs.png", pair_dir / "theirs.png", camera["aspect"], plat["output"], rec)
    subprocess.run(["magick", "montage", pair_dir / "theirs.png", pair_dir / "ours.png", "-tile", "2x1", "-geometry", "+2+2",
                    pair_dir / "side.png"], check=True)
    old = rec.get("overlap") or {}
    rec["overlap"] = ce.overlap_score(pair_dir / "theirs.png", pair_dir / "ours.png")
    ce.ps2_widened_note(rec)
    rec["environment"] = ce.environment_text(plat, rec)
    pj.write_text(json.dumps(rec, indent=2) + "\n")
    print("%s: rmse %.3f -> %.3f, edge %.2f -> %.2f, mean grey %.2f -> %.2f"
          % (pair_dir.name, old.get("rmse", float("nan")), rec["overlap"]["rmse"], old.get("edge_ncc", float("nan")),
             rec["overlap"]["edge_ncc"], old.get("mean_grey", float("nan")), rec["overlap"]["mean_grey"]))


def patch_manifest(path):
    text = path.read_text()
    images = path.parent / tomllib.loads(text).get("page", {}).get("images", ".")
    blocks = re.split(r"(?m)^(?=\[\[entry\]\]\s*$)", text)
    patched = 0
    for i, block in enumerate(blocks):
        original = re.search(r'(?m)^original = "(.*)"$', block)
        pj = images / Path(original.group(1)).parent / "pair.json" if original else None
        if pj is None or not pj.is_file():
            continue
        rec = json.loads(pj.read_text())
        if not (rec.get("original") or {}).get("widen"):
            continue
        fields = ce.environment_fields(rec)
        for key in ("rmse", "edge_ncc", "mean_grey"):
            block = re.sub(r'(?m)^%s = ".*"$' % key, lambda _: "%s = %s" % (key, ce.toml_str(fields[key])), block)
        note = re.search(r'(?m)^note = (".*")$', block)
        if note and ce.PS2_WIDENED_NOTE not in note.group(1):
            start = note.start(1) + 1
            sentence = ce.toml_str(ce.PS2_WIDENED_NOTE)[1:-1] + (" " if len(note.group(1)) > 2 else "")
            block = block[:start] + sentence + block[start:]
        blocks[i] = block
        patched += 1
    path.write_text("".join(blocks))
    print("%s: %d entries" % (path, patched))


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    if args[0] == "--manifests":
        for path in args[1:]:
            patch_manifest(Path(path).resolve())
    else:
        for pair_dir in args:
            rebuild(Path(pair_dir).resolve())


if __name__ == "__main__":
    main()
