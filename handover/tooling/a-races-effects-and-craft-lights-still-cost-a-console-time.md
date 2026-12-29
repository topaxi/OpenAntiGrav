---
status: measure
titles: [pulse, pure]
updated: 2026-12-29
summary: "With weapons a real PSP draws 53.7 pictures a second on 16_Track, without effects 58; exhausts and shadows are cut, the rest is spread out"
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

Exhaust ribbons and craft shadows are laid with each point once on both consoles
([figures](../../docs/architecture/console-targets.md#draw-code-per-console)).

## Open

- **The rest of the PSP's gap.** The aim, a race with weapons as fast as one without effects, is not
  reached: 53.7 pictures a second against 58. In `psp-model` the effects themselves take 0.41 ms a
  picture on this circuit. The model's shares are not a console's.
- **Craft lights** take 0.30 to 0.32 ms a picture in `psp-model`, 0.11 of it in
  `Course::light_scale_at` (`crates/race/src/course.rs`): a search in two times 24 steps, about 98
  points of the curve for each craft and picture. Measured and dropped:
  - passing over far lights by distance, and switching the lighting only where it changes (0.01 to
    0.04 ms);
  - a search that skips the comparisons a Newton estimate already decides. It read 42 points instead
    of 98 and gave the same bytes at 4.7 million places of Pulse's circuits (Pure not run), and cost
    more than the plain one, 500 against 376 million cycles in 9,992 pictures: its error bounds take
    two divisions a round.

## Next Steps

1. Decide whether a craft's light may differ from the desktop's by 1 of 255. If so, three Newton
   steps replace the search, about 0.1 ms a picture (an estimate, not measured). If not, close
   the craft lights.
2. Time the effects of a fight close to the camera on a real PSP: the figures here are of a whole
   race on the autopilot.
