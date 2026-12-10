---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-10
summary: "Skilled now waits less and takes a wider miss: it separates from Ace per Rocket shot but sits on Novice; the middle rung is open"
size: S (35)
difficulty: medium (40)
---

# Our AI's aim lean rarely engages

Our driver's aim is per weapon (`oag_ai::Tuning::aim`, `docs/gameplay/ai.md`, "Per
weapon"), scales with `oag_ai::Difficulty` (lead, pull, patience and `lead_miss`,
`Difficulty::aim_skill`; Elite and Ace untouched; "Aim by difficulty") and a mod sets the values in
`oag-mod.toml`'s `[ai-aim.<weapon>]` (`docs/tools/mods.md`, "AI aim").

## Open

- Skilled's Rocket per shot (0.493 over 576 Pulse races) sits on Novice's (0.488), not between it
  and Ace's (0.532). Two share sets (half the patience and twice the miss, shipped; a third and
  three times) landed alike. No level separates from Ace in Rocket hits, since a driver that
  waits less shoots more.
- Three default-race thresholds trip when Elite's aim changes (Elite at 0.7 turned them red):
  `eliminator_pads_ground_truth`'s steering-for-pads ratio,
  `projectile_tilt_ground_truth::hd_shuriken_rides_the_floor_on_a_bank` and
  `sol_ground_truth::a_field_of_seven_laps_2048_sol_at_elite`. Fragile race-outcome thresholds.

## Next Steps

1. Try a Skilled closer to Ace (patience share about 0.75, `lead_miss` factor about 1.25) on four
   seed sets (about 1,150 races; the Novice to Ace gap in rate is 0.044 and its sd at 576 races
   0.012, so a true midpoint needs about this many). An arm override tries it without a rebuild
   (`aim=skilled,rocket.patience=2.25,rocket.lead_miss=5`, plus the Cannon's). About 40 minutes
   of sweep; whether four levels need separate hit ladders at all is the maintainer's call.
