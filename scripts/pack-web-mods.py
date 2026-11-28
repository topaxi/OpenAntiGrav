#!/usr/bin/env python3
"""The official mods as the web build carries them: one `.zip` each plus `index.json`.

The page fetches them from `pkg/<hash>/mods/` and hands each to the module before it
boots (docs/tools/web.md, "Official mods"). The desktop packages ship the same tree as
folders (`scripts/stage-official-mods.sh`, which this starts from).

A zip holds what a game reads: the mod's own README, its screenshots, and the sources
that build it (`guest/`, `src/`) stay out. The staged tree, screenshots and all, is
audited with `check-leakage.py --dir` first, since that audit cannot see into a zip.

    scripts/pack-web-mods.py <dest>    # write <dest>/*.zip and <dest>/index.json
    scripts/pack-web-mods.py --check   # the same into a temporary folder, then discard
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

import oag_tmp

REPO = Path(__file__).resolve().parent.parent

# Cloudflare Pages refuses a larger file (docs/tools/web.md).
MAX_FILE = 25 * 1024 * 1024

# Directories of a mod that only its build reads.
SOURCES = {"guest", "src"}

IMAGES = {".png", ".jpg", ".jpeg"}


def shipped(mod: Path) -> list[Path]:
    """The files of `mod` a game reads, relative to it, sorted."""
    readme = mod / "README.md"
    shots = readme.read_text(errors="replace") if readme.is_file() else ""
    out = []
    for path in sorted(mod.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(mod)
        if any(part.startswith(".") for part in rel.parts):
            continue
        if len(rel.parts) > 1 and rel.parts[0] in SOURCES:
            continue
        if rel.parts == ("README.md",):
            continue
        # A screenshot the README shows: beside the manifest, and named by the README.
        if len(rel.parts) == 1 and path.suffix.lower() in IMAGES and path.name in shots:
            continue
        out.append(rel)
    return out


def pack(mod: Path, out: Path) -> None:
    """`mod` as a zip with the manifest at its root, the same bytes for the same files."""
    with zipfile.ZipFile(out, "w") as archive:
        for rel in shipped(mod):
            info = zipfile.ZipInfo(rel.as_posix(), date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            archive.writestr(info, (mod / rel).read_bytes(), compresslevel=9)


def build(dest: Path) -> None:
    with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as scratch:
        stage = Path(scratch) / "mods"
        subprocess.run(
            [str(REPO / "scripts" / "stage-official-mods.sh"), str(stage)], check=True
        )
        # A built guest leaves `guest/target` behind, which is no part of any mod.
        for target in stage.glob("*/guest/target"):
            shutil.rmtree(target)
        subprocess.run(
            [sys.executable, str(REPO / "scripts" / "check-leakage.py"), "--dir", str(stage)],
            check=True,
        )
        dest.mkdir(parents=True, exist_ok=True)
        names = []
        for mod in sorted(path for path in stage.iterdir() if path.is_dir()):
            out = dest / f"{mod.name}.zip"
            pack(mod, out)
            size = out.stat().st_size
            if size > MAX_FILE:
                sys.exit(f"{out.name} is {size} bytes, over the host's {MAX_FILE} per file")
            names.append(out.name)
            print(f"{out.name}: {len(shipped(mod))} files, {size} bytes")
        (dest / "index.json").write_text(json.dumps(names) + "\n")


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: pack-web-mods.py <dest> | --check", file=sys.stderr)
        return 2
    if sys.argv[1] == "--check":
        if not any((REPO / "assets" / "mods" / "official").glob("*/oag-mod.toml")):
            print("official mods not packed: the assets/mods/official submodule is not checked out")
            return 0
        with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as scratch:
            build(Path(scratch) / "mods")
        return 0
    build(Path(sys.argv[1]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
