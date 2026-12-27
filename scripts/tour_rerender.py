#!/usr/bin/env python3
"""Draw ours again for the circuit tours' pairs; the originals are left alone.

    scripts/tour_rerender.py [--circuit ID]... [--image IMAGE]

A place is drawn with ours' own chase camera and with the race clock the original's HUD shows; a start grid
at the countdown tick whose picture fits the original's. Both clocks are fitted against the original's frame,
because the pair's RAM reads follow the grab by a fraction of a second
(`docs/tools/compare-page.md`, "Circuit tours"). The capture's own flags stay in `ours.flags_captured`.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compare_circuits  # noqa: E402
import compare_env as ce  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
#: The digits of the original's `CURRENT` row, where both HUDs print the race clock.
CLOCK_CROP = "85x26+140+96"
#: Above this level a pixel is HUD text: the rest of the row is scenery, which differs for its own reasons.
CLOCK_TEXT_LEVEL = "92%"
#: How far the race clock's read can follow the grab, seconds.
CLOCK_BACK_S = 1.2
#: How far before the recorded tick the countdown is searched.
COUNTDOWN_BACK_TICKS = 60
#: The pickup slot of the 960x544 HUD, and the share of it the Turbo's disc must cover: a held one covers 0.16 to 0.51
#: of it over the 22 circuits, an empty slot 0.00.
PICKUP_CROP = (101, 402, 88, 88)
HELD_TURBO_COVER = 0.1


def value_of(flags, name):
    return flags[flags.index(name) + 1]


def with_value(flags, name, value):
    flags = list(flags)
    if name in flags:
        flags[flags.index(name) + 1] = str(value)
    else:
        flags += [name, str(value)]
    return flags


def without_rig(flags):
    """The flags with the rigid camera taken out, so ours' own chase camera draws the place."""
    kept, skip = [], False
    for flag in flags:
        if skip:
            skip = False
        elif flag == "--camera-fov":
            skip = True
        elif not flag.startswith("--camera-pose="):
            kept.append(flag)
    return kept


def with_clock(flags, seconds):
    fields = value_of(flags, "--hud-state").split(",")
    fields[2] = fields[3] = "%.4f" % seconds
    return with_value(flags, "--hud-state", ",".join(fields))


def crop_rmse(a, b, crop):
    frames = []
    for path in (a, b):
        frames += ["(", str(path), "-alpha", "off", "-crop", crop, "+repage", "-colorspace", "gray", "-threshold", CLOCK_TEXT_LEVEL, ")"]
    r = subprocess.run(["magick", *frames, "-metric", "RMSE", "-compare", "-format", "%[distortion]", "info:"],
                       capture_output=True, text=True, check=True)
    return float(r.stdout)


def weapons_off(profile):
    """Switch ours' WEAPONS row off in the private settings: the campaign event the native circuits are flown as says NO
    WEAPONS, and a `--track` race has no event to take that from. A time trial has no row to take it."""
    path = ce.settings_path(profile)
    text = path.read_text() if path.exists() else ""
    head, found, rest = text.partition("[race]\n")
    if not found:
        head, rest = text.rstrip("\n") + "\n\n", ""
    body, _, tail = rest.partition("\n[")
    body = re.sub(r"(?m)^weapons = .*\n?", "", body)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(head + "[race]\nweapons = \"Off\"\n" + body + ("\n[" + tail if _ else ""))


def private_profile(shared, own):
    """A copy of `shared`'s settings under `own` with WEAPONS off: a capture running beside the redraw rewrites the
    shared file."""
    ce.settings_path(own).parent.mkdir(parents=True, exist_ok=True)
    for sub in ("data", "state"):
        (own / sub).mkdir(parents=True, exist_ok=True)
    if ce.settings_path(shared).exists():
        ce.settings_path(own).write_text(ce.settings_path(shared).read_text())
    weapons_off(own)
    return own


def require_weapons_off(env):
    """Raise unless the settings the run just rewrote still read WEAPONS off, so no picture with weapon pads in it
    replaces a stored one."""
    path = Path(env["XDG_CONFIG_HOME"]) / "oag" / "settings.toml"
    row = tomllib.loads(path.read_text()).get("race", {}).get("weapons")
    if row != "Off":
        raise RuntimeError("picture refused: the run's own settings read [race] weapons = %r, not 'Off'" % row)


class Ours:
    def __init__(self, binary, image, env, scratch):
        self.binary, self.image, self.env, self.scratch = binary, image, env, scratch

    def draw(self, flags, name):
        out = self.scratch / name
        r = subprocess.run([str(self.binary), str(self.image), *flags, "--screenshot", str(out)], env=self.env,
                           capture_output=True, text=True, timeout=240)
        if r.returncode:
            raise RuntimeError("oag-game failed: %s" % r.stderr.strip()[-400:])
        require_weapons_off(self.env)
        return out

    def best(self, candidates, score):
        """`(score, key, picture)` of the candidate `(key, flags)` whose picture scores lowest."""
        scored = []
        for key, flags in candidates:
            picture = self.draw(flags, "try-%s.png" % key)
            scored.append((score(picture), key, picture, flags))
        return min(scored, key=lambda s: s[0])


def holds_turbo(picture):
    """Whether a 2048 picture shows the Turbo's green disc in its pickup slot (`HELD_TURBO_COVER`)."""
    x, y, w, h = PICKUP_CROP
    r = subprocess.run(["magick", str(picture), "-resize", "960x544!", "-crop", "%dx%d+%d+%d" % (w, h, x, y), "+repage",
                        "-fx", "(g>0.3&&g>r*2&&g>b*2)?1:0", "-format", "%[fx:mean]", "info:"],
                       check=True, capture_output=True, text=True)
    return float(r.stdout) > HELD_TURBO_COVER


