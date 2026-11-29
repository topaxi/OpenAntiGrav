---
status: measure
titles: [pure]
updated: 2026-11-29
summary: "Photo mode's entry on Pure decomposes the sheared chase view into a rigid camera, so opening it may turn the camera; unmeasured"
categories: [rendering]
size: S (50)
---

# Pure's photo mode entry seeds from a sheared view

Pure's chase view is not a rotation
([between ticks](../../docs/rendering/between-ticks.md#a-view-that-is-not-a-rotation)).
`on_screen_camera` (`crates/raceplay/src/photo.rs`) inverts it and takes
`to_scale_rotation_translation()` to seed the rigid camera override.

## Open

- Read in the code, not measured: opening photo mode on Pure may turn the camera by a few degrees
  from the frame that was on screen.
- A rigid override cannot hold the shear. The choice is between carrying the shear in the override
  and seeding the nearest rotation.

## Next Steps

1. Capture the frame before and after opening photo mode on Pure and measure the turn.
2. Make the choice above and wire it.
