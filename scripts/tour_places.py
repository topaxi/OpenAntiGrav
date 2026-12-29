#!/usr/bin/env python3
"""The places of a circuit tour: what is on the compare page's circuit pages (`docs/tools/compare-page.md`, "Circuit tours").

    python3 scripts/tour_places.py selftest

One list per title, `scripts/tour-places-<title>.json`: `divisions` (a lap is cut in that many, so there are `divisions - 1`
places beside the start grid), and per circuit its ship and optional `extras` (`{"name": ..., "share": ...}`, hand-picked
named places). A place is named by its share of the lap, never by its index, so a list with more divisions keeps the pairs
of the places it shares with an older one. The pairs of a tour live at `<tours>/<title>/<circuit>/<place>/pair.json`.
The tour scripts write pairs under `<work>/staging`; `commit` moves a circuit into the tours once every place is a pair.
"""

import importlib.util
import json
import shutil
import sys
from pathlib import Path

import compare_provenance
import oag_tmp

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


def complete(tours, staging, doc, circuit, retake=None):
    """The staged places of `circuit` that may move into `tours` now: none until every place is a pair, staged or
    already there. `retake` names places asked for again, which must all be staged and replace what is there;
    without it a staged place only fills a gap."""
    ready = []
    for place, _ in places(doc, circuit):
        staged = done(pair_dir(staging, doc, circuit, place))
        kept = done(pair_dir(tours, doc, circuit, place))
        if retake is not None and place in retake:
            if not staged:
                return []
            ready.append(place)
        elif not kept:
            if not staged:
                return []
            ready.append(place)
    return ready


def repath(text, source, target):
    """A moved record's paths into `source` point at `target`, in every spelling a pair script records: as given,
    resolved, and as `compare_provenance.portable_text` writes either (`{scratch}/...`)."""
    forms = {}
    for spelled in (str(source), str(source.resolve())):
        forms[spelled] = str(target.resolve())
        forms[compare_provenance.portable_text(spelled)] = compare_provenance.portable_text(str(target.resolve()))
    for spelled in sorted(forms, key=len, reverse=True):
        text = text.replace(spelled, forms[spelled])
    return text


def commit(tours, staging, doc, circuit, retake=None):
    """Move `circuit`'s staged places into `tours` when `complete` says so, the circuit's folder swapped whole, so
    `tours` never holds part of them. Paths into `staging` in a moved pair's records are rewritten. Returns the moved
    places."""
    final = Path(tours) / doc["title"] / circuit["id"]
    new, old = final.with_name(final.name + ".new"), final.with_name(final.name + ".old")
    if old.exists() and not final.exists():
        old.rename(final)  # a swap that died between its two renames
    for left in (new, old):
        if left.exists():
            shutil.rmtree(left)
    ready = complete(tours, staging, doc, circuit, retake)
    if not ready:
        return []
    if final.exists():
        shutil.copytree(final, new, symlinks=True)
    new.mkdir(parents=True, exist_ok=True)
    for place in ready:
        source = pair_dir(staging, doc, circuit, place)
        target = new / place
        if target.exists():
            shutil.rmtree(target)
        shutil.copytree(source, target, symlinks=True)
        for record in target.rglob("*.json"):
            record.write_text(repath(record.read_text(), source, final / place))
    if final.exists():
        final.rename(old)
    new.rename(final)
    shutil.rmtree(old, ignore_errors=True)
    for place in ready:
        shutil.rmtree(pair_dir(staging, doc, circuit, place))
    return ready


def todo(tours, staging, doc, circuit, retake=None):
    """The places this run takes: those named in `retake`, else those with no pair moved or staged."""
    if retake:
        return [p for p in places(doc, circuit) if p[0] in retake]
    return [p for p in missing(tours, doc, circuit) if not done(pair_dir(staging, doc, circuit, p[0]))]


def unstage(staging, doc, circuit, taking):
    """Drop staged pairs before a retake: one from an earlier run must not pass for this one's if it fails."""
    for place, _ in taking:
        shutil.rmtree(pair_dir(staging, doc, circuit, place), ignore_errors=True)


def move(tours, staging, doc, circuit, retake, log):
    """Move the circuit's staged pairs into the tours once it is whole, and say what stays behind."""
    moved = commit(tours, staging, doc, circuit, retake)
    if moved:
        log("%s: moved %s into %s" % (circuit["id"], ", ".join(moved), tours))
        return
    held = [i for i, _ in places(doc, circuit) if done(pair_dir(staging, doc, circuit, i))]
    if held:
        log("%s: not whole yet, %d pair(s) held under %s" % (circuit["id"], len(held), staging))


