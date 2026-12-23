---
status: re-first
titles: [hd, 2048, omega]
updated: 2026-12-23
summary: "Vineta K: HD rock-to-sand blend unread; 2048 panes match, left are the normal-mapped sample point, the target sky and one mesh's fog"
---

# Vineta K's glass refraction and arch glow: what is left

2026-10-07, `hd-vineta-ceiling`, then `hd-glass-opus` and `hd-behind-glass`. The reads and the fixes are in
[rcsmaterial.md](../../docs/formats/rcsmaterial.md), "Vineta K's ceiling: the tunnel glass reads the screen, and the
arch lights lost their glow", its section 3 "The behind-the-glass target is drawn", and
[visibility.md](../../docs/ghidra/functions/ps3-hdfury-eu/visibility.md), 2026-10-07.

**Landed (`hd-behind-glass`):** the behind-the-glass target is drawn (640x360, the sky plus the `0x10` chunks, 4/3
wider tangent, the `0x20` alternate fog, single-sided), and the glass is one opaque draw reading it. Pose A's right
ceiling panes: reference `(4, 87, 87)`, before `(135, 176, 57)`, after `(14, 72, 72)`. Lane scratch:
a scratch directory, not kept (`report.md`, `shots/`, `sweep/`).

## Open

- **2048 Vineta K: the main view leaves out the meshes named `wohdmeshrefract` (wired 2026-11-01, `psp2-glass-re`).** It is not a file field. `Environment_Load` substring-matches each track mesh object's name and sets instance flag `0x20`. `TrackPass_FilterSubmesh` (`0x813b9670`) rejects that flag in the main view and draws flags `0x30` only into the half-size `screenSpaceRefractionTex` target. Confidence 82, evidence in `docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`. There are 238 such meshes on Vineta K. The `tunnel_understruts*` are **not** among them, so the original 2048 draws them in its main view (HD's chunk 1574 has no 2048 counterpart in this rule). Wired for 2048 and Omega (`psp2::refraction_only`, `psp2_refraction_only_ground_truth`).
  - **Omega: ported (2026-11-01, `omega-glass-re`).** `TrackPass_FilterSubmesh` is at `0x01605760` with the same kind-0 `0x20` and kind-1 `0x30` tests (confidence 80, `docs/ghidra/functions/ps4-omega-eu/refraction-pass.md`). The `is_ps4` guard is gone. Omega skips 212 meshes on Vineta K, plus one on **Sebenco Climb** (`ice_tunnel_wohdmeshrefract2Shape`; the Vita's Sebenco has none).
  - **Zone keeps them (wired).** Zone pass kinds never test `0x20`: kinds 2 to 4 on the Vita, 3 to 5 on Omega. So the skip runs outside Zone only.
  - **Sebenco Climb moved, and the glass is wired (2026-11-01, `omega-icetunnel-glass`).** The icy rock sheet above the track is drawn into the target and `rt_icetunnel` samples it (`2 * Constant1 * a * G`, `a` the vertex colour, law and offsets on the Omega page). Still generic: the glass's cube reflection, snow and ice normal blends and own lit combine. Compare against the wipeout_pc native port at that spot when a frame exists.
  - The render target of Omega's kind-1 list `0x01f8f310` is not traced (`FUN_016304d0(5, ...)` in `FUN_015c63a0`).
  - **The refraction target is drawn (2026-11-01, `psp2-refraction-target`).** The left-out meshes go into a half-surface target (2048 480x272 measured, Omega 960x540 inherited) and `mt_tunnelrefraction` (2048, 26 submeshes) and Omega's `mt_`/`cl_tunnelrefraction` sample it: law `mix(fog, W * 2.0039 * D.a * G^2 + spec + lit * D^2, vis)` read off Vita3K's cached fragment SPIR-V (80). Test: `psp2_refraction_only_ground_truth` (target set == Zone's draws of the `0x30` meshes, main view == Zone minus refract, Zone has no target). The sample coordinate and the 0.75 narrowing are read on the Vita too; single-sided drawing is still inherited from HD. 2026-12-21: the 2048 panes drew near black because the glass read the picture's red lane as `D.a`; fixed (refraction-pass.md, "`D.a` was the red lane until 2026-12-21").
  - **2048's panes match the capture (2026-12-23, `vineta-k-2048`).** Two terms were missing: the alternate fog on the `wohdsecondaryfog` meshes and the glass's square of the target's linear texel (refraction-pass.md, "The alternate fog", "The target holds linear light and the glass squares it"). Omega: checked, differs on both. **Open:** (1) the original's sample point uses the normal-mapped normal, so its silhouettes are wavy where ours are straight (needs the glass's `NormalAndSpecular` picture and tangents bound); (2) the original's target has no sky behind its meshes, black instead (`scene::behind_glass::Target::build` is passed the circuit's sky; no pane of the pair sees the difference); (3) the tagged meshes of the main view (`tunnel_glasstube0_1_3`, reversed also `Cave11`) take the alternate fog in the original and the primary in ours.
  - **Open: `rt_icetunnel`'s remaining terms** (cube reflection `cubeReflectionTexSampler` with `Reflectivity*`, `SnowIceAlphaBlend`/`snow1`/`icenormal` blends, `SnowSpec`, the normal-mapped sample point): all in the 311-instruction pixel program `0x4824`, read in outline on the Omega page, not drawn.
  - A Vita3K capture of the target's draws at the tunnel would take the confidence from 82 to 90+.
- **The dunes inside the target are rock, the capture's are sand.** `and_rocktosand`'s red-channel blend mask
  (`j_rockblend5`) is read as the rock picture alone (rcsmaterial.md's table, "the red shape behind the glass"). It
  now shows through every pane that looks at the terrain.
- **The sea sheet is a smooth gradient where the capture's is rippled**: its `TC1 * R` term, the runtime 512x256
  dual-paraboloid `paraboloidReflectionTex`, is not drawn; its lower half has no disc source found (rcsmaterial.md
  section 2). This is now the largest difference at the top of the target.
  **2026-11-17 (`water-re`): no longer blocked.** The probe is the circuit's sky (hd-track-tone.md, drawn for the
  glass), and the three wave taps' scales and scroll rates are read (`docs/rendering/water.md`, "HD/Fury: Vineta K
  and Amphiseum"). Wiring is lane 1 of [water-setting-across-titles.md](water-setting-across-titles.md).
- **Why the glass's literal coordinate is twice the target's.** `refractProject` and `distortion` as read give
  `(1 + x/w, 1 - y/w)`; the picture agrees with `0.5 + 0.5 (x/w, -y/w)` (90 % against 0 % on 7,341 pane pixels).
  A texture normalisation rule of the linear `R5G6B5` target is the likely reason; unread.
- The normal map's offset of the glass's projected point is not drawn (vertex normal, one unit).
- The 5 main-view chunks with flag `0x20` keep the primary fog.
- Ours draws every PVS-allowed node-placed chunk (197) without a frustum test; the original tests each one's runtime
  world sphere. The writer of those spheres is not found.
- The arch glow texture is sampled at the diffuse coordinate; the program samples it at `f[TC0].zw`.
- `accumulates`' per-lane taint reaches 20 of 28 circuit models (`hd_add_second_census.rs`); only Talon's Junction
  `03` has a reference. Take a frame of Modesto Heights or Amphiseum at a matched pose.
- Talon's Junction's frame moved by 1/255 in one pixel with this change (Pulse is byte-identical); loader report and
  draw counts are unchanged and neither fragment entry point's old code removes it. Cause not isolated.
- `cl_tunnelrefraction`'s own diffuse-colour scale (0.2549) and doubled grab are read off the disassembly, not pinned
  by a test.
- **Tech de Ra's glass road: ours is too wide a rainbow, not wrongly rainbow** (2026-10-21, `hd-rainbow-glass`). A cold-boot original is lilac and
  blue with a pink band; ours adds a yellow-green far band and a rainbow wedge. Read `rpcs3-capture.md`, "Tech de Ra's glass road is iridescent
  in the original too", for what is ruled out (the ramp sign). Not yet read: the bias/light scaling of the ramp, the undrawn `paraboloidReflectionTex`
  tint, fog at distance. Talon's far track has no cold-boot capture yet (`rpcs3-hd-cold-pair.sh <lane> 8 <out>`).

## Next Steps

1. Read `and_rocktosand`'s mask blend (`j_rockblend5` red channel between `and_sand_sand` and `and_rock4`) and draw
   it; re-dump the target at pose A (`OAG_DUMP_BEHIND_GLASS`) against `target_be.png` in the `hd-glass-opus` scratch.
2. Measure whether the 4/3 holds at speed (`place --speed`, dump `0x00c49240..0x00c492b0` and the vertex constants in
   the hook's last round), and capture a second pose with the glass in view to re-check the coordinate law.
3. RPCS3-capture a second circuit that `hd_add_second_census` shows moved (`place --hook`, same recipe).

- **Glass sweep, 2026-10-21 (`hd-glass-sweep`, then `hd-glass-fable`): the grid's coordinate is right, its mip level is the structure, `c` is on the road.** `rpcs3-capture.md`, "The grid's coordinate is right and its mip level is the structure". The "`in.texcoord` about 27" reading is withdrawn: the road samples the grid at `Uv1` as the program does, at derivative level 3 to 6, where the original reads 2 to 2.5 levels finer (its `-1.5` bias plus the stored frame's scale-150 supersampling); the fix is the held `material_lod_bias` rule, re-judged on the scale-100 originals. `emissive` no longer claims sheen slots, so `glass_sheen::bias` writes `c` on Tech de Ra's road: saturation 0.31 to 0.26 (original 0.24), far G/R 1.24 to 1.02 (1.01); the pair's mean grey rises 0.41, and the excess is the ramp's coordinate on the mid and far road (the original's pixel implies `u` about 0.36 to 0.5 where ours reads 0.10 to 0.20). Next: dump draw 354's vertex constants (`c[209]`, `0x3466fc0e`) at the cold pair's tick against the view matrix's eye, then the chunk's packed normal.
