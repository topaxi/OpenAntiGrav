---
status: ready-to-wire
titles: [all]
updated: 2026-12-24
summary: "ADR-0123 steps 1a to 5 landed; ADR-0133 replaces 6 to 8 with five moves out of wgpu crates, none on main yet"
categories: [rendering, tooling]
kind: debt
---

# Engine-owned scene types: the lanes, in order

The decision, the sketch and the proof rules are in
`docs/architecture/adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md`; the counts are in
`docs/architecture/render-interface-census.md`. Steps 1a to 4 are built; the rest is below.

## Open

- **Fewer `wgpu` references in `oag-raceplay`: no move of 150 under the frozen rows (2026-12-23).**
  The count, per candidate, is in the census ("Moving GPU work out of `oag-raceplay`"). The one
  route found is a shared test harness in `oag-mesh-render` landing with a move in one change;
  it needs a decision that savings in tests may pay for moved code.

- ADR-0123 steps 1a to 4 landed, 2b included, and `Model` holds `Material`s (ADR-0128, landed
  2026-12-21, below). Step 5 is accepted with stereo 3D as its milestone (ADR-0129); its lane 5a
  landed (below, "5a, checkpoint" and "5a, one plan per frame"). ADR-0133 replaces steps 6
  to 8: no `Backend` trait, a renderer per platform on the engine's data.
- **Stills the `Model` step did not take** (optional, about 30 minutes): an Omega flyer card, a
  Pulse shine tick and a caustic tick, `a7fc1dab47` against main at AE 0. Every other case of that
  step was proved at AE 0 and by the pinned model digests.
- **5b, two eyes (2026-12-21)**, landed: `plan_stereo` holds two eye views in one
  `FramePlan` (each eye's own reflection, behind glass and scene; the portal view shared, the
  only target the plan says so for, `FramePlan::eyes_keep_apart`), and `Scene::render_stereo`
  records and submits each eye apart. HD only, anaglyph only, `OAG_STEREO=anaglyph`
  (`docs/rendering/stereo.md`, "Wired"). Mono proof as 5a's (pass log, AE, hashes, five titles
  plus a split, old against old and old against new). Left for 5c and later: a temporal upscaler
  per eye, per-eye framebuffers in the window (it lays the eyes before one resolve), packed
  outputs and the menu rows; the HUD and composite order is the plan's (below).
- **The recorder runs the plan as a list (2026-12-23).** `scene/frame_plan/stage.rs` gives every
  pass its stage (before, prepare, scene, finish, after, caller), and one loop a stage takes the
  plan's passes in order and dispatches on each (`Scene::record_before`, `prepare_view`,
  `finish_view`, `render_slots`). A pass moved within its stage, added or left out in the plan is
  moved, added or left out in the frame (`scene::recorder_tests` records edited plans on a GPU); a
  pass moved across stages, or one no loop takes, fails a debug assertion. A view's scene pass
  cannot be left out: its entry also holds the view's camera (`Steps::main_view`). Proof against
  `f4817e80a7`: five titles flat, with `mapped` shadows and motion blur, two views split, two
  windows and side by side, Zone on Pulse and HD, and the threaded, reversed and overlapped split
  recordings: 46 stills at `compare -metric AE` 0, 31 pass logs equal (recording order, taken in
  the `wgpu` crate's `begin_render_pass` and `begin_compute_pass`), state hashes equal; repeated after the
  weapon lights of `958b02b3f5` were merged, against that commit. The
  callers' HUD and bloom composite loop is as before (`Scene::closing`).
- **Desktop frame time of the plan loop (2026-12-23): no change found.** `0eb8796442` against its merge
  `78a6f8d2cb`, `bench-render --ticks 2400`, one view, 1920x1080, NVIDIA RTX PRO 2000, four
  interleaved rounds with other builds running. Lowest round's median record time before and
  after: Pulse 644 and 650 us, HD 614 and 617, 2048 663 and 673; GPU times and state hashes
  equal. Rounds differ by far more than that (HD 614 to 1179 us), so a cost up to about 10 us a
  frame is not ruled out. Two views and the AMD GPU were not timed.
- **Target sizes: each renderer's own (ADR-0133).** The plan sizes the scene's colour, linear scene, depth and
  velocity attachments, the glass or reflection target and the portal. The rest hold `None` because
  none is one texture of one size: the shadow maps (an atlas and a depth map), the sun occlusion
  (two layer arrays), the probe maps, the advert cards (a full and a reduced size), the bloom's
  lanes (one per view); a stereo output is the caller's. Nothing reads a size back.
- Two slot-word inputs stay with the loader: the material index (the row) and the colour factor's
  sign in `sun_mask` (`crates/mesh/src/mesh/rcs.rs:625`, `factor_sun_mask`, read off
  `look.lighting.colour_factor`), which turns on whether the chunk has baked vertex light, a fact of
  the chunk, not the material.
- `Program::lane` stays public for tests that inspect a lowered row's lanes (the ground-truth
  walks); the loaders, the race and the lit-path fixtures never call it.

