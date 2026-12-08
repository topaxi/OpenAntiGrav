---
status: re-first
titles: [2048, hd]
updated: 2026-12-08
summary: "Draw set, order, box fit wired; 2048 defaults to original. Open: Moa Therma hull 11 grey dark, not in the occlusion map"
size: M (55)
difficulty: medium (55)
---

# 2048's hull takes the road's sun occlusion, without the self-shadow

2026-12-08, lane `hull-shade-2048`. Evidence:
[ship-shadows.md](../../docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md), "Does 2048 shade its hull from a
per-craft map? Yes, from the track's baked sun visibility" (confidence 75, static read, two sites per link).

## Open

- **The draw set is wired (2026-12-08, `2048-occl-draw-set`; `ship-shadows.md`, "Which sub-meshes the pass draws", 85).**
  The original walks a load-time list of the mesh objects named `wohdtrack` (no pad, reflect or refract name), tests
  each object's authored sphere, and draws its lightmapped submeshes in order. Ours now does the same; Moa Therma's and
  Ubermall's grid frames draw the original's captured index lists exactly, and layer 0's centre reads 254.5 and 255.0
  (original 254.7 and 255.0). Hull window over the 15 pairs, `off` / `original` before / after: per-pixel mean absolute
  grey 24.8 / 23.9 / 21.9, difference of window means 8.2 / 9.2 / 6.5. **`original_shadows: Built` for 2048 can go ahead
  on these numbers** (done 2026-12-08, `2048-occl-box-fit`: `Built`, so a fresh profile starts on `original`; an existing install keeps the `shadows` value the game wrote, `off`, with no migration, maintainer's call): both metrics put the fixed `original` closer than `off` on average; on the window means it is
  further on four pairs (moa-therma by 8 grey, chenghou-project 6, dlc-vineta-k 3, modesto-heights 1), on the per-pixel
  metric moa-therma and ubermall are closer than `off`. The lead decides the flip (step 2 below). ~~Open: the whole-tile
  lit share (Moa Therma 43 % against 56 %, Ubermall 60 % against 87 %), which needs the box fit read.~~ **Done
  (2026-12-08, `2048-occl-box-fit`; `ship-shadows.md`, "The box the atlas is fitted to", 85):** the box is a cube of
  half-side 6 in the craft's frame through the drawn (0.75-scaled) matrix, turning with the craft; layer 0 now reads
  57.1 % / 87.9 % lit against the original's 56.1 % / 87.4 %. **The hull window does not move** (MAE 21.86 before and after,
  Moa Therma 83.9 against 95.0): the 11 grey is not in the occlusion map.
