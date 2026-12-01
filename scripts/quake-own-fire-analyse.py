#!/usr/bin/env python3
"""Read a `rpcs3-hd-quake-own-fire.py` run.json: the firer's lift per tick against HD's law.

    python3 scripts/quake-own-fire-analyse.py data/scratch/<lane>/run1/run.json [--lead 15]

Per row: the wave's age and amplitude, the firer's offset vector length (`ship + 0x6a20`, the
lift as the view reads it), the gate value `+0x6a74`, the body's speed and height, and the wave's
distance `d` backed out of the lift itself (`raw = offset - max(prev - 30 dt, 0)`,
`d = 50 sqrt(1 - raw/amp)`), set beside the distance the law predicts for the measured speed
(`lead + 270 age - the body's travel along its heading`). The eye height is the camera's `y`
less the body's.
"""
import argparse
import json
import math
import sys

FALL = 30.0
RADIUS = 50.0
WAVE_SPEED = 270.0


def length(v):
    return math.sqrt(sum(x * x for x in v))


def predict(rows, lead, split=False, back=0):
    """The lift the law gives for the measured body track: `(d, raw, y)` per row.

    With `split`, a row whose lap-clock dt covers several 1/60 s frames is run as that many
    updates, the age, amplitude and the body's travel interpolated between the rows."""
    y, out = 0.0, []
    fired = next(i for i, r in enumerate(rows) if r["quake"]["age"] > 0)
    p0 = rows[max(fired - back, 0)]["pos"]
    fwd = rows[fired]["rows"][2]

    def travel(pos):
        return sum((a - b) * f for a, b, f in zip(pos, p0, fwd))

    for i, r in enumerate(rows):
        age = r["quake"]["age"]
        if i < fired or age <= 0:
            out.append(None)
            continue
        dt = r["dt"] or 1 / 60
        before = rows[i - 1] if i > fired else None
        steps = max(1, round(dt * 60)) if split and before else 1
        for k in range(1, steps + 1):
            frac = k / steps
            a = age if before is None else before["quake"]["age"] + (age - before["quake"]["age"]) * frac
            amp = r["quake"]["amp"] if before is None else before["quake"]["amp"] + (
                r["quake"]["amp"] - before["quake"]["amp"]) * frac
            pos = r["pos"] if before is None else [
                x + (z - x) * frac for x, z in zip(before["pos"], r["pos"])]
            d = lead + WAVE_SPEED * a - travel(pos)
            raw = amp * (1 - (d / RADIUS) ** 2) if abs(d) < RADIUS else 0.0
            sub_dt = dt / steps
            y = min(max(y - FALL * sub_dt, 0.0), amp)
            if raw:
                y = min(max(y + raw, 0.0), amp)
        out.append((d, raw, y))
    return out


def fit_lead(rows, split=False, back=0):
    """The launch distance that best reproduces the measured lift over the rows the wave touches.

    Returns `(lead, rms)` over `0.0 .. 60.0` in steps of 0.1: the law of [`predict`] against
    the lift vector's length, from the fire row to the first row after the lift has gone."""
    fired = next(i for i, r in enumerate(rows) if r["quake"]["age"] > 0)
    end = fired
    while end < len(rows) and (end < fired + 3 or length(rows[end]["offset"]) > 1e-3):
        end += 1
    best = None
    for tenth in range(0, 601):
        lead = tenth / 10.0
        pred = predict(rows, lead, split, back)
        err = [(length(r["offset"]) - p[2]) ** 2 for r, p in zip(rows[fired:end], pred[fired:end])]
        rms = (sum(err) / len(err)) ** 0.5
        if best is None or rms < best[1]:
            best = (lead, rms)
    return best


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run", type=argparse.FileType())
    ap.add_argument("--lead", type=float, default=15.0)
    ap.add_argument("--fit", action="store_true", help="print only the best-fit launch distance")
    ap.add_argument("--back", type=int, default=0, help="the wave starts at the body pose this many rows before the fire row")
    ap.add_argument("--split", action="store_true", help="run a multi-frame row as one update per 1/60 s")
    args = ap.parse_args()
    run = json.load(args.run)
    rows = run["frames"]
    if args.fit:
        lead, rms = fit_lead(rows, args.split, args.back)
        fired = run["fired_at"]
        print("speed %.1f  best lead %.1f  rms %.3f  peak lift %.3f" % (
            rows[fired]["speed"], lead, rms, max(length(r["offset"]) for r in rows)))
        return 0
    pred = predict(rows, args.lead, args.split, args.back)
    prev, gate_prev = 0.0, 0.0
    print("fired_at %s, speed at fire %.1f" % (run["fired_at"], rows[run["fired_at"]]["speed"]))
    print("%3s %-5s %5s %6s %7s %7s %7s %7s %8s %8s %6s %6s" % (
        "n", "lbl", "age", "amp", "dt", "speed", "lift", "gate", "d_meas", "d_pred", "y_pred", "eye_up"))
    for i, (r, p) in enumerate(zip(rows, pred)):
        lift = length(r["offset"])
        amp, age, dt = r["quake"]["amp"], r["quake"]["age"], r["dt"] or 1 / 60
        d_meas = ""
        if age > 0 and amp > 0:
            raw = lift - max(prev - FALL * dt, 0.0)
            if raw > 1e-3 and lift < amp - 1e-3:
                d_meas = "%.1f" % (RADIUS * math.sqrt(max(0.0, 1 - raw / amp)))
        cam = r.get("camera")
        eye = ""
        if cam:
            try:
                eye = "%.2f" % (cam["eye"][1] - r["pos"][1])
            except (KeyError, TypeError, IndexError):
                eye = ""
        print("%3d %-5s %5.3f %6.2f %7.4f %7.1f %7.3f %7.3f %8s %8s %6s %6s" % (
            i, r["label"][:5], age, amp, dt, r["speed"], lift, r["gate"], d_meas,
            "%.1f" % p[0] if p else "", "%.2f" % p[2] if p else "", eye))
        prev = lift
    return 0


if __name__ == "__main__":
    sys.exit(main())
