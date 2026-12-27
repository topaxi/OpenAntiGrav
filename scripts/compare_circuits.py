#!/usr/bin/env python3
"""The compare page's circuits: what an entry belongs to, a title's tour pairs, and each circuit's line.

    scripts/compare_circuits.py selftest
    scripts/compare_circuits.py lines --title 2048 --image IMAGE [--tours DIR]

`scripts/compare-page.py` builds the pages from it; `scripts/vita-2048-tour.py` makes the pairs
(`docs/tools/compare-page.md`, "Circuit tours").
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tour_places  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
#: The titles with a list of places.
TOUR_TITLES = ("2048", "pulse-psp", "pulse-ps2", "hd", "pure")
#: Sections of a title's page besides its circuits, in page order.
SECTIONS = ("Zone", "Detonator", "Race", "Menus and loading")
#: Samples along the line for the map.
LINE_SAMPLES = 240


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower().replace("'", "")).strip("-")


def circuit_key(name: str) -> str:
    """One key for a circuit across titles: case, apostrophes, a leading article and a parenthesis do not count."""
    name = re.sub(r"\([^)]*\)", " ", name)
    return re.sub(r"^the-", "", slug(name))


#: Circuits whose White entry loads the reversed layout; on every other circuit the Black one does
#: (`docs/formats/track.md`, "White and Black"; the PS2-only two in `docs/tools/compare-page.md`).
WHITE_IS_REVERSED = {"metropia", "de-konstruct", "amphiseum", "fort-gale", "basilico", "vostok-reef", "gemini-dam"}


def layout_of(name: str) -> dict:
    """The circuit behind a name and the way round it is raced: Pulse sells one circuit as a White and a Black
    entry, HD races each of its circuits forward and as a `<name> Reverse`, and every other title races the forward
    layout alone. `variant` is the colour or "Reverse", or None."""
    key = circuit_key(name)
    if key.endswith("-reverse"):
        return {"family": key.removesuffix("-reverse"), "variant": "Reverse", "reversed": True}
    match = re.fullmatch(r"(.+)-(white|black)", key)
    if match is None:
        return {"family": key, "variant": None, "reversed": False}
    family, colour = match.groups()
    return {"family": family, "variant": colour.capitalize(),
            "reversed": (colour == "white") == (family in WHITE_IS_REVERSED)}


def section_of(entry: dict) -> str | None:
    """The section a manifest entry belongs to, or None when it is a circuit's grid pair."""
    ident, title = entry["id"], entry["title"]
    if "menu" in ident or "race-load" in ident:
        return "Menus and loading"
    if "zone" in ident:
        return "Zone"
    if "detonator" in ident:
        return "Detonator"
    if re.search(r"\bgrid\b|Time Trial start", title) and str(entry.get("track", "")).strip():
        return None
    return "Race"


def grid_circuit(entry: dict) -> str:
    """A grid pair's circuit name: its title up to the first comma, without a parenthesis."""
    return re.sub(r"\s*\([^)]*\)", "", entry["title"]).split(",")[0].strip()


#: Each toured title's HUD corners, `(x, y, width, height)` at its pair size: lap, record or place and XP, clocks,
#: energy and speed.
HUD_BOXES = {
    "2048": ((0, 0, 240, 125), (750, 0, 210, 75), (0, 360, 200, 184), (600, 480, 360, 64)),
    "pulse-psp": ((0, 0, 60, 45), (380, 0, 100, 45), (0, 200, 120, 72), (295, 200, 185, 72)),
    "pulse-ps2": ((0, 0, 150, 120), (1030, 0, 250, 115), (0, 510, 310, 210), (720, 480, 560, 220)),
    # Pure also draws the held pickup's box across the top middle.
    "pure": ((0, 0, 110, 55), (370, 0, 110, 35), (210, 0, 66, 45), (0, 228, 70, 44), (310, 215, 170, 57)),
    # HD also draws the shield and its radar bar across the top middle.
    "hd": ((70, 50, 240, 200), (540, 40, 860, 220), (1540, 50, 340, 130), (80, 840, 480, 190), (1390, 810, 470, 210)),
}


def scene_rmse(a: Path, b: Path, title: str = "2048") -> float:
    """The normalised RMSE of two same-size frames with the HUD's corners blacked out on both."""
    boxes = []
    for x, y, w, h in HUD_BOXES[title]:
        boxes += ["-draw", "rectangle %d,%d %d,%d" % (x, y, x + w - 1, y + h - 1)]
    frames = []
    for path in (a, b):
        frames += ["(", str(path), "-alpha", "off", "-fill", "black", *boxes, ")"]
    r = subprocess.run(["magick", *frames, "-metric", "RMSE", "-compare", "-format", "%[distortion]", "info:"],
                       capture_output=True, text=True, check=True)
    return float(r.stdout)


def tour_docs() -> dict:
    return {title: tour_places.load(title) for title in TOUR_TITLES}


