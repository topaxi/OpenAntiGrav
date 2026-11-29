---
status: blocked-maintainer
titles: [pure]
updated: 2026-11-29
summary: "Pure's stepped camera tilt is fixed and measured; open: a look in the window, and photo mode's entry on Pure seeds from the sheared view"
categories: [rendering]
---

# Pure's race camera tilts in steps

2026-11-29, the maintainer: "In Pure, the camera sometimes tilts choppy, ex. during the benchmark
run." Not reported for Pulse.

Cause: neither a stepped nor a jittering roll. The between-ticks blend decomposed Pure's sheared
chase view as a rotation. Fixed, with the numbers and the tests, in
[between ticks](../../docs/rendering/between-ticks.md#a-view-that-is-not-a-rotation).

## Open

1. **The maintainer's look.** Run Pure's benchmark in a window and say whether the tilt is smooth.
   The race also sits at the sheared view's own pitch now (every running frame used to draw about
   half of it), so the craft rides where a paused frame and the compare pairs show it.
2. **Photo mode's entry on Pure** (read, not measured): `on_screen_camera`
   (`crates/raceplay/src/photo.rs`) seeds the rigid override by decomposing the same sheared view,
   so opening photo mode may turn the camera by a few degrees. A rigid override cannot hold the
   shear; the fix is a choice between carrying it in the override and seeding the nearest rotation.

## Next Steps

1. The maintainer's look; then a small lane for item 2 if wanted (about 1 hour, confidence 50).
