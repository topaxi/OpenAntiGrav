#!/usr/bin/env python3
"""Records the render pipelines a title's races ask for, for the menus to compile before a race.

    cargo build --release -p oag-game -p oag-raceplay --bin oag-game --example circuits
    scripts/record-race-pipelines.py TITLE IMAGE [--ps2] [--jobs N] [--out FILE]
    scripts/record-race-pipelines.py --check TITLE IMAGE [--ps2]

Races every circuit the image and its packs offer, a Zone race too where the circuit has one, and every craft on
the first circuit, each under every setting that changes what is asked for (water, scenery sort, own shield), for one
tick without a window, and merges what each asked for into `crates/TITLE/src/race_pipelines.tsv`. An image replaces
its own races in the file and keeps the others', so a title with two pressings is recorded in two runs.
Run it after a change to `mesh.wesl`'s overrides or entry points, to a pipeline's state, or to what a circuit's
materials ask for; `ahead_pipelines_ground_truth` fails where it is needed. `--check` writes nothing and
fails if the file would change. `docs/architecture/load-time.md`, "A race's shaders compile while the player
is in the menus".
"""
import argparse
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import oag_tmp  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
RELEASE = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target") / "release"
#: The modes whose races ask for pipelines of their own, and the mark behind the circuit's name
#: (`app::pipelines_ahead::kind`). Every other mode asks for what a Single Race does.
MODES = {"single_race": "", "zone": "#zone", "zone_battle": "#zone_battle", "detonator": "#detonator"}
#: The name the craft's own pipelines are filed under (`Recording::CRAFT`).
CRAFT = "*craft"
HEADER = [
    "# The render pipelines this title's races ask for. Written by scripts/record-race-pipelines.py; do not edit.",
    "# state: what the pipeline is created from but for its overrides, as TOML.",
    "# A pipeline: the circuits (bit n: the nth of them), the settings they ask for it under (bit n: the variant",
    "# with index n, `recorded::Variant`), its state and its overrides (the nth of each, from 0).",
]
#: The `[render_profiles]` keys a race's settings file is written under, every title's.
PROFILES = ["Wipeout Pulse (PSP)", "Wipeout Pulse (PS2)", "Wipeout Pure (PSP)", "Wipeout HD (PS3)",
            "Wipeout 2048 (Vita)", "Wipeout Omega Collection (PS4)"]
#: `Variant::index`: water (0 original, 1 off, 2 enhanced), foliage depth, own shield.
WATER = ["original", "off", "enhanced"]
VARIANTS = 12


def variant(water: int, depth: int, shield: int) -> int:
    return water + 3 * depth + 6 * shield


def name_of(entry: str, kind: str) -> str:
    """`recorded::circuit_name`: the directory the circuit's files are in."""
    return entry.replace("\\", "/").split("/")[-2].lower() + kind


def merge(into: dict[str, int], more: dict[str, int]) -> None:
    for line, mask in more.items():
        into[line] = into.get(line, 0) | mask


def read(path: Path) -> dict[str, dict[str, int]]:
    """What each circuit in the file asks for, and under which variants (a bit set)."""
    circuits: list[str] = []
    states: list[str] = []
    overrides: list[str] = []
    asked: dict[str, dict[str, int]] = {}
    for line in path.read_text().splitlines() if path.exists() else []:
        if not line or line.startswith("# "):
            continue
        first, rest = line.split("\t", 1)
        if first == "circuits":
            circuits = [name for name in rest.split("\t") if name]
            asked = {name: {} for name in circuits}
            continue
        if first in ("state", "override"):
            (states if first == "state" else overrides).append(rest)
            continue
        variants, state, chosen = rest.split("\t", 2)
        whole = states[int(state)] + "\t" + " ".join(overrides[int(at)] for at in chosen.split())
        for at, name in enumerate(circuits):
            if int(first, 16) >> at & 1:
                asked[name][whole] = asked[name].get(whole, 0) | int(variants, 16)
    return asked


def text(asked: dict[str, dict[str, int]]) -> str:
    """The file, the pipelines most races share first: they are compiled in this order."""
    circuits = sorted(name for name in asked if asked[name])
    if len(circuits) > 128:
        sys.exit("more than 128 circuits: the reader's set is 128 bits")
    everything = sorted(set().union(*asked.values()))
    split = [line.rsplit("\t", 1) for line in everything]
    states = {state: at for at, state in enumerate(dict.fromkeys(state for state, _ in split))}
    overrides = {pair: at for at, pair in enumerate(sorted({pair for _, pairs in split for pair in pairs.split()}))}
    rows = []
    for line, (state, pairs) in zip(everything, split):
        chosen = " ".join(str(overrides[pair]) for pair in pairs.split())
        of_variants: dict[int, int] = {}
        for at, name in enumerate(circuits):
            if mask := asked[name].get(line):
                of_variants[mask] = of_variants.get(mask, 0) | 1 << at
        shared = -sum(bits.bit_count() for bits in of_variants.values())
        rows += [(shared, line, f"{bits:x}\t{mask:x}\t{states[state]}\t{chosen}")
                 for mask, bits in sorted(of_variants.items())]
    lines = [*HEADER, "\t".join(["circuits", *circuits])]
    lines += [f"state\t{state}" for state in states] + [f"override\t{pair}" for pair in overrides]
    lines += [row for *_, row in sorted(rows)]
    return "\n".join(lines) + "\n"


