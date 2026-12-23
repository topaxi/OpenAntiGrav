#!/usr/bin/env python3
"""`oag-mesh` holds no glow-table row: its `Model` carries `Material`s, and `oag-mesh-render`'s
`mesh_render::encode` lowers them (ADR-0123 step 2, ADR-0127 decision 4).

1. No line of `crates/mesh/` (source and tests, comments aside) names a row: an `Emissive` type
   or literal, a `program: [` lane, a `PROGRAM_*` code or a `*_RATE` rate-lane code.
2. No file of any crate, test, comment or shader included, names a `PROGRAM_` constant outside
   `oag-mesh-render`'s `mesh_render/encode.rs` and `mesh_render/encode/`: everything else asks a
   row or a `Material` what it runs through `encode::Program`.
3. No code of `crates/mesh/src/` but `mesh/vertex.rs`, which defines them, and none of
   `crates/game/src/`, names a slot word's lighting bits (`NO_AMBIENT`, `NO_SUN`, `EMISSIVE`), a
   role bit a `Material` sets, or a texel glow: a loader says what a draw looks like with
   `Model::looks`, and `oag-mesh-render`'s `encode/slot_word.rs` lowers it.
4. No code of `crates/mesh/src/` writes a glow value other than `0.0` into a vertex: a `glow:`
   field inside a `GpuVertex { .. }` literal, or a `.glow =` assignment. The glow is the look's.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MESH = ROOT / "crates/mesh"
ROW = re.compile(
    r"\bEmissive\b|\bprogram: \[|\bPROGRAM_[A-Z0-9_]+\b"
    r"|\b(?:ZONE_EXEMPT|REFLECTION|WINDOW_REFLECTION|HULL_OVERLAY|WATER_FLAG|DAMAGE_LIGHTS)_RATE\b"
)
SLOT_WORD_ROOTS = (MESH / "src", ROOT / "crates/game/src")
SLOT_WORD_HOME = {MESH / "src/mesh/vertex.rs"}
VERTEX_GLOW_ASSIGN = re.compile(r"\b(?:vertex|vert|v)\.glow\s*=(?!\s*0\.0\s*;)")
VERTEX_GLOW_FIELD = re.compile(r"^\s*glow:(?!\s*0\.0\s*,)")
SLOT_WORD = re.compile(
    r"\btexel_glow\b|\bslots::(?:NO_AMBIENT|NO_SUN|EMISSIVE|ICE|HOLO_BILLBOARD|FACING_RAMP_SHEEN"
    r"|RIM_GLOW|RIM_EDGE|LIGHT_CONE|PAD_NE|REFRACTION|MAG_WAVE|MAG_LOOP|CLOCK_SCROLL_RING"
    r"|CLOCK_SCROLL_HALO|PLASMA_SPHERE|BOMB_FIRE|BOMB_HALO|MINE_HALO|BOMB_SHOCK|MISSILE_CORE|MISSILE_RAYS"
    r"|MISSILE_SHOCK|WEAPON_PROGRAM_BITS)\b"
)
PROGRAM = re.compile(r"\bPROGRAM_[A-Z0-9_]+\b")
ENCODE = ROOT / "crates/mesh-render/src/mesh_render/encode.rs"
PROGRAM_HOME = ENCODE.with_suffix("")


def code_lines(path: Path, *, stop_at_tests: bool):
    for number, line in enumerate(path.read_text().splitlines(), 1):
        if stop_at_tests and line.strip() == "#[cfg(test)]":
            return
        if not line.lstrip().startswith("//"):
            yield number, line


def program_names():
    for path in sorted((ROOT / "crates").rglob("*")):
        if path.suffix not in (".rs", ".wesl") or "target" in path.parts:
            continue
        if path == ENCODE or PROGRAM_HOME in path.parents:
            continue
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if PROGRAM.search(line):
                yield f"{path.relative_to(ROOT)}:{number}: {line.strip()}"


def rows_in_mesh():
    for path in sorted(MESH.rglob("*.rs")):
        for number, line in code_lines(path, stop_at_tests=False):
            if ROW.search(line):
                yield f"{path.relative_to(ROOT)}:{number}: {line.strip()}"


def code_files(root: Path):
    for path in sorted(root.rglob("*.rs")):
        if path in SLOT_WORD_HOME or path.name == "tests.rs" or "tests" in path.parent.parts:
            continue
        yield path


def slot_words_outside_home():
    for root in SLOT_WORD_ROOTS:
        for path in code_files(root):
            for number, line in code_lines(path, stop_at_tests=True):
                if SLOT_WORD.search(line):
                    yield f"{path.relative_to(ROOT)}:{number}: {line.strip()}"


def vertex_glow_writes():
    """A `glow:` field is a vertex's when it sits inside a `GpuVertex {` literal's braces."""
    for path in code_files(MESH / "src"):
        depth = None
        for number, line in code_lines(path, stop_at_tests=True):
            if depth is None and "GpuVertex {" in line:
                depth = 0
                line = line[line.index("GpuVertex {"):]
            if depth is not None:
                if depth == 1 and VERTEX_GLOW_FIELD.search(line) or (
                    depth == 0 and VERTEX_GLOW_FIELD.search(line.split("{", 1)[-1])
                ):
                    yield f"{path.relative_to(ROOT)}:{number}: {line.strip()}"
                depth += line.count("{") - line.count("}")
                if depth <= 0:
                    depth = None
            if VERTEX_GLOW_ASSIGN.search(line):
                yield f"{path.relative_to(ROOT)}:{number}: {line.strip()}"


def main() -> int:
    checks = [
        ("a PROGRAM_ code named outside oag-mesh-render's encode", program_names()),
        ("a glow-table row in oag-mesh", rows_in_mesh()),
        ("a slot word's lighting or role bit, or a texel glow, written in oag-mesh or oag-game", slot_words_outside_home()),
        ("a vertex glow other than 0.0 written in oag-mesh", vertex_glow_writes()),
    ]
    failed = False
    for what, found in checks:
        found = list(found)
        if found:
            failed = True
            print(f"{what}:")
            print("\n".join(found))
    if failed:
        return 1
    print("material encoding: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
