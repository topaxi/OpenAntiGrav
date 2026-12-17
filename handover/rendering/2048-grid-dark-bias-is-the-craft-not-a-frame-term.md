---
status: measure
titles: [2048, omega]
updated: 2026-12-17
summary: "2048 hull cube, texel decode, gloss lane and four-image reflection wired; left: live read of the atlas row, dark spine, live gamma-bit read"
difficulty: medium (50)
---

# The 2048 grid pairs' dark bias is the craft's box and a spatial error, not a frame term

2026-11-09, lane `tone-2048-grid` (measure, read-only; ours rendered headless on SwiftShader). Claim: one frame-wide term
of ours accounts for most of the dark bias on `2048-empire-climb-grid`, `2048-mall-grid` and `2048-dlc-vineta-k-grid`.
**False** (confidence 75; each original is one capture). Method, every toggle's numbers and the falsifier are in
[exposure.md](../../docs/ghidra/functions/vita-2048-eu-v104/exposure.md), "Where ours is darker than the original".

## Open

- **2026-12-17: the hull's gloss was the picture's red lane; the reflection is now the four-image blend.** The four weights, the raw
  texel and the row's direction are read and wired (hull-colour.md, "The gloss was the red lane" and "The reflection row"). In the hull
  box `mall` 3.38 to 3.02, `empire-climb` 4.14 to 3.97, `mall-speed-pad` 5.37 to 5.18. Open here: one live read of the atlas row and
  `Refbrightness` (Vita3K below load 10), and the dark spine.

- **2026-12-10 (`2048-flare-flicker`): the engine spikes now match the original's boxes within 1 px; the intakes still
  miss red** (Empire Climb 115,89,68 against 136,94,72; Mall 89,63,51 against 105,70,58). - **2026-12-12 (`2048-boost-sheets`): the `EF_Boost` sheets add no pixel to the intakes; nothing wired.** Two fresh
  RenderDoc captures (grid and race, Empire Climb, craft at rest): every one of 409 sheet writes in the intake boxes failed
  the depth test or was back-face culled, 0 passed (hull-colour.md, "The boost sheets add no pixel to the intakes").
  The intake red gap above is not a flare shape; ours drawing the sheets at zero blend matches the original there. Omega:
  checked, applies, nothing to wire.
