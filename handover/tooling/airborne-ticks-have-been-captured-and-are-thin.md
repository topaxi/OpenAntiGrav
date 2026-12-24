---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Airborne law leftovers: grip_air has no runtime leg, the weathervane needs a sideslip drop, four census residuals"
---

# Airborne ticks: what is still unmeasured

The record is [airborne-ground-truth.md](../../docs/physics/airborne-ground-truth.md). Two clean-lap
captures (`data/traces/talons-junction-*.csv`) hold 65 airborne ticks, none longer than 14.

## Open

- **`grip_air`** (`crates/physics/src/airbrake.rs`) has no runtime leg. Those ticks cannot fit it
  (the craft is yawing), but a pose walk over the airbrake term can falsify a wrong value.
- **The `-0.3` airborne weathervane.** The placed drops had velocity along the nose, so its yaw term
  is under the residual.
- **Census residuals.** (a) The nose drifts `-6` mrad between the 1584 cage tick and 1594 in a roll
  from 1578. (b) Fort Gale player ramp `1190` tick 58: ours escapes `0.21` off the rear probe after a
  wall hit, the original does not. (c) Magstrip hold at full blend sits a median `+0.034` higher in the
  original (282 rows). (d) Weave run 700, tick 804: the original moves the body `0.053` down on a
  wall-contact row.
- **Air pitch residual** `-0.34` rad/s^2 on the clean lap's ten fully airborne crest rows (`+0.008`
  on the drops). Unattributed.
- `13_Track`, with the clean authored jump, is locked on a fresh profile (`<Unlock Grid="Grid6">`);
  RaceBox offers only `16_Track`, `03_Track`, `18_Track`, and `10_Track` (`Grid0`) is the nearest
  locked one (read 2026-08-26). A drop test makes this matter little.
- The `--reseed 60` crest enters tick 1594 `1.7` units/s fast (accumulated state).

## Next Steps

1. Drop with sideslip: `psp-trace.py --place` with a velocity off the nose (or a write of
   `body+0x140` after the place), stick centred. Ten degrees at 110 units/s is about `0.6` rad/s^2 of
   weathervane yaw. Run through `crates/trace/tests/crest_pitch_pose_walk.rs`
   (`OAG_CREST_TRACE=<csv>`).
2. The 1584 cage tick: `OAG_ROLL_FROM=1578 OAG_ROLL_TO=1612` on the same test, then compare
   `oag_gameplay::cage::pass`'s angular term with `Body_ResolveContact`
   ([collision-cage.md](../../docs/ghidra/functions/psp-pulse-usa/collision-cage.md)). Placed 20 units
   up, a craft was back on the track by tick 0; 9 units flew.
