---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "HD sprite flare: distance scale and view-dot sign are chosen; three tuning rows have no located consumer"
---

# HD's sprite flare: the values still chosen

The law is ported (`oag_fx::exhaust::hd`) and the original does not draw the sprite on the viewing
player's own craft. Evidence, including the ruled-out buffers and functions:
[engine-trail.md](../../docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md), "Ninth session" and
"Tenth session".

## Open

- **Chosen:** `SPRITE_DISTANCE_SCALE = 1.0` (the per-view table at `*(r2+0x5aa0)` is unread) and the
  hemisphere of the view dot.
- **No consumer located** for `Flare Max Rotate Angle` (`+0x478`), `Flare Size Clamp` (`+0x4b0`) and
  `Flare Depth Bias` (`+0x4b4`). Unopened: `FUN_002c4ad0` (four-vertex submit) and the occluder
  proxy draw `0x005f0c10`.
- `Engine Flare Particles` (`+0x450` enable, `+0x44c` min alpha): no `.pob` or emitter matched; the
  bright dashes under the nozzle in an original capture are the candidate.
- Split screen (`view >= 0`) and the camera-object override rest on the listing alone.
- The trail itself is suspected inaccurate (player report), not investigated. A separate Fury or
  Zone trail asset is refuted on engine-trail.md.

## Next Steps

1. Read the table at `*(r2+0x5aa0)`, and one live sample of the view dot's sign at `0x002a0c8c` on
   an AI craft the camera is behind.
2. Read `FUN_002c4ad0` and `0x005f0c10`.
