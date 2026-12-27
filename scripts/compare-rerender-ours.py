#!/usr/bin/env python3
"""Re-render only OUR side of every comparison pair, leaving each original untouched.

    just compare-rerender-ours [--only <substring>] [--no-build] [--jobs N] [DIR]   # DIR default data/reference/compare-page

No emulator runs. Each pair's `pair.json` records the exact `oag-game` flags that drew `ours.png` (`ours.flags`), and
the pose, camera, field and clock in those flags were read out of the original's RAM when `theirs.png` was captured.
Since `theirs.png` is kept, those recorded values are still the ones that match it, so this is the one place a stored
pose is reused (`compare-rerender` re-reads it because it re-captures the original too).

Per pair: every input file (`--pose-from`, `--field-from`, `--input-script`) and every recorded path under a lane's
scratch directory (`{scratch}/.../trace.csv`) or a reaped worktree is read from the file of the same name in the pair
directory (`compare_env.resolve_input_flags`, the rule `check-pair-provenance` applies); a pair whose input is not there is
skipped and named. The current `oag-game` (built first, the dev profile the pair scripts use) renders into a temporary file with
a private settings directory written from the pair's profile; on success `ours.png`, `side.png`, `ours.binary`,
`ours.rendered_at`, `overlap` and the environment are replaced, and the old overlap is kept as `previous_ours`. The
original's fields, provenance and checks are not touched. Then the page manifests are rewritten from the pairs they
already list and the page is rebuilt.

Pairs render `--jobs` at a time (default 3, each its own `oag-game` process); results print in pair order, with one
status line on a terminal naming the pairs still running.

`--regressions` adds, per title, the best places and every place worse than the picture it replaced, and exits 2 when
one is worse by more than 1.0 mean grey (`docs/tools/compare-page.md`, "What got worse").
"""

import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
from concurrent.futures import ThreadPoolExecutor
import tomllib
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import oag_tmp  # noqa: E402

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import compare_env as ce  # noqa: E402
import compare_menu as cm  # noqa: E402
import pcsx2_state  # noqa: E402
import tour_rerender  # noqa: E402

BINARY = ROOT / "target/debug/oag-game"


def raced_without_weapons(rec, pair_dir):
    """Whether a pair is a 2048 circuit tour, whose original is a campaign event with NO WEAPONS: its pads are not
    drawn, and ours' flags name no event to take that from."""
    return rec["profile"].startswith("2048") and "tours" in pair_dir.parts


def hd_flame_clock_flags(rec, flags):
    """`flags` with `--flame-clock` added for an HD pair that recorded the frame context clock (`original.flame_clock_s`),
    so ours' flame draws at the original's noise phase; a record without one, or flags that carry one, are left alone."""
    flame = (rec.get("original") or {}).get("flame_clock_s")
    if rec["profile"] != "hd-fury" or "--flame-clock" in flags or flame is None:
        return flags
    return flags + ["--flame-clock", "%.4f" % ce.flame_pin(flame)]


def ps2_world_clock_flags(rec, flags):
    """`flags` with `--world-clock-offset` added for a Pulse PS2 grid pair recorded without it.

    A PS2 pair's animated surfaces (Orcus' neon strips cycle magenta, cyan, yellow) run on the original's world clock, not on ours' tick count; the
    value comes from the state file and the grab bracket (`docs/tools/compare-page.md`, "The Orcus neon strips are the world animation clock").
    Mutates `rec["ours"]` to record it."""
    if rec["profile"] != "pulse-ps2" or "--world-clock-offset" in flags:
        return flags
    offset = pcsx2_state.record_world_clock_offset(rec, ROOT)
    if offset is None:
        return flags
    rec["ours"]["world_clock_offset_s"] = offset
    return flags + ["--world-clock-offset", "%.3f" % offset]


def pure_advert_seed_flags(rec, flags):
    """`flags` with `--advert-seed` added for a Pure pair whose record holds the original's seed
    (`original.advert_seed`, `scripts/pure-advert-seeds.py`), so ours draws the adverts the original's pool held."""
    seed = (rec.get("original") or {}).get("advert_seed")
    if rec["profile"] != "pure-psp" or "--advert-seed" in flags or seed is None:
        return flags
    return flags + ["--advert-seed", seed]


