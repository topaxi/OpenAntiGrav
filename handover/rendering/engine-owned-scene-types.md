---
status: ready-to-wire
titles: [all]
updated: 2026-12-20
summary: "ADR-0123 accepted for 1a and 1b only; 1b and the oag-mesh crate split (ADR-0126) landed; 2a to 4 need a new yes"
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

**1b landed (2026-12-20)**, the numbers for the 2a decision:

- `rg -c wgpu crates/mesh/src/mesh/ crates/mesh/src/mesh.rs`: 27 lines in 8 files (18 code references)
  to 0, held by `ZERO_PATHS` in `scripts/check-wgpu-reach.py` (since replaced by the crate boundary, below). The `oag-mesh` ceiling fell 2,487 to
  2,479 (the lowering and its tests moved into `mesh_render/`, so the crate total fell by 8, not 18),
  `oag-raceplay` 822 to 819, `oag-view` 156 to 155.
- Mesh owns `Blend` (four factors, add only, `Eq + Hash`, 256 combinations lowered injectively),
  `UploadedTexture` (an `Arc<dyn Any>` the renderer downcasts), `texture_offer` (one thread-local slot
  holding a `TextureUploader`), `LightBound`, `pack_quake`, `assign_lod_codes`. `BlockFormat` stayed the
  texel format type; it is ADR-0123's `TexelFormat` (no second enum). `mesh_render` lowers with `Blend::wgpu`,
  `BlockFormat::wgpu`, installs the uploader, and keys its authored pipelines by `Blend`.
- `cargo nextest list -p oag-mesh`: 447 tests before, 452 after (4 blend, 1 block format, 1 moved
  GPU test).
- Stills (1280x720, tick 240, five titles) `compare -metric AE` 0 old against new and old against old.
- **Not measured: frame time.** Needs the Deck and the S24 (ADR decision 4); the lowering runs at
  pipeline build, not per draw, so none is expected.
**The crate split landed (2026-12-20), [ADR-0126](../../docs/architecture/adr/0126-oag-mesh-splits-into-a-data-crate-and-a-gpu-crate.md)**,
ahead of the "not yet" on open choice 2:

- `oag-mesh` (data) links no `wgpu`, `oag-gpu` or `pollster`; `oag-mesh-render` holds `mesh_render/`,
  `capture`, the shaders and the tests that draw. The `oag-mesh` BASELINE row (2,479) is
  `oag-mesh-render`'s; `oag-mesh` has none, and `ZERO_PATHS` is gone.
- `texlod_vertex_code`, `mip_chain` and `TrackFog` moved down into `mesh/`; `SceneStore` moved from
  `oag-gpu` to `oag-display`. Orphan rules turned `Blend::wgpu`, `BlendFactor::wgpu` and
  `BlockFormat::wgpu` into `lower_blend_state`, `lower_blend_factor` and `lower_block_format`.
  **Step 2a lowers through free functions in `oag-mesh-render`** for the same reason.
- `cargo nextest list --workspace`: 16,870 tests before, 16,871 after (the new crate's
  `every_test_file_is_listed`). `oag-mesh` keeps 274 of 694; five GPU-free test files moved with
  the tests whose helper they share (`omega_crowd_shadowed_check`, `omega_glass_reflect_check`,
  `archive_cache`), and could go back if the helpers are copied.
- Stills, five titles, `compare -metric AE` 0 old against new.

Each is one lane. Every lane proves stills at `compare -metric AE` 0 and no frame time lost on the
Steam Deck and the S24 (ADR, decision 4). Numbers in brackets are confidence.

1. **1a** has its own thread, `handover/rendering/shade-program-tests-skip-the-mask.md`. It needs no
   decision.
2. ~~**1b, size M (60), medium (65).**~~ Landed, see above. `Blend`, `TexelFormat` and an opaque uploaded-texture handle in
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