def selftest_tour(title, run_tour):
    """A tour script over a stand-in original: a circuit with a place that fails leaves the old pairs as they are.

    `run_tour(tours, work, circuit, extra, take)` runs the script's own `main` on that one circuit, with `extra` more
    arguments; `take(out)` is what the stand-in original does with a pair directory: writes the pair, or raises.
    """
    import tempfile

    doc = load(title)
    circuit = doc["circuits"][0]
    every = [i for i, _ in places(doc, circuit)]
    with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as tmp:
        taken, failing = [], set()

        def take(out):
            out = Path(out)
            taken.append(out.name)
            if out.name in failing:
                raise RuntimeError("stand-in: %s fails" % out.name)
            fake_pair(out, "new")

        def marks(tours):
            records = [pair_dir(tours, doc, circuit, p) / "pair.json" for p in every]
            return [json.loads(r.read_text())["mark"] if r.is_file() else "gone" for r in records]

        tours, work = Path(tmp) / "retake" / "tours", Path(tmp) / "retake" / "work"
        for place in every:
            fake_pair(pair_dir(tours, doc, circuit, place), "old")
        named = [word for place in every for word in ("--places", place)]
        failing = {every[-1]}
        run_tour(tours, work, circuit["id"], named, take)
        assert marks(tours) == ["old"] * len(every), "a retake with a place missing moved pairs: %s" % marks(tours)
        failing = set()
        run_tour(tours, work, circuit["id"], named, take)
        assert marks(tours) == ["new"] * len(every), marks(tours)

        tours, work = Path(tmp) / "fresh" / "tours", Path(tmp) / "fresh" / "work"
        tours.mkdir(parents=True)
        failing = {every[-1]}
        run_tour(tours, work, circuit["id"], [], take)
        assert not (tours / doc["title"] / circuit["id"]).exists(), "a circuit with a place missing moved"
        failing, taken[:] = set(), []
        run_tour(tours, work, circuit["id"], [], take)
        assert taken == [every[-1]], "a second run takes only what is not staged: %s" % taken
        assert marks(tours) == ["new"] * len(every), marks(tours)


def fake_pair(directory, mark, refused=()):
    """A stand-in pair as `selftest_tour` and `selftest_commit` write it."""
    directory.mkdir(parents=True, exist_ok=True)
    # A pair script records its own folder both as a path and as `compare_provenance` spells it.
    record = {"refused": list(refused), "mark": mark,
              "argv": [str(directory.resolve()), compare_provenance.portable_text(str(directory.resolve()))],
              "original": {"camera_view": {"view": "close"}}}
    (directory / "pair.json").write_text(json.dumps(record))
    (directory / "ours.png").write_bytes(b"")


def script_selftest(name):
    """Run `scripts/<name>.py`'s own selftest."""
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.selftest()


def selftest_commit(tmp):
    """`commit` over fake pairs: nothing moves until a circuit is whole, a retake replaces only when all of it is
    staged, and the records point at where the pair ends up."""
    doc = {"title": "t", "divisions": 6, "circuits": []}
    circuit = {"id": "c"}
    tours, staging = Path(tmp) / "tours", Path(tmp) / "data" / "scratch" / "lane" / "staging"
    every = [i for i, _ in places(doc, circuit)]

    def fake(root, place, mark, refused=()):
        fake_pair(pair_dir(root, doc, circuit, place), mark, refused)

    def mark(place):
        return json.loads((pair_dir(tours, doc, circuit, place) / "pair.json").read_text())["mark"]

    for place in every[:-1]:
        fake(staging, place, "new")
    assert commit(tours, staging, doc, circuit) == [] and not tours.exists(), "five of six do not move"
    fake(staging, every[-1], "new", refused=["x"])
    assert commit(tours, staging, doc, circuit) == [], "a refused sixth does not complete it"
    fake(staging, every[-1], "new")
    assert commit(tours, staging, doc, circuit) == every
    moved = pair_dir(tours, doc, circuit, every[0])
    want = [str(moved.resolve()), compare_provenance.portable_text(str(moved.resolve()))]
    got = json.loads((moved / "pair.json").read_text())["argv"]
    assert got == want, "a moved record still names the staging folder: %s" % got
    assert not pair_dir(staging, doc, circuit, every[0]).exists()
    fake(staging, every[1], "retake")
    assert commit(tours, staging, doc, circuit, retake=every[1:3]) == [] and mark(every[1]) == "new"
    assert commit(tours, staging, doc, circuit) == [], "a plain run does not replace a pair with a left-over one"
    fake(staging, every[2], "retake")
    assert commit(tours, staging, doc, circuit, retake=every[1:3]) == every[1:3]
    assert [mark(p) for p in every[:4]] == ["new", "retake", "retake", "new"]
    assert sorted(p.name for p in (tours / "t").iterdir()) == ["c"], "no swap folder left behind"
    (tours / "t" / "c").rename(tours / "t" / "c.old")
    commit(tours, staging, doc, circuit)
    assert mark(every[1]) == "retake", "a swap that died between its renames is put back"


def selftest():
    import tempfile

    doc = {"title": "t", "divisions": 6, "circuits": []}
    circuit = {"id": "c", "extras": [{"name": "ford", "share": 0.4}]}
    got = places(doc, circuit)
    assert [i for i, _ in got] == ["grid", "lap-17", "lap-33", "ford", "lap-50", "lap-67", "lap-83"], got
    finer = dict(doc, divisions=12)
    assert {i for i, _ in places(doc, {"id": "c"})} <= {i for i, _ in places(finer, {"id": "c"})}, "a finer list keeps the coarse names"
    with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as tmp:
        d = pair_dir(tmp, doc, circuit, "lap-17")
        d.mkdir(parents=True)
        assert not done(d), "no record"
        (d / "pair.json").write_text(json.dumps({"refused": ["x"]}))
        (d / "ours.png").write_bytes(b"")
        assert not done(d), "a refused pair is taken again"
        (d / "pair.json").write_text(json.dumps({"refused": []}))
        assert done(d)
        assert "lap-17" not in [i for i, _ in missing(tmp, doc, circuit)]
        selftest_commit(Path(tmp) / "commit")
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
    # Both have no selftest recipe of their own.
    script_selftest("vita-2048-tour")
    script_selftest("rpcs3-hd-tour")
    print("tour_places selftest: ok")


if __name__ == "__main__":
    if sys.argv[1:] != ["selftest"]:
        sys.exit(__doc__)
    selftest()