**ADR-0133 step C landed (2026-12-24), branch `console-base`.** `oag-fx` is effects as data and links no
`wgpu`; `oag-fx-render` holds pipelines, uploads, shaders and `mod_shader`. Open after it:

- The effect drivers stay in `oag-raceplay` behind `view` (`contact_fx.rs`, `effects.rs`,
  `load/flare_sprite.rs`): which trigger, texture and trail blend a title uses. A port drives `oag-fx`
  itself until step C2 moves them.
- `hull_overlay::build` sits in `oag-fx-render`, because it lowers looks into mesh shader rows
  (`oag_mesh_render::mesh_render::encode`); a port that draws the absorb overlay needs that encoding
  moved first.
- `beam::Style` (the blends of the HD ribbons) sits with the pipelines, since it names a topology.

## Next Steps

**Deck frame time, steps 1a to 4 plus the row half (2026-12-21): flat.** Base `c284286cd6` (before
1a) against `a7fc1dab47` (1a, 1b, the split, 2a, 2b, 3, 4 and `Model` holding `Material`s; the
slot-word half is not in it). Release builds in the bookworm container (`-C target-cpu=znver2`), on the
Deck through `~/oag-perf/adr0123/` (the `batch2` harness: a short warm-up per case, then three
rounds of headless gamescope, `--seed 1 --autopilot --no-audio --frame-log --render-scale 100`,
26 s, first 6 frame-log lines dropped, n = 19 per run). Median of three rounds, `total` ms per frame:

| case | 800p base / new | 1080p base / new | 4K base / new |
| --- | --- | --- | --- |
| Pure 1v | 3.597 / 3.615 | 4.645 / 4.645 | 5.642 / 5.641 |
| Pure 2v | 5.166 / 5.191 | 6.247 / 6.267 | 7.792 / 7.900 |
| Pulse 1v | 3.963 / 3.963 | 5.411 / 5.409 | 6.633 / 6.723 |
| Pulse 2v | 6.366 / 6.344 | 7.938 / 7.928 | 10.877 / 10.909 |
| HD 1v | 6.629 / 6.576 | 7.518 / 7.501 | 10.316 / 10.376 |
| HD 2v | 10.582 / 10.445 | 11.229 / 11.275 | 16.188 / 16.260 |

Every cell is within 1.5 %, and fps and p99 move by less than the rounds differ. The one direction
that held in all three rounds is Pure 2v at 4K, where new is 0.03 to 0.16 ms slower (7.746, 7.792,
7.823 against 7.907, 7.900, 7.849). Pulse 1v at 4K was +0.09 ms in two rounds and -0.03 ms in the
third. The raw output is `data/bench/deck-adr0123/all.out`, which is not tracked.

**Deck frame time, the slot-word half (2026-12-21): flat.** `a7fc1dab47` against `1e23816913` (looks,
slot words lowered in `oag-mesh-render`, the `.vex` glow and the stale-span fix), with the same harness
in `~/oag-perf/adr0123-slots/`. Median `total` ms, base / new; `*` marks a cell where all three
rounds moved the same way:

| case | 800p | 1080p | 4K |
| --- | --- | --- | --- |
| Pure 1v | 3.618 / 3.611 | 4.675 / 4.672 | 5.631 / 5.640 |
| Pure 2v | 5.166 / 5.162 | 6.095 / 6.234 | 7.794 / 7.832 * |
| Pulse 1v | 3.984 / 3.979 | 5.445 / 5.427 | 6.717 / 6.693 * |
| Pulse 2v | 6.388 / 6.366 | 7.983 / 8.042 | 10.905 / 10.955 * |
| HD 1v | 6.582 / 6.487 | 7.547 / 7.541 | 10.316 / 10.422 |
| HD 2v | 10.585 / 10.622 | 11.213 / 11.154 | 16.391 / 16.235 * |

The largest gap is Pure 2v at 1080p (+2.3 %), and it is not consistent: the new build was 6.114 ms
against 6.139 in the first round, then 6.366 against 6.094 and 6.234 against 6.095. The four cells
that moved the same way in every round go both ways, all within 1 %. fps differs by at most 1.7.
Raw: `data/bench/deck-adr0123-slots/all.out`. **Still owed:** the S24.

