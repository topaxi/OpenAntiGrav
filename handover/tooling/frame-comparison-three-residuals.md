---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Frame comparison: the fov rests on one ship, the shot-versus-row phase (1-2 ticks) is unpinned"
---

# Frame comparison: three residuals

The method and the measurements are in
[frame-compare.md](../../docs/tools/frame-compare.md#open-ends), "Open ends".

## Open

- The fov reading rests on one ship, one view and one track section (confidence 85).
- The shot lags the trace row by 1 or 2 ticks; two of three samples disagree with the third. The
  Xvfb `import -window root` path is the suspect and was never compared with a compositor's path.
- Whether the integrator's post-loop rebuild covers the `+0xc0` transpose alone, without the basis
  rows `place` writes with it, was never isolated.

## Next Steps

1. Take a second team's authored fov and the internal view (about an hour of emulator time).
2. Re-run the phase capture on a yawing section, so the phase reads off `dx` as a ramp across
   candidate rows instead of a peak height.