- **2026-12-09 (`2048-hull-ibl-wire`, second member): the overshoot was the raw hull texel; decoded.** `+Y = ibl2 + ibl3`
  holds (Vita3K's own `.dsm` of paint `#13` agrees with ours, confidence 85). The race draws `#13` (in Vita3K's cache, `#17`
  never), which multiplies the texel once, and the GXT loader sets the texture's gamma mode per load
  (`sceGxmTextureSetGammaMode` at `0x812f1172`, `0x08000000` when the load parameter's `+4` is set). Ours' mode 41 lit
  `texel.rgb`; lighting `srgb_decode(texel.rgb)` instead was tried and then reverted (a fit: the live read shows gamma mode
  0 on every race texture and the scene surface is not encoded, so the original lights the raw texel). Hull box main /
  before / with the decode: `empire-climb` 21.77 / 26.69 / 24.46 (bias +8.7,+8.0,+5.2), `mall` 20.42 / 25.15 / 18.54, every other
  pair unchanged; mean of the 15 race pairs 22.40 / 21.96 / 21.52. Evidence and the table:
  [hull-colour.md](../../docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md), "The hull texel is not decoded by the texture unit".
  **2026-12-09 live attempt, second round: no read.** Recipe that keeps Vita3K uncapped and only the scan capped under
  Yama `ptrace_scope` 1: launch Vita3K through a two-line wrapper that calls `prctl(PR_SET_PTRACER, PR_SET_PTRACER_ANY)`
  (`0x59616d61`, `-1`) and then `execvp`s it (the exception survives `exec`: a sibling process under
  `systemd-run --user --scope -p MemoryMax=8G` read the wrapped process's memory). Then stop the guest at the grid and run the
  scan as that separate capped process. The scan fingerprints the Feisar 2048 and `environments/tower` (Empire Climb)
  `.gxt`s by high-entropy 32-byte windows on 16-byte strides, keeps descriptors with LOD bias raw 19, and prints word 0 bits
  27-28 per texture kind. It ran dry in 84 MB. All three boots hung on "Sony Computer Entertainment presents", the last at
  load 10. Every boot of that profile has hung since the one that reached the race was killed while stopped (six in a row,
  capped or not), so suspect the profile or its cache (the autosave `ux0/user/00/savedata/PCSF00007/-AUTO-` was rewritten),
  not the cap: next time start from a fresh copy of the profile.
  **2026-12-09 live read, third round: done.** Fresh profile copy; boot 1 hung on the Sony card (load 60), boot 2 (load 19)
  reached the grid and the capped scan read every Feisar 2048 and Empire Climb descriptor: gamma mode 0 on all (hull diffuse
  159, track 5,189). The texture unit does not decode the hull. So the profile was not the cause of the hangs; load is the
  suspect. Items (1) and (4) below are settled; the scene colour surface is not encoded either (static, `0x81015a5c` is a round-trip offscreen target), so the decode
  was reverted.
  **2026-12-09, fourth round: the race draws the patch's programs, which square the texel.** The `#13` census read the base
  file; the grid run's shader log names `data2.psarc` paint `#20`/`#25` and tech `#21`/`#24`/`#27`, all `VC1 * T^2`, plus an
  `occlusionMap` on `N.L` and the specular and an added vertex light. Mode 41 now takes 2048's decode (the square): race
  mean 22.40 (main) to 21.33; `empire-climb` 23.58, `mall` 17.15, `moa-therma` 23.73 (not mode 41). Open: the hull
  `occlusionMap` (not in ours), the dark centre spine and missing red intakes on the Feisar, its white side panels reading
  grey, and the specular's chosen exponent 60 (hull-colour.md, "The race draws the patch's programs").
  **Open:** (1) the live read of the bound hull `Diffuse_Texture`'s word 0 bits 27-28 (recipe on that page; the scan must
  skip low-entropy windows, run under `systemd-run ... MemoryMax=8G`; capped boots hung on the intro movie three times, uncapped
  boots reached the grid; about 1 h); (2) who sets the loader parameter's `+4` (resource vtable `0x81517618`, slot `+0xc`);
  (3) Empire Climb's remaining 24.46: the centre spine (paste bound 3.49) and the red intake panels (1.25) are dark in ours; (4) the sampler records' `+0x14` bit `0x2000` marks every colour map, the track's too, so the per-texture gamma story is unproven (mechanism 50).
- **2026-12-08 (`2048-hull-ibl-wire`): the cube is wired and matches the original; Empire Climb and Mall now overshoot.**
  `Psp2Probes::hull_cube` (`oag_vex::psp2_probes`) is the law (two nearest segments, clamped projections, lerp, blend by `w`,
  x2); `sh_probes.rs` writes `+Y = ibl2 + ibl3` into the row (the shader arm is unchanged). Tests: the fixture lerp and x2
  (`psp2_probes::tests`), the `+Y` sum (`sh_probes::tests`), and `hd_env_probes_ground_truth::
  empire_climb_grid_hull_cube_matches_the_original_live` (ours' cube at the original's grid pose against the live slot, 0.02
  per channel). Reverting the x2 turns all three red, the `ibl3` on `+Y` turns the last two red, a single segment turns only the
  fixture red (the grid's two segments are within 0.02 of each other). **Posed on the 15 pairs' recorded flags** (shadows
  original, hull box 300-665 x 255-530, signed bias theirs minus ours R/G/B): `moa-therma` 25.91 / +9.9,+10.8,+9.5 to 23.73 /
  +4.4,+3.1,+1.8; `dlc-vineta-k` 13.23 to 10.68; `sol-2` 23.79 to 18.43; `chenghou-project` 15.64 to 13.37; but `empire-climb`
  21.77 / -0.4,+4.4,+3.0 to **26.69 / -15.1,-15.5,-17.1** and `mall` 20.42 / -4.2,+2.7,+4.2 to **25.15 / -19.4,-17.3,-15.1**
  (ours now too bright), `talons-junction` 26.43 to 29.56. Mean hull box error 22.40 to 21.96. The `+21/+15/+11` is gone from the
  baseline: main's later wires (engine light, occlusion box) had already closed it, so the old stand-in was right by accident
  there. A/B with `+Y = ibl2` alone (cube x2 only): `empire-climb` 22.20 / -7.2,-4.1,-5.1, `mall` 20.39 / -11.9,-7.4,-5.7,
  `moa-therma` 24.78 / +7.4,+7.4,+6.1, so the `ibl3` sum on `+Y` (the weakest part of the law, confidence 75, pairing inferred
  from the squaring pairs) carries about half of the overshoot. ~~Not resolved.~~ Resolved 2026-12-09 (bullet above). ~~The `VC1 * T` against ours' about `T^2` albedo is **not** the cause~~ (wrong: ours' mode 41 lit the raw texel; it was the cause, 2026-12-09 above). The upward plates read pale grey in ours against the original's saturated yellow, which points at an additive term
  or a skipped multiply: whether the race hull's technique (`#17` and later declare `occlusionMap`, plus the `VL` count) applies
  the occlusion to the cube where `#13` does not, the face-to-index pairing, or a term ours adds that was tuned while the cube
  was at half strength (the hull's `spu`, the reflection at `Refbrightness`). ~~Next: read which `ibl` index the `n.y > 0` weight
  multiplies in paint `#13` and what `#17`+ do to the cube (USSE read, no emulator, about 1 h).~~ Done 2026-12-09. HD: unchanged (its `.probes` is a separate reader and
  path); Omega: checked, differs (SH9). Known gaps left: the race decodes the reflection with `decode_pvrtii_4bpp` (the BC1
  reader in `psp2_probes.rs` was dead and is removed); ~~it uploads the nearest node's image where the original blends four
  node images by the `+0x228` weights~~ (wired 2026-12-17); and DLC1's `track_reversed.probes` v1 is refused.
- ~~**2026-12-08 (`2048-hull-ibl`): the `ibl` writer is found; ready to wire.**~~ Wired, above. Evidence, law and values:
  [hull-colour.md](../../docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md), "The `ibl` writer". In short:
  - **Source:** the circuit's `track.probes` (overturns "`.probes` is PVS data"; the file is planar: header, `n` positions,
    `n` six-face `f32` RGB sets, `n` `64x32` PVRTC-II images; node pairs are segments). Ours already reads it
    (`oag_vex::psp2_probes`) and binds a six-face cube (`oag_raceplay::sh_probes`, `shade.wesl` `sh_hull_ambient`, the
    `weights.z == 2` arm).
  - **Law to wire** (confidence 85; 16 live slot cubes on Empire Climb match it within 0.013): per craft, at the hull's bounding-sphere centre (the craft's position is within 0.01 per
    face at the grid), take the **two** segments with the nearest midpoints, project onto each (`tA`, `tB`, clamped), lerp
    each segment's two end colours, blend the two results by the projection `w` between the projected points, multiply by
    **2.0**. In the shader: `+Y` face is **`ibl2 + ibl3`**, `-Y` is `ibl3`; the cube is then multiplied by
    `Ship diffuse brightness` (already in ours as `diffuse_k`); the sun is **not** multiplied by `probeOffsetAndDiffuse.x`
    (that is the reflection atlas row, `slot / 8`).
  - **Values at the Empire Climb grid** (read live, 90; the static evaluation agrees within 0.008): original `+X 0.315,0.297,0.277`, `-X 0.351,0.373,0.355`,
    `+Y 0.897,0.945,0.901`, `-Y 0.497,0.544,0.524`, `+Z 0.434,0.435,0.396`, `-Z 0.385,0.402,0.378`, against ours'
    nearest-node raw faces at about half (and `+Y 0.200`): the size and sign of the `+21 / +15 / +11` hull bias.
  - **What to change in ours:** `Psp2Probes` gains a segment query (`nearest` over node pairs' midpoints, k = 2) and the
    blend; `ShAmbient::row_of`'s `Psp2` arm writes `2 * blend`; `sh_hull_ambient`'s `weights.z > 1.5` arm adds
    `sh_probe_table[at + 3u]` into the `+Y` term. Test that fails if the 2.0, the second segment or the `ibl3` on `+Y` is
    dropped: the grid values above off the disc file. Then re-measure `2048-vita/empire-climb` and `mall` (posed).
  - **Ours reaches that arm today** (read 2026-12-08): on a 2048 race `scene/frame/shadow.rs` sets the hull's `env_layer`
    from `sh_ambient` (the `Psp2` source) when no HD probes load, so `sh_hull_ambient` runs; the "constant ambient"
    wording of the 2026-12-07 bullet below is stale. Wiring traps: the `2.0` already in the row's `z`
    (`row[(TEXELS - 1) * 4 + 2]`) is the arm selector (`weights.z > 1.5`), not the probe scale; the x2 goes on the six
    faces. The `#13`+ albedo is `VC1 * T` (one multiply) where ours' sampler decode gives about `T^2`: same sign as the
    cube gap, so A/B the cube change alone before reading the posed pair. DLC1's `track_reversed.probes` are version 1,
    `16 + 72` bytes a node (no images; Anulpha Pass reversed: 858 nodes, 75,520 bytes) and `Psp2Probes::parse` refuses
    them; how the original reads a version-1 file is not read.
  - **Reflection (same path, wired 2026-12-17):** `paraboloidReflectionTex` is a `64x256` atlas, one `64x32` row per craft
    slot, blended each frame from the two segments' four node images by four weights (`wo_blendprobe`, `blendweights`);
    not `skyParaboloid.gxt`. The images are `SCE_GXM_TEXTURE_FORMAT_PVRTII4BPP_1BGR` (`sceGxmTextureInitSwizzled` at
    `FUN_81020322`), while `psp2_probes.rs` decodes them as BC1: **checked, differs**; check a decoded image before wiring
    the reflection. The four weights' pairing is read (2026-12-17).
  - **Still open:** the law reads about 0.7 % above the live cube (unexplained, below any visible level). The `#13` albedo is
    `VC1 * T` (one multiply) where `#3` squares the texel; not chased.
  - **Omega: checked, differs** (`track.shprobes` SH9, no `.probes` on disc, eboot names only the `.shprobes` path).

- **2026-12-07 (`ec-craft`): the craft's occlusion colour is wired; the paint's race-variant light is not.** The Vita hull programs
  multiply `VertexColour1.rgb` (a grey baked occlusion) into albedo and specular, and ours drew white
  ([hull-colour.md](../../docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md), wired for the three read families). Posed pair
  numbers, whole frame / hull box error / box bias: `empire-climb` 19.20 / 27.08 / +8.7,+4.6,+2.3 to 19.18 / 26.89 /
  +21.3,+15.4,+10.8; `mall` 22.11 / 27.45 / -19.6,-11.2,-6.1 to 21.17 / 22.50 / -6.8,+0.9,+3.3. The structure error went (plate 48.5 to 35.3
  on Empire Climb), the level did not on Empire Climb: the race hull draws `#13+` (`ibl` six-colour ambient cube,
  `probeOffsetAndDiffuse`, `paraboloidReflectionTex * Refbrightness`), not the constant-ambient `#3`/`#5` ours imitates. ~~Open: the
  writer of engine-param slot `0x24` (`ibl`, registered `0x8101dc76`; `.probes` is PVS data, not it) and the reflection's
  wiring from `skyParaboloid.gxt`.~~ Found 2026-12-08 (above): `.probes` is the source of both. Tool: `scripts/vita-2048-param-probe.py` (the walk ran; the scan stage is unrun, the guest hung on every boot of the lane, hull-colour.md "The engine-parameter slots"). Method: live read of the six `vec3` at the Empire Climb grid, or find the slot-`0x24` writer
  (28 `movs r1, #0x24` sites, none read). The camera shift is not a term: the original's hull centroid wanders 5.6 px in x
  over its own 10 settled frames (`pair.json`), and a 4 px shift buys 0.44 of the frame's 19.18.
- **Region worth on the posed pair (ec-scout, 2026-12-07).** Mean grey 19.20 on `2048-vita/empire-climb`, reproduced by
  `magick ... -colorspace Gray -compose difference -composite`. Each region's theirs pixels pasted into ours; the drop is an upper bound
  (grey worth, bias theirs minus ours R/G/B): craft minus plate 4.78 (+10/+5/+2); right stands and barriers 2.32 (+19/+11/+7, partly an
  opponent's pose); HUD all boxes 2.97 (mixed with road, measure text alone); sky top-left 1.03 and top-right 0.98 (+4/+5/+5, haze round
  the wired flare); opponent shadows 0.88 and 0.16 (ours hard-edged, original faint); road tint offset alone 0.38; bridge billboard 0.38
  (original blue-white, ours dark); rear plate 0.42 (-26 red bias). Next lane: the stands (read which pass draws them, estimate 20 min,
  confidence 50); the sky residual is checked against the wired flare (`docs/ghidra/functions/vita-2048-eu-v104/lens-flare.md`). The ship shadows are the
  original's `ShipShadow_DrawCasters_q` (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`); which of our passes draws the sharp
  ellipses is not traced.
- **The bottom third is the craft's box.** The hull box is 37 % of the band and carries -15.9 of Empire Climb's -16.5 luma
  bias (Queens Mall -9.2 of -8.3, Vineta K -5.0 of -6.9); the band's scenery is -2.0 / +2.4 / -2.0. Three parts, not separated:
  the pose offset (`pose_delta`); ~~a white ring under the original's craft that ours does not draw~~ (the 2048 HUD radar, drawn since 2026-11-16:
  `docs/ghidra/functions/ps4-omega-eu/hud-radar.md`, hull-box error 44.4 to 39.1 on Moa Therma); and the light on the paint. **The size is not a term**: the recorded 1.31 x 1.35
  was the yellow mask's box, and landmark boxes agree within 2 % on all three pairs with ours on `OPT_CLOSE` (step 0, struck). Yellow-paint median
  luma at baseline: Queens Mall ours 130.1 against 156.1 (same pixel count, ours 17 % dark: a light term), Empire Climb ours
  152.6 against 143.1 (not darker: the gap is the road glow, ring and pose). Ambient x3 to x4 on every no-lightmap material
  closes 62 / 69 / 46 % of the bottom third and lowers impact 10 / 14 / 9 % (x4: 9 / 18 / 3 %), but overshoots Empire Climb's
  paint (192.9) and white panels and lifts Vineta K's top third by 9.7: a **probe, not a law**.
