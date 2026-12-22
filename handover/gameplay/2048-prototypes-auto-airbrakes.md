---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-22
summary: "auto_airbrakes is 10% airbrake at full stick, person only, on seven craft; wire it. Piranha's AI needs a driver that turns on airbrakes"
size: S (75)
difficulty: easy (70)
categories: [gameplay]
---

# 2048's auto airbrakes and auto thrust

## Open

- **The law is read, not wired** (confidence 84, static):
  [prototype-abilities.md](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md),
  "`auto_airbrakes` and `auto_thrust`". Seven craft author `auto_airbrakes="10"`: craft `2` of all five
  2048 teams, and the AG Systems and Piranha prototypes. Piranha's prototype alone authors `auto_thrust`.
- **It will not make Piranha's prototype finish under our AI.** The original gives an AI neither ability,
  and a tenth of an airbrake turns that craft 3.8 degrees in 45 ticks against 2.3 without. A full airbrake
  turns it 17.9. Piranha's is unfinished in 51 of 52 AI runs and stays in `prototypes_not_drawn`
  (`crates/2048/src/race.rs`) until the driver steers with its airbrakes.
- AG Systems' prototype sticks in four of 52 runs; the cause is untested and unlikely to be this.
- The Feisar and Auricom prototypes finish but usually place last (6.4 and 6.7 of 7 at VENOM); not tuned.
- On `sol` the Feisar, Qirex and Auricom craft `1` do not finish either (about 160 respawns): the driver's
  problem there, not the prototypes'.
- Omega ships the same seven files and the same law, so the reader and the rule serve both. Its
  `ERA_2048_ROSTER` declares no `prototype_craft`, so no Racebox race there draws one.

## Decide first

- **Does our AI get the two abilities?** The original's does not. Our AI flying on the player's rules
  argues for it, and it would be a choice, not a measurement. It moves the AI hashes of craft `2`.
- **The ramp.** The original's airbrake state hunts around a target of 10 (mean 12.5 at 60 updates a
  second); `oag_physics::controls::ramp` holds 10.0. Recommended: keep ours. Changing the ramp moves every
  craft with a partial airbrake, analogue triggers included.
- **The stick.** The original takes the raw stick, and the d-pad gets nothing. Our
  `InputSnapshot::stick_x` has a deadzone and carries d-pad and keyboard too, so keyboard players would get
  the ability unless the two are told apart.

## Next Steps

1. `crates/tables/src/handling.rs`: read both beside `regenerate_health` (`<BespokeStats>`'s
   `<Airbrakes auto_airbrakes>`, clamped to `0..=100`, and `<Misc auto_thrust>`), and extend the census in
   `two_title_2048_sources_ground_truth.rs`: seven and one, on 2048 and Omega.
2. Carry them on the craft beside `regenerate_health` in `oag_weapons::armament`.
3. Apply them in `RaceSim::player_controls` (`crates/raceplay/src/player_step.rs`) on the person's branch,
   straight after `ship_controls`: thrust `1.0`; and with both airbrakes exactly `0`, the steered side gets
   `stick_x.abs() * auto_airbrakes / 100`. The finish cap, the Disruptor and the countdown gate stay after it.
4. Check the start boost reads the same controls: with `auto_thrust` the original should grade a stall
   (inferred, 65).
5. Tests: full stick gives `0.1` on that side only; any held airbrake switches it off; a flown-for-the-player
   craft gets neither. State hashes of every craft but the seven stay unchanged.
6. **A second lane, in `oag-ai`:** a driver that turns on the airbrakes for a craft whose `Turning` is this
   low. Accept it when Piranha finishes in `ai_2048_prototype_board`; then empty `prototypes_not_drawn`.
   The comment there and `docs/gameplay/ai.md` blame the unread attributes and need the new cause.
