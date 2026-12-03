#!/usr/bin/env python3
"""Ours, posed where `psp-pure-contact-frames.py` read the original's craft, with the contact spark thrown a given age before the frame.

    XDG_CONFIG_HOME=data/scratch/<lane>/profile/cfg uv run python3 scripts/psp-pure-contact-ours.py \\
        --frames data/scratch/<lane>/cap/contact/frames.jsonl --out data/scratch/<lane>/ours --track 01_Vineta_K \\
        --contact 0 --node 0 --severity 1.66 --ks 2,3,4,6,8

For each `--ks` frame index k the original's frame `f<k>` was taken at the stop of update `contact + k`, and the picture on screen
is two updates older than the stop (`LAG_UPDATES`), so ours takes the pose logged at frame `k - 2` (at least 1: frame 0 is the
trigger's own stop and carries the pose frame 1 re-reads) and throws the spark `(k - 3) / 30` seconds before it (the trigger
fires in the update whose end state frame 1 reads; Pure's game loop is 30 Hz). `--pose-spark` runs through `--field-warmup`, which wants a
`--field-from` file: only the player's row is written. Writes `ours-f<k>.png` per frame (`control-f<k>.png` with `--control`).
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402

LAG_UPDATES = 2
UPDATE_SECONDS = 1.0 / 30.0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--frames", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--track", required=True)
    ap.add_argument("--contact", type=int, default=0, help="the frame index that is the contact update")
    ap.add_argument("--node", type=int, default=0)
    ap.add_argument("--severity", type=float, default=1.66)
    ap.add_argument("--ks", default="2,3,4,6,8")
    ap.add_argument("--platform", default="pure-psp")
    ap.add_argument("--class", dest="klass", default="vector")
    ap.add_argument("--team", default="Feisar")
    ap.add_argument("--oag-game", default=str(HERE.parent / "target/debug/oag-game"))
    ap.add_argument("--mode", default="time_trial")
    ap.add_argument("--nodamage", action="store_true", help="throw the no-damage spark (the original's call with the damaged flag clear)")
    ap.add_argument("--weapon", help="instead of a spark: give this weapon (`--give`) and press square (fire) at tick 520, the craft held on the pose of frame `--contact` "
                    "(`psp-pure-weapon-fire.py`'s poses.jsonl); frame k is shot at tick 520 + 2 * (k - 2), the original's 30 Hz updates in ours' ticks")
    ap.add_argument("--control", action="store_true", help="throw no spark: the same posed scene, for the metric's control")
    ap.add_argument("--extra", nargs="*", default=[])
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    plat = ce.platform(args.platform)
    image = ce.MAIN / plat["image"]
    profile_dir = Path(os.environ["XDG_CONFIG_HOME"]).parent
    ce.write_ours_settings(plat, profile_dir)
    rows = {}
    for line in args.frames.read_text().splitlines():
        r = json.loads(line)
        rows[r["frame"]] = r
    track = "Data\\Environments\\%s\\track.vex" % args.track
    env = {**os.environ, **ce.ours_env(profile_dir)}
    for k in (int(v) for v in args.ks.split(",")):
        r = rows[args.contact] if args.weapon else rows[args.contact + max(k - LAG_UPDATES, 1)]
        age = max(k - LAG_UPDATES - 1, 0) * UPDATE_SECONDS
        csv = args.out / ("pose-f%d.csv" % k)
        values = {"tick": 0, "dt": 1 / 60, "pos_x": r["pos"][0], "pos_y": r["pos"][1], "pos_z": r["pos"][2],
                  "vel_x": r["vel"][0], "vel_y": r["vel"][1], "vel_z": r["vel"][2], "speed": r["speed"]}
        for name in ("right", "up", "fwd"):
            for a, v in zip("xyz", r[name]):
                values["%s_%s" % (name, a)] = v
        ce.write_trace_row(csv, values)
        field = args.out / ("field-f%d.csv" % k)
        ce.write_field_csv(field, [{"player": True, "slot": 0, "team": args.team, "left": r["right"],
                                    "up": r["up"], "fwd": r["fwd"], "pos": r["pos"], "vel": r["vel"]}], with_player=True)
        if args.weapon:
            script = args.out / "press.inputs"
            script.write_text("520 none\n1 square\n600 none\n")
            posed = ["--ticks", str(520 + 2 * max(k - LAG_UPDATES, 0)), "--give", args.weapon, "--input-script", str(script)]
        else:
            posed = ["--ticks", "0", "--field-from", field, "--field-warmup",
                     *([] if args.control else ["--pose-spark", "0:%d:%.4f:%.3f%s" % (args.node, age, args.severity, ":nodamage" if args.nodamage else "")])]
        cmd = [args.oag_game, image, "--race", "--track", track, "--pose-from", csv, "--pose-tick", "0", "--no-camera", "--pose-hold",
               "--camera-fov", "60", "--camera-view", "close", *posed,
               *ce.ours_flags(plat), "--mode", args.mode, "--class", args.klass, "--team", args.team, *args.extra,
               "--screenshot", args.out / ("%s-f%d.png" % ("control" if args.control else "ours", k))]
        print("+", " ".join(str(c) for c in cmd), file=sys.stderr)
        subprocess.run([str(c) for c in cmd], check=True, env=env, stdout=subprocess.DEVNULL)


if __name__ == "__main__":
    main()
