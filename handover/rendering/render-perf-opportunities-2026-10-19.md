---
status: measure
titles: [all]
updated: 2026-11-30
summary: "Render CPU: the HUD overlay runs up to four untimed full-target passes a frame"
categories: [rendering]
---

# Render performance opportunities, 2026-10-19: the HUD overlay's untimed passes

2026-10-19, `render-perf-scout`, a read-only sweep of `crates/render`, `crates/mesh`, `crates/fx`,
`crates/post`, `crates/present`, the race's view side in `crates/raceplay` and the HUD and
UI passes in `crates/game`. **Nothing here was measured by this scout.** Every item is a
reading of the code, labelled as one. The win numbers are estimates with the reasoning shown.
The lane that takes an item measures it before and after.

Already written down, cited and not re-reported: the 4K and FSR cost, the Deck's 4K numbers
([high-resolution-cost.md](../../docs/rendering/high-resolution-cost.md), "Steam Deck, 4K"); HD's
bloom floor and half-resolution blur ([hd-gpu-cost.md](../../docs/rendering/hd-gpu-cost.md));
the split-screen encoder and uniform uploads
([split-screen-cpu-and-per-view-effects-owe-deck-numbers.md](split-screen-cpu-and-per-view-effects-owe-deck-numbers.md));
bindless on the Deck ([bindless-textures-could-take-a-fifth-of-a-views-cpu.md](bindless-textures-could-take-a-fifth-of-a-views-cpu.md));
the shadow map's GPU share, which another lane owns ([hd-gpu-cost.md](../../docs/rendering/hd-gpu-cost.md), "shadow passes").

## Open

1. **The HUD overlay runs up to four full-target passes a frame, each untimed.**
   `crates/game/src/hud_overlay.rs:386` to `:410` (`paint`) calls `Overlay::overlay` for values,
   captions, rows and skin. Each call is `render_with` (`crates/game/src/render.rs:619`), which
   begins a pass with the `load` op (`LoadOp::Load`) on the whole target (`render.rs:908` to `:921`).
   - Reading: the target is a full-size attachment, but on an immediate-mode GPU the load only
     reads the fragments the draws touch, so the GPU cost is small. The CPU cost is four pass
     begins, four `write_buffer`s and the per-call `HudStretch::measure`. Tens of microseconds.
   - Frequency: once a frame, for the whole screen; a split is one list (`draw_views`), so not per view.
   - Estimated win (estimate): tens of microseconds of CPU a frame. Merging the four into one pass
     saves three begins and three writes.
   - Measure: a timing of `paint`, and a presented run with the HUD on and off.
   - Risk: layering. The four overlays must draw in the same order over the same pixels. The
     check is a byte-for-byte `--screenshot` of the HUD, before and after, on Pulse and HD.

## Checked, no finding

These were read because a plausible concern would have been one. None is a finding.

- **No blocking readback on the runtime path.** Every `wait_indefinitely` and `map_async` in the
  render crates is in a test, in a `read_back` helper that only a capture calls, or in the opt-in
  GPU timer (`crates/gpu/src/timing/timer.rs:461`).
- **The shadow sample is gated per draw.** `crates/mesh-render/shaders/shadow.wesl:122` returns on
  `scene.shadow.strength <= 0.0`, and `crates/mesh-render/shaders/shade.wesl:246` skips the occlusion
  for `receives_shadow == 2`, the track's pipelines. `shade.wesl`'s per-slot branches read
  `in.slots`, which is constant per draw, so they do not diverge within a draw.
- **Shadows are drawn once per frame in a split.** `shadow.rs:72` `render_shadow_passes` returns
  before the map passes on a later view. Only the `Mapped` depth map is redrawn per view, and only
  for the craft that view follows.
- **The behind-the-glass target draws per view,** because its projection comes from the view's own
  camera (`crates/raceplay/src/scene/frame.rs:519`). It cannot be shared.

## Next Steps

1. Time `paint` on the Deck's panel before merging the four passes. The Deck's race-start stall and
   the other two items of this sweep are closed ([hd-gpu-cost.md](../../docs/rendering/hd-gpu-cost.md)).