def race(image: str, entry: str, mode: str, scratch: Path, craft: tuple[str, str] | None,
         water: int, depth: int, shield: int) -> set[str] | None:
    folder = Path(tempfile.mkdtemp(dir=scratch))
    out = folder / "asked"
    env = {name: value for name, value in os.environ.items() if name not in ("DISPLAY", "WAYLAND_DISPLAY")}
    env |= {"OAG_RECORD_PIPELINES": str(out), "OAG_NO_AUDIO": "1", "OAG_MODS": str(folder / "mods")}
    env |= {f"XDG_{name}_HOME": str(folder / name.lower()) for name in ("CONFIG", "DATA", "STATE")}
    settings = "".join(f'[render_profiles."{key}"]\nwater = "{WATER[water]}"\n' for key in PROFILES)
    settings += f"[graphics]\nown_shield = {str(bool(shield)).lower()}\n"
    (folder / "config" / "oag").mkdir(parents=True)
    (folder / "config" / "oag" / "settings.toml").write_text(settings)
    # Four samples and the simplified lighting: what the reader takes out again (`recorded::Settings`).
    command = [RELEASE / "oag-game", image, "--race", "--no-audio", "--no-soundtrack", "--track", entry, "--mode",
               mode, "--msaa", "4x", "--circuit-lighting", "simplified", "--scenery-sort",
               "depth" if depth else "original", "--seed", "7", "--ticks", "1", "--size", "640x360",
               "--screenshot", str(folder / "frame.png")]
    if craft:
        command += ["--team", craft[0]] + (["--variant", craft[1]] if craft[1] else [])
    done = subprocess.run(command, env=env, capture_output=True, text=True)
    if done.returncode != 0:
        print(f"{entry} ({mode}) does not race, skipped: {done.stderr.strip()[-300:]}", file=sys.stderr)
        return None
    return {line for line in out.read_text().splitlines() if line}


def every_variant(image: str, entry: str, mode: str, scratch: Path,
                  craft: tuple[str, str] | None) -> dict[str, int] | None:
    """What one race asks for under every variant. A setting that leaves this race as it was is
    not raced together with another, nor is the own shield raced with any: what it changes about a
    race's set (lines it takes away and adds) it changes under every water and foliage setting."""
    def ask(water: int, depth: int, shield: int = 0) -> set[str] | None:
        return race(image, entry, mode, scratch, craft, water, depth, shield)

    base = ask(0, 0)
    if base is None:
        return None
    # A craft's own pipelines follow no circuit setting.
    waters = [0] if craft else [1, 2]
    asked = {(0, 0): base} | {(water, 0): ask(water, 0) for water in waters if water}
    deep = base if craft else ask(0, 1)
    asked[0, 1] = deep
    for water in waters:
        if water:
            alone = asked[water, 0]
            asked[water, 1] = alone if deep == base else deep if alone == base else ask(water, 1)
    shielded = ask(0, 0, 1)
    if shielded is None or any(run is None for run in asked.values()):
        sys.exit(f"{entry} ({mode}) races without a setting and not with it")
    if craft:
        asked |= {(water, depth): asked[0, 0] for water in (1, 2) for depth in (0, 1)}
    found: dict[str, int] = {}
    for (water, depth), lines in asked.items():
        for shield, of in ((0, lines), (1, (lines - (base - shielded)) | (shielded - base))):
            for line in of:
                found[line] = found.get(line, 0) | 1 << variant(water, depth, shield)
    return found


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("title", help="the title's crate: pulse, pure, hd, 2048 or omega")
    parser.add_argument("image")
    parser.add_argument("--ps2", action="store_true", help="the image is the title's PS2 pressing")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    path = args.out or ROOT / "crates" / args.title / "src" / "race_pipelines.tsv"
    listing = subprocess.run([RELEASE / "examples" / "circuits", args.image], capture_output=True, text=True)
    if listing.returncode != 0:
        sys.exit(listing.stderr)
    pressing = "#ps2" if args.ps2 else ""
    offered = [line.split("\t") for line in listing.stdout.splitlines()]
    crafts = [(team, hull) for kind, team, hull in (row for row in offered if row[0] == "craft")]
    races: list[tuple[str, str, str, tuple[str, str] | None]] = []
    for mode, mark in MODES.items():
        circuits = [row[1] for row in offered if row[0] == ("zone" if mode == "zone" else "race")]
        races += [(name_of(entry, pressing + mark), mode, entry, None) for entry in circuits]
        races += [(CRAFT + pressing + mark, mode, circuits[0], craft) for craft in crafts if circuits]
    found: dict[str, dict[str, int]] = {}
    of_crafts: dict[str, list[dict[str, int]]] = {}
    with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as scratch, ThreadPoolExecutor(args.jobs) as pool:
        asks = [pool.submit(every_variant, args.image, entry, mode, Path(scratch), craft)
                for _, mode, entry, craft in races]
        for (name, _, _, craft), ask in zip(races, asks):
            if (asked := ask.result()) is None:
                continue
            if craft:
                of_crafts.setdefault(name, []).append(asked)
            else:
                merge(found.setdefault(name, {}), asked)
                print(f"{name}: {len(asked)}", file=sys.stderr, flush=True)
    # What differs between two craft on one circuit is a craft's own; the rest is in every circuit's race.
    for name, runs in of_crafts.items():
        own: dict[str, int] = {}
        for bit in range(VARIANTS):
            sets = [{line for line, mask in run.items() if mask >> bit & 1} for run in runs]
            merge(own, {line: 1 << bit for line in set().union(*sets) - set.intersection(*sets)})
        found[name] = own
        print(f"{name}: {len(own)}", file=sys.stderr)
    kept = {name: asked for name, asked in read(path).items() if ("#ps2" in name) != args.ps2}
    new = text(kept | found)
    if args.check:
        if new != path.read_text():
            sys.exit(f"{path} is out of date: run {Path(__file__).name} {args.title} {args.image}")
        return
    path.write_text(new)
    print(f"{path}: {len(set().union(*(kept | found).values()))} pipelines of {len(kept | found)} races")


if __name__ == "__main__":
    main()
