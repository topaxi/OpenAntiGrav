---
status: measure
titles: [pulse, pure, hd]
updated: 2026-10-21
summary: "After switching to the original's laws: a 06_Track number, Pure turbo scale, a tumble residual, route fallback"
---

# The held deviations are switched to the original's laws: what is left

Every law this project had held back from the original's runs the original's since 2026-10-21
("Original shall always be the default"): Pure's bank-to-yaw `50` and world-axis inertia, the
magstrip escape on Pulse and HD, the Zone turbo add. Evidence:
[pure-physics.md](../../docs/physics/pure-physics.md),
[airborne-ground-truth.md](../../docs/physics/airborne-ground-truth.md),
[hover-four-point.md](../../docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md). What is left:

## Open

- **`06_Track` RAPIER**: three of the row's 45 runs find no share that laps (a slow share stalls
  in the 1196-1200 gap); `14_Track` PHANTOM laps 1.6 s slower on a lower share with no less
  contact; route plans keep the unchecked fallback
  ([ai.md](../../docs/gameplay/ai.md#the-fallback-plan-is-verified-2026-10-21)). A same-input number
  on the crest is also open.
- **Pure scales its turbo add by `craft+0x288` while it is below `1.0`** (`0x0892f568`), on both
  engine branches; the field is unread and ours adds the full turbo on Pure.
- **Pure**: an Ace grinding tail after the switch (two seeds at one torque, `2175` and `1617` wall
  ticks; the old base had one at `1099`).
- **A tumbling Pulse craft (`2` to `8` rad/s) fits neither inertia frame**: on the placed drops
  (`data/traces/talons-pitch-*.csv`) the yaw residual is about `2.5` rad/s² rms in both frames
  and is larger on the faster rows; unexplained (candidates: the gyroscopic term ours omits, a
  rate clamp, the damping's form). Only reachable off a placement kick or a hard crash; not
  chased.
- **HD's escape off a wall was not seen live**: 247 probe hits, all floors. The class numbering
  (`0` wall, `2` reset) is read off two uses, not HD's loader.

## Next Steps

1. Replay the captured `held` stream on the `06_Track` crest through ours
   (`psp-magstrip-escape.py` writes it per tick). About 2 hours.
2. Pure `craft+0x288`: find its writers in Pure's image (`psp-relocate.py`) and watch it across
   a Turbo in PPSSPP Pure. About an hour once a Pure state exists.
3. The tumble term: step `crest_pitch_pose_walk.rs` on `talons-pitch-down-24-s1.csv`'s first
   twenty rows with each angular term zeroed in turn (damping, the gyroscopic `omega x I omega`
   ours omits) and see which one closes the yaw residual. About 2 hours.
4. The verified fallback for route plans (`hull_plans_for`'s routes still follow the reference's
   route unchecked), and a share that clears `06_Track`'s short gap. Start from
   `crates/raceplay/tests/ai_contact_where.rs`. About half a day.
