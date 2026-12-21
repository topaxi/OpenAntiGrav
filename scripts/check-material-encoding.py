#!/usr/bin/env python3
"""Only `mesh/material/encode.rs` writes a program code or a rate-lane code of a glow-table row,
a texel-glow value, or the lighting bits (`NO_AMBIENT`, `NO_SUN`, `EMISSIVE`) of a slot word.

ADR-0123 step 2a (ADR-0127): the loaders of Wipeout HD and Pulse describe a surface as a
`Material` and `mesh::material::encode` lowers it, so a later move of that lowering behind the
renderer's backend stays mechanical. This fails on a `PROGRAM_*` or `*_RATE` code, an `Emissive`
literal or a `program: [` lane written anywhere else in `crates/mesh/src/mesh/` outside test code.

Every title's loaders are scanned (ADR-0123 step 2b), and no file of any crate, test, comment or
shader included, names a `PROGRAM_` constant outside `crates/mesh/src/mesh/material/`: the race and
the tests ask a row what it runs through `encode::Program`.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCANNED = ROOT / "crates/mesh/src/mesh"
EXEMPT = {"material/encode.rs", "material/programs.rs", "emissive.rs", "vertex.rs"}
FORBIDDEN = re.compile(
    r"(?<!-> )\bEmissive \{|\bprogram: \[|\bPROGRAM_[A-Z0-9_]+\b"
    r"|\b(?:ZONE_EXEMPT|REFLECTION|WINDOW_REFLECTION|HULL_OVERLAY)_RATE\b"
    r"|\btexel_glow\b|\bslots::(?:NO_AMBIENT|NO_SUN|EMISSIVE)\b"
)


def code_lines(path: Path):
    for number, line in enumerate(path.read_text().splitlines(), 1):
        if line.strip() == "#[cfg(test)]":
            return
        if not line.lstrip().startswith("//"):
            yield number, line


PROGRAM = re.compile(r"\bPROGRAM_[A-Z0-9_]+\b")
PRIVATE_TO = ROOT / "crates/mesh/src/mesh/material"


def program_names():
    for path in sorted((ROOT / "crates").rglob("*")):
        if path.suffix not in (".rs", ".wesl") or "target" in path.parts:
            continue
        if PRIVATE_TO in path.parents:
            continue
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if PROGRAM.search(line):
                yield f"{path.relative_to(ROOT)}:{number}: {line.strip()}"


def main() -> int:
    bad = list(program_names())
    for path in sorted(SCANNED.rglob("*.rs")):
        rel = path.relative_to(SCANNED).as_posix()
        if rel in EXEMPT or rel.endswith(("/tests.rs", "tests.rs")):
            continue
        for number, line in code_lines(path):
            if FORBIDDEN.search(line):
                bad.append(f"{rel}:{number}: {line.strip()}")
    if bad:
        print("a program, rate-lane, glow or lighting code outside mesh/material/ (PROGRAM_* anywhere):")
        print("\n".join(bad))
        return 1
    print("material encoding: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
