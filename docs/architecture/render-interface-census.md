# Where the renderer names wgpu, counted (2026-12-17)

The numbers behind [ADR-0123](adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md), taken at
commit `f6d39fdebe`. They are a snapshot: rerun the commands before relying on one.

## References and GPU objects by crate

"All" is `just check-wgpu-reach`'s count as it stood then, tests included (since 2026-12-23 it counts what
a crate ships and prints the tests' count beside it, `python3 -I scripts/check-wgpu-reach.py --table`). "Non-test" uses the same
`measure` function and leaves out `tests/`, `examples/`, `benches/`, `build.rs`, `tests.rs`,
`*_tests.rs`, `test_adapter.rs`, `split_fixture.rs` and inline `#[cfg(test)] mod` bodies. The other
columns count call sites in the non-test code (`.create_render_pipeline(`, `.create_bind_group(`
and so on), and `Pod` structs by their derive.

| Crate | All | Non-test | Files | Render pipelines | Compute | Bind group layouts | Bind groups | Buffers | Textures | Samplers | Shader modules | Render passes | `Pod` structs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `oag-post` | 2,748 | 1,757 | 28 | 12 | 4 | 31 | 15 | 17 | 15 | 13 | 16 | 15 | 14 |
| `oag-mesh` | 2,487 | 856 | 33 | 1 | 0 | 5 | 6 | 12 | 10 | 6 | 1 | 1 | 10 |
| `oag-game` | 1,785 | 1,221 | 74 | 6 | 0 | 5 | 8 | 14 | 12 | 9 | 5 | 8 | 6 |
| `oag-fx` | 1,261 | 1,113 | 15 | 14 | 0 | 18 | 15 | 24 | 8 | 10 | 13 | 5 | 2 |
| `oag-render` | 855 | 556 | 10 | 7 | 1 | 10 | 10 | 13 | 6 | 1 | 7 | 7 | 2 |
| `oag-raceplay` | 823 | 576 | 56 | 0 | 0 | 0 | 4 | 10 | 4 | 0 | 0 | 3 | 1 |
| `oag-gpu` | 577 | 301 | 15 | 0 | 0 | 0 | 1 | 7 | 2 | 1 | 0 | 1 | 0 |
| `oag-present` | 241 | 115 | 6 | 1 | 0 | 0 | 0 | 0 | 2 | 1 | 1 | 1 | 1 |
| `oag-view` | 156 | 136 | 3 | 1 | 0 | 1 | 2 | 3 | 3 | 1 | 1 | 2 | 1 |
| **Total** | **10,933** | **6,631** | **240** | **42** | **5** | **70** | **61** | **100** | **62** | **42** | **44** | **43** | **37** |

Call sites are not objects: one site in `oag-mesh` builds most of a race's pipelines. An HD Talon's
Junction race held 84 distinct ones ([render-bench.md](../tools/render-bench.md)).
About 4,300 references sit in tests, 1,631 of them in `oag-mesh`, so a lane that renames a type pays
there too: 69 test files name `blend_state` alone.

**`oag-mesh` by half.** *(Step 1b has landed: `src/mesh/` and `mesh.rs` now name wgpu nowhere, and
`just check-wgpu-reach` holds them at zero; the paragraph is the count it started from.)* `src/mesh/` had 18: `rcs.rs` 10 (blend states), `model_texture.rs` 7 (formats
and an uploaded `TextureView`), `draw_call.rs` 1 (`DrawCall::blend_state`). It also calls up into
`mesh_render`: `offer_to_texture_sink`, `texlod::assign_lod_codes`, and the type
`light_select::LightBound` on `Model`.

## Who builds GPU objects outside the render crates

- `oag-raceplay`: `drawable.rs`, `drawable/scene_block.rs`, `drawable/instance.rs`, `adverts.rs`,
  `env_probes.rs`, `sh_probes.rs`, `sh_probes/reflection.rs`, `light_select.rs`, `gpu_texture.rs`,
  `scene/behind_glass.rs`, `scene/portal_view.rs`, `scene/record.rs`. It builds no pipeline.