def redraw_exact(pair_dir, ours):
    """A Pulse PS2 tour pair: its clocks were read from the original's own frame, so ours is drawn again from the recorded flags."""
    record = pair_dir / "pair.json"
    rec = json.loads(record.read_text())
    picture = ours.draw([str(f) for f in rec["ours"]["flags"]], "redraw.png")
    os.replace(picture, pair_dir / "ours.png")
    subprocess.run(["magick", "montage", str(pair_dir / "theirs.png"), str(pair_dir / "ours.png"), "-tile", "2x1",
                    "-geometry", "+2+2", str(pair_dir / "side.png")], check=True)
    rec["ours"]["binary"] = ce.binary_record(ours.binary)
    rec["overlap"] = ce.overlap_score(pair_dir / "theirs.png", pair_dir / "ours.png")
    record.write_text(json.dumps(rec, indent=2) + "\n")
    return {"redrawn": "recorded flags"}


def rerender(pair_dir, ours, mode):
    record = pair_dir / "pair.json"
    rec = json.loads(record.read_text())
    theirs = pair_dir / "theirs.png"
    captured = rec["ours"].setdefault("flags_captured", list(rec["ours"]["flags"]))
    captured = with_value(captured, "--mode", mode)
    held = "Turbo" if holds_turbo(theirs) else None
    if held:
        captured = with_value(captured, "--hud-pickup", held)
    note = {}
    if "--pose-hold" in captured and "--hud-state" in captured:
        flags = without_rig(captured)
        read = float(value_of(captured, "--hud-state").split(",")[3])
        times = [read - i * 0.1 for i in range(int(CLOCK_BACK_S * 10) + 1)]
        score, at, picture, flags = ours.best([("%.1f" % t, with_clock(flags, t)) for t in times if t >= 0],
                                              lambda p: crop_rmse(theirs, p, CLOCK_CROP))
        note = {"camera": "ours' own chase camera", "race_clock_read_s": read, "race_clock_drawn_s": float(at),
                "fitted_on": "the CURRENT row, RMSE %.4f" % score}
        rec["ours"]["camera"] = {"kind": "ours' own chase camera at tick 0 behind the posed craft"}
    else:
        tick = int(value_of(captured, "--ticks"))
        world = rec["original"].get("world_clock_s")

        def at_tick(t):
            flags = with_value(captured, "--ticks", t)
            return flags if world is None else with_value(flags, "--world-clock-offset", "%.3f" % (world - t / 60))

        def score(p):
            return compare_circuits.scene_rmse(theirs, p)

        coarse = ours.best([(t, at_tick(t)) for t in range(max(0, tick - COUNTDOWN_BACK_TICKS), tick + 1, 10)], score)
        score_, best, picture, flags = ours.best(
            [(t, at_tick(t)) for t in range(max(0, coarse[1] - 8), min(tick, coarse[1] + 8) + 1, 4)], score)
        note = {"countdown_tick_read": tick, "countdown_tick_drawn": best, "fitted_on": "the frame without the HUD, RMSE %.4f" % score_}
        rec["ours"]["ticks"] = best
    note["held_pickup"] = held
    os.replace(picture, pair_dir / "ours.png")
    subprocess.run(["magick", "montage", str(theirs), str(pair_dir / "ours.png"), "-tile", "2x1", "-geometry", "+2+2",
                    str(pair_dir / "side.png")], check=True)
    rec["ours"].update(flags=flags, rerender=note)
    rec["overlap"] = ce.overlap_score(theirs, pair_dir / "ours.png")
    record.write_text(json.dumps(rec, indent=2) + "\n")
    return note


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--circuit", action="append", default=[])
    ap.add_argument("--title", default="2048", choices=compare_circuits.TOUR_TITLES)
    ap.add_argument("--image", type=Path, default=ROOT / "data" / "extracted" / "vita" / "PCSF00007")
    ap.add_argument("--tours", type=Path, default=ROOT / "data" / "reference" / "compare-page" / "tours")
    ap.add_argument("--oag-game", type=Path, default=ROOT / "target" / "debug" / "oag-game")
    args = ap.parse_args()
    shared = Path(os.environ["XDG_CONFIG_HOME"]).parent
    scratch = shared / "rerender" / str(os.getpid())
    profile = private_profile(shared, scratch / "profile")
    env = {**os.environ, **ce.ours_env(profile), "OAG_NO_AUDIO": "1"}
    ours = Ours(args.oag_game, args.image, env, scratch)
    modes = {c["id"]: "single_race" if c.get("campaign") == "single" else "time_trial"
             for c in compare_circuits.tour_docs()[args.title]["circuits"]}
    failed = []
    for pj, where in compare_circuits.tour_pairs(args.tours, compare_circuits.tour_docs()):
        if where["title"] != args.title or (args.circuit and where["circuit_id"] not in args.circuit):
            continue
        try:
            note = (redraw_exact(pj.parent, ours) if args.title == "pulse-ps2"
                    else rerender(pj.parent, ours, modes[where["circuit_id"]]))
        except (RuntimeError, subprocess.SubprocessError, OSError, KeyError, ValueError) as e:
            failed.append("%s/%s: %s" % (where["circuit_id"], where["place"], e))
            print(failed[-1], file=sys.stderr)
            continue
        print(where["circuit_id"], where["place"], json.dumps(note), flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
