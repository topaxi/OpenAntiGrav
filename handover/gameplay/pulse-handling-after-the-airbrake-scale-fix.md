---
status: measure
titles: [pulse]
updated: 2026-10-20
summary: "Reference lap odd rows' up-axis residual at ticks 1-5; compare initial_state hover seeding with the original"
---

# Pulse handling after the airbrake scale fix: what is left on the reference lap

The reference lap (`data/traces/talons-junction-clean-lap.csv`, `--script-lead 2`) stays under
5 units of the original over its wall-free window, ticks 0-255 (4.6 at tick 240), pinned by
`lap_window_ground_truth.rs`.

## Open

- **`07_Track` FLASH reads `Died` to `Eliminated`**, a window artefact (a second wreck at tick
  17834, 166 ticks before the cut).
- **A craft that clips `05_Track`'s crest lip is never rescued**: it slides back on a ~60-tick
  cycle for up to 5,000 ticks, never stopped two seconds and never far from the line. A race
  rules gap ([ai.md](../../docs/gameplay/ai.md), "A valley is not a corner" and the text after).
- **A small residual without airbrakes, now the largest one left in the clean
  window.** The one-tick walk (`oag-trace run --reseed 2`, odd rows) shows the
  original decelerating 2-7 units/s^2 more than we do above about 70 units/s
  with no airbrake held, and a constant `-0.75` units/s^2 along the hull's up
  axis on every tick, speed-independent. Neither is localised yet. The up
  residual appearing even at standstill (ticks 1-3) suggests a seeding or
  gravity-frame artefact rather than a force term; check that first.
- **`oag-trace drive` (and so `just scripted-sim`) still takes no pads.**
  `DriveOptions` has no track pad list; only `run` loads one.
- **The swept pad test now exists twice**: `oag_raceplay::pads` and
  `oag_trace::replay::pads`. `oag-trace` cannot depend on the composition root,
  so the shared part (sweep + first containing pad) wants a home both can
  reach, `oag-vex` or `oag-race`.

## Next Steps

1. Run `oag-trace run ... --reseed 2` on the clean lap and read the odd rows'
   up-axis residual at ticks 1-5, where the craft is still; if it is `-0.75`
   there too, compare `initial_state`'s seeding of the hover (`grounded_prev`,
   the landing timers) against a two-tick run from tick 0.
2. Fit the no-airbrake forward residual against `speed^2` and `speed` over
   ticks 36-50 and 83-99 of the clean lap (airbrakes off, wall-free) to see
   whether it is the quadratic drag or the rolling resistance.
3. Give a craft that clips `05_Track`'s crest lip a rescue (see the second open
   bullet). `bend_angle` flattens onto world Y; a past-vertical bank would need
   the line's own frame.