- `oag-game`: `render.rs`, `render/backdrop.rs`, `render/scene.rs`, `render/glow.rs`,
  `render/video.rs`, `render/resources.rs`, `preview.rs`, `preview/hull_shine.rs`,
  `hud_countdown.rs`, `app/gpu.rs`, `app/web.rs`, `photo/average.rs`. Six pipelines.

No simulation crate names wgpu (`just check-deps`, rule 1). Before ADR-0123 step 2b, seven source files
of `oag-raceplay` named a `PROGRAM_` constant (`drawable/program_glow.rs`, `detonator_look.rs`,
`load/roster.rs` and four under `scene/`), finding a model's rows by their float. They ask
`oag_mesh_render::mesh_render::encode::Program` now, through `rows_of` and `carries_any` over a
model's `Material`s, read a pad's class from `Material::pad_bars`, and write a row's live values as
`live_row(tint, offset)`; the constants are private to `oag-mesh-render`'s `mesh_render/encode/`.

## Shaders

WESL and WGSL together are 14,927 lines; `crates/mesh-render/shaders/shade.wesl` alone is 2,719. Counted
with `rg '^override' crates -g '*.wesl' -g '*.wgsl'`: 64 override constants, 42 in the mesh shader.
With `var<uniform>` in the same files: 48 uniform bindings.

The mesh shader uses all four bind groups and all 16 vertex attributes of WebGPU's default limits
(`vertex_layout.rs`); `material_layout.rs` asserts that it stays within the 16 sampled textures.

## Material programs

`crates/mesh-render/src/mesh_render/encode/programs.rs` defines 42 whole-number program codes (1 to 43 without 38) and
three fractions of code 9 for pads. A code is a float in a row of 128; a vertex names its row in
7 bits of a slot word, beside the role bits. `mesh_render::specialise::row_codes` turns the rows a
model uses into a 64-bit mask (`program_codes` and `program_codes_hi`), and `program_in` tests a
program through it, so a program no row uses compiles out. Every test on a row's program goes
through it (`specialise::tests::program_tests_all_ask_the_mask` fails on a plain compare in
`shade.wesl` or `mesh.wesl`). Codes from 63 up share bit 63; none is that high (the last is 44).
Programs 1 to 3, 8, 9, 12, 19, 20, 23, 24, 27 to 37 and 39 were tested by a plain float compare
before ADR-0123 step 1a.

  ```sh
  rg 'program_in\(' crates/mesh-render/shaders
  rg 'glow_program [<>]|row_scale\.z [<>]|\.z > [0-9]+\.5' crates/mesh-render/shaders   # finds only weights.z and tints
  ```

The shared bit has already caused a wrong picture once: the first wiring of mode 42 never ran in a
circuit ([2048-material-params.md](../formats/2048-material-params.md), "The etched glass floor").

