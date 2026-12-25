#!/usr/bin/env python3
"""Compare Eliminators stage by stage: pickups, shots, hits, shield lost, kills.

Reads event logs of one or more groups and prints one column per group, each figure the
median over its races (quartiles where they matter). Two formats, told apart per file:

- the original's, `scripts/psp-eliminator-log.py` against a running PPSSPP;
- this engine's, `OAG_ELIM_LOG=DIR` on `ai_head_to_head_board::eliminator_original` or
  `eliminator_ours` (`crates/raceplay/tests/ai_head_to_head_board.rs`).

    python3 scripts/eliminator-chain.py original=orig/med-*.jsonl ours=ours/original-*.jsonl

Every per-minute figure is over the seven opponents together. The parked player is
counted as a victim and never as a shooter. `docs/gameplay/race-modes.md`, "The chain
from pad to kill, against the original".
"""

import bisect
import glob
import json
import statistics
import sys

WEAPONS = {
    0: "Rocket", 1: "Missile", 2: "Quake", 3: "Cannon", 4: "Turbo", 5: "Shield", 6: "Autopilot",
    7: "Plasma", 8: "Mine", 9: "Bomb", 10: "LeachBeam", 11: "Repulser", 12: "Shuriken",
}  # fmt: skip
SOURCES = ("wall", "craft", "weapon")


class Race:
    """One race in one shape: times in seconds from the release."""

    def __init__(self):
        self.grants, self.spends, self.damage, self.kills, self.deaths = [], [], [], [], []
        self.field = []  # (t, [(shield, racing, distance, speed, holds)])
        self.end, self.finished, self.player, self.length = 0.0, False, 0, 0.0


def from_ours(rows):
    race = Race()
    race.length = rows[0]["track_len"]
    for row in rows[1:]:
        kind, value = next(iter(row.items()))
        if kind == "grant":
            race.grants.append(tuple(value))
        elif kind == "spend":
            race.spends.append(tuple(value))
        elif kind == "dmg":
            race.damage.append(tuple(value[:5]) + (None,))
        elif kind == "kill":
            race.kills.append(tuple(value))
        elif kind == "down" and value[2]:
            race.deaths.append(tuple(value[:2]))
        elif kind == "t":
            race.field.append((value, [tuple(c) for c in row["field"]]))
    counts = {}
    for _, slot in race.kills:
        counts[slot] = counts.get(slot, 0) + 1
    race.finished = max(counts.values(), default=0) >= 5
    race.end = race.kills[-1][0] if race.finished else race.field[-1][0]
    return race


def from_original(rows):
    race = Race()
    race.player = rows[0]["kind"].index(0)
    race.length = rows[0]["track_len"]
    racing = [r for r in rows if r.get("st") == 2]
    count = len(racing[0]["c"])
    held = [-1] * count
    kills = [0] * count
    state = [1] * count
    clocks, times = [], []
    # `mode+0x7c0` runs through the race; the craft clock the damage log carries is mapped onto it.
    for row in racing:
        t = row["t"]
        clocks.append(row["c"][0][12])
        times.append(t)
        for slot, craft in enumerate(row["c"]):
            if craft[7] != held[slot]:
                if held[slot] != -1:
                    race.spends.append((t, slot, WEAPONS[held[slot]]))
                if craft[7] != -1:
                    race.grants.append((t, slot, WEAPONS[craft[7]]))
                held[slot] = craft[7]
            for _ in range(craft[3] - kills[slot]):
                race.kills.append((t, slot))
            kills[slot] = craft[3]
            if state[slot] in (1, 3) and craft[1] not in (1, 3):
                race.deaths.append((t, slot))
            state[slot] = craft[1]
        race.field.append(
            (t, [(c[0], c[1] == 1, c[4], sum(v * v for v in c[11]) ** 0.5, c[7] != -1) for c in row["c"]])
        )
    last = [r for r in rows if "c" in r][-1]
    if last["st"] == 3:
        race.finished = max(c[3] for c in last["c"]) >= 5
        for slot, craft in enumerate(last["c"]):
            race.kills += [(times[-1], slot)] * (craft[3] - kills[slot])
    race.end = times[-1]
    for row in rows:
        if "dmg" not in row:
            continue
        victim, amount, source, _, shield, status, by, clock, kind = row["dmg"]
        amount, clock = float(amount), float(clock)
        if int(status) not in (1, 3):
            continue
        at = times[min(bisect.bisect_left(clocks, clock), len(times) - 1)]
        taken = min(amount, max(float(shield), 0.0))
        race.damage.append((at, int(victim), taken, int(source), int(by), int(kind)))
    return race