def settled_2048_menu_flags(rec, flags):
    """2048's Home and Game Mode stills in older records were taken on the tick the screen is entered (`--ticks`
    counts from boot), before the widgets' entry fades: run past it, as `vita3k-2048-menu-pair.py` records them now."""
    if rec.get("profile") != "2048" or rec.get("kind") != "menu" or "--until" not in flags:
        return flags
    if flags[flags.index("--until") + 1] not in ("Home", "GameModeChoice"):
        return flags
    flags = list(flags)
    if "--press-until-reached" not in flags:
        flags.append("--press-until-reached")
    if "--ticks" in flags:
        flags[flags.index("--ticks") + 1] = "490"
    else:
        flags += ["--ticks", "490"]
    return flags


def zone_stage_flags(rec, flags):
    """`flags` with `--zone-stage` for a 2048 Zone pair recorded without it: at tick 0 an unpinned stage is the commit frame of
    the stage sweep, a white-out. `None` when the record names no stage either (`original.zone.stage_pinned`)."""
    zone = (rec.get("original") or {}).get("zone")
    if rec.get("profile") != "2048" or not zone or "--zone-stage" in flags:
        return flags
    stage = zone.get("stage_pinned")
    return None if stage is None else flags + ["--zone-stage", str(stage)]


def rerender(pj, binary):
    rec = json.loads(pj.read_text())
    pair_dir = pj.parent
    if rec.get("refused"):
        return "skipped: refused pair"
    flags = (rec.get("ours") or {}).get("flags")
    if not flags:
        return "skipped: no recorded ours.flags"
    ce.ensure_detonator_inputs(rec, pair_dir)
    # Pairs recorded with their own `--screenshot <path>` would meet the one appended below twice (a clap error).
    while "--screenshot" in flags:
        at = flags.index("--screenshot")
        del flags[at:at + 2]
    flags, problems = ce.resolve_input_flags(rec, flags, pair_dir)
    # The HD and PS2 pair scripts record the run length beside the flags (`ours.ticks`), not in them; without it the
    # frame is tick 0 (a clock of 0.00.0, no GO board).
    if "--ticks" not in flags and rec["ours"].get("ticks") is not None:
        flags += ["--ticks", str(rec["ours"]["ticks"])]
    # Pairs recorded before `--no-hull-shake` existed drew no shake; keep it that way (`compare_env.ours_flags`).
    if "--no-hull-shake" not in flags:
        flags += ["--no-hull-shake"]
    if problems:
        return "skipped: " + "; ".join(problems)
    # A race shot (`--field-from`, drawn at tick 0) runs ours' animation on the offset alone: the original's own mesh
    # clock, its offset over the HUD clock plus the HUD clock. Pairs recorded before 2026-10-26 carry
    # `offset - GO_TICK / 60`, 43 s short on `pulse-psp-race/talons-alongside` (the left wall's neon strips dark).
    orig = rec.get("original") or {}
    if "--field-from" in flags and "--world-clock-offset" in flags and orig.get("world_clock_offset_s") is not None \
            and orig.get("race_clock_s") is not None and rec["profile"] == "pulse-psp":
        flags[flags.index("--world-clock-offset") + 1] = "%.3f" % (orig["world_clock_offset_s"] + orig["race_clock_s"])
    flags = ps2_world_clock_flags(rec, flags)
    flags = pure_advert_seed_flags(rec, flags)
    # A Detonator pair holds ours' craft at rest (`--pose-hold-ticks`), where the cannon gauge's speed gate never opens and the
    # gauge stays the bind's red; pairs recorded before `--detonator-gauge-speed` carry the original's speed in `ship.vel`.
    vel = (orig.get("ship") or {}).get("vel")
    if "--pose-hold-ticks" in flags and "--detonator-gauge-speed" not in flags and vel:
        flags += ["--detonator-gauge-speed", "%.3f" % sum(c * c for c in vel) ** 0.5]
    # Any pair whose record holds the offset it was made with (`ours.world_clock_offset_s`) but whose flags lost it keeps the
    # original's scenery phase on a re-render.
    recorded = (rec.get("ours") or {}).get("world_clock_offset_s")
    if recorded is not None and "--world-clock-offset" not in flags:
        flags += ["--world-clock-offset", "%.3f" % recorded]
    # A race shot's pickup row (the running Autopilot's icon and countdown): pairs recorded before 2026-10-26 draw none.
    # The countdown is the timer the pair script read at the stop (`autopilot_timer_at_stop_s`); it runs when the
    # newer `held_pickup.autopilot_running` says so or, in an older record, the provenance's `autopilot.armed`.
    held = orig.get("held_pickup") or {}
    running = held.get("autopilot_running", ((orig.get("provenance") or {}).get("autopilot") or {}).get("armed"))
    timer = orig.get("autopilot_timer_at_stop_s")
    if "--hud-state" in flags and "--hud-autopilot" not in flags and rec["profile"] == "pulse-psp" and running \
            and timer is not None and 0.0 < timer <= 600.0:
        flags += ["--hud-autopilot", "%.4f" % timer]
    # A held pickup (`original.held_pickup.held_word`, `record+0x1bc`) other than the running Autopilot: its backdrop and icon
    # are the readout's, so a pair whose record names one but whose flags lack it keeps the row on a re-render.
    if "--hud-state" in flags and "--hud-pickup" not in flags and rec["profile"] == "pulse-psp" and not running:
        flags += ce.held_pickup_flags(held.get("held_word"))
    # The shield bar's post-hit flash (`original.hud.shield_flash_s`): the bar is forced red while it runs, whatever the pool.
    if "--hud-state" in flags and "--hud-shield-flash" not in flags and rec["profile"] == "pulse-psp":
        flags += ce.shield_flash_flags(orig.get("hud"))
    # An HD pair's gantry pin is the RAM time less the presented lag (`ce.gantry_pin`); pairs made before 2026-10-27 pin the raw
    # RAM time, which sits on the GO board's rising edge on Tech de Ra and Modesto Heights.
    lag = (orig.get("presented_lag") or {}).get("hud_clock_ticks")
    if rec["profile"] == "hd-fury" and "--gantry-seconds" in flags and orig.get("gantry_seconds") is not None and lag is not None:
        flags[flags.index("--gantry-seconds") + 1] = "%.6f" % ce.gantry_pin(orig["gantry_seconds"], lag)
    flags = hd_flame_clock_flags(rec, flags)
    flags = settled_2048_menu_flags(rec, flags)
    flags = zone_stage_flags(rec, flags)
    if flags is None:
        return "skipped: a 2048 Zone pair with no recorded stage draws the stage sweep's commit frame"
    flags = ce.recorded_mine_volume_flags(rec, flags)
    flags = ce.hud_text_phase_flags(rec, pair_dir, flags)
    flags = ce.ps2_refresh_flags(rec, flags)
    flags = ce.countdown_flags(rec, flags, ce.go_tick())
    flags = ce.detonator_picture_flags(rec, flags, ce.go_tick())
    flags = ce.pure_lag_flags(rec, flags, ce.go_tick())
    plat = ce.recorded_pilot_assist(rec, ce.platform(rec["profile"]))
    flags = ce.profile_anisotropy_flags(flags, plat, rec.get("kind"))
    flags = ce.profile_pilot_assist_flags(flags, plat, rec.get("kind"))
    # Pairs recorded before the profile held the exposure (2048) drew an adapting one; hold it as the profile says.
    if "--hold-exposure" not in flags:
        flags += ce.exposure_hold_flags(plat["ours"])
    # Pairs recorded before the profile carried Pilot Assist (2048, 2026-10-29) drew no indicator, where every original frame
    # of the title draws it; a menu pair has no race to assist.
    if "pilot_assist" in plat["ours"] and "--pilot-assist" not in flags and rec.get("kind") not in ("menu", "loading"):
        flags += ["--pilot-assist", plat["ours"]["pilot_assist"]]
    # The pair scripts record the flags after the disc image (`base[2:]`): the image is the pair's `--image`, else its
    # profile's, the same rule the scripts apply.
    argv = rec.get("argv") or []
    image = argv[argv.index("--image") + 1] if "--image" in argv else str(ce.MAIN / plat["image"])
    with tempfile.TemporaryDirectory(prefix="oag-ours-", dir=oag_tmp.temp_root()) as tmp:
        tmp = Path(tmp)
        # The Safe Area the pair's original ran at (`original.safe_area`) overrides the profile's pin; a pair with none
        # recorded keeps the pin and the record says so. A menu pair's own extras (front-end styling, the race
        # selection a picker highlights) are put back too: without them a picker draws the title's first team.
        safe_area = ce.recorded_safe_area(rec)
        ce.write_ours_settings(plat, tmp / "profile", safe_area)
        if raced_without_weapons(rec, pair_dir):
            tour_rerender.weapons_off(tmp / "profile")
        if rec.get("kind") in ("menu", "loading"):
            style = rec["ours"].get("front_end_style")
            # a pair records prose for a title with no styling choice ("the disc's own"): only HD's two values are a setting
            cm.extra_settings(tmp / "profile", style if style in ("HD", "FURY") else None, rec["ours"].get("race"),
                              locked=rec["ours"].get("unlock_everything") is False, player=rec["ours"].get("player"))
        if "hud_safe_area" in plat["ours"]:
            rec["ours"]["safe_area_basis"] = ("the pair's recorded original value, %d%%" % safe_area if safe_area is not None
                                             else "no value recorded for this pair: the profile's %d%%" % plat["ours"]["hud_safe_area"])
        shot = tmp / "ours.png"
        env = dict(os.environ, **ce.ours_env(tmp / "profile"))
        if rec.get("kind") in ("menu", "loading"):
            # The same rule as `compare_menu.render_ours`: the original's fresh profile holds no downloaded pack.
            (tmp / "no-dlc").mkdir()
            env["OAG_DLC"] = str(tmp / "no-dlc")
        if cm.DRIVE in flags:
            # A menu pair played through our own session (the pause screen): the pair's `ours.drive` is the script.
            at = flags.index(cm.DRIVE)
            line = cm.drive_command(binary, image, [cm.DRIVE, str(pair_dir / "ours.drive")] + flags[at + 2:], shot, tmp)
            done = subprocess.run(line + [f for f in flags[:at]], env=env, cwd=ROOT, capture_output=True, text=True, timeout=900)
            if done.returncode == 0:
                cm.box_down(shot)
        else:
            done = subprocess.run([str(binary), image] + flags + ["--screenshot", str(shot)], env=env, cwd=ROOT,
                                  capture_output=True, text=True, timeout=600)
        if done.returncode != 0 or not shot.exists():
            tail = (done.stderr.strip().splitlines() or ["no output"])[-1]
            return "FAILED (rc %d): %s" % (done.returncode, tail)
        if ce.image_size(shot) != ce.image_size(pair_dir / "theirs.png"):
            return "FAILED: ours is %s, theirs %s" % (ce.image_size(shot), ce.image_size(pair_dir / "theirs.png"))
        if "hud_safe_area" in plat["ours"]:  # the override reached the run: the file the game rewrote still says it
            want = safe_area if safe_area is not None else plat["ours"]["hud_safe_area"]
            got = tomllib.loads(ce.settings_path(tmp / "profile").read_text())["graphics"].get("hud_safe_area")
            if got != want:
                return "FAILED: ours ran with hud_safe_area %r, the pair says %r" % (got, want)
        offset = ce.display_offset_record(rec["profile"], rec.get("kind")) or rec["ours"].get("display_offset")
        if offset:
            offset["pixels"] = ce.apply_display_offset(shot, offset)
            rec["ours"]["display_offset"] = offset
        shutil.move(str(shot), pair_dir / "ours.png")
    subprocess.run(["magick", "montage", pair_dir / "theirs.png", pair_dir / "ours.png", "-tile", "2x1",
                    "-geometry", "+2+2", pair_dir / "side.png"], check=True)
    old = rec.get("overlap") or {}
    rec["previous_ours"] = {"overlap": old, "binary": rec["ours"].get("binary"), "rendered_at": rec["ours"].get("rendered_at")}
    rec["ours"]["flags"] = flags
    if "anisotropy" in (rec["ours"].get("settings_readback") or {}) and rec.get("kind") not in ("menu", "loading"):
        rec["ours"]["settings_readback"]["anisotropy"] = plat["ours"]["anisotropy"]
    rec["ours"]["image"] = image
    rec["ours"]["binary"] = ce.binary_record(binary)
    rec["ours"]["rendered_at"] = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    rec["overlap"] = ce.overlap_score(pair_dir / "theirs.png", pair_dir / "ours.png")
    rec["environment"] = ce.environment_text(plat, rec)
    pj.write_text(json.dumps(rec, indent=2) + "\n")
    return "ok: " + changes(old, rec["overlap"], "%s/%s" % (pair_dir.parent.name, pair_dir.name))