**Deck frame time, ADR-0129 5a's checkpoint (2026-12-21), the last Deck run.** `bebcc3d8dd` against
`4476ec8538` (a plan per view, not yet per frame), same harness in `~/oag-perf/adr0129-5a/`. Median
`total` ms, base / new; `*` marks a cell where all three rounds moved the same way:

| case | 800p | 1080p | 4K |
| --- | --- | --- | --- |
| Pure 1v | 3.685 / 3.686 | 4.319 / 4.489 | 5.455 / 5.374 |
| Pure 2v | 5.294 / 5.275 | 5.831 / 5.783 | 7.601 / 7.545 |
| Pulse 1v | 4.128 / 4.164 | 5.303 / 5.359 | 6.437 / 6.530 |
| Pulse 2v | 6.871 / 6.912 | 7.588 / 8.088 * | 10.609 / 10.751 |
| HD 1v | 7.052 / 7.049 | 7.914 / 7.526 * | 10.442 / 10.374 |
| HD 2v | 11.202 / 11.149 | 11.358 / 11.253 | 16.189 / 16.099 |

Pulse 2v at 1080p is slower in every round (7.588 / 8.088, 7.572 / 7.778, 7.997 / 8.433: +0.2 to
+0.5 ms), the one consistent loss; HD 1v at 1080p is faster in every round (-0.2 to -0.4 ms). Pure 1v
at 1080p (+3.9 %) reverses in round 3. The final 5a head (`b8bef5fba0`) reworks the split path this
cell runs, so it is unmeasured on the Deck; **open:** the Pulse 2v cell old against new on one machine
before 5b. Raw: `data/bench/deck-adr0129-5a/all.out`. The maintainer ended Deck runs here.

**Desktop frame time, ADR-0129 5b's two-view plan (2026-12-22): flat.** `bebcc3d8dd` against
`f920914206`, release builds, Pulse in a two-view split at 1920x1080 (`scripts/bench-render.py run
pulse --views 2h,2v --size 1920x1080 --binary ...`), integrated GPU, three interleaved rounds with
the base run twice as a control. Same tick count (6897) and `final_state_hash`
(`a5bcb148d0f261f2`) in all 18 results. Median of three rounds, ms:

| case | frame p50 base / control / new | frame p99 base / control / new |
| --- | --- | --- |
| 2h | 4.016 / 3.987 / 4.062 | 5.599 / 5.677 / 5.668 |
| 2v | 4.035 / 4.013 / 4.044 | 5.502 / 5.512 / 5.641 |

The new build is within 2 % of the base and control in p50; single control rounds spread
wider than that (2h p50, 3.780 to 3.992). p99 at 2v is 2.5 % up. The first base run overlapped a
test run and reads high (2h p50 5.528). Raw: `data/bench/desktop-adr0129-5b/`, not tracked.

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

**2a landed (2026-12-20), [ADR-0127](../../docs/architecture/adr/0127-adr-0123-step-2a-is-accepted.md)**:

- `Material`, `Surface` (one variant per HD program, the Pulse sea and shine mask, the weapon
  looks), `Reflection`, `ZoneRole` and `WeaponLook` are in `crates/mesh/src/mesh/material.rs`;
  `mesh/material/encode.rs` is the one place that writes a program code or rate-lane code, held by
  `just check-material-encoding`. The lowering is in `oag-mesh`, not `oag-mesh-render`
  (ADR-0127 decision 4). `rcs/psp2/` (2048, Omega) is not scanned yet: that is 2b.
- One material per draw held on every HD, Pulse and Pure circuit, hull and weapon
  (`Model::mixed_material_draws`, asserted in `vertex_buffer_census_ground_truth` and
  `hd_water_ground_truth`). The walks pin `Model::shader_bytes_digest` per model in
  `crates/mesh-render/tests/model_digests.tsv`, taken from `05abf159bf`.
- Stills (1280x720, debug build, `--seed 1 --autopilot --no-audio`) `compare -metric AE` 0 old against
  new, and old against old, on HD, Pulse and Pure: single race at tick 240 and 600, Zone (HD, Pulse)
  at 300, split screen (`--players 2`) at 300. `final_state_hash` equal old, new and a second old
  run on all three (`scripts/bench-render.py run --profile debug --binary ...`). Load time
  (`--ticks 0 --screenshot` wall clock, debug, interleaved, three runs each): HD 4228 ms old, 3770 ms
  new; Pulse 2070 ms old, 2076 ms new (medians; the spread is larger than the difference).
- **Not measured: frame time on the Deck and the S24.** Lowering runs at load, so none is expected. Deck
  (build `old` and `new` AppImages, same recipe as ADR-0123 decision 4, load time is the line to read):
  `OAG_RENDER_BENCH_RACE=hd-new ./OpenAntiGrav.AppImage IMAGE --race --mode single_race --seed 1
  --autopilot --no-audio --size 1920x1080 --ticks 3000 --screenshot out.png`, old and new in turn,
  at 1280x800, 1920x1080 and 3840x2160. S24: the in-game benchmark (`docs/tools/in-game-benchmark.md`)
  on the old and new build, three runs each.