- **Checked 2026-11-12 against the substituted-pair finding (`vita-2048-race-pairs`): holds, with one correction to what "the craft" means.** `2048-dlc-vineta-k-grid` is
  the authored HD Campaign node (`grid0_3_1`), never substituted, and a second grab of it is 0.063 RMSE from the stored one, so its numbers stand. What the three pairs
  are not is one craft: Empire Climb and Queens Mall fly 2048's own `feisar2048` (yellow), Vineta K the HD-derived Feisar HD, so the three hull-box figures above
  (-15.9, -9.2, -5.0) are two crafts' paint and light and are not pooled into one term. Five authored pairs on other circuits (Talons Junction, Modesto Heights, Anulpha Pass, Tech
  De Ra, Amphiseum) are now clean Feisar HD frames, and the substituted ones render the same as the authored ones (RMSE 0.055 to 0.065 between originals), so
  the Feisar HD hull's luma gap can be read per circuit off them. The scout's sign flip between circuits fits one craft under each circuit's lighting, not a
  second craft (ours draws the same `hdships` hull on all of them; the hull boxes were not measured here).
- **The top and middle thirds' scenery is 10 to 15 luma dark** on Empire Climb and Vineta K, and no frame term closes it:
  lightmap scale x1.5 closes the middle and overshoots the bottom scenery by 15; the sun's lens flare and the haze round
  it are in the original's top third and absent in ours ([lens-flare.md](../../docs/rendering/lens-flare.md), 2048 not wired).