#: `(key, label, format, lower is better)`, in the order printed.
SCORES = (("mean_grey", "mean grey", "%.2f", True), ("rmse", "rmse", "%.3f", True), ("edge_ncc", "edge", "%.2f", False))
COLOUR = (sys.stdout.isatty() and "NO_COLOR" not in os.environ) or bool(os.environ.get("FORCE_COLOR"))
GREEN, RED, DIM, RESET = "\033[32m", "\033[31m", "\033[2m", "\033[0m"
TALLY = {"better": 0, "worse": 0, "same": 0}
TALLY_LOCK = threading.Lock()
#: `(pair, old mean grey, new mean grey)` of every pair that had a previous score, for the closing summary.
MOVES = []
#: A mean grey move smaller than this is reported as small: a frame that differs by a few pixels' worth.
SMALL = 0.5
#: How many of the largest gains and regressions the summary names.
NAMED = 5


def paint(text, code):
    return code + text + RESET if COLOUR else text


def changes(old, new, pair):
    """Each score old -> new, green where it improved, red where it regressed and dim where the printed value did not
    move; the pair is tallied by its mean grey difference and kept for the summary."""
    parts = []
    for key, label, fmt, lower in SCORES:
        if key not in old or key not in new:
            continue
        a, b = fmt % old[key], fmt % new[key]
        verdict = "same" if a == b else "better" if (float(b) < float(a)) == lower else "worse"
        if key == "mean_grey":
            with TALLY_LOCK:
                TALLY[verdict] += 1
                MOVES.append((pair, old[key], new[key]))
        parts.append(paint("%s %s -> %s" % (label, a, b), {"same": DIM, "better": GREEN, "worse": RED}[verdict]))
    return ", ".join(parts) if parts else "no previous scores"


