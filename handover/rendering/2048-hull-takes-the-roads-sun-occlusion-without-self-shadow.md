---
status: partly-wired
titles: [2048, hd]
updated: 2026-12-08
summary: "2048's hull reads HD's road sun-occlusion map only (linear, bilinear), no self-shadow; wire a HullShade variant, clear table, lit-only casters"
size: S (60)
difficulty: medium (55)
---

# 2048's hull takes the road's sun occlusion, without the self-shadow

2026-12-08, lane `hull-shade-2048`. Evidence:
[ship-shadows.md](../../docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md), "Does 2048 shade its hull from a
per-craft map? Yes, from the track's baked sun visibility" (confidence 75, static read, two sites per link).

## Open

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
  2048). **Open: step 2 (the clear table), the default tier (2048 is `Unbuilt`, so a player's default is `off`), the
  slot-sort and tile layout.**
- **Wire, in order (struck where done):**
  1. Add a `HullShade` variant whose hull reads the road mask alone (for example `RoadMask`) and set it on 2048. Check
     `oag_raceplay::scene::frame::shadow::render_sun_occlusion` and the hull's layer word (`layer + 1` / `-word`), which
     keys on the variant today. A test must fail if 2048 falls back to the self term.
  2. 2048's clear value: 0.0 (no sun outside any chunk's reach), and 1.0 on `17/18_Track` (Talon's Junction),
     `23/24_Track` (Tech De Ra) and `07/15_Track` (Sol 2). That is the same rule as HD's, and HD's is unwired too
     (`ship-sun-occlusion.md`, "The six names are three circuits"). One rule wired for both titles closes both.
  3. Casters: lightmapped sub-meshes only (sub-mesh bit `0x2`, technique `NovaShipOcclusion`). Ours draws every chunk
     in reach (HD's "second divergence" on `ship-sun-occlusion.md`).
  4. Gate: the hull takes this path only when the craft has an IBL probe (`ModelInstance_Setup_q` clears the craft's
     `0x40` otherwise). Check whether ours ever runs a 2048 circuit without one.
- **A question for the wire lane (not RE).** 2048's `original_shadows` is `Unbuilt`, so the `original` tier draws
  nothing there, and the `mapped` tier forces `RoadMaskTimesSelf` on every title. Decide whether the new variant runs
  under `original` (which means building 2048's `original` tier, including the road craft shadow that
  `ship-shadows.md` "What the caster pass writes" says ours already draws) or under `mapped` for 2048 only. Ask the
  lead.
- **The box is HD's** (confidence 60): a 12-unit cube around the craft, 70 deep either side along the sun, which is
  what `oag_render::shadow::occlusion` already uses. **Chosen until read** (the page's "The open values"): the atlas filter (four unresolved `SceGxm` NIDs in `0x8103fe72`), and the point the
  slot sort uses (`FUN_8102d6d2`). A craft past the nearest eight samples the road's craft-shadow map instead (open
  edge; ours can draw full sun there).
- **The encode is read: 2048 stores and reads the mask linear** (2026-12-08, `hull-occl-encode`, live on Vita3K: colour
  surface gamma 0, texture gamma 0, confidence 80; `ship-shadows.md`, "Read live on Vita3K"). HD's is sRGB-encoded, so
  `occlusion.wesl`'s encode must be off for 2048 (a 12/255 road texel gates the sun at 0.047, not 0.24). Sample the atlas
  bilinear (min and mag filter linear, read live). The draw-order overlap rule agrees with ours (no depth surface, no depth
  test). Still unread: a written texel (the target is not written back to guest memory; needs RenderDoc) and the clear on
  a native circuit.
- **Omega is not affected.** Its hull samples `shadowMap`, the depth map `CircuitAndSelf` draws
  (`track-shadow.md`, "Wired").

## Next Steps

1. Read `crates/raceplay/src/scene/frame/shadow.rs` around `render_sun_occlusion` and the hull's occlusion-layer word,
   then add the variant (step 1 above). About 2 hours with a test.
2. Wire the clear table for 2048 and HD together (step 2), with a ground-truth test on the six keys.
3. Compare the Empire Climb and Queens Mall pairs' hull boxes before and after. The `2048-grid-dark-bias` thread's
   hull-box numbers are the baseline.
