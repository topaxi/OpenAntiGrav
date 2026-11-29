---
status: measure
titles: [pure]
updated: 2026-11-29
summary: "Pure's race camera sometimes tilts in visible steps (seen in the benchmark run); cause unmeasured: render-rate stepping or a jittering roll"
categories: [rendering]
---

# Pure's race camera tilts in steps

2026-11-29, the maintainer: "In Pure, the camera sometimes tilts choppy, ex. during the benchmark
run." Not reported for Pulse.

## Open

1. **Which of two causes.** Log the chase camera's roll (and pitch) per *drawn frame* during the
   Pure benchmark run, with the frame rate above 60 (vsync off, `docs/tools/render-bench.md`):
   - roll changes only on simulation ticks, flat between them: the camera's tilt skips the
     between-ticks interpolation on Pure (a stepped visual at the render rate);
   - roll moves every tick, but jumps back and forth or in large steps: the tilt's source jitters
     (the track normal or bank it follows, or a filter Pure's camera does not apply).
   Run the same log on Pulse, same circuit family where possible, as the control.
2. Then fix whichever it is; acceptance: the per-frame roll curve over the same stretch has no
   step larger than its neighbours' median times a stated factor, and the stretch looks smooth
   to the maintainer.

## Next Steps

1. One sonnet measure lane (about 2 hours, confidence 40): the per-frame log on Pure and Pulse,
   the cause named with the curve, and the code that produces it.
