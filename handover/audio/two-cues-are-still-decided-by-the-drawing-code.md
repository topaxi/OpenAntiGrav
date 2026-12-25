---
status: ready-to-wire
titles: [pulse, pure, hd, omega, 2048]
updated: 2026-12-25
summary: "Weapon-hit Collision and LeachEnergy are raised by raceplay's view, so a console build is silent on both"
---

# Two cues are still decided by the drawing code

A race built without `oag-raceplay`'s `view` (the consoles) raises every cue a race with it
does, except these two. `scripts/check-cue-parity.sh` names them as `OPEN` and fails once
either stops differing.

## Open

- **Weapon-hit `Cue::Collision`** (`hit_sparks.rs`, `fire`): gated by the per-locator
  cooldown `hit_sparks.cooldown[slot][node]` and `draws()`, on a locator that
  `hit_sparks.rng` picks from the hull's `Ship Collision Fx` anchors. All of it is
  `RaceView`'s, and the anchors are loaded with the hull model.
- **`Cue::LeachEnergy`** (`weapons/visuals.rs`): raised when `oag_fx::beam::Ribbon::advance`
  returns `pulsed`, which is its cursor at zero: the tick counter over a segment count from
  the two craft's distance, no randomness. The cue's point is `Ribbon::energy_point` over
  the spline. `leach_beam_rng` feeds the ribbon's amplitudes only.

## Next Steps

1. LeachEnergy: move the counter and cursor into a small struct beside `SimRace` that the
   ribbon reads; the drawn picture should not change (compare a capture).
2. Collision: decide whether the locator list and its pick can live beside `SimRace` without
   changing which locator throws the sparks. Do not substitute a simpler rule on the consoles.
3. Remove each from `OPEN` in the script.