def summary():
    """The closing lines: the tally split by size, the summed mean grey per title and overall, and the largest gains
    and regressions by name, so a run with many small regressions and a few large wins reads as what it is."""
    if not MOVES:
        return []
    deltas = [(new - old, pair) for pair, old, new in MOVES]
    big_better = sum(1 for d, _ in deltas if d <= -SMALL)
    big_worse = sum(1 for d, _ in deltas if d >= SMALL)
    small = sum(1 for d, _ in deltas if 0 < abs(d) < SMALL)
    lines = ["mean grey moves: %s, %s, %s, %s" % (
        paint("%d better by %.1f+" % (big_better, SMALL), GREEN), paint("%d worse by %.1f+" % (big_worse, SMALL), RED),
        "%d within %.1f" % (small, SMALL), paint("%d unchanged" % sum(1 for d, _ in deltas if d == 0), DIM))]
    titles = {}
    for pair, old, new in MOVES:
        t = titles.setdefault(pair.split("/")[0], [0, 0.0, 0.0])
        t[0] += 1
        t[1] += old
        t[2] += new
    net = sum(d for d, _ in deltas)
    lines.append("summed mean grey: %.1f -> %.1f (%s), per title:" % (
        sum(o for _, o, _ in MOVES), sum(n for _, _, n in MOVES), paint("%+.1f" % net, GREEN if net < 0 else RED if net > 0 else DIM)))
    for name, (n, old, new) in sorted(titles.items(), key=lambda kv: kv[1][2] - kv[1][1]):
        if new != old:
            colour = GREEN if new < old else RED
            lines.append("  %-18s %3d pair(s)  %8.2f -> %8.2f  %s" % (name, n, old, new, paint("%+.2f" % (new - old), colour)))
    gains = sorted(d for d in deltas if d[0] <= -SMALL)[:NAMED]
    losses = sorted((d for d in deltas if d[0] >= SMALL), reverse=True)[:NAMED]
    if gains:
        lines.append("largest gains:   " + ", ".join(paint("%s %+.2f" % (p, d), GREEN) for d, p in gains))
    if losses:
        lines.append("largest regressions: " + ", ".join(paint("%s %+.2f" % (p, d), RED) for d, p in losses))
    return lines


