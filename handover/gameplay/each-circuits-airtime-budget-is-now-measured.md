---
status: blocked-maintainer
titles: [pulse]
updated: 2026-12-25
summary: "Should roll_caution or roll_airtime differ per circuit? The measured airtime table is in ai.md"
---

# Per-circuit roll tuning for this project's driver

The airtime a craft gets on each circuit is measured
([ai.md](../../docs/gameplay/ai.md#airtime-per-circuit-2026-09-07)): Moa Therma and `13_Track`
offer no roll at all, `25_Track` clears every tier. No roll axis (`roll_caution`, `roll_airtime`,
`roll_chance`, `roll_floor`) was tuned. The original's opponents never roll, so this only affects
this project's driver.

## Open

- Whether `roll_caution`/`roll_airtime` should differ per circuit or direction (a decision).
- Borderline rows: `17_Track`, `05_Track` Novice and the `AGGRESSIVE`, `PASSIVE` and `SHY` pilots
  are unmeasured cleanly.

## Next Steps

1. Decide the per-circuit question; if yes, design against `25_Track` and Moa Therma as the two
   ends.
