---
status: blocked-hardware
titles: [all]
updated: 2026-12-25
summary: "Dynamic resolution's learned reserve never read on the Steam Deck; race at target_fps 90 and read the overlay and trace"
categories: [rendering, gameplay]
---

# Dynamic resolution on the Deck: the learned reserve is unread

The budget subtracts what is timed and learns the rest, capped at `RESIDUAL_SHARE` (0.20, one
circuit's number). [dynamic-resolution.md](../../docs/rendering/dynamic-resolution.md), "The
controller"; ADR-0042 to ADR-0045.

## Open

- **No Deck reading since the freeze fixes.** The report was: `target_fps = 90`, `render_scale =
  150`, `minimum_resolution = 50`, `fsr3`, the scale settled at 60-65 % and stayed, while the
  same scene held 90 with `reconstruction = off`. Not ruled out besides the fixed freezes: a
  mis-scaled timestamp period (if `SCENE` alone reads near the frame period while the rate is
  fine, suspect the reading).
- The `FSR3 REN` and `FSR3 OUT` rows replace the old single `FSR3` (4-5 ms there before the split).
- **vsync at the target rate** destroys the reserve's evidence once the controller is comfortable.
  The overlay's `CPU`, `PRESENT` and `OUTSIDE` rows now measure the sleep, display only. Feeding it
  into `drs::residual` needs a new ADR: the CPU mean and the GPU readings are a frame out of phase.
- `0.20` is still the fallback for a display refreshing below the target.
- A full AI grid's physics cost is not a measured term.

## Next Steps

1. A race on the Deck with `perf_overlay = dev` and `RUST_LOG=oag_game=trace`: note `FPS`, `SCENE`,
   `BLOOM`, `BLUR`, `FSR3 REN`, `FSR3 OUT`, `OTHER`, `CPU`, `PRESENT`, `OUTSIDE`, the render scale
   and the `residual ... (learned|assumed)` field.