def rewrite_manifests(d):
    """Every page manifest in `d`, so no page row keeps a score from before the re-render (a fixed list once left the
    `menus*.toml` rows at their old numbers)."""
    for toml in sorted(d.glob("*.toml")):
        dirs = [str((toml.parent / e["original"]).parent) for e in tomllib.loads(toml.read_text()).get("entry", [])]
        hand_made = [p for p in dirs if not (Path(p) / "pair.json").is_file()]
        if hand_made:
            # A pair with no pair.json has no recorded flags to re-render or metrics to write; rebuilding the
            # manifest from pair.json files would drop it, so the hand-written manifest stays as it is.
            print("kept %s as written: %d pair(s) without pair.json" % (toml.name, len(hand_made)))
            continue
        if dirs:
            ce.manifest(toml, dirs)


def missing_meta(d):
    """The pairs `rewrite_manifests` would refuse for want of a `meta` id and title, so a re-render that cannot end in
    a page stops before it starts rather than after every pair is drawn."""
    missing = []
    for toml in sorted(d.glob("*.toml")):
        dirs = [(toml.parent / e["original"]).parent for e in tomllib.loads(toml.read_text()).get("entry", [])]
        if any(not (p / "pair.json").is_file() for p in dirs):
            continue
        for p in dirs:
            m = json.loads((p / "pair.json").read_text()).get("meta") or {}
            if not m.get("id") or not m.get("title"):
                missing.append(p / "pair.json")
    return sorted(set(missing))


