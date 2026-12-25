---
status: measure
titles: [pulse, 2048]
updated: 2026-12-25
summary: "Default chase view unmeasured on Pulse PS2 (PCSX2) and 2048 (declared only); decide a Title field when one differs"
---

# The default chase view is measured on Pulse PSP, Pure and HD only

`CameraView::default()` is `Close` on every title (decided 2026-10-01). Per-title authored blocks,
scales and what is measured: [camera.md](../../docs/ghidra/functions/psp-pulse-usa/camera.md),
"The authored camera blocks per title".

## Open

- Default view unmeasured on Pulse PS2 (PCSX2, empty profile) and 2048 (declared only).
- A `Title` default field (and an optional `[graphics] camera_view`) only when a title measures
  something other than Close.
- HD's and 2048's `0.7` eye scale in Detonator (mode 14) is not applied: this engine has no such
  eye mode in `ChaseParams::craft_scale`. Pure, HD and 2048 runtime scale: 2048 and HD are read,
  not measured live.
- `lookat_height` (HD) and `head_tilt` (2048 native `ExternalCamera*` blocks, not read by
  `ExternalCamera::from_node`) have no consumer in the tree.
- `hd_engine_flare_ground_truth` and `sfx_ground_truth` pin `Far` explicitly; revisit if a title's
  default differs.

## Next Steps

1. Boot each title on an empty profile the way `scripts/psp-camera-pair.py` did;
   `scripts/pcsx2-camera-eye.py` reads the eye in the craft frame on PCSX2 (race savestate and a
   PINE slot of its own).