- **Glow and Lighting landed (2026-12-20)**: `Material` carries `glow: Glow` (`Constant`, or `Texel`
  with a `GlowSource`) and `lighting: Lighting` (`ambient`, `sun`, `colour_factor`). `rcs/skin.rs`
  and `rcs/pad_ne.rs` set them; `encode::glow_value`, `lighting_roles` and `vertex_colour_is_factor`
  are the only writers of the table bytes, and `check-material-encoding` now also refuses
  `texel_glow` and `slots::NO_AMBIENT`/`NO_SUN`/`EMISSIVE` outside `encode.rs` (`vertex.rs`, which
  defines the bits, exempt). Every value mapped to a clean field. The 543 model digests are
  unchanged; stills at `compare -metric AE` 0 on HD, Pulse and Pure, plus one Zone tick each.
  Pulse's sea writes a per-vertex glow constant (`vex_sea.rs`), not a table value, and stays as
  it is; 2048 and Omega (`rcs/psp2*`) are 2b.
- **2b landed (2026-12-21)**: the 2048 and Omega loaders (`rcs/psp2/`, `rcs/psp2.rs`) build `Material`s
  through `encode.rs`. One `Surface` variant per recovered program the two titles run (`WeaponGlow`,
  `VitaPhongSpecPow`, `VitaShipPaint`, `VitaTintedEmissive`, `VertexBlend`, `Tarmac`, `OmegaSnow`,
  `OmegaRock`, `IceGlass`, `PanelMap`, `ShieldNoise`, `EmissiveAdd { kind: AddKind }`, `Crowd`) and
  `Reflection::FresnelWindow` for Omega's Fresnel glass; the programs HD already had gained a field
  where 2048 or Omega writes a lane differently (`ChevronCombine`, `ElectricityAudio::squared_taps`,
  `CannonBolt::colour_tap`), which HD fills with what it wrote before. `Lighting::UNLIT` and
  `Lighting::SUN_ONLY` replace the slot-word bits in `psp2.rs`. The duplicate `PadClass` of
  `psp2/circuit_pads.rs` is `oag_vex::pads::PadClass`.
- The `PROGRAM_*` constants are private to `mesh/material/programs.rs`. `encode::Program` names a program;
  `rows_of`, `carries_any`, `pad_bar_class`, `as_pad_bars` and `live_row` are how the race finds a row and
  writes its live tint and offset (`Drawable::write_program_glow` takes a `Program`).
  `just check-material-encoding` scans every loader and refuses a `PROGRAM_` name in any `.rs` or
  `.wesl` outside `mesh/material/`. `WEAPON_PROGRAM_BITS` (`vertex.rs`) is the role-bit mask of the weapon
  looks, a different thing that happens to contain the letters.
- 2048's equaliser surface (`rcs/psp2/eq.rs`) writes no row; it takes `Lighting::UNLIT` for its
  slot bits.
- Proof: `Model::shader_bytes_digest` of all 2,079 models `shader_census_ground_truth` builds with real
  textures (2048 975, Omega 1,104, one digest per model) is pinned in
  `crates/mesh-render/tests/model_digests.tsv`, taken from the loaders before this change and unchanged
  after. Changing `VitaShipPaint`'s lowering turns `w2048_race_materials_are_the_baselines_programs` red.
  Stills (1280x720, `--seed 1 --autopilot --no-audio`, tick 240 plain and tick 300 Zone with
  `--zone-spectrum-test`) on 2048, Omega, HD and Pulse: `compare -metric AE` 0 old against new and old
  against old. `final_state_hash` equal (`scripts/bench-render.py run --profile debug`).
- **Not measured: frame time on the Deck and the S24**; lowering still runs at load.

**Model holds Materials landed (2026-12-21), ADR-0128**, branch `model-materials`:

- `Model::materials: Vec<Material>` replaces `Model::emissive`; `Material` gained `pad_bars`
  (2048's and Omega's per-pad light-bar copies). The row encoding (`Emissive`, the rate codes,
  `Program`, the `PROGRAM_` constants, `row`/`rows`, `rows_of`, `carries_any`, `runs`, `live_row`,
  `pad_bar_class`, `shader_bytes_digest`) is `oag_mesh_render::mesh_render::encode`; `Emissives::of`
  lowers the materials when the table is uploaded. `oag-mesh` names no row (`just
  check-material-encoding`).
