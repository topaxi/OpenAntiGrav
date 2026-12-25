---
status: measure
titles: [pulse]
updated: 2026-10-26
summary: "Quake slowdown depth and decay unattributed; take a clean-straight capture before touching oag_physics::slowdown"
---

# Why a Quake hit feels stronger on the original: what differs, measured

A Quake hit was captured on PPSSPP and compared per frame with ours, after the report that it
feels stronger on the original. The camera shake, sparks, flash, picture, damage and cues match,
and no FOV or HUD shake exists for a Quake. Evidence and method:
[cannon-quake-leachbeam.md](../../docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md)
(the two 2026-10-26 sections); original-side tool `scripts/psp-quake-hit.py`.

## Open

1. **The slowdown's depth and decay: open, unattributed.** The first original reading (112.3 units/s
   at the hit to 57.0 at +76, then +1.3 a frame; thrust word 0 for 78 frames) against ours (110.5
   to 62.6, +1.0 a frame; both timers 1.28 at +1 and 0 at +79) differs, and the decel laws differ
   (`0.0077 v + 1.7e-5 v^2` against `0.0007 v + 8.1e-5 v^2`). **But the save state has the
   Autopilot running**, so the original's craft was steering and airbraking throughout and the
   reading is not a physics reference (an Autopilot run never is). Next measurement: clear the bit
   (`scripts/psp-quake-hit.py --no-autopilot`) on a stretch of straight road at least 1.5 s long;
   this state's straight ends 5 frames after the hit, so use a state made on a long straight, or a
   shooter near enough that the hit lands in the first 10 rows. Ours: `--pilot-assist off`, the
   same hold, a counterfactual run with nothing fired on both sides. Ours: `--force-quake TICK:SLOT`
   launches the rival's wave with its bump on the player (`SimRace::force_quake`); a shooter further
   behind needs the same launch at `progress - distance`, and `--trace-out` logs the speed and timers.

Smaller, not worth a lane alone:

- The hover dip under the slowdown's sink: ours peaks 0.3 deeper (-1.20 against -0.88), inside the
  noise of an Autopilot-flown reading; re-read with the slowdown.
- The flash's edge point `A` (ours `left`, 30 units from the eye at the hit; the original's reads
  46): `Quake_SampleSpan`'s two points, which is `A`, is unread.
- Every contact shakes the original's whole HUD and the FOV (`Hud_Update`, 15 frames, peaks of
  21 to 95 pixels); ours has neither. A contact gap, not a Quake one: the writer of `entity+0x80`
  is unnamed.
- **`.COLLISIONS` on a weapon hit outside Pulse.** Every executable names the cue (Pure once, HD
  once, reached through a data pointer at `0x008a8e34`, 2048 twice), but the weapon-hit call site is unread
  on all three, and the hit sparks it rides are unwired there too (Pure's `Ship_Damage` branch, HD's
  `Cannon_ApplyCraftHit` kind 1 spark, 2048's own). Wire the cue with each title's sparks.
- **The static outside Pulse** is settled: Pure inherits Pulse's (its disc ships the same noise), HD,
  2048 and Omega draw none. Pure's `Ship_Damage` is unread, so a read could still change Pure's rule.
- **The two choices the wiring made without a measurement**: the noise is sampled linearly, and the
  static draws before the screen flash inside their shared layer `0x4f000000` (order unread).

## Next Steps

1. The slowdown: a clean-straight capture, then compare the decel law before touching
   `oag_physics::slowdown`.
