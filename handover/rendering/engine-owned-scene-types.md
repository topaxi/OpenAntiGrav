---
status: ready-to-wire
titles: [all]
updated: 2026-12-17
summary: "ADR-0123, accepted for steps 1a and 1b only: step 1b (the mesh data half names no wgpu) is ready; steps 2a to 4 need a new yes"
categories: [rendering, tooling]
kind: debt
---

# Engine-owned scene types: the lanes, in order

The decision, the sketch and the proof rules are in
`docs/architecture/adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md`; the counts are in
`docs/architecture/render-interface-census.md`. Nothing is built.

## Open

- The ADR is accepted for steps 1a and 1b only (2026-12-17). **Do not start 2a to 4**: they wait for a
  decision with the numbers of 1a and 1b.
- One material per draw was counted on eight circuits and one hull, not on Omega, Pure or weapons.

## Next Steps

Each is one lane. Every lane proves stills at `compare -metric AE` 0 and no frame time lost on the
Steam Deck and the S24 (ADR, decision 4). Numbers in brackets are confidence.

1. **1a** has its own thread, `handover/rendering/shade-program-tests-skip-the-mask.md`. It needs no
   decision.
2. **1b, size M (60), medium (65).** `Blend`, `TexelFormat` and an opaque uploaded-texture handle in
   `crates/mesh/src/mesh/`; the 18 references go. Turn round the calls into `mesh_render`
   (`offer_to_texture_sink`, `assign_lod_codes`, `LightBound`). 69 test files name
   `blend_state`. Teach `scripts/check-wgpu-reach.py` to hold that one folder at zero.
3. **2a, size L (50), medium (50).** `Material`, its lowering, and the HD, Pulse and Pure loaders.
   First assert one material per draw on every model. The weapon effects' role bits become variants too. Compare lowered bytes with the old ones inside
   a test that already walks the circuits.
4. **2b, size L (45), medium (50).** The 2048 and Omega loaders (`mesh/rcs/psp2/`). Then make the
   `PROGRAM_` constants private to the lowering; seven files of `oag-raceplay` look rows up by them
   (`drawable/program_glow.rs`, `detonator_look.rs`, `load/roster.rs`, four under `scene/`) and need a
   typed handle.
5. **3, size M (45), medium (45).** `ViewPass` without wgpu (`crates/raceplay/src/scene/record.rs`).
   In the way: the target view, the timestamps, `&Drawable`, `EffectsDrawn`, the ghost's hull and
   `Interleave::draw`. Measure `render_viewports` CPU, pinned and interleaved.
6. **4, size L (45), medium (50). Weakest case, last.** One pipeline description for `oag-fx`'s 14
   sites; `beam::Style` is the closest start.

Steps 5 to 8 of the ADR get no lane until a second backend has a named milestone.