- **Not the cause, measured:** fog (density 0.001, off or x2 moves impact by 1 %), bloom factor and gate (x0, x3, gate 0
  move impact by -10 to +41 % in no consistent direction), exposure (E = 1.15 is the original's value; E 1.4 changes impact
  by -5 / +23 / +11 %), sun diffuse (x2 is +75 %), a display gain (best -8 % on Empire Climb, worse on the other two).
- **Impact does not fall on a tone term.** A per-band per-channel affine fit leaves 9.06 / 8.53 / 6.59 M of 9.83 / 7.40 /
  6.34 M, so rows 3, 4 and 6 of `compare-pairs-ranked-by-area-times-error.md` are spatial error: the craft's pose, ring and
  light, and the flare.
- The Vineta K baseline is 6.33 M by this method against the scout's 5.22 M; the other two agree within 0.1 M.
  Unreconciled (the scout's script is not in the repo).
- **Omega lineage:** fog, bloom, exposure: checked, differs. The craft's light: not checkable here (neither title's craft
  program read; Omega's `constantAmbientColour` is on 4,337 pixel shaders, not shown to be the craft's); recipe `gcn_dump` on
  an Omega craft material. No trusted Omega race frame to fit a factor.

## Next Steps

0. ~~Rule out the chase camera's distance setting~~ (settled 2026-11-11, `c2048-chase-camera`, confidence 75): ours flies
   `OPT_CLOSE` (the default, byte-identical to `--camera-view close`), the original's hull matches it within 2 % on landmark boxes (three pairs)
   and is 32 % from ours on Far, so the original did too (inferred from the frame; its stored `pair.json` records no setting). The
   1.31 x 1.35 was the yellow mask. The HD absorb pair's 1.5x is a separate case (its profile's autosave carried `OPT_FAR`, see
   `rpcs3-capture.md`) and is not read here. Method and numbers: [compare-page.md](../../docs/tools/compare-page.md), "The chase
   camera and the craft's size". The maintainer can decide the setting outright from the Vita3K save's `CameraP1`.

