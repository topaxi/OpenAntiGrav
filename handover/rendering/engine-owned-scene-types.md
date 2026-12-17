---
status: blocked-maintainer
titles: [all]
updated: 2026-12-17
summary: "ADR-0123 (Proposed): engine-owned materials and draw lists in six lanes, then stop; step 1a (64-bit program mask) is ready without it"
categories: [rendering, tooling]
size: XL (50)
difficulty: medium (50)
kind: debt
---

# Engine-owned scene types: six lanes, in order

The decision, the sketch and the proof rules are in
`docs/architecture/adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md`; the counts are in
`docs/architecture/render-interface-census.md`. Nothing is built.

## Open

- The ADR is Proposed. Its "Open choices" holds three questions with a recommendation each.
- What the 12 programs on the shared bit cost on the Deck and the S24 is not measured.
- One material per draw was counted on eight circuits and one hull, not on Omega, Pure or weapons.

## Next Steps

Each is one lane. Every lane proves stills at `compare -metric AE` 0 and no frame time lost on the
Steam Deck and the S24 (ADR, decision 4). Numbers in brackets are confidence.

1. **1a, size XS (70), easy (75). Needs no decision.** Give `program_codes` a second word for codes
   32 to 63: `specialise.rs` (`code_bit`, `row_codes`), `bindings.wesl` (`code_bits`, `program_in`),
   the override table in `pipeline_cache.rs`. Test: a table with only code 41 leaves 31 to 40 out.
   Measure the `scene` GPU span on HD Talon's Junction (codes 12, 31, 36).
2. **1b, size M (60), medium (65).** `Blend`, `TexelFormat` and an opaque uploaded-texture handle in
   `crates/mesh/src/mesh/`; the 18 references go. Turn round the calls into `mesh_render`
   (`offer_to_texture_sink`, `assign_lod_codes`, `LightBound`). 69 test files name
   `blend_state`. Add a zero row for the folder to `scripts/check-wgpu-reach.py`.
3. **2a, size L (50), medium (50).** `Material`, its lowering, and the HD, Pulse and Pure loaders.
   First assert one material per draw on every model. Compare lowered bytes with the old ones inside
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