def place_of(pair_json: Path, docs: dict) -> dict | None:
    """The circuit and place a tour pair's path names, `<tours>/<title>/<circuit>/<place>/pair.json`."""
    title, circuit_id, place_id = pair_json.parts[-4:-1]
    doc = docs.get(title)
    if doc is None:
        return None
    for i, circuit in enumerate(doc["circuits"]):
        if circuit["id"] != circuit_id:
            continue
        for j, (name, share) in enumerate(tour_places.places(doc, circuit)):
            if name == place_id:
                return {"title": title, "circuit": circuit["name"], "circuit_id": circuit_id, "order": i,
                        "place": place_id, "place_order": j, "share": share, "ship": circuit["ship"],
                        "note": circuit.get("note", "")}
    return None


def tour_pairs(tours: Path, docs: dict) -> list[tuple[Path, dict]]:
    """Every listed, finished, unrefused pair under `tours`, in circuit then lap order."""
    found = []
    for pj in tours.glob("*/*/*/pair.json"):
        where = place_of(pj, docs)
        if where and tour_places.done(pj.parent):
            found.append((pj, where))
    return sorted(found, key=lambda f: (f[1]["title"], f[1]["order"], f[1]["place_order"]))


def line_file(tours: Path, title: str, circuit_id: str) -> Path:
    return tours / title / circuit_id / "line.json"


def read_line(tours: Path, title: str, circuit_id: str) -> dict | None:
    """`{"line": [[x, z]...], "places": {share id: [x, z]}}`, or None before `lines` ran."""
    path = line_file(tours, title, circuit_id)
    return json.loads(path.read_text()) if path.is_file() else None


def sample_line(binary: Path, image: Path, track: str, shares: list[float]) -> list[list[float]]:
    out = subprocess.run([str(binary), str(image), track, *("%.6f" % s for s in shares)],
                         check=True, capture_output=True, text=True).stdout
    points = []
    for row in out.split():
        fields = row.split(",")
        if len(fields) == 5 and fields[0][0].isdigit():
            points.append([round(float(fields[1]), 1), round(float(fields[3]), 1)])
    if len(points) != len(shares):
        raise RuntimeError("%s: %d points for %d shares" % (track, len(points), len(shares)))
    return points


def write_lines(title: str, image: Path, tours: Path, binary: Path) -> None:
    doc = tour_places.load(title)
    for circuit in doc["circuits"]:
        places = tour_places.places(doc, circuit)
        line = sample_line(binary, image, circuit["track"], [i / LINE_SAMPLES for i in range(LINE_SAMPLES)])
        points = sample_line(binary, image, circuit["track"], [share or 0.0 for _, share in places])
        path = line_file(tours, title, circuit["id"])
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"line": line, "places": {name: xy for (name, _), xy in zip(places, points)}}))
        print("wrote %s" % path)


def selftest() -> None:
    assert circuit_key("The Amphiseum") == circuit_key("Amphiseum (DLC1 circuit)") == "amphiseum"
    assert circuit_key("Talon's Junction") == circuit_key("Talons Junction")
    assert layout_of("Moa Therma White") == {"family": "moa-therma", "variant": "White", "reversed": False}
    assert layout_of("Moa Therma Black")["reversed"] and layout_of("The Amphiseum White")["reversed"]
    assert not layout_of("The Amphiseum Black")["reversed"]
    assert layout_of("Amphiseum") == {"family": "amphiseum", "variant": None, "reversed": False}
    assert layout_of("Talon's Junction Reverse") == {"family": "talons-junction", "variant": "Reverse", "reversed": True}
    assert grid_circuit({"title": "Vineta K (2048 DLC, HD Campaign), grid before GO"}) == "Vineta K"
    grid = {"id": "2048-mall-grid", "title": "Queens Mall, grid before GO", "track": "Queens Mall"}
    assert section_of(grid) is None and grid_circuit(grid) == "Queens Mall"
    assert section_of({"id": "a-zone-b", "title": "Vineta K, Zone mode, grid", "track": "Vineta K"}) == "Zone"
    assert section_of({"id": "2048-menu-map", "title": "Campaign map", "track": "front end"}) == "Menus and loading"
    assert section_of({"id": "x-alongside", "title": "mid-pack", "track": "16_Track"}) == "Race"
    docs = tour_docs()
    first = docs["2048"]["circuits"][0]
    ids = [name for name, _ in tour_places.places(docs["2048"], first)]
    where = place_of(Path("t/2048") / first["id"] / ids[2] / "pair.json", docs)
    assert where["place_order"] == 2 and where["ship"] == first["ship"]
    assert place_of(Path("t/2048/nowhere/grid/pair.json"), docs) is None
    print("compare_circuits selftest: ok")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=("selftest", "lines"))
    ap.add_argument("--title", default="2048", choices=TOUR_TITLES)
    ap.add_argument("--image", type=Path)
    ap.add_argument("--tours", type=Path, default=ROOT / "data" / "reference" / "compare-page" / "tours")
    ap.add_argument("--places-bin", type=Path, default=ROOT / "target" / "debug" / "examples" / "circuit_places")
    args = ap.parse_args()
    if args.command == "selftest":
        selftest()
        return
    if args.image is None:
        ap.error("lines needs --image")
    write_lines(args.title, args.image, args.tours, args.places_bin)


if __name__ == "__main__":
    main()
