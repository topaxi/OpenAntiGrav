---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-10
summary: "Aim scales with difficulty and mods set it ([ai-aim]); open: the per-level hit ladder separates only at its ends, patience is the lever"
size: S (30)
difficulty: medium (40)
---

# Our AI's aim lean rarely engages

Our driver's aim is per weapon (`oag_ai::Tuning::aim`, `docs/gameplay/ai.md`, "Per
weapon"), scales with `oag_ai::Difficulty` (each level keeps a share of `lead` and `pull`,
`Difficulty::aim_skill`; Elite and Ace untouched; "Aim by difficulty") and a mod sets the values in
`oag-mod.toml`'s `[ai-aim.<weapon>]` (`docs/tools/mods.md`, "AI aim"), hashed into a race
mod's content hash and mounted by a joiner.

## Open

- The per-level ladder of hits per shot separates only Novice from the rest: Novice is
  lowest on both weapons and seed sets (Rocket -87, sd 38, on seeds 48-95), Skilled sits
  inside Ace's nudge, and Elite (the default) aims as measured. The Rocket's gain lives in the trigger waiting (`patience`,
  `lead_miss`), which no level scales, so a Novice still lines its Rocket up for the
  rival's current offset.
- Three default-race thresholds trip when Elite's aim changes (Elite at 0.7 turned them
  red, all green at 1.0): `eliminator_pads_ground_truth`'s steering-for-pads ratio (1.17
  against 1.2), `projectile_tilt_ground_truth::hd_shuriken_rides_the_floor_on_a_bank`
  (20.6 degrees) and `sol_ground_truth::a_field_of_seven_laps_2048_sol_at_elite` (a craft
  respawned 20 times, no flying lap). Fragile race-outcome thresholds; not worked here.

## Next Steps

1. Scale `WeaponAim::patience` with the level's lead share, or widen `lead_miss` below Ace,
   in `Difficulty::aim` (`crates/ai/src/difficulty.rs`) for Skilled and Novice; Elite and Ace
   stay untouched. An Elite change at 0.7 already turned three default-race thresholds red
   (`docs/gameplay/ai.md`, "Aim by difficulty"); any change to Elite reruns those and the Omega
   `arena_beneath_ground_truth` and `sol_ground_truth` (moved by aim changes before) and the `race_ground_truth` lone-craft gate. About 1 hour
   plus the reruns.
2. Re-run the ladder (`docs/gameplay/ai.md`, "Aim by difficulty", the command there) on
   both seed sets and report per shot with d, sd and the nudge. Four rungs need roughly
   ten times the 288 races an arm to resolve one by one; the ends are the claim to hold.
