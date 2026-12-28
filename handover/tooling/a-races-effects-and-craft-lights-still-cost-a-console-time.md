---
status: measure
titles: [pulse, pure]
updated: 2026-12-28
summary: "The effects are cheaper in the PSP model; the consoles' own times and the craft lights' curve search are open"
size: S (40)
difficulty: easy (40)
---

# A race's effects and craft lights still cost a console time

Particles are culled by emitter before they are laid out, hull matrices are looked up only for the
craft that need one, and each port takes a particle's quad straight into its own vertices
(`oag_fx::psys`, the `Sink`). In `psp-model` the effects of a picture fell from 536, 576 and 648 us
to about 360, 445 and 460 (07_Track, 03_Track, 16_Track with weapons). The model has no figure for
the 3DS and ranks only: a console proves.

## Open

- The times on a real PSP and a real New 3DS. The aim is a race with weapons as fast as one
  without effects.
- The ports' own vertices (the last of the three) show no gain in the PSP model. If the 3DS shows
  none either, the generic `Sink` is not worth its code.
- Craft lights take 0.30 to 0.32 ms a picture in the model. `Course::light_scale_at`
  (`crates/race/src/course.rs`) is 0.12 of it: a search in two times 24 steps, about 96 points of
  the curve for each craft and picture. Passing over far lights by distance and switching the
  lighting only where it changes were measured and dropped (0.01 to 0.04 ms).

## Next Steps

1. Run a race of `07_Track`, `03_Track` and `16_Track` on both consoles and compare the work mean
   with a build from before the change.
2. Give `light_scale_at` a search that needs fewer points and gives the same bytes; prove it with
   `crates/raceplay/tests/hull_light_scale_ground_truth.rs` and `psp-model`
   (`ports/psp/README.md`).
