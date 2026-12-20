# ADR-0126: `oag-mesh` splits into a data crate and a GPU crate

## Status

Accepted (2026-12-20). It resolves open choice 2 of
[ADR-0123](0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md) ahead of the "not yet" that ADR
recommended, and changes nothing else in it.

## Context

ADR-0123 step 1b made the scene-construction half of `oag-mesh` (`src/mesh/`, `src/mesh.rs`) name
`wgpu` nowhere, and held that folder at zero in `scripts/check-wgpu-reach.py`. The ADR recommended
leaving it there and splitting the crate only if the folder leaked. The ratchet is weaker than a
crate boundary: it counts names, so a method call on a wgpu value, or a type reached through a
dependency that itself exposes wgpu, adds nothing. `mesh/` in fact still reached wgpu through
`oag-gpu`: it took `SceneStore` from `oag_gpu::formats`, and `oag-gpu` depends on wgpu.

## Decision

1. **`oag-mesh` is the data half and `oag-mesh-render` (`crates/mesh-render`) the GPU half.** The
   data half keeps `mesh/` (decoders, `Model`, `Blend`, `TrackFog`, `LightBound`, `Overlap`,
   `texlod_code`, `mip_chain`) and `orbit`. The GPU half takes `mesh_render/`, `capture`, the
   shaders and `build.rs`, and every test that names wgpu or draws. `oag-mesh-render` depends on
   `oag-mesh`; the reverse edge does not exist. `oag-mesh` drops `wgpu`, `oag-gpu`, `pollster`,
   `sha2` and `oag-io`.
2. **No re-exports.** Every `oag_mesh::mesh_render` and `oag_mesh::capture` path in the workspace
   now names `oag_mesh_render`.
3. **Four things that crossed the boundary were moved or turned round**, none of them a logic
   change:
   - `texlod_vertex_code` (with `bias_term` and `TEXLOD_CODE_OFFSET`), `mip_chain` and `TrackFog`,
     called from `mesh/` into `mesh_render/`, are CPU code and live in `mesh/` now.
   - `SceneStore` (an enum and the CPU twin of the shaders' encode and decode curves) moves from
     `oag-gpu` to `oag-display`, whose vocabulary it fits and which `oag-gpu` can depend on. The
     two `oag-gpu` functions that take it (`scene_format`, `is_scene_target`) stay.
   - Rust's orphan rule forbids an inherent `impl` of an `oag-mesh` type in `oag-mesh-render`.
     `Blend::wgpu`, `BlendFactor::wgpu` and `BlockFormat::wgpu` are the free functions
     `lower_blend_state`, `lower_blend_factor` and `lower_block_format`. `LightBound::reached_by`
     is CPU, so it and its `Overlap` enum moved to `mesh/`.
   - `not_exiting` is `pub`, since both halves call it.
4. **The wgpu ratchet loses its folder rule.** `oag-mesh` has no `BASELINE` row and so a ceiling
   of zero, and a manifest dependency on wgpu is refused; `ZERO_PATHS` is deleted. The
   `oag-mesh` row (2,479) is now `oag-mesh-render`'s, unchanged.

## Consequences

- `cargo tree -p oag-mesh -e normal` reaches no `wgpu`, no `oag-gpu`, no `pollster`. What now
  stops a leak: naming `wgpu` in `oag-mesh` does not compile, because the manifest has no
  dependency on it; `check-wgpu-reach` refuses adding one and holds the name count at zero. What
  stops nothing: re-adding a crate that itself links wgpu (`oag-gpu`) and using its wgpu-typed
  values, which `check-deps` would have to be taught.
- A change to a shader, a pipeline or a drawing test no longer rebuilds or reselects the data half
  (`oag-mesh` keeps 274 of its 694 tests, 207 unit and 67 decoder censuses; the 420 that draw follow the pipeline, with five GPU-free files that share a helper with one that draws: `hd_speed_pad_owner_ground_truth`, `omega_panel_map_ground_truth`, `omega_tarmac_markings_ground_truth`, `omega_glass_reflect_check` and `omega_crowd_shadowed_check`).
- One more crate, one more `Cargo.toml`, and about 200 files re-pathed once. `oag-render`'s
  `perf-probe` feature forwards to `oag-mesh-render` now.
- The orphan-rule fallout is a small API change: a call that was `blend.wgpu()` is
  `lower_blend_state(blend)`. The same would apply to every lowering step 2a adds, so 2a lowers
  through free functions in `oag-mesh-render` from the start.
- Measured: no pixel moved. One still per title (Pulse, Pure, HD/Fury, 2048, Omega), taken with
  `oag-game --race --screenshot` before and after, compares equal under `compare -metric AE`.
  `cargo nextest list --workspace` reads 16,870 tests before and 16,871 after (12,677 and 12,678 runnable): the one added is the new crate's own `every_test_file_is_listed`; three `SceneStore` tests moved from `oag-gpu` to `oag-display` by name.