What the mask was worth for the codes it separates: the Deck's frame 8 % shorter at 1080p and 10 %
at 4K, flat at 800p, 1.6 ms at best on the S21
([hires-gpu-levers.md](../rendering/hires-gpu-levers.md), "A circuit's row kinds fold where its table
has none"). The cost of the 22 is not measured.

No loader writes these codes. Every title's loaders build `oag_mesh::mesh::Material`s, and
`oag_mesh::mesh::Model` holds those (`Model::materials`), not rows: `oag-mesh-render`'s
`mesh_render::encode` lowers each to its row when the table is uploaded (`Emissives::of`), and
the per-model digest walk (`crates/mesh-render/tests/model_digests.tsv`) pins the lowered bytes.
The row table stays shared, deduplicated and capped at `rcs::EMISSIVE_LIMIT`; the loaders
deduplicate by `Material` value, which the digests show is the same table as deduplicating by row.
A loader that reads its table back mid-load (a holographic slot's routing, a water block's
lanes) reads the `Material`. `just check-material-encoding` refuses a row (`Emissive`,
`program: [`, a `PROGRAM_` or rate code) anywhere in `crates/mesh/`, a `PROGRAM_` name outside
`mesh_render/encode`, and a texel glow, a `NO_AMBIENT`/`NO_SUN`/`EMISSIVE` lighting bit or a role
bit a `Material` sets anywhere in `oag-mesh`'s code but `vertex.rs`, which defines them.

The shaders ask for a row's program by name: `shaders/modes.wesl` holds a `MODE_` constant per program
they test, and `just check-program-numbers` refuses one whose number is not the `PROGRAM_` constant's
of the same name, and a number written out in a shader. `scripts/check-program-numbers.py --write`
writes the module.

The slot word's bits are lowered the same way. A loader says what each draw looks like as a
whole `Material` in `Model::looks`, and `DrawCall::look` names that entry and the vertices the
draw emitted (a span, not the index range: a chunk can carry vertices no index names, and their
bits are pinned too). HD's per-material slot words take theirs from `Model::looks` entry for
entry. `oag-mesh-render`'s `encode::lower` (in `encode/slot_word.rs`) ORs each look's lighting and
role bits into those vertices and writes its glow value; the race lowers in place when a model
becomes drawable, because it re-uploads the vertices every frame, and the mesh path lowers a copy
at upload. Two things stay with the loader: the material index in the slot word (the row, from
`Model::materials`), and the colour factor's sign in `sun_mask`, which turns on whether the chunk
has baked vertex light. The `.vex` loaders' glow (Pulse's and Pure's batch glow from the pass mask,
the sky dome, the sea) is a look too. A pass that drops draws keeps their looks in
`Model::stray_looks`, and a pass that rebuilds vertices lowers first: a look's span names vertices
by position.

## One material per draw

Built with the race's own loaders, then for each `DrawCall` the distinct material rows, and the
distinct (slot word, specular exponent, glow) triples, over the vertices its index range names:

| Model | Opaque | Cut-out | Blended | Draws with more than one of either | Programs present |
| --- | ---: | ---: | ---: | ---: | --- |
| HD `talons_junction` | 1,783 | 52 | 376 | 0 | 12, 31, 36 |
| HD `15_anulpha_pass` | 2,373 | 59 | 172 | 0 | 1, 3, 6, 12, 32, 34, 36 |
| HD `03_track` | 2,086 | 25 | 622 | 0 | 1, 12, 17, 36 |
| 2048 `altima` | 2,391 | 196 | 230 | 0 | 8, 9, 18, 20, 42, 43 |
| 2048 `Vineta_K` | 2,465 | 208 | 84 | 0 | 8, 9, 12, 40 |
| 2048 `Moa_Therma` | 2,846 | 10 | 299 | 0 | 9, 18, 19, 20, 40 |
| 2048 Feisar hull | 17 | 0 | 5 | 0 | 41 |
| Pulse `01_Track` | 1,359 | 233 | 142 | 0 | none |
| Pulse `16_Track` | 1,555 | 270 | 254 | 0 | none |

20,112 draws, none mixed. Step 2a asserted the rest: every HD circuit (both directions, built with
the race's textures), every HD craft and weapon model, and every Pulse and Pure circuit and hull,
plus 2048's and Omega's circuits, have no draw with two `(slot word, specular exponent, glow)`
triples (`Model::mixed_material_draws`). **All six HD and 2048 circuits use programs, all six one from 31 up**, so each
keeps the 22 unmasked tests and all four of 40 to 43. Omega, Pure and the
weapon models were not counted; the vertex layout allows a mixed draw, so step 2a must assert it.

The check, for any `oag_mesh::mesh::Model`:

```rust
for draw in model.draws.iter().chain(&model.alpha_tested_draws).chain(&model.transparent_draws) {
    let range = draw.range.start as usize..draw.range.end as usize;
    let rows: BTreeSet<u32> = model.indices[range]
        .iter()
        .map(|&i| (model.vertices[i as usize].slots >> MATERIAL_SHIFT) & MATERIAL_MASK)
        .collect();
    assert!(rows.len() <= 1);
}
```

## Passes in one frame

From wgpu-core's own log, for a headless run that draws one frame at tick 600 (1280x720, one view,
default settings and circuit, autopilot, a release build of 2026-12-16):

