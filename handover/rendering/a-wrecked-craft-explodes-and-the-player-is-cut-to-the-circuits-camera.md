---
status: measure
titles: [pulse]
updated: 2026-12-28
summary: "Wreck: unmeasured deaths by real weapon or wall, the flag and standings, mode-2 spawn spread, other titles"
categories: [gameplay]
---

# A wrecked craft: what is unmeasured after the wreck, the explosion and the camera landed

Evidence: [ship-wreck-model.md](../../docs/ghidra/functions/psp-pulse-usa/ship-wreck-model.md),
[camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md) ("The destroy camera"),
[wreck-collision.md](../../docs/ghidra/functions/psp-pulse-usa/wreck-collision.md),
[after-the-finish.md](../../docs/gameplay/after-the-finish.md) (the hold, then the results).

## Open

- **A wreck made by a real weapon or wall** was never captured (`scripts/psp-wreck-capture.py`
  calls `Ship_SetState(entity, 4)`).
- **The flag.** What `Race_FinishAllCrafts` does to a wreck at the flag, and whether the standings
  drop a wreck, are derived, not run to the end.
- **Whether a weapon, the AI or a shadow still sees a wreck** (the collider byte is not what they
  read). HD has a per-body enable byte in `Collision_ProcessPairs`, writer not found. 2048 and
  Omega unread.
- **Explosion look, small residuals:** mode-2 emitters (`SHIP_DEBRIS`, `FIRESPIKES`) spread 15-30%
  more than the uniform frame scale gives, the fire holds `1.5x` at frame 180, our slot is about
  25 px off, and the particles lag the ring by about 2.7 frames
  ([particle-system.md](../../docs/ghidra/functions/psp-pulse-usa/particle-system.md)).
- **Other craft-parented effects** (hull collision sparks and others) ride the same 0.75-row matrices
  and still play at frame scale 1.0: probably the same law, unmeasured (same page).
- **Camera.** Ours lets go "when the craft is racing again" (chosen). The ten-second hand-over is
  read, not ported; the station latch and re-pick have their own thread
  ([the-wreck-camera-takes-the-crafts-latched-station.md](the-wreck-camera-takes-the-crafts-latched-station.md)).
  Focus rate `0.4` seen on Venom only (Flash `0.5`, Rapier and Phantom `0.6` read).
- **Under a wreck** our blob shadow, shield shell and absorb overlays still draw as for a hull. The
  wreck's two authored `Trail` nodes were not looked for in the original's frames. `+0x2c` bit
  `0x1000000` appears on the wreck at state 6, unread.
- **Default profile:** the state-5 shake turns the view past the 4 degree field, so the cut frame
  and the shake frames show a white diagonal smear (the motion blur has no history to reset).
- **PS2 Pulse and HD** wrecks and `Ship_SetState` are unread; Zone's `zonewreck.vex` loads but no
  Zone craft was wrecked on the original. Zone's ending stands still with cosmetics only
  (chosen, `after-the-finish.md`).

## Next Steps

1. Wreck a craft with a real weapon or wall on PPSSPP and run a Single Race to the flag with the
   wreck in it (read the standings).
2. Measure the mode-2 spawn spread and what delays the particles behind the ring.
