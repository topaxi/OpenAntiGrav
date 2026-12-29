#!/usr/bin/env python3
"""A ratchet on race rules decided in drawing code.

The renderer draws what it is told and decides nothing
(`docs/architecture/renderer-decides-nothing.md`). This counts, per file, the
lines of non-comment code that match a race mode variant (`Mode::Zone`) or read a
title's race rules (`title.race.`): a rule asked where the answer should have
arrived. Type mentions (`mode: oag_race::Mode`) are not counted.

Scope: the crates that draw, and the console ports' sources. A port links none of
`view`, so a rule it needs and finds only there is copied into it; that copy is
counted too, and its row goes when the answer is shared.

A ratchet in `check-title-reach.py`'s shape, over a per-file `BASELINE`: a file
may have at most its row and may drop freely, a file without a row may have none.
Tests are skipped, as there. The count cannot see a rule written as a method call
on a mode or as a trigger with no mode in it.

`python3 scripts/check-render-rules.py --list` prints every counted site.
"""

from __future__ import annotations

import importlib.util
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

_spec = importlib.util.spec_from_file_location("title_reach", ROOT / "scripts" / "check-title-reach.py")
assert _spec is not None and _spec.loader is not None
_title_reach = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_title_reach)

DRAW_CRATES = ("render", "livery", "fx-render", "fx", "mesh-render", "mesh", "post", "present", "gpu", "view")
# Ports' sources, less the host tools in `check/` that run a race to compare it.
PORT_DIRS = ("ports/psp", "ports/n3ds")
SKIPPED_PORT_PARTS = {"tests", "examples", "benches", "check", "target"}

RULE = re.compile(
    r"\bMode::(?:TimeTrial|SpeedLap|Zone|SingleRace|Eliminator|Head2Head|Tournament|Detonator)\b"
    r"|title\.race\."
)

# Rule lines per file. Lower a row when a file drops; delete it at zero. Never
# raise one.
BASELINE: dict[str, int] = {
    "crates/livery/src/entry.rs": 2,
    "crates/livery/src/lib.rs": 2,
    "crates/livery/src/own_hull.rs": 1,
    "crates/livery/src/user_skin/info.rs": 2,
    "crates/livery/src/zone_end.rs": 1,
    "crates/livery/src/zone_livery.rs": 1,
    "ports/n3ds/app/src/race.rs": 2,
    "ports/n3ds/app/src/world.rs": 1,
    "ports/n3ds/drive/src/disc_offer.rs": 3,
    "ports/n3ds/drive/src/field.rs": 5,
    "ports/n3ds/drive/src/fx.rs": 1,
    "ports/n3ds/drive/src/locks.rs": 2,
    "ports/n3ds/drive/src/menu.rs": 7,
    "ports/n3ds/drive/src/pure_results.rs": 1,
    "ports/n3ds/drive/src/results.rs": 2,
    "ports/n3ds/drive/src/soundtest.rs": 1,
    "ports/n3ds/drive/src/team_select.rs": 4,
    "ports/n3ds/drive/src/track_select.rs": 1,
    "ports/n3ds/drive/src/variants.rs": 3,
    "ports/n3ds/packer/src/bin/convert.rs": 14,
    "ports/psp/race/src/iso.rs": 1,
    "ports/psp/race/src/main.rs": 1,
    "ports/psp/race/src/play.rs": 4,
    "ports/psp/race/src/script.rs": 1,
}


def sources() -> list[Path]:
    out: list[Path] = []
    for name in DRAW_CRATES:
        out.extend((ROOT / "crates" / name / "src").rglob("*.rs"))
    for name in PORT_DIRS:
        out.extend((ROOT / name).rglob("*.rs"))
    return sorted(
        path
        for path in out
        if not SKIPPED_PORT_PARTS & set(path.relative_to(ROOT).parts[:-1])
        and path.name != "tests.rs"
        and not path.name.endswith("_tests.rs")
    )


def measure() -> dict[str, list[tuple[int, str]]]:
    measured: dict[str, list[tuple[int, str]]] = {}
    for path in sources():
        hits = _title_reach.counted_lines(path, RULE)
        if hits:
            measured[path.relative_to(ROOT).as_posix()] = hits
    return measured


def judge(measured: dict[str, int], baseline: dict[str, int]) -> tuple[list[str], list[str]]:
    failures = [
        f"{rel}: {count} rule line(s), baseline {baseline.get(rel, 0)}"
        for rel, count in measured.items()
        if count > baseline.get(rel, 0)
    ]
    hints = [
        f"{rel}: {measured[rel]} now, baseline {allowed} - lower the row"
        if rel in measured
        else f"{rel}: none left or file gone - delete its BASELINE row"
        for rel, allowed in sorted(baseline.items())
        if measured.get(rel, 0) < allowed
    ]
    return failures, hints


def selftest() -> None:
    assert RULE.search("if mode == oag_race::Mode::Zone {")
    assert RULE.search("title.race.eliminator_skin")
    assert RULE.search("craft_title.race.ships_for(team)")
    assert not RULE.search("    mode: oag_race::Mode,")
    assert not RULE.search("mode: Mode::Window,")
    assert judge({"a.rs": 2}, {"a.rs": 1})[0], "a file over its row fails"
    assert judge({"new.rs": 1}, {})[0], "a new file fails"
    assert judge({}, {"a.rs": 1}) == ([], ["a.rs: none left or file gone - delete its BASELINE row"])


def main() -> int:
    if "--selftest" in sys.argv:
        selftest()
        return 0
    measured = measure()
    total = sum(len(hits) for hits in measured.values())
    if "--list" in sys.argv:
        for rel, hits in measured.items():
            for number, text in hits:
                print(f"{rel}:{number}: {text}")
        print(f"{total} line(s) in {len(measured)} file(s)")
        return 0
    failures, hints = judge({rel: len(hits) for rel, hits in measured.items()}, BASELINE)
    for hint in hints:
        print(f"hint: {hint}")
    if failures:
        print("a rule is being asked where drawing happens; pass the answer in (docs/architecture/renderer-decides-nothing.md):")
        for failure in failures:
            print(f"  {failure}")
        return 1
    print(f"render rules: {total} line(s) in {len(measured)} file(s), within baseline")
    return 0


if __name__ == "__main__":
    sys.exit(main())