#: `--regressions`: a place worse by more than this is listed, and by more than the second fails the run.
LISTED, FAILING = 0.05, 1.0
#: The best places named per title.
BEST = 4


def regressions(pairs, root):
    """`(lines, worst)`: per title (a tour's is `tours/<title>`), how many places moved either way, the `BEST` best and
    every one worse by more than `LISTED` mean grey, each against the picture it replaced (`previous_ours`); `worst` is
    the largest rise, 0.0 where none rose."""
    titles = {}
    for pj in pairs:
        rec = json.loads(pj.read_text())
        old = ((rec.get("previous_ours") or {}).get("overlap") or {}).get("mean_grey")
        new = (rec.get("overlap") or {}).get("mean_grey")
        if old is None or new is None:
            continue
        place = pj.parent.relative_to(root).parts
        title = "/".join(place[:2]) if place[0] == "tours" else place[0]
        titles.setdefault(title, []).append((new - old, old, new, "/".join(place)))
    lines, worst = [], 0.0
    for title, rows in sorted(titles.items()):
        rows.sort()
        worse = [r for r in rows if r[0] > LISTED]
        lines.append("%s: %d place(s), mean grey %.1f -> %.1f, %d better, %d worse by more than %.2f" % (
            title, len(rows), sum(r[1] for r in rows), sum(r[2] for r in rows),
            sum(r[0] < -LISTED for r in rows), len(worse), LISTED))
        lines += ["  best  %+.2f %.1f -> %.1f %s" % r for r in rows[:BEST] if r[0] < -LISTED]
        lines += [paint("  worse %+.2f %.1f -> %.1f %s" % r, RED) for r in worse]
        worst = max(worst, rows[-1][0])
    return lines, worst