- **HD keeps the old selection** (every chunk in reach, model order): its walk is a runtime list, not 2048's name list,
  and which chunks it holds is unread (`ship-shadows.md`, same section; next: the writers of renderer state `+0xa11c`
  and `+0xc180` in HD's `EBOOT`).

- **The law to wire.** The eight craft nearest the camera each get a tile of one 128 x 128 one-channel atlas. Tile 0 is
  128 x 64, tile 1 is 64 x 32 and the rest are 32 x 32. Into each tile the lightmapped track sub-meshes in the craft's
  sun column are drawn from the sun as their own `lightmap.a`. The hull multiplies one plain sample of it into the sun's
  diffuse `N.L` and the sun's lobe. The IBL ambient and the reflection do not take it. **No ship material binds
  `shadowMap`, so the hull has no self-shadow and no ship-on-ship term.**
- **Ours today.** 2048 runs `HullShade::RoadMaskTimesSelf` (`crates/2048/src/lib.rs`), which is HD's road mask times the
  craft's own depth map. The road half (`oag_render::shadow::occlusion`) is the original's mechanism already. The self
  half is not in 2048.
- **Wired (`hull-occl-wire`): steps 1, 3 and the encode.** `HullShade::RoadMask` on 2048, `MaskLaw::LinearLightmapOnly`
  (linear store, lightmapped casters only), tests `only_2048_takes_the_road_mask_alone_and_linear` and
  `a_linear_map_stores_the_lightmap_alpha_as_is_and_draws_only_lightmapped_roads`. Pairs run `--shadows original`
  already, so no tier change was needed to see it. Step 4 not modelled (every craft read had a probe; ours has none for
  2048). **The clear table landed (`occl-clear-wire`, `Title::occlusion_clear`; map-edge only, frames identical). Open: ~~the default tier~~ (`Built` since 2026-12-08), the
  slot-sort and tile layout.**
- **Wire, in order (struck where done):**
  1. Add a `HullShade` variant whose hull reads the road mask alone (for example `RoadMask`) and set it on 2048. Check
     `oag_raceplay::scene::frame::shadow::render_sun_occlusion` and the hull's layer word (`layer + 1` / `-word`), which
     keys on the variant today. A test must fail if 2048 falls back to the self term.
  3. Casters: lightmapped sub-meshes only (sub-mesh bit `0x2`, technique `NovaShipOcclusion`). Ours draws every chunk
     in reach (HD's "second divergence" on `ship-sun-occlusion.md`).
  4. Gate: the hull takes this path only when the craft has an IBL probe (`ModelInstance_Setup_q` clears the craft's
     `0x40` otherwise). Check whether ours ever runs a 2048 circuit without one.
- **The wire lane's question, answered by measurement** (2026-12-08, `2048-original-shadow-tier`; numbers and method in
  `ship-shadows.md`, "What `--shadows original` already draws on 2048, against the pairs"). The premise was off:
  `original_shadows` only picks the *default* tier (`render_profile::default_shadows`, `cpu_governor::authored_shadows`);
  no pass reads it, so an explicit `original` already draws the road craft shadow and the `RoadMask` hull on 2048, and
  `mapped` already keeps `RoadMask` there. Nothing needs building under `original`; the question is the default.
  Build plan, in order:
  1. **The layer-0 read is done** (2026-12-08, `2048-atlas-renderdoc`, RenderDoc on Vita3K, `ship-shadows.md`, "Read from a
     RenderDoc capture", confidence 85-90): the original's atlas clears to 0, lays its tiles out as the static table, tests no
     depth and writes the lightmap alpha. **Under the player's craft the original reads lit (255) on Moa Therma and Ubermall,
     and ours' layer 0 reads 0** (Ubermall: every texel); on Empire Climb (native) both read 255. So the residual is the mask
     (D ~ 255, each circuit seen on one boot), only on the two DLC circuits. **Isolated in ours** (ship-shadows.md, same section): the
     geometry, cull, box and caster filter are fine (a forced mask of 1 fills the layer; the vertex carrier alone fills it;
     `cull_mode: None` changes nothing); **the lightmap's alpha reads 0 across the box on both DLC circuits** while its red
     channel decodes and the original's host copy has alpha 255. **Step 1 done, claim false (2026-12-08, `2048-lmap-alpha`): the decode is clean (ship-shadows.md, "Why ours' layer 0 reads black"); the cause is the pass's draw set and order. ~~New step 1: read which sub-meshes the original draws into slot 0 and in what order~~ done (`2048-occl-draw-set`, the bullet at the top of Open).** (Struck: read the GXT format word of
     `moa_therma` / `ubermall` `nova_mesh_combine_track_*-lmap.gxt` and `oag_texture`'s alpha for it** (about an hour; a
     decode fix, then the road's own light on those circuits may move too.). Gate: ours' layer-0 centre 9 x 9 mean at or above 250 on both
     pairs (the original reads 254.7 and 255.0) and the hull window within about 10 grey of the original (92.6, 123.9).
     Talons Junction (original near black, ours barely moves, the opposite sign) was not captured: capture it next.
  2. ~~**Then `original_shadows: Built` in `crates/2048/src/lib.rs`** (~~not yet: with the DLC masks black it makes moa-therma and
     ubermall hulls worse by 2-9 grey by default~~; the masks are fixed, see the top of Open: ready for the lead's call) (a one-line title-data change, ADR-0058). What it does:
     a new profile and a profile with no `shadows` key start on `original`; a saved `off` survives; the governor's
     authored tier becomes `original`. Update the `Shadows::Original` and `OriginalShadows::Unbuilt` doc comments (2048
     leaves the Unbuilt list) and `docs/rendering/shadows.md`'s built-on list; `settings::tests` already derives the
     expected default from the title. Passes and their order: unchanged (`render_shadow_map` coverage map, then
     `render_sun_occlusion`).~~ Done 2026-12-08 (`2048-occl-box-fit`); `a_fresh_install_defaults_shadows_per_title` pins 2048 by name.
  3. **Keep `mapped` as it is for 2048:** road mask alone on the hull (already the case) plus the project's own depth-map
     self shadow, which the original lacks. It is the beyond-original tier, offered on every title.
  4. ~~Flip even before step 1 only if a maintainer accepts moa-therma and ubermall hulls reading too dark by default
     (24.4 grey `off` and 23.6 `original`, a wash)~~: moot, the masks are fixed (21.9 `original` against 24.8 `off` now).
  The road light on 2048 reading 15 to 20 percent strong is a separate open item and shows up as a residual in every
  number above.
- **Notes on the two open edges (not part of the plan).** Empty layers stay unnamed (below); a craft past the nearest eight reads the road's craft-shadow map (last bullet of this group).
- **Empty layers stay unnamed.** The clear value only reaches the hull through a partly covered map; a layer no chunk drew
  into is left unnamed (full sun), so a craft over nothing reads lit on a `0.0` circuit where the original reads black.
  Naming it would darken craft off authored geometry on every `0.0` circuit: a decision for the lead, not wired.
- ~~**The box is HD's** (confidence 60)~~: read and wired, 2048's own cube (`OcclusionBox::CraftCube`, 85). HD keeps the
  12-unit square, which is not HD's own fit either (HD fits the ship's bbox when it has one; values unread). **Chosen until read** (the page's "The open values"): the atlas filter (four unresolved `SceGxm` NIDs in `0x8103fe72`), and the point the
  slot sort uses (`FUN_8102d6d2`). A craft past the nearest eight samples the road's craft-shadow map instead (open
  edge; ours can draw full sun there).
- **The encode is read: 2048 stores and reads the mask linear** (2026-12-08, `hull-occl-encode`, live on Vita3K: colour
  surface gamma 0, texture gamma 0, confidence 80; `ship-shadows.md`, "Read live on Vita3K"). HD's is sRGB-encoded, so
  `occlusion.wesl`'s encode must be off for 2048 (a 12/255 road texel gates the sun at 0.047, not 0.24). Sample the atlas
  bilinear (min and mag filter linear, read live). The draw-order overlap rule agrees with ours (no depth surface, no depth
  test). The written texel and the clear on a native circuit are read now (RenderDoc, above: clear 0 on Empire Climb, texels the lightmap alpha, depth test always).
- **Omega is not affected.** Its hull samples `shadowMap`, the depth map `CircuitAndSelf` draws
  (`track-shadow.md`, "Wired").

## Next Steps

0. ~~Step 1 above: the original's draw selection and order into slot 0~~ done (`2048-occl-draw-set`). ~~Next: the lead's call on
   the `Built` flip~~ done (`2048-occl-box-fit`). ~~Next: the box fit~~ done (`2048-occl-box-fit`), and Moa
   Therma's residual is not there. Next for its hull (11 grey dark, with mask, clear, draw set and box all matching): the
   hull's IBL probe and ambient on that circuit (`hull-colour.md`), then the DLC road light reading 15 to 20 percent strong.
   A read plus pair renders, about 2 hours. Optional: a PostVS solve on one Vita3K capture to read `craft + 0x48` directly
   (raises the box from 85; one boot, about an hour with stalls).
1. Read `crates/raceplay/src/scene/frame/shadow.rs` around `render_sun_occlusion` and the hull's occlusion-layer word,
   then add the variant (step 1 above). About 2 hours with a test.
2. Compare the Empire Climb and Queens Mall pairs' hull boxes before and after. The `2048-grid-dark-bias` thread's
   hull-box numbers are the baseline.