- ADR-0127's three reasons, as built: (1) the table stays shared, deduplicated and capped; each
  loader finds-or-pushes by `Material` value, and every digest shows that is the same table as
  by row; (2) the mid-load read-backs read the `Material` (`holo_billboard`'s routing, `water`'s and
  `vex_water`'s block lanes, `vex_sea::still`, `vita_slots`' dedupe, `billboard_glass`' second UV,
  `psp2/crowd`'s report, `psp2/circuit_pads`, `alpha_emissive` and `water`'s picture-add test);
  (3) the gantry pushes `Material { zone: ZoneRole::Exempt, .. }` and the hull overlay clears
  `materials`. The race's live writes take `Program` and `ProgramRow` handles over `&[Material]`.
- Proof: the 2,622 lines of `model_digests.tsv` regenerate from the new walk identical to the old
  walk on the same commit (the digest is now taken over the lowered rows, `encode::shader_bytes_digest`);
  changing `VitaShipPaint`'s lowering turns both 2048 walks red. Stills (1280x720, debug, `--seed 1
  --autopilot --no-audio`) `compare -metric AE` 0 old against new and old against old: five titles at
  tick 240, HD and 2048 Zone at 300, HD Zone with the start gantry's card at 100, Omega Zone at 90,
  2048 and Omega with lit pad bars (1470, 870), Pulse's absorb overlay (730). `final_state_hash` equal
  on Pulse and HD. Load time (debug, interleaved): HD 2787 ms old, 2793 ms new; 2048 8159 old, 8151
  new (medians of five, new run first).
- **The slot words followed (2026-12-21)**: a loader names each draw's look, a whole `Material`,
  in `Model::looks`, and `DrawCall::look` (`Look { index, vertices }`) names the entry and the
  vertices the draw emitted (a span, since Talon's Junction carries chunk vertices no index names,
  and the digests pin their bits). HD's `material_slots` take their look from `Model::looks` entry
  for entry; `Model::material_glow` and `material_colour_factor` are gone. `encode/slot_word.rs`
  (moved from `oag-mesh`) and `encode::lower` write the role, lighting and glow bits; the race
  lowers in place in `Drawable::new` (it re-uploads the vertices each frame), the mesh path and the
  digests lower a copy. 2048's and Omega's light inputs and the refraction role are looks too;
  `psp2::refraction::clear` turns the glass's looks plain. Every pinned digest is unchanged; the
  rule in `check-material-encoding` now refuses any lighting bit, role bit or texel glow written in
  `oag-mesh`'s code.
- **The `.vex` glow and the preview's light followed (2026-12-21)**: a Pulse or Pure batch's glow,
  the sky dome's mask and the `.vex` sea's value are each a draw's look (`Glow::Constant`), and
  `oag-game`'s PS4 card preview gives its atlas draws an unlit look instead of writing
  `NO_AMBIENT`/`NO_SUN`. `check-material-encoding` scans `crates/game/src` too and refuses a
  non-zero vertex glow written in `oag-mesh`. Draws a pass drops (`keep_nearest`, a merge's far
  tiers, the refraction meshes left out of the main view) leave their looks in
  `Model::stray_looks`, so the vertex buffer is the same whichever draws remain. Pulse's and
  Pure's pinned digests are unchanged.
- **A stale-span bug on main, fixed here**: `psp2::refraction_only::compact` rebuilt the
  refraction target group's vertices after the loader named its looks' spans, so 2048's Vineta K
  target lost its light bits (5,807 pixels at tick 900). `compact` now remaps each span; the
  track lowers at the top of `Scene::new`, before the shine and caustic copies; the flyer's
  `rebuild`/`reflect` and the card preview lower before they cut. `encode::lower` asserts in
  debug builds that every index a draw names lies in its look's span.

**3 landed (2026-12-21), ADR-0123 decision 1's line for a view**, branch `viewpass-3`:

- `ViewPass` (`crates/raceplay/src/scene/view_pass.rs`) holds no wgpu type and borrows nothing (no
  lifetime; `owned::<ViewPass>()` is a compile-time check in `record.rs`, and
  `plan::tests::the_view_pass_file_names_no_gpu_type` reads the file for `wgpu`). Its draws are
  `Draw` values; a drawable is a `DrawId { pool, index }` (`draw_ids.rs`), looked up by the
  `Recorder`'s `Drawables`, a table of slices `Scene::draw_pools` builds per frame. A pool with
  nothing at an id is skipped by the recorder, so the decision names a draw without asking the pool.
- What was in the way, each turned: the target view and the timestamps go in `PassTarget`, and come
  back in `ViewHandles` beside the pass; `EffectsDrawn` is split into plain counts (`EffectsDrawn`, in
  the pass) and the `Drawer` clones (`EffectDrawers`, in `ViewHandles`); the ghost's hull is
  `GhostDraw { slot, batches, fade }`, the recorder builds the `Hull` from `ships[slot]`
  (`Drawable::ghost_batches`, `ghost_hull`); `&Drawable` is a `DrawId`. **`Interleave::draw` needed no
  change:** the pass holds only `flare_keys: Vec<u32>`, and the callback is made inside
  `Recorder::draw_track` from the exhaust drawer, so it was already on the recorder's side (the thread
  lagged the code).
- The decision is `plan::plan_draws`, a function of a `Race`, a `Roster` (which hull bounds, wrecks,
  flares, plumes and shells the scene holds) and `Live` (how many of each weapon the uploads wrote), so
  a test lists a view's draws with no device: `plan::tests` (fixture race, runs everywhere) and
  `pulse_and_hd_lists_differ_only_in_the_ribbons` (Pulse and HD off the discs). Eight `draw_*` helpers in
  `wreck`, `zone_end`, `ship_debris`, `shine`, `absorb_*`, `weapon_models` and `frame/beam` moved into it.
- `prepare_view` takes a `PassTarget` and returns `(ViewPass, ViewHandles)`; its
  `too_many_arguments` allow is gone (`check-too-many-args`: 166 exemptions to 165).
- **`check-wgpu-reach` did not fall for `oag-raceplay` (795 before and after).** The handles and the
  recorder are still in `oag-raceplay`; the count falls when the recorder moves behind a backend
  crate (steps 5 to 8), not here.
- Not built, as briefed: `ViewPlan` fields past what `ViewPass` needed (`projection`, `view`, `lighting`,
  `writes`/`reads` are still the pass's own scalars and the scene's targets), `FramePlan`, `Backend`.
- **Not measured: frame time on the Deck and the S24.** Deck (AppImages of `main` and the branch, same
  recipe as step 1b; read `cpu_us` of the split case, `record_us` is the whole call):
  `OAG_RENDER_BENCH_RACE=hd-new ./OpenAntiGrav.AppImage IMAGE --race --mode single_race --seed 1 --autopilot
  --no-audio --size 1920x1080 --players 2 --split-cut vertical --ticks 3000 --screenshot out.png`, old and
  new in turn, three each, at 1280x800, 1920x1080 and 3840x2160. S24: the in-game benchmark
  (`docs/tools/in-game-benchmark.md`) on the old and the new build, three runs each.

**4 landed (2026-12-21)**, branch `fx-pipelines-4`:

- `oag_fx_render::pipeline::desc` is the plain-data description (`Description`: entries, fragment
  constants, vertex buffers, topology, cull, depth test/write/bias, colour format, `Blend`, write
  mask, velocity role, sample count; `Binding` for textures, samplers and uniforms).
  `pipeline::lower` is the only `create_render_pipeline` call in the crate (14 before, 1 after).
  `pipeline::tests` reads `desc.rs` for `wgpu` and walks `src/` for any other creation call. No
  site needed an escape hatch: mod shaders pass their own module to the same function.
- The blend constants are `oag_mesh::mesh::Blend`, which gained `BlendFactor::Zero`.
  `Scene`'s `trail_blend` is now a `Blend` too.
- `check-wgpu-reach`: `oag-fx` 1261 to 814, `oag-raceplay` 795 to 791.
- Proof: with a temporary log at every creation call, the pipeline and bind group layout
  descriptors of a race (handles stripped) are identical old and new on Pulse PSP and PS2, two
  Pulse weather circuits, Pure, HD (one view and split), 2048 and Omega, at MSAA off and (without
  the split and PS2) at 4x. 136 pixel readbacks of the
  crate's draw tests (flash, cloud and mist added by a temporary test) are identical, old against
  old as control. Race stills `compare -metric AE` 0, the cockpit hit and screen flash
  (`--force-quake 300:1 --camera-view internal`) and the cloud field (`05_Track`, tick 1970) among
  them; `final_state_hash` equal on Pulse and HD.
- Heat haze and a mod's shader were drawn in no race still; the draw tests above cover them.
- **Not measured: frame time on the Deck and the S24.** Lowering runs at pipeline build only, so
  none is expected.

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
4. ~~**2b, size L (45), medium (50).**~~ Landed, see above. The 2048 and Omega loaders (`mesh/rcs/psp2/`). Then make the
   `PROGRAM_` constants private to the lowering; seven files of `oag-raceplay` look rows up by them
   (`drawable/program_glow.rs`, `detonator_look.rs`, `load/roster.rs`, four under `scene/`) and need a
   typed handle.
5. ~~**3, size M (45), medium (45).**~~ Landed (2026-12-21), see "3 landed" below.
6. ~~**4, size L (45), medium (50).**~~ Landed (2026-12-21), see "4 landed" below.

Steps 6 to 8 of the ADR are replaced by ADR-0133's steps A to E; step 5 has stereo 3D as its milestone (ADR-0129).

Next: [ADR-0129](../../docs/architecture/adr/0129-adr-0123-step-5-the-frame-as-data-with-stereo-3d.md)
accepts step 5 with stereo 3D as its milestone (2026-12-21). 5a landed as a checkpoint (below);
5b (two eye views) builds on it. Take an S24 baseline first, since steps 1a to 4 never got one.

**5a, checkpoint (2026-12-21)**, branch `frameplan-5a`:

- `crates/raceplay/src/scene/frame_plan.rs` (no GPU type; `tests::the_frame_plan_file_names_no_gpu_type`)
  holds `FramePlan { targets, passes }`. `plan_frame(&FrameFacts)` decides it from plain values
  (`Scene::frame_facts` reads them off the scene and the race): `PortalView`, `ShadowMaps
  { mapped_only }`, `AdvertCards`, `Glass(ViewPlan)` (HD's behind-the-glass view, narrowed, or the
  planar mirror, `view * mirror`, `flip_x * projection`, `drawn` false below the floor, which still
  clears), `ProbeBlend`, `View(ViewPlan)`, `OverScene` (wakes, lens and sun flare), `Post(PostChain)`
  (`Hd`, `Omega`, `Wo`, `Bloom`), `BoostZoom`, `MotionBlur`, `PhotoFx`, then the caller's `Hud` and
  `BloomComposite`. A `ViewPlan` holds `role`, `view`, `projection` (unjittered), `viewport`,
  `writes` and `reads` (`TargetId`).
- **How the recorder follows it**: every pass site calls `FramePlan::step`/`runs` and encodes
  nothing the plan does not hold; a site out of the plan's order, or a planned pass no site took
  (`FramePlan::finish`), fails a debug assertion, and every target a view names must be one the plan
  declares. `prepare_view` and `finish_view` take the plan in place of the viewport, and the main
  view's matrices come from it. A split view's plan travels with its log from `Views::prepare` to
  `submit_view`; the portal view builds its own, ending at its scene pass.
- **One plan is one view's frame.** A whole picture's plan is the frame; a split's views each have
  their own, and the split's frame-level passes stay where they were (see Open).
- Unit tests (`frame_plan/tests.rs`, no device): the reflection's `writes` precede the view that
  `reads` it, above and below the water; the glass likewise; a whole picture's full order; a later
  split view's (mapped shadows only, no chain); the portal's; the cursor's skips and both debug
  failures. Moving the glass entry after the view in `plan_frame` turns
  `a_planar_reflection_is_written_before_the_view_that_reads_it` red. The `declares_its_targets`
  assertion caught a portal plan that named an undeclared target before any race ran.
- `check-wgpu-reach`: `oag-raceplay` 784 before and after (no pass setup left the crate; the plan
  adds no reference). `check-too-many-args`: 154 exemptions, none added. `check-size`: `frame.rs`
  1,345 to 1,365.
- **Proof (debug builds of `bebcc3d8dd` and the branch, 1280x720, `--seed 1 --autopilot --no-audio`):**
  a temporary `eprintln!` at each of the 49 non-test `begin_render_pass`/`begin_compute_pass` sites
  (file, site index, label; `OAG_WGPU_DEBUG=1`), not committed. With `OAG_RENDER_BENCH_RACE` set
  every tick draws a frame, so a 600-tick run logs every pass of 600 frames. Sixteen cases: Pulse
  240, 600, Zone 300 (`--zone-spectrum-test`), split 300 (`--players 2`); Pure 240, 600; HD
  (Talon's Junction) 240, 600, Zone 300, split 300; HD Moa Therma (`/data/environments/03_track/track.vex`,
  planar reflection) 240; HD Vineta K (`/data/environments/01_vineta_k/track.vex`, behind the glass)
  240; 2048 240, 600; Omega 240, 600. Old against old and old against new: every pass log
  byte-identical (1,203 to 22,779 passes a run; HD's probe blend and the glass pass among them),
  every still `compare -metric AE` 0, every `final_state_hash` equal. Moa Therma and Vineta K
  again at ticks 1200 and 2100 (in Vineta K's glass tunnel at 1200), still and the target itself
  (`OAG_DUMP_BEHIND_GLASS`): AE 0 old against old and old against new, the mirrored Moa Therma
  scene and the tunnel's picture in the dumps. No 2048 or Omega circuit in the set blends hull
  probes; the probe entry is proven on HD, whose hulls run the same compute pass.
- Four more cases for the entries the sixteen never ran, the same way: motion blur (`--motion-blur
  high`) on Pulse and HD at 600, and the `oag.window` example's portal view (`OAG_MODS` on
  `assets/mods/examples`, `[mods] enabled = ["oag.window"]`) on Pulse at 548 with the blur and on
  HD Time Trial at 1022, the ticks `mod_shader_frame_ground_truth` uses. The portal draws (its
  `portal view from` debug line) in debug builds, so the plan's order assertions ran through it.
  Pass logs byte-identical, AE 0, hashes equal, old against old and old against new.
- **Not measured: frame time.** The plan is a few small allocations per view per frame.
  The lead's Deck run of this checkpoint (`4476ec8538` against `bebcc3d8dd`) is the number. Deck
  (ADR-0129 section 5): base `bebcc3d8dd`, head the branch, headless gamescope, `--seed 1
  --autopilot --no-audio --frame-log --render-scale 100`, 26 s, first 6 lines dropped, three rounds,
  median `total` ms, one and two views at 800p, 1080p and 4K.

**5a, one plan per frame (2026-12-21)**, branch `frameplan-5a`, `c1a65bfac7`:

- `FramePlan { targets, before, views, after }`: `before` is the frame's `PortalView`, `views[i]`
  view `i`'s own passes (`ShadowMaps` to `BoostZoom`, and a whole picture's `Post`, `MotionBlur`,
  `PhotoFx`), `after` a split's `SplitPost(PostChain)`, `SplitBloom` and `SplitBlur`, then the
  caller's `Hud` and `BloomComposite` in the title's order (`bloom_under_hud`: Pure's composite
  before the HUD, Pulse's over it). Each run of passes is a `Steps` with its own cursor, since a
  batched split prepares every view before it encodes any view's post passes.
- `plan_frame(&FrameFacts)` plans one view (a whole picture, a window, a portal);
  `plan_split(&[FrameFacts], SplitFacts)` a split. `Scene::plan_split_frame` reads each view's
  facts with the scene's cells pointed at that view (`enter_view`) before the first is drawn, and
  puts the layer, history and viewpoint back. `prepare_view` debug-asserts that the camera the plan
  holds is the one the view draws with; `Views::prepare` that the viewport is.
- Every recording path follows the one plan: `render_slots` steps `before` and `after`, the
  interleaved path calls `render_steps` with `plan.view(i)`, and `SplitViews` carries the plan to
  `Views::prepare` and `submit_view` (batched and overlapped). The bloom's `post_stage` still runs
  on every title (it moves the folded log), and asks the plan inside.
- `Pass::writes`/`reads` name every pass's targets. Unit tests (16): a later split view reads only
  what an earlier pass of the frame wrote (every title's chain, the bloom on and off), and a whole
  picture likewise; a split's chains, bloom and blur after its last view, each view under its own
  camera and rectangle; the bloom off still clears its lanes and composites none; a later window
  reuses the frame's work; Pure's composite before the HUD. Moving the split's first `after` entry
  into `before` turns four red, the cross-view rule among them.
- Proof, as for the checkpoint (debug builds of `bebcc3d8dd` and `c1a65bfac7` with the temporary
  pass log, uncommitted; every baseline retaken after the Mesa upgrade): the sixteen cases, the four
  blur and portal cases, and twenty split cases: Pulse and HD two-way under each
  `OAG_SPLIT_RECORDING` (`interleaved`, `serial`, `reversed`, `threaded`, `overlapped`), Pulse with
  `OAG_SPLIT_SUBMIT=views`, Pulse three-way and HD four-way with the blur, Pure, 2048 and Omega
  two-way (each title's split chain), HD Moa Therma two-way (the mirror per view), Pulse two-way
  with the bloom off (`render_profiles."Wipeout Pulse".bloom = "off"`), and the `oag.window` portal
  in a Pulse two-way at 548 and an HD two-way at 1022 (`portal view from` logged). Plus Moa Therma
  and Vineta K at 1200 and 2100 with the target dumped. Old against old and old against new: every
  pass log byte-identical (up to 60,713 passes a run), every still and dumped target AE 0, every
  `final_state_hash` equal; no debug assertion fired in any new run.
- The session's own race path, the frame loop a window runs: a windowed `--race` prints no state
  hash and does not stop at a tick, so each title's race went through `--drive` (the real
  `Session`, `Stage::race` and `Session::frame`, one tick a frame, menus walked; 2048 through
  the race its front end starts after `boot`), hash at tick 600, `bebcc3d8dd` against
  `c1a65bfac7`: equal on all five titles. The window itself: each title's `--race` in an Xvfb
  window on lavapipe for 90 s with the branch's debug build, no panic, the race drawn in the window.