def render_all(pairs, root, jobs):
    """Renders `pairs` `jobs` at a time and prints each result in pair order as soon as every earlier one is in; on a
    terminal one status line below the rows names what is still running. Returns how many were not re-rendered, and the
    pairs that were."""
    live = sys.stdout.isatty()
    names = [str(pj.parent.relative_to(root)) for pj in pairs]
    results, running, cond = {}, set(), threading.Condition()

    def work(i):
        with cond:
            running.add(i)
            cond.notify()
        try:
            result = rerender(pairs[i], BINARY)
        except Exception as e:  # one pair's crash is that pair's row, not the run's end
            result = "FAILED: %s" % e
        with cond:
            running.discard(i)
            results[i] = result
            cond.notify()

    bad, printed, done = 0, 0, []
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for i in range(len(pairs)):
            pool.submit(work, i)
        with cond:
            while printed < len(pairs):
                cond.wait_for(lambda: printed in results or bool(running))
                if live:
                    sys.stdout.write("\r\033[K")
                while printed in results:
                    result = results[printed]
                    bad += not result.startswith(("ok", "skipped: refused"))
                    if result.startswith("ok"):
                        done.append(pairs[printed])
                    if not result.startswith(("ok", "skipped")):
                        result = paint(result, RED)
                    print("%-55s %s" % (names[printed], result))
                    printed += 1
                if live and printed < len(pairs):
                    now = ", ".join(names[i] for i in sorted(running)) or "starting"
                    status = "[%d/%d] %s" % (printed, len(pairs), now)
                    width = shutil.get_terminal_size().columns - 1
                    sys.stdout.write(paint(status[:width], DIM))
                sys.stdout.flush()
                if printed < len(pairs) and printed not in results:
                    cond.wait()
    return bad, done


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("dir", nargs="?", type=Path, default=ROOT / "data/reference/compare-page")
    ap.add_argument("--only", help="substring of the pair directory path")
    ap.add_argument("--no-build", action="store_true", help="use target/debug/oag-game as it is")
    ap.add_argument("--no-page", action="store_true", help="leave the manifests and the page alone")
    ap.add_argument("--jobs", type=int, default=3, choices=range(1, 5), metavar="N",
                    help="pairs rendered at once, 1-4 (default 3)")
    ap.add_argument("--regressions", action="store_true",
                    help="list each title's best places and every one worse than the picture it replaced; exit 2 when "
                         "one is worse by more than %.1f mean grey" % FAILING)
    args = ap.parse_args()
    if not args.no_page:
        missing = missing_meta(args.dir)
        if missing:
            for pj in missing:
                print("%s: no `meta` with an id and a title; the page cannot be rebuilt" % pj, file=sys.stderr)
            sys.exit("%d pair(s) without meta; add it (or pass --no-page) before re-rendering" % len(missing))
    if not args.no_build:
        subprocess.run(["cargo", "build", "-p", "oag-game"], cwd=ROOT, check=True)
    pairs = [pj for pj in sorted(args.dir.rglob("pair.json")) if not args.only or args.only in str(pj.parent)]
    bad, done = render_all(pairs, args.dir, args.jobs)
    if not args.no_page:
        rewrite_manifests(args.dir)
        subprocess.run([sys.executable, str(HERE / "compare-page.py"), str(args.dir), "--out", str(ROOT / "data/compare")], check=True)
    print("%d pair(s), %d not re-rendered; by mean grey: %s, %s, %s" % (
        len(pairs), bad, paint("%d better" % TALLY["better"], GREEN), paint("%d worse" % TALLY["worse"], RED),
        paint("%d same" % TALLY["same"], DIM)))
    for line in summary():
        print(line)
    worst = 0.0
    if args.regressions:
        lines, worst = regressions(done, args.dir)
        for line in lines:
            print(line)
    sys.exit(1 if bad else 2 if worst > FAILING else 0)


if __name__ == "__main__":
    main()