def load(path):
    with open(path) as f:
        rows = [json.loads(line) for line in f]
    return from_original(rows) if "heap" in rows[0] else from_ours(rows)


def gaps(race):
    """Nearest racing craft ahead of each racing opponent, along the lap, per sample."""
    out = []
    step = max(1, len(race.field) // 400)
    for _, field in race.field[::step]:
        for slot, craft in enumerate(field):
            if slot == race.player or not craft[1]:
                continue
            ahead = [
                (other[2] - craft[2]) % race.length
                for o, other in enumerate(field)
                if o != slot and other[1]
            ]
            if ahead:
                out.append(min(ahead))
    return out


def holds(race):
    """Seconds each opponent weapon was held before it was spent, by weapon."""
    open_at, out = {}, {}
    events = [(t, 1, slot, w) for t, slot, w in race.grants] + [(t, 0, slot, w) for t, slot, w in race.spends]
    for t, granted, slot, weapon in sorted(events):
        if slot == race.player:
            continue
        if granted:
            open_at[slot] = t
        elif slot in open_at:
            out.setdefault(weapon, []).append(t - open_at.pop(slot))
    return out


def figures(race):
    minutes = race.end / 60.0
    out = {"seconds to five": race.end if race.finished else float("inf"), "race minutes": minutes}
    crafts = [s for s in range(len(race.field[0][1])) if s != race.player]
    out["kills a minute"] = len(race.kills) / minutes
    out["opponent deaths a minute"] = sum(s != race.player for _, s in race.deaths) / minutes
    grants = [g for g in race.grants if g[1] != race.player]
    spends = [s for s in race.spends if s[1] != race.player]
    out["pickups a minute"] = len(grants) / minutes
    out["weapons spent a minute"] = len(spends) / minutes
    samples = [c for _, field in race.field for s, c in enumerate(field) if s in crafts and c[1]]
    out["holding a weapon, share of time"] = sum(bool(c[4]) for c in samples) / len(samples)
    out["mean speed, opponents"] = statistics.fmean(c[3] for c in samples)
    out["mean shield, opponents"] = statistics.fmean(c[0] for c in samples)
    for source, name in enumerate(SOURCES):
        hurt = [d for d in race.damage if d[3] == source and d[1] != race.player]
        out[f"shield lost to {name} a minute, opponents"] = sum(d[2] for d in hurt) / minutes
    weapon = [d for d in race.damage if d[3] == 2]
    out["weapon shield a minute, everybody"] = sum(d[2] for d in weapon) / minutes
    mine = [d for d in weapon if d[1] == race.player]
    out["player: weapon hits a minute"] = len({(round(d[0], 1), d[4]) for d in mine}) / minutes
    out["player: weapon shield a minute"] = sum(d[2] for d in mine) / minutes
    out["player: eliminated a minute"] = sum(s == race.player for _, s in race.deaths) / minutes
    out["weapon shield per weapon spent"] = sum(d[2] for d in weapon) / max(len(spends), 1)
    ahead = gaps(race)
    out["nearest craft ahead, median units"] = statistics.median(ahead)
    out["somebody inside 100 ahead, share"] = sum(g < 100 for g in ahead) / len(ahead)
    out["somebody inside 300 ahead, share"] = sum(g < 300 for g in ahead) / len(ahead)
    held = holds(race)
    for name in sorted(set(WEAPONS.values())):
        out[f"spent a minute: {name}"] = sum(s[2] == name for s in spends) / minutes
        if name in held:
            out[f"held before spent, s: {name}"] = statistics.fmean(held[name])
    for number, name in WEAPONS.items():
        by_kind = [d[2] for d in weapon if d[5] == number]
        if by_kind:
            out[f"weapon shield a minute, tag {number}"] = sum(by_kind) / minutes
    return out


def main():
    groups = {}
    for arg in sys.argv[1:]:
        name, _, pattern = arg.partition("=")
        groups[name] = [figures(load(p)) for p in sorted(glob.glob(pattern))]
    keys = []
    for rows in groups.values():
        for row in rows:
            keys += [k for k in row if k not in keys]
    keys.sort(key=lambda key: key.startswith(("spent a", "held before", "weapon shield a minute, tag")))
    print("| Figure | " + " | ".join(f"{n} ({len(r)} races)" for n, r in groups.items()) + " |")
    print("| --- |" + " --- |" * len(groups))
    for key in keys:
        cells = []
        for rows in groups.values():
            got = sorted(r.get(key, 0.0) for r in rows)
            if not got:
                cells.append("-")
                continue
            low, mid, high = got[len(got) // 4], statistics.median(got), got[(3 * len(got)) // 4]
            cells.append(f"{mid:.2f} ({low:.2f} to {high:.2f})")
        print(f"| {key} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
