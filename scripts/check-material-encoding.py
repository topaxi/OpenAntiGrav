#!/usr/bin/env python3
"""Only `mesh/material/encode.rs` writes a program code or a rate-lane code of a glow-table row,
a texel-glow value, or the lighting bits (`NO_AMBIENT`, `NO_SUN`, `EMISSIVE`) of a slot word.

ADR-0123 step 2a (ADR-0127): the loaders of Wipeout HD and Pulse describe a surface as a
`Material` and `mesh::material::encode` lowers it, so a later move of that lowering behind the
renderer's backend stays mechanical. This fails on a `PROGRAM_*` or `*_RATE` code, an `Emissive`
literal or a `program: [` lane written anywhere else in `crates/mesh/src/mesh/` outside test code.

`rcs/psp2/` (2048 and Omega) is ADR-0123 step 2b and is not scanned yet; the day it moves, its
directory leaves `UNMOVED` and the check covers it.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCANNED = ROOT / "crates/mesh/src/mesh"
UNMOVED = ("rcs/psp2/", "rcs/psp2.rs")
EXEMPT = {"material/encode.rs", "emissive.rs", "vertex.rs"}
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


def main() -> int:
    bad = []
    for path in sorted(SCANNED.rglob("*.rs")):
        rel = path.relative_to(SCANNED).as_posix()
        if rel in EXEMPT or rel.startswith(UNMOVED) or rel.endswith(("/tests.rs", "tests.rs")):
            continue
        for number, line in code_lines(path):
            if FORBIDDEN.search(line):
                bad.append(f"{rel}:{number}: {line.strip()}")
    if bad:
        print("a program, rate-lane, glow or lighting code outside mesh/material/encode.rs:")
        print("\n".join(bad))
        return 1
    print("material encoding: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