```sh
OAG_WGPU_DEBUG=1 RUST_LOG=warn,wgpu_core=trace oag-game IMAGE --race --mode single_race \
  --seed 1 --autopilot --no-audio --size 1280x720 --ticks 600 --screenshot out.png > run.log 2>&1
rg -o "Begin encoding (render|compute) pass with .* label" run.log | uniq -c
```

| Title | Render passes | Compute passes | Most of them |
| --- | ---: | ---: | --- |
| Pure | 11 | 0 | bloom 4 |
| Pulse | 14 | 0 | bloom 8 |
| 2048 | 27 | 2 | sun occlusion and self shadow 16, composite 5 |
| Omega | 29 | 1 | tone map and bloom 22 |
| HD | 36 | 1 | bloom 16, sun occlusion and self shadow 12 |

The count covers the whole process, so it can include a pass that only runs while the scene is
built. A phone with lower settings runs fewer: 26 and 1 on an S21 in HD.

## What an engine layer in front of wgpu would cost

A toy program, not the engine and not kept: 2,894 commands (1,872 draws, 231 pipeline and 791 bind
group switches, the totals of the HD log above, every pass included) pushed into a vector of 32-byte
records with a reference count taken per pipeline and bind group. Best of 4,000 rounds, Ryzen 9 7900,
three runs on a loaded machine. Read it as an order of size.

| How the commands are issued | us a frame, three runs |
| --- | --- |
| Direct references | 6.3, 6.3, 6.2 |
| Ids looked up in a table with a generation check | 7.1, 11.8, 7.0 |
| The same through a trait object | 7.9, 11.6, 7.8 |
| The list rebuilt each frame, then ids looked up | 9.8, 14.8, 9.8 |

So 3.5 us in a quiet run and 8.5 in a disturbed one, against 2,022 us to record and submit an HD view
([render-bench.md](../tools/render-bench.md)). The tables are small and warm here; a real scene
misses the cache more. It bounds nothing on a phone. Step 3 has to be measured in the engine.

## Moving GPU work out of `oag-raceplay` (2026-12-23)

Counted at `d78a77cf57` with `scripts/check-wgpu-reach.py`'s own `measure`. **No move found takes
150 references out of `oag-raceplay` without another crate's row rising**, so none was made. The
destinations looked at are `oag-gpu`, `oag-mesh-render` and `oag-render`; `oag-post`, `oag-fx`,
`oag-game` and `oag-present` were not searched.

- `oag-raceplay` holds 775: about 500 outside tests, 270 in tests. About half of the former name a
  type that a signature or a field carries (`Device`, `Queue`, `TextureFormat`, `TextureView`,
  `CommandEncoder`, `RenderPass`). Those leave only with their whole function.
- Every row equals its crate's count, so a crate can take code only by deleting at least as many
  references of its own.

| Candidate | Leaves `oag-raceplay` | What the destination can delete for it |
| --- | --- | --- |
| Readback (the behind-the-glass dump, 10) | 8 | `oag-render`'s four `read_back` bodies hold 53. One shared helper there would free about 30, room under that row for about 30 more arrivals. An estimate: no helper was written |
| Scene and uniform blocks into `oag-mesh-render` (`drawable/scene_block.rs`, 28 outside tests, and the bind groups beside it) | about 40 | No second copy found. Its 12 `create_buffer` and 6 `create_bind_group` sites outside tests were counted, not read one by one |
| Whole resources: probe maps, SH probes, Zone equaliser, video screens, light bounds | 67, one for one | No copy looked for |
| Offscreen targets (textures and views) | under 30 | A single-level texture helper exists in `oag-raceplay` already (`gpu_texture::texture_2d`); no destination copy of the same shape was found |
| Render pass descriptors: the race pass (18), behind the glass (16), advert cards (15) | at most 49, one for one | No destination copy looked for |

One route would reach 150 and was not taken. `oag-mesh-render`'s tests hold 1,508 references, 1,351
of them in 34 files that each build their own target and read it back. One shared test harness
would free some of those, by estimate hundreds (not measured), which could pay for code arriving
from `oag-raceplay`. Both would have to land
in one change, since a lowered row is never raised again, and the saving would come from tests
rather than from the moved code.
