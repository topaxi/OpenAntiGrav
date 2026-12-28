---
status: measure
titles: [pulse, pure]
updated: 2026-12-28
summary: "With weapons a real PSP draws 53.4 pictures a second on 16_Track, without effects 58.0; the craft's exhausts are the largest rest on both consoles"
size: S (40)
difficulty: easy (40)
---

# A race's effects and craft lights still cost a console time

Particles are culled by emitter before they are laid out, hull matrices are looked up only for the
craft that need one, and each port takes a particle's quad straight into its own vertices
(`oag_fx::psys`, the `Sink`). The flight's track panel is laid out once
([figures](../../docs/architecture/console-targets.md#draw-code-per-console)).

Real PSP, `16_Track` with weapons, autopilot, builds run in turn, every race ending at tick 7583
with the same state hash:

| Build | Pictures a second |
| --- | --- |
| before | 51.2, 51.1, 51.3, 51.2 |
| culling and hull matrices | 53.0 in four races |
| and the port's own vertices | 53.3, 53.5 |
| before, no effects or exhausts drawn (`nofx`) | 58.0, 58.1 |

Real New 3DS, upper screens pixel-identical: laying the effects of a standing scene with a
LeachBeam took 7.0 ms before and after the culling, 4.1 with the port's own vertices. Driving, a
picture went from 17.6 to 16.8 ms with one eye and from 28.7 to 28.0 with two.

## Open

- **The rest of the PSP's gap.** The aim, a race with weapons as fast as one without effects, is not
  reached. `nofx` leaves out the exhausts too, which neither effects timer covers. In `psp-model`
  that function takes 1.02 ms a picture on this circuit: 0.41 is the effects, 0.61 the exhausts
  with their set-up. The model's shares are not a console's.
- **The 3.0 ms of `fx` a driven picture costs a New 3DS are nearly all exhausts.** A craft's ribbon
  and flare are 218 triangles (3 layers, 9 pieces, 4 fins, 2 triangles, and the flare's 2). In 45 of
  the 75 lines a drive logs, the triangles laid are exactly 218 for each craft in sight, so nothing
  else is drawn; those cost 0.41 ms a craft, about 1.9 us a triangle. That includes copying the
  vertices to the chip's memory and the part of the cost that does not grow with them, which no
  timer tells apart.
- **Craft lights** take 0.30 to 0.32 ms a picture in `psp-model`. `Course::light_scale_at`
  (`crates/race/src/course.rs`) is 0.12 of it: a search in two times 24 steps, about 96 points of
  the curve for each craft and picture. Passing over far lights by distance and switching the
  lighting only where it changes were measured and dropped (0.01 to 0.04 ms).

## Next Steps

1. Time the ribbon's build, its conversion and the copy apart on the 3DS (`Flame::lay`,
   `ports/n3ds/app/src/flame.rs`). Each of its quads is six whole vertices; corners shared through
   the index buffer would be fewer to convert and copy. Not tried.
2. Give `light_scale_at` a search that needs fewer points and gives the same bytes; prove it with
   `crates/raceplay/tests/hull_light_scale_ground_truth.rs` and `psp-model`
   (`ports/psp/tools/README.md`).
