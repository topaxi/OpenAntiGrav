#!/usr/bin/env python3
"""`oag-mesh` holds no glow-table row: its `Model` carries `Material`s, and `oag-mesh-render`'s
`mesh_render::encode` lowers them (ADR-0123 step 2, ADR-0127 decision 4).

1. No line of `crates/mesh/` (source and tests, comments aside) names a row: an `Emissive` type
   or literal, a `program: [` lane, a `PROGRAM_*` code or a `*_RATE` rate-lane code.
2. No file of any crate, test, comment or shader included, names a `PROGRAM_` constant outside
   `oag-mesh-render`'s `mesh_render/encode.rs` and `mesh_render/encode/`: everything else asks a
   row or a `Material` what it runs through `encode::Program`.
3. Inside `crates/mesh/src/mesh/`, only `material/slot_word.rs` (and `vertex.rs`, which defines
   them) writes a texel-glow value or a slot word's lighting bits (`NO_AMBIENT`, `NO_SUN`,
   `EMISSIVE`), outside test code.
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
SLOT_WORD_ROOT = MESH / "src/mesh"
SLOT_WORD_HOME = {"material/slot_word.rs", "vertex.rs"}
SLOT_WORD = re.compile(r"\btexel_glow\b|\bslots::(?:NO_AMBIENT|NO_SUN|EMISSIVE)\b")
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


def slot_words_outside_home():
    for path in sorted(SLOT_WORD_ROOT.rglob("*.rs")):
        rel = path.relative_to(SLOT_WORD_ROOT).as_posix()
        if rel in SLOT_WORD_HOME or rel.endswith("tests.rs"):
            continue
        for number, line in code_lines(path, stop_at_tests=True):
            if SLOT_WORD.search(line):
                yield f"{path.relative_to(ROOT)}:{number}: {line.strip()}"


def main() -> int:
    checks = [
        ("a PROGRAM_ code named outside oag-mesh-render's encode", program_names()),
        ("a glow-table row in oag-mesh", rows_in_mesh()),
        ("a texel-glow value or lighting bit outside material/slot_word.rs", slot_words_outside_home()),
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