1. Match the craft's pose on the three pairs (`pose_delta`) (~~identify the white ring~~: the radar, drawn); re-measure the hull box's bias and the pair's impact (method in exposure.md).
2. Then read the 2048 craft's pixel program from Vita3K's SPIR-V by the container's SHA-256 (`scripts/vita-gxp.py`,
   `2048-composite-leftovers.md` has the recipe) and name the term that lights the paint past `ambient + sun * N.L`
   (Queens Mall, 17 % dark).
3. The sun lens flare on 2048: gated by `Lighting.Use Lens Flare` and `Use Lens Flare H Ray` (read 2026-12-04, thread `2048-omega-lens-flare-read-the-shaders-then-wire.md`).
4. **2026-12-04 update (`empire-climb` follow-up)**:
   - `grid_walk` on 2048 (`0d7169e6a`) moved `2048-vita/empire-climb` `25.76 -> 23.01` (`2048-vita` summed `430.2 -> 409.0`).
   - `eboot.elf` `0x811c69ca` -> `0x81174cb0` gates `EngineFlare_SubmitVertexLight` to `player_ship->slot == ship->slot` (`player_only: true` on 2048): `2048-vita/mall` `22.98 -> 22.10`, `empire-climb` `23.01 -> 23.38` (removed 7 opponent engine lights on the grid).
   - Posed on `original.pose_read` (`--pose 295.8662,8.2813,1223.1191,1.42 --pose-hold --pose-hold-ticks`), `empire-climb` is `19.23` (`road_right` `-39.0, -16.7, -11.7` and a bright `pow(rdl, 50)` hotspot on `road_bottom` absent in `theirs.png`); A/B disabling `program 40` (`fc16_phong_Alpha_normal_SpecPow`) drops posed `empire-climb` to `16.04` (`road_right` bias `-1.9, +5.2, +2.5`, `road_left` `+2.5, +1.5, +0.1`). Open: `fc16.rcsmaterial` `#16` USSE and `eboot.elf` `0x8101892c` (`0x815195f4 = 0.30`) both match `program 40`'s `(1 - sw)` and `pow(rdl, 50)`, yet `theirs.png` (`2026-10-26`) shows neither the 30% sun cut nor the `road_bottom` specular pool; remaining posed `16.04` gaps are `sky_ul`/`sky_ur` (`-8.5..-6.7`), `mid_right` (`-18.3, -6.3, -4.2`), and `craft_box` (`23.44`, `dx = +4` px from `camera_tripod_shake: "on"`).
   - **2026-12-07 (`ec-road`): the program-40 pool is not the road's error.** Law, inputs and the A/B table:
     [2048-material-params.md](../../docs/formats/2048-material-params.md), "Empire Climb's road, `fc16_phong_Alpha_normal_SpecPow`";
     the upload that feeds it: [lighting-schema.md](../../docs/ghidra/functions/vita-2048-eu-v104/lighting-schema.md), "Where the sun
     reaches a shader". Program 40 is read (confidence 90), its inputs are the file's sun (85), the original runs it and Vita3K
     translates it faithfully (80). Removing the specular makes the pair worse (19.20 -> 20.66); `s.w = 0` gives 16.68 and still
     leaves the sunlit road 25 short in red (`road_right` -25.1, -5.9, -4.8). The live probe ran (2026-12-07). The original's RAM holds the file's sun and `s.w` 0.30. Poking the sun specular to 0 changes
     nothing on the road. Poking `s.w` to 0 brightens the sunlit road about as much as it does in ours (+19/+15/+10 against
     +16.5/+11.6/+7.5). So neither term is the error. **2026-12-07 (`ec-road-terms`), pokes of the sun diffuse and of `novaScaleBiasPower.x` against the same edits in ours
     (numbers in the material page, "Which term, measured"): the sun term (1.13 times ours, scalar), `scale*lm` and `bias` agree with the original, the fog
     region colour is dark and neutral, `D^2` cannot supply it. What is left is a red-heavy light of about (1.0, 0.2, 0.07) that survives the sun at 0 and is
     modulated by the road's picture, absent from ours.** **Found and wired (2026-12-07, `ec-road-terms`): the road's missing light is the vertex light of permutation #22 (engine light), which the program-40
     branch dropped; `+ spu` moves `empire-climb` 19.20 -> 16.36 and `mall` 21.25 -> 20.34.** Left: `road_right` still -31.6/-13/-9. Read 2026-12-07: the gate on the engine light is not player-only (`player_only: false` gives `empire-climb` 14.70 but `mall` 21.12) and the original sums the first six lights of its insertion order that overlap a draw's bound (`engine-light.md`, "The per-draw selection"); the candidates' order (who submits first) decides it. The pavement and marking pixels already take the light and share the shortfall. The composite pokes (bloom, exposure) never ran. Follow-up, not this lane: ours shades
     program 40 with the vertex normal where #16 builds `N` from `road_a_n` (halves the lobe's peak).
