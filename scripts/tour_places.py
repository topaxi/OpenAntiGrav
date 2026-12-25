#!/usr/bin/env python3
"""The places of a circuit tour: what is on the compare page's circuit pages (`docs/tools/compare-page.md`, "Circuit tours").

    python3 scripts/tour_places.py selftest

One list per title, `scripts/tour-places-<title>.json`: `divisions` (a lap is cut in that many, so there are `divisions - 1`
places beside the start grid), and per circuit its ship and optional `extras` (`{"name": ..., "share": ...}`, hand-picked
named places). A place is named by its share of the lap, never by its index, so a list with more divisions keeps the pairs
of the places it shares with an older one. The pairs of a tour live at `<tours>/<title>/<circuit>/<place>/pair.json`.
"""

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
GRID = "grid"


def load(title, directory=HERE):
    return json.loads((Path(directory) / ("tour-places-%s.json" % title)).read_text())


def place_id(share):
    """`lap-17` for a sixth of the way round: the share in whole percent."""
    return "lap-%02d" % round(share * 100)


def places(doc, circuit):
    """`[(id, share)]` in lap order, the start grid first (`share` None)."""
    n = doc["divisions"]
    at = [(place_id(k / n), round(k / n, 5)) for k in range(1, n)]
    at += [(extra["name"], extra["share"]) for extra in circuit.get("extras", [])]
    at.sort(key=lambda p: p[1])
    ids = [i for i, _ in at]
    if len(set(ids)) != len(ids):
        raise ValueError("%s: two places share a name: %s" % (circuit["id"], ids))
    return [(GRID, None)] + at


def pair_dir(tours, doc, circuit, place):
    return Path(tours) / doc["title"] / circuit["id"] / place


def done(directory):
    """A pair that exists and was not refused: the batch skips it. A refused one is taken again."""
    record = Path(directory) / "pair.json"
    if not record.is_file() or not (Path(directory) / "ours.png").is_file():
        return False
    return not json.loads(record.read_text()).get("refused")


def missing(tours, doc, circuit):
    """The places of `circuit` that still need a pair."""
    return [(i, s) for i, s in places(doc, circuit) if not done(pair_dir(tours, doc, circuit, i))]


def selftest():
    import tempfile
    import os
    doc = {"title": "t", "divisions": 6, "circuits": []}
    circuit = {"id": "c", "extras": [{"name": "ford", "share": 0.4}]}
    got = places(doc, circuit)
    assert [i for i, _ in got] == ["grid", "lap-17", "lap-33", "ford", "lap-50", "lap-67", "lap-83"], got
    finer = dict(doc, divisions=12)
    assert {i for i, _ in places(doc, {"id": "c"})} <= {i for i, _ in places(finer, {"id": "c"})}, "a finer list keeps the coarse names"
    with tempfile.TemporaryDirectory(dir=os.environ.get("OAG_TOUR_SELFTEST_DIR", str(HERE.parent / "target"))) as tmp:
        d = pair_dir(tmp, doc, circuit, "lap-17")
        d.mkdir(parents=True)
        assert not done(d), "no record"
        (d / "pair.json").write_text(json.dumps({"refused": ["x"]}))
        (d / "ours.png").write_bytes(b"")
        assert not done(d), "a refused pair is taken again"
        (d / "pair.json").write_text(json.dumps({"refused": []}))
        assert done(d)
        assert "lap-17" not in [i for i, _ in missing(tmp, doc, circuit)]
    for listed in sorted(HERE.glob("tour-places-*.json")):
        real = load(listed.stem.removeprefix("tour-places-"))
        ships = [c["ship"] for c in real["circuits"]]
        roster = real.get("ships")
        if roster is None:
            assert len(set(ships)) == len(ships), "%s: two circuits fly one ship: %s" % (listed.name, ships)
        else:
            assert set(ships) == set(roster), "%s: the roster and the ships flown differ: %s" % (listed.name, ships)
        ids = [c["id"] for c in real["circuits"]]
        assert len(set(ids)) == len(ids), listed.name
        for c in real["circuits"]:
            places(real, c)
    print("tour_places selftest: ok")


if __name__ == "__main__":
    if sys.argv[1:] != ["selftest"]:
        sys.exit(__doc__)
    selftest()
