# Ship shadows: the two gates, the light they cast along, and what is still unread

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007`, patch v1.04), image
base `0x81000000`. Read 2026-10-19 (`omega-2048-original-shadows`) from the
two `Lighting.Debug.Draw Ship ...` keys outward. Names are applied from
[names.tsv](names.tsv); a name below 70 carries `_q`. The caster pass's rows were added and the
first two raised on 2026-12-07 (`ec-shadow-depth`, "What the caster pass writes" below).

| Address | Name | Confidence | Role |
| --- | --- | ---: | --- |
| `0x8101b70c` | `ShipShadow_BuildLightMap` | 75 | builds the ship-shadow light matrix, opens pass target 1 and binds the two maps |
| `0x8102d9e8` | `ShipShadow_DrawCasters` | 75 | draws the craft into that pass with the `ShadowColour` technique |
| `0x813bfe54` | `Craft_DrawWithTechnique_q` | 65 | one racer's model, every submesh, through the named technique |
| `0x8103ee1c` | `RenderPass_Begin_q` | 65 | pushes a pass record and snapshots the scene uniform table into it |
| `0x8103efb0` | `RenderPass_SelectTarget` | 75 | sets the current pass's target id (1 = the ship-shadow occlusion target) |
| `0x81042afa` | `ShipShadow_OcclusionTexture` | 85 | returns the `occlusionMap` texture (`0x816c46b0`) |
| `0x81042b04` | `ShipShadow_DepthTexture` | 80 | returns the `shadowMap` texture (`0x816c46f0`) |
| `0x816a1974` (data) | `g_ship_shadow_caster_technique` | 90 | `~crc32("ShadowColour")`, the casters' technique key |
| `0x8102d92a` | `ShipSunOcclusion_DrawAll` | 75 | per craft, the sun-occlusion pass (renamed from `ShipEnvShadow_DrawAll_q` on 2026-12-08) |
| `0x8102d748` | `ShipSunOcclusion_RenderForShip` | 75 | one craft's tile of the sun-occlusion atlas (renamed from `ShipEnvShadow_RenderForShip_q`) |
| `0x8102d5b6` | `ShipSunOcclusion_AssignSlots` | 75 | gives the eight instances nearest a point an atlas slot at `+0xec` |
| `0x81040136` | `ShipSunOcclusion_BuildMatrices` | 85 | one craft's light `viewProj` (`+0x88`) and its `occlusionMatrix` (`+0x48`), fitted to a cube of half-side 6 in the craft's frame ("The box the atlas is fitted to") |
| `0x816c4214` (data) | `g_ship_sun_occlusion_cube_min` | 85 | the cube's low corner, `(-6, -6, -6)`, a guarded function-local static |
| `0x816c4220` (data) | `g_ship_sun_occlusion_cube_max` | 85 | the cube's high corner, `(6, 6, 6)` |
| `0x8103fe72` | `ShipSunOcclusion_CreateTarget` | 80 | the 128 x 128 one-channel target and its texture |
| `0x81040050` | `ShipSunOcclusion_BeginTarget` | 75 | pass target 2: begins the scene and clears it to `g_ship_sun_occlusion_clear` |
| `0x81040046` | `ShipSunOcclusion_Texture` | 85 | returns the atlas texture (`0x816c40c8`) |
| `0x813be044` | `ModelInstance_Draw_q` | 65 | one model instance (the race craft among them), every submesh |
| `0x8102c4b4` | `ModelInstance_Setup_q` | 60 | binds an instance's model, probe and per-light-count technique sets |
| `0x81425858` (data) | `g_ship_sun_occlusion_viewports` | 85 | eight `(x, y, w, h)` atlas tiles |
| `0x816a1b90` (data) | `g_ship_sun_occlusion_clear` | 80 | the atlas clear value, 1.0 or 0.0 per circuit |
| `0x815d169c` (data) | `g_nova_ship_occlusion_technique` | 90 | `~crc32("NovaShipOcclusion")`, the atlas's technique key |
| `0x8103ff9a` | `ShipSunOcclusion_BuildChunkList` | 85 | at load, the mesh objects flagged `wohdtrack` and no pad, reflect or refract bit, as `u16` indices |
| `0x8103ff58` | `ShipSunOcclusion_ChunkCount` | 85 | returns `g_ship_sun_occlusion_chunk_count` |
| `0x8103ff64` | `ShipSunOcclusion_ChunkList` | 85 | returns `g_ship_sun_occlusion_chunks` |
| `0x8103ff70` | `ShipSunOcclusion_FreeChunkList` | 70 | frees the list and zeroes its count |
| `0x8151c6dc` (data) | `g_ship_sun_occlusion_chunk_count` | 85 | how many mesh objects the list holds |
| `0x8151c6e0` (data) | `g_ship_sun_occlusion_chunks` | 85 | the list, `u16` mesh-object indices in table order |

## The two gates are live, on, and authored by no circuit

`Environment_RegisterLightingSchema` (`0x810175fc`, [lighting-schema.md](lighting-schema.md))
registers `Lighting.Debug.Draw Ship Shadows` at `EnvInfo + 0x4a4` (string
`0x81508ad4`, call `0x81017cc4`) and `Lighting.Debug.Draw Ship Env Shadows` at
`EnvInfo + 0x4a5` (string `0x81508af8`, call `0x81017cdc`). The bytes are
`0x815cb9cc` and `0x815cb9cd` (`0x815cb528 + 0x4a4`/`0x4a5`).

- **Default `1` for both** (confidence 90): the registrar's `movs r0,#1` at
  `0x810177ac` is the register stored by `strb.w` at `0x81017862` (`+0x4a5`) and
  `0x8101786a` (`+0x4a4`) with nothing between them writing `r0`.
- **No shipped circuit authors either key.** Ten base circuits' `track.EnvSettings`
  (`altima arena bridge cathedral mall park sol square subway tower`) carry no
  `Debug.` line at all, so the default is what runs (confidence 85; the DLC
  circuits were not walked).
- **Read live, 2026-10-19:** a Vita3K guest read of `0x815cb9cc..0x815cb9cd`
  in a Metro Park time trial returned `01 01` (confidence 90 that both gates are
  on in a race, and that these are the right bytes: the read is what a changed
  default would break).
- **The only readers** are both in `FUN_8101bc7a`, the per-frame scene setup
  (`ldrb.w r0,[r0,#0x4a4]` at `0x8101ce14`, `[r0,#0x4a5]` at `0x8101ce24`, after a
  `bl 0x810175fc`). A whole-program `search_instructions` for both displacements
  finds exactly these two.

## Which light: `Ship shadow direction`, not `ShadowLight`

`Environment_RegisterLightingSchema` binds `0x815d13a0` to the string at
`0x815085d0` (`Lighting.Sun direction`, call `0x810178f0`) and `0x815d13b0` to the
string at `0x815085e8` (`Lighting.Ship shadow direction`, call `0x81017908`).
Confidence 90 on both identities (the strings were read from memory).

| Pass | Gate | Direction read | Address |
| --- | --- | --- | --- |
| ship map (`FUN_8101b70c`) | `+0x4a4` | **`Lighting.Ship shadow direction`** (`0x815d13b0`, read at `0x8101b732`) | confidence 80 |
| environment onto craft (`FUN_8102d92a`) | `+0x4a5` | `Lighting.Sun direction` (`0x815d13a0`, loaded at `0x8101ce36` and passed in `q0`) | confidence 70 |

**This corrects the lane brief and `shadows.md`'s "cast along `ShadowLight`".**
`Lighting.ShadowLight direction` is the `shadowLightDirection` uniform (global
slot `0x11` of the scene constant table built in `FUN_8101d068`), a *shading*
term the nova prelit shaders use; nothing in either shadow pass reads it
(`FUN_8101b70c` reads `0x815d13b0` only). The shipped values differ per
circuit: altima `0.45 0.60 1.20` (not unit length, so the magnitude is
discarded: the pass normalises), park `-0.545 0.5299 0.6496` (equal to its
`Sun direction`), square `-0.102 0.7245 0.6817`, sol `-0.217 0.348 -0.700`. The
default is `(0.099, 0.990, 0.099)`, nearly straight up (`DAT_815d13b0`,
`0x3f7d7a4f3dcac83f`, `0x3dcac83f`).

## What the passes do (read, not yet run against the original)

Confidence 60-70 each, from the decompile; the instruction-level numbers are
quoted so the next reader can check them.

- **`FUN_8101b70c` (`ShipShadow_BuildLightMap`, 75).** Builds a view from the
  ship-shadow vector with up `(0,1,0)` (`local_d8 = (0,1,0)`), takes eight
  frustum corners, scales by `0x42700000` (60.0) and fits a box to them, then
  writes one matrix to `DAT_815cbf40` that it uploads to **both** global slot
  `0x67` (`shadowMatrix`) and slot `0x6a` (`occlusionMatrix`), binds
  `DAT_816c46f0` to slot `0x66` (`shadowMap`) and `DAT_816c46b0` to slot `0x69`
  (`occlusionMap`) through `FUN_81042b04`/`FUN_81042afa`, and writes
  `(0.5 / w, 0.5 / h, 0, 0)` of the map to slot `0x68` (`shadowFactors`). The slot
  names are the rows of the table built in `FUN_8101d068`
  (`FUN_812f3f8c(&DAT_815cd380, 0x66, "shadowMap", ...)` and its neighbours). It
  also calls `FUN_8102d9e8` (below). **The fit is one map for the whole view,
  sized by the camera frustum, not one map per craft as HD's is.**
- **`FUN_8102d9e8` (`ShipShadow_DrawCasters`, 75).** Walks the racer table
  (`DAT_815d3980`, count `DAT_815d4f50`) and draws every entry whose flag word
  (`DAT_815d7e10 + i*0x250`) has bit `0x2` set, or whose mesh's material flag
  `+0x60` has bit `0x400`, into the pass the previous function opened. The
  casters are the craft (confidence 65).
- **`FUN_8102d92a` (`ShipSunOcclusion_DrawAll`, 75) and `FUN_8102d748`
  (`ShipSunOcclusion_RenderForShip`, 75).** For each racer with flag bit `0x2`,
  build a per-ship matrix at `ship + 0x88` from the *sun* vector and, for every
  track chunk whose bounding sphere satisfies `|(centre - ship) x dir|^2 <=
  r^2 + 100`, draw its sub-meshes whose flag word has bit `0x2`. Those are
  environment pieces over or beside the craft, drawn from the light into a map of
  their own, so this is the **environment-casts-onto-craft** half, not the craft's
  shadow on the road. Read through to the hull on 2026-12-08: it is HD's sun-occlusion
  map ("The hull reads the track's baked sun visibility" below).

## What receives, and what the receiver does with it

- **Receivers are the track's own materials.** 2,075 fragment-program
  occurrences across `data.psarc`, `data1.psarc` and `data2.psarc` (base and
  patch copies counted separately; `gxp.md`'s 1,799 is the deduplicated count)
  bind `shadowMap` (a
  single-channel sampler at texture unit 3, beside `lightmap` at unit 1 and
  `occlusionMap` at unit 2); `scripts/vita-gxp.py grep` lists them. The global
  slots `0x66` and `0x69` above are what those samplers resolve to.
- **The receiver reads as a depth compare, not a plain coverage lookup**
  (confidence 70). Vita3K's `.dsm` log of `fc06_lambert_simple.rcsmaterial`
  fragment program #14 (the variant that binds `shadowMap`; a log's file name is
  the SHA-256 of the whole GXP container, which matched 5 of 5 programs tried)
  reads, next to the same material's unshadowed #16:

  ```text
  VPCKF16F32 pa0.x pa10.x                       ; fragment depth in the light, to f16
  VF16ADD    pa0.x -pa0.w pa0.x                 ; depth - stored sample
  VMOVC.f16  pa0.xy (pa0.xy < 0) ? pa6.xx : sa10.xx
  VF16MUL    pa0.xyz pa2.www pa0.xxx            ; scales the lit term by the chosen value
  ```

  The same subtract-then-select appears in a material with a different literal
  table, `diffuse_normal_specular` #14 (`VMOVC ... (pa0.xy < 0) ? pa14.xx :
  sa14.xx`), so the shape is not one compiler accident. It differs from HD,
  whose receiver block has no compare because the RSX compares inside the
  depth-texture sample.
- **What the two values are (confidence 65).** The select's constant register
  moves with the program's literal layout: `sa10` in `fc06_lambert_simple` #14
  (declared uniforms end with `fogColour` at words 6-9) and `sa14` in
  `diffuse_normal_specular` #14 (`fogColour` at words 10-13), in each case the
  first word past the declared uniforms, where the first literal record lives
  (index 2, `f16` pair `(1.0, 0.0)`). In `diffuse_normal_specular` the same
  `sa14.x` is also what `VF16ADD sa6.xyz -sa6.www sa14.xxx` subtracts from
  `shadowLightSpecularDiffuse.w` (a `1 - w`), which reads as a 1.0. So **one
  branch of the select is the literal 1.0 (no darkening)** and **the other is an
  interpolant, `pa6.x` / `pa14.x`, written by the vertex program**: the
  shadowed strength comes per vertex, not from a constant in the fragment
  program. **Which branch is the lit one is not read** (the depth orientation
  is unknown), and the vertex program that fills the interpolant is unread, so
  **no strength is claimed for 2048 or Omega.**

## What the original draws, on Vita3K

- **`Ship shadow direction` is live where the executable says** (confidence 90):
  a guest read of `0x815d13b0..0x815d13bb` on the Metro Park grid returned
  `(-0.545, 0.5299, 0.6496)`, `park`'s authored `Lighting.Ship shadow direction`
  to the digit. Nothing rewrites it within seconds of a write.
- **Both flags and the vector were driven live** (`W 0x815cb9cc`, `W 0x815d13b0`
  through `scripts/vita3k-mem.py`, a guest-memory daemon that owns Vita3K) on
  the sunlit Metro Park grid: the authored vector, `(1, 0.25, 0)`, `(-1, 0.25, 0)`
  and `(0.01, 1, 0.01)`, each with the gate on and off, six stills read by eye.
  **No streak appears, moves or disappears in any of them**: the road behind the
  craft is the same frame in every state (a dark ellipse right of centre is in
  all of them, and in the flag-off ones: baked). So Vita3K draws no craft
  shadow from this pass on the grid. **That is a blocker of its own and not
  "unmeasured"**: either Vita3K does not render the depth-compared projected
  map (the receiver's compare needs the map bound and the depth texture
  sampled as depth), or the pass does not reach this material in this view.
  Nothing here separates the two, and neither is a statement about a real Vita.
- **Earlier pixel comparisons are void.** A paused photo-mode scene gave an exact
  0-pixel difference across all four flag states, which means that frame was not
  being redrawn (the pause menu freezes the scene), so it says nothing about the
  flags. In a live drive and on the grid the camera moves between captures, which
  swamps a pixel difference. The vector experiment above is the test that
  does not depend on either.
- **Strength cannot be measured from stills for the same reason**: with no
  craft shadow in any frame there is no in-shadow against out-of-shadow
  luminance to take.

## The road receiver, read from the bytes (2026-12-07, `ec-shadows`)

`fc16_phong_AlphaSpec_Normal_Emissive.rcsmaterial` is the circuits' road
(`gxp.md`, "`fc16_phong_alphaspec_normal_emissive` adds its emissive map"); its
program #14 is the variant that binds `shadowMap`. `scripts/vita-gxp.py dump` gives
its inputs (`pa14` = the **`occlusionMap` texel** at interpolant 0, `pa18` = the
**`shadowMap` texel** at the same interpolant, `pa0.w` = the fragment's depth in the
light) and `scripts/vita-usse.py disasm ... 14` the code (primary words 5-8):

```text
 5  pck.f16.f32 pa0.x, pa18.x               ; stored depth (shadowMap texel)
 6  add.f16     pa0.x, -pa0.w, pa0.x        ; stored - fragment depth
 7  movc.f16    pa0.xy, pa0.xy, <0, pa14.xx, sa16.xx   ; < 0 ? occlusionMap.x : 1.0
 8  mul.f16     pa12.xyz, pa2.www, pa0.xxx  ; lightmap.a * S
```

`sa16.x` is the literal 1.0 (secondary word 0 forms `1 - shadowLightSpecularDiffuse.w`
from it). `pa12 = lightmap.a * S` is then what words 22 and 34 multiply into the
**sun diffuse** (`liveLighting0diffuse * (1 - w) * pa12 * N.L`) and the **sun lobe**
(`liveLighting0specular * D.a * pa12 * y^SpecPower`); the prelit/ambient terms (words
24, 26) do not take it. Confidence 75 that `S` scales the sun's diffuse and specular
and nothing else (the same shape as Omega's receiver, `track-shadow.md`).

- **The earlier "pa6.x interpolant" reading is superseded for the road**: the
  non-1.0 branch is a *texture* texel (`occlusionMap`), not a vertex output (that
  reading came from `fc06_lambert_simple` #14, whose layout was not dumped).
- **Which branch is shadow: `stored - fragment < 0` takes `occlusionMap.x`**, so it is the
  shadowed branch if the depth grows away from the light (confidence 65; the depth
  orientation is the one unread assumption).
- **How dark is therefore `occlusionMap.x` inside a craft's shadow: 0 under an opaque hull, 1 elsewhere**
  (read 2026-12-07, "What the caster pass writes" below). So a covered road pixel loses its whole sun
  diffuse and sun lobe and keeps its prelit and ambient terms; there is no residual strength.
- **No `Lighting.*` key authors the strength** (`tower`'s file lists `Ship diffuse
  brightness`, `Ship specular ...`, `ShadowLight ...` only), so it is code or target
  content, not circuit data.

**Which circuits author a ship-shadow direction other than their sun**, read from the ten
base `track.EnvSettings` and the four DLC1 ones: altima `(0.45, 0.6, 1.2)`, bridge
`(-0.25, 0.6, 0.954)`, mall `(0.45, 0.6, 1.2)` (2 degrees from the sun), sol, square and
Vineta K differ from `Sun direction`; arena, cathedral, park, subway, tower, Anulpha Pass,
Chenghou Project and Moa Therma author the same vector twice. **Wired
2026-12-07:** `oag_raceplay::load::environment::envsettings_ship_shadow_axis` reads the key
and the craft maps are cast along it (`Scene::ship_shadow_axis`); the sun-occlusion pass
keeps the sun, which is what `FUN_8102d92a` reads. Test:
`shadow_ground_truth::ship_shadow_axis_is_2048s_own_vector_and_omegas_is_none`.
On the compare pairs it moves almost nothing (Empire Climb is `tower`, which authors the same
vector twice: 16.36 unchanged; Queens Mall 20.34 to 20.32; Vineta K 14.38 to 14.36), because
the error there is the strength, not the direction.

**The original does draw them on Vita3K** (revising the "draws no craft shadow" bullet above,
which was a Metro Park grid test): the Empire Climb grid pair
(`data/reference/compare-page/2048-vita/empire-climb`, Vita3K v0.2.1 4285) shows a soft,
faint shadow under the player's craft and under the opponent ahead, in the same places as
ours; ours darkens those pixels to 0.58 and 0.43 of the `off` render (player-ahead and
right-lane shadows), the original's frame is within a few per cent of the `off` render
there (1.03 and 1.13; the frame differs from ours elsewhere, so this is a bracket, not a
measurement).

## What the caster pass writes (2026-12-07, `ec-shadow-depth`)

**The law: the ship-shadow target is cleared to white and every caster is drawn into it in black, so the
road's shadowed `S = occlusionMap.x` is 0 under an opaque hull and 1 everywhere else.** Combined with the
receiver above, a covered road pixel keeps its prelit and ambient light and loses the sun diffuse and
sun lobe entirely. Confidence 75 for the law as a whole: each link below is read, and two are read at
80-90. The weakest links are the clear's draw state (NIDs not resolved, 75) and the depth gate (open).

**The caster technique is `ShadowColour` (confidence 90).** `ShipShadow_DrawCasters` passes
`DAT_816a1974` to `Craft_DrawWithTechnique_q` (`0x813bfe54`, call at `0x8102da62`). The only writer
is `0x8102dc6e`-`0x8102dc84`: `r0 = 0x81421970` (the string `ShadowColour`), `bl 0x812fa860` (the
name hash), `mvns r0,r0`, `str r0,[0x816a1974]`. So the word is `~crc32("ShadowColour")` =
`0x76e0e41e`. The same initialiser fills the neighbouring words: `0x816a196c` = `Ambient` and
`0x816a1978` = `DepthOnly` (`0x8142198c` is `DirectionalNoGamma`). `DepthOnly` is written and never
read (`get_xrefs_to 0x816a1978` returns only the store). `Craft_DrawWithTechnique_q` resolves the
draw's program pair by `FUN_812f2dcc(DAT_816a1960, technique, ...)`, a `(vertex-blend, technique)` key.

**How a Vita `.rcsmaterial` names its technique programs (confidence 85).** The header holds a table of
`0x30`-byte records before the first GXP: `+0x00` the vertex-blend hash (`wo.VBE.LocalTransform`
`0x68c22377` on the ship paint), `+0x04` the technique hash, `+0x08`/`+0x0c` two unread words, `+0x10` the
vertex program's offset, `+0x14` the fragment program's offset, `+0x18` `0x7e0`. An offset plus one base
per file is a GXP container's start. On `2048_Ship_Paint_Shiny_FINAL.rcsmaterial` the base is `0x5a0`:
`Directional{VL1,VL2,VL4,VL6}` share fragment `0x1460` (program #5 at `0x1a00`, exact), and their
vertex offsets land 0x10 before #4, #6, #7 and #8. Every one of the 27 `Ships/materials` files in
the base `data.psarc` carries exactly one `ShadowColour` and one `DepthOnly` record. No reader in
`oag_rcs` parses this table; the census resolved it by hand.

**What `ShadowColour` writes: black (confidence 85).** On the ship paint the record (`0x6b0`) gives vertex
#9 and fragment #10 (`0xd0` bytes, no parameters); `scripts/vita-usse.py disasm` reads:

```text
secondary  0  mov.f16 sa0.xyzw, c0.xxxx
primary    0  phase
           1  mov.f16 pa0.xyzw, sa0.xyzw        ; output = c0.x = 0
```

`c0.x` is the constant ROM's 0 (`gxp.md`, "Register naming and the constant bank", 85). A census of the
27 ship materials' `ShadowColour` fragments, resolved through the record table and disassembled, agrees.
Nine hull materials (`2048_Ship_Paint_*`, `Carbon_Fibre_Shiny`, `Plastic`, `TECH` and others) run the
identical program above. Every other one zeroes rgb by a different encoding and keeps an alpha:
`mul.f16 pa0.xyzw, pa0.000w, c15.yyyy` (`BasicAlpha`, `Glass_Texture_Wrecked`), `sa0.000x * 1.0`
(`Absorb_Effect`, `Ship_Lights`), or `pck.f16.f16 pa0.xyz, sa0.xyz` after `sa0 = c0` (`Shipshield_OLD`,
`Holographic_Projector2`, `Ship_glass_DG`, `Nitro_Perspex_Debris_EDIT`). Two encodings landing on
black are the cross-check on `c0.x = 0`. The `DepthOnly` fragments (#11) are the same code with a
different source guid.

**The target and its clear (confidence 75).** `FUN_81042354` creates both maps:

| Map | Texture | Surface | Size | Format word |
| --- | --- | --- | --- | --- |
| `occlusionMap` (slot `0x69`) | `0x816c46b0` | colour `0x816c466c`, render target `0x816c4704` | 1024 x 1024 | `0x80800000`, by the vitasdk enums a one-channel 8-bit colour format (not checked against a header) |
| `shadowMap` (slot `0x66`) | `0x816c46f0` | depth `0x816c46c4` (`0x02444000`, read as D16), render target `0x816c4738` | 256 x 256 | texture `0x09000000`, read as a 16-bit integer channel |

The two sizes differ, so they are two scenes, not one target's colour and depth.
`ShipShadow_BuildLightMap` calls `RenderPass_SelectTarget(1, 0)` (`0x8101baa0`) before drawing the casters.
The pass player `FUN_8103f11e` switches on the record's target id: case 1 calls `FUN_81042b0e`, which
begins a scene on render target `0x816c4704` with colour surface `0x816c466c` and no depth surface. It
then calls `FUN_812f60c2(1.0, ctx, 1, {1.0, 1.0, 1.0, 1.0})`. That is `FUN_812f7bc8`, which draws one full-screen
triangle at depth `2 * 1.0 - 1` with the four floats as its colour. Its mode bit 1 keeps colour writes
on and bit 2 (clear here) turns depth writes off. So **the occlusion map starts each frame at 1.0 and the
casters write 0 into it**. The GXM state calls are read by their argument values
(`0x100000`, `0x200000`), not by resolved NIDs (`F32CBF34`, `575958A8`); that is the 75.

**The depth map is a different pass (open, not blocking).** When pass 1 ends (`FUN_8103f11e`'s second
switch, case 0) the player calls `FUN_81042b68`, then `FUN_81042b92`. That begins the 256 x 256 depth-only
scene and clears depth to `1.0` if `DAT_8151c6ec` else `0`. `DAT_8151c6ec` is
`FUN_81043388(!(*(FUN_811704aa() + 0x11d50) == 0))`, set in `ShipShadow_BuildLightMap`, where the same
flag decides whether `FUN_810417f2` (the `track_proximity_shadow` draw) runs. Then the player calls
`FUN_810431a0`, which is unread. It decides when the receiver's `stored - fragment < 0` takes
`occlusionMap.x`, so it decides *where* the shadow shows, not how dark it is.

**Ours already draws this law on the 2048 road (confidence 90, measured).** The `original` tier's
coverage map feeds `shadow::shadowed`, and on a fragment whose combine is the generic one
(`SunTerms::known`) that subtracts `coverage * sun.delta`, the sun term, rather than multiplying by
`MAP_STRENGTH`. Probe: with `MAP_STRENGTH` set to `1e-6` (still on, so the coverage is computed), the
Empire Climb grid pair re-renders byte-for-byte the same (0 of 522,240 pixels differ) and scores
the same (14.02). This is Empire Climb's grid road, `fc16_phong_Alpha_normal_SpecPow` drawn as glow-table program
40 ([2048-material-params.md](../../../formats/2048-material-params.md), "Empire Climb's road"). Its
`sun_road` already carries the original's `(1 - shadowLightSpecularDiffuse.w)` and `lightmap.a`, and
its lobe carries `lightmap.a`. So `sun.delta` is the same diffuse-plus-lobe sum that the original's `S`
scales.

**How dark, measured on the pair (confidence 70).** Each value is a shadow's mean over the mean of a ring
6 pixels wide around it, in the same frame. "Core" is the shadow eroded by 3 pixels, so a soft edge
does not dilute it. The original's column uses the same mask, moved up to 16 pixels to sit on its own
shadow:

| Shadow | Ours | Ours, `shadows = off` | The original | Mask moved by |
| --- | ---: | ---: | ---: | --- |
| ahead of the player, full / core | 0.854 / 0.818 | 1.054 / 1.046 | 0.881 / 0.836 | none |
| right lane | 0.829 / 0.808 | 1.178 / 1.190 | 0.911 / 0.888 | (-16, -16), at the search's edge |
| far, under the opponents | 0.914 / 0.896 | 1.123 / 1.101 | 0.895 / 0.922 | (16, -14) |

Only the shadow ahead of the player falls in the same place in both frames: the original's right-lane
opponent stands elsewhere, and its offset sits at the edge of the search. There, ours and the original agree to 2 per cent in the
core and 3 per cent over the whole shadow, and the difference is the original's softer edge (a crop
read at 3x shows it). **So the craft shadow on the 2048 road is as dark as the original's, by the
original's own law.** The earlier "0.58 / 0.43 of the `off` render" bracket divided pixels of one
frame by pixels of another, so it measured the frames' difference as well as the shadow. `MAP_STRENGTH` still reaches a 2048 surface whose combine is not
the generic one (a glass floor, a light cone). What is left is where the shadow falls and how soft
it is: the original fits one 1024 x 1024 map to the camera frustum, ours fits one map per craft, and
the depth gate above is unread.

**Omega: checked, differs in mechanism, agrees in law.** Omega's receiver also multiplies only the sun
diffuse and sun lobe by `S`, and live `S` reaches 0 inside a craft's shadow
([track-shadow.md](../ps4-omega-eu/track-shadow.md)). Its `S` comes from cascaded exponential depth maps,
not a cleared colour target. Omega's PS4 materials carry the `ShadowColour` hash at `+0x724`
([rcsmaterial.md](../../../formats/rcsmaterial.md)), but its programs are not read. Omega's
`original` tier is `Unbuilt` (`Title::original_shadows`), and whether its road fragments set
`SunTerms::known` was not checked here.

## Omega

Checked, differs (confidence 75), from `/omega/eboot-ps4-omega-eu.bin`; the re-shipped
2048 circuits' `track.EnvSettings` author no `Ship shadow direction` line either (`mall`,
`tower` read 2026-12-07), so the wiring above reads nothing there and the Omega pairs do not move:

- **Absent:** `Lighting.Ship shadow direction`, `Lighting.Debug.Draw Ship
  Shadows`, `Lighting.Debug.Draw Ship Env Shadows` and `Lighting.ShadowLight
  specular colour` return no string match. Omega's `ShadowLight` keys are
  `direction` (`0x01829a1e`) and `specular power scale` (`0x01829a3d`).
- **Present, not in 2048:** `shadowCoeffs` (`0x0182aa3e`, beside `shadowMap` and
  `shadowMatrix`), `CastShipShadows` / `CastNoShipShadows` (`0x0182ba32`, `0x0182ba42`,
  referenced from `FUN_015fb4c0`) and `Lighting.Ship diffuse brightness (shadow)`
  (`0x01829b21`, destination `R14 + 0x168`, registered in `FUN_015c1f20`).
- **`ShadowLight direction`** (destination `0x01e3de40`) is read and normalised at
  `0x015cb394` in `FUN_015c63a0` as a shading term, the same role as 2048's.
- **The cast axis for Omega is not recovered**: there is no `Ship shadow direction`
  key to read it from, so it is either `Lighting.Sun direction`, the shadow-light
  vector, or hard-wired. `FUN_015c63a0` is a 55 KB function; not read further.

## Does 2048 shade its hull from a per-craft map? Yes, from the track's baked sun visibility (2026-12-08, `hull-shade-2048`)

**The law: each of the eight craft nearest the camera gets a tile of one 128 x 128 one-channel atlas, into which the
lightmapped track sub-meshes in the craft's sun column are drawn from the sun as their own `lightmap.a`. The hull's
`DirectionalIBLOcclusion*` fragment programs take one plain sample of that atlas at the fragment's projected position and
multiply it into the sun's diffuse `N.L` and the sun's specular lobe, and into nothing else. There is no depth compare, no
bias, no filter kernel and no self-shadow term.** It is HD's ship sun-occlusion map
([ship-sun-occlusion.md](../ps3-hdfury-eu/ship-sun-occlusion.md)) with HD's second half, the craft's own depth map, gone.
Confidence 75 for the law as a whole (80 for the encode and filter after the live read, "Read live on Vita3K" below; not 85, the texels were not read). The rest is static only: a decompile and disassembly of the executable plus a census of
the shipped programs. No capture was made. Every link below has two sites that agree, or is read off data directly.
This replaces the `pr-hull-shadow` section's "checked, applies in part, not wired (55)". That section's description of
the producer (per-ship pass, sun, track chunks in the craft's light column) stands. Its "depth map" framing does not.

**The target (confidence 80).** `ShipSunOcclusion_RenderForShip` (`0x8102d748`) selects pass target 2
(`RenderPass_SelectTarget(2, 0)` after `RenderPass_Begin`). The pass player `FUN_8103f11e`'s case 2 calls
`ShipSunOcclusion_BeginTarget` (`0x81040050`, call at `0x8103f518`). That function begins a scene on render target
`0x816c40dc` with colour surface `0x816c4084` and a 4th argument of 0. The fill routine `FUN_812f6052` gets the same
shape from target 1's `FUN_81042b0e` (`movs r3,#0x0` at `0x81042b28`), which this page reads as "no depth surface". It
then sets a full-target viewport and draws `FUN_812f60c2`'s full-screen clear with all four channels at
`g_ship_sun_occlusion_clear` (`0x816a1b90`). `ShipSunOcclusion_CreateTarget` (`0x8103fe72`, called from
`FUN_81035b10`) builds it:

| What | Address | Value |
| --- | --- | --- |
| colour surface | `0x816c4084` | format word `0x80800000`, the same one-channel 8-bit format as `occlusionMap`'s; `0x80 x 0x80` |
| texture | `0x816c40c8` | made from the surface by `FUN_812f7592`; `ShipSunOcclusion_Texture` (`0x81040046`) returns it |
| render target | `0x816c40dc` | `FUN_812f6720(&0x816c40dc, 0, 0x80, 0x80, 0, 1)` |

The texture calls `SceGxm_8699ECF4(tex, 2)`, `SceGxm_FA22F6CC(tex, 2)` and, when `SceGxm_F65D4917` does not return
`0xc0000000`, `SceGxm_416764E3(tex, 1)` and `SceGxm_1CA9FE0B(tex, 0)`. Those NIDs are not in VitaLoaderRedux's
`BuiltinNIDDatabase.yaml`, so **the filter mode is unread**.

**The atlas (confidence 85, read off the table).** `ShipSunOcclusion_RenderForShip` sets its viewport from
`g_ship_sun_occlusion_viewports` (`0x81425858`; `FUN_81040102` reads four eight-word columns, x at `+0x00`, y at `+0x20`,
w at `+0x40`, h at `+0x60`), indexed by the craft's slot at `+0xec`:

| Slot | x, y | w x h |
| ---: | --- | --- |
| 0 | 0, 0 | 128 x 64 |
| 1 | 0, 64 | 64 x 32 |
| 2, 3 | 64 / 96, 64 | 32 x 32 |
| 4 to 7 | 0 / 32 / 64 / 96, 96 | 32 x 32 |

`ShipSunOcclusion_AssignSlots` (`0x8102d5b6`) takes every instance whose flag word (`+0xf0`) has bit `0x1` or `0x2`,
measures its squared distance to the point it is given, and sorts ascending with the comparator at `0x813c06e0`. It
writes slot `0..7` to the nearest eight and `-1` to the rest. The point is presumably the camera; its caller
`FUN_8102d6d2` is unread. `ShipSunOcclusion_BuildMatrices` (formerly `_q`) (`0x81040136`) also reads the table (`0x81040744`). It
writes two matrices from the sun vector `ShipSunOcclusion_DrawAll` normalises: the light `viewProj` at `craft + 0x88`
(uploaded to scene slot 4, `viewProj`, by `FUN_812ee0c0(ctx, 4, ship + 0x88)`) and the `occlusionMatrix` at
`craft + 0x48`. **The box is HD's (confidence 60, decompile only; superseded 2026-12-08: the box is the craft's own cube, not HD's square, "The box the atlas is fitted to").** Two guarded statics hold a cube of half-extent 6
around the craft: `0x816c4214..0x816c421c` = `-6.0` (`0xc0c00000`) behind guard `0x816c420c`, and
`0x816c4220..0x816c4228` = `6.0` (`0x40c00000`) behind guard `0x816c4210`. Its eight corners are projected (a loop of 8)
to fit the light-space x and y. The eye is built with `70.0` (`0x428c0000`) times the sun vector added to the craft's
translation (`param_3[3]`), and the depth span defaults to `140.0` (`0x430c0000`). So the box is 12 units wide and 70
deep either side of the craft, which is exactly HD's box (`ship-sun-occlusion.md`, "What this project does with it").
The tile's scale and bias come from the viewport table times `1/128` (`0.0078125`), with a `-0.5` (`0xbf000000`) for
the NDC-to-texel half. Which of the two fitted extents wins when the corners and the static cube disagree is not read.

**What is drawn into it: `lightmap.a` of lightmapped track sub-meshes (confidence 80, two sites).** The loop keeps a
track chunk when `|(centre - craft) x dir|^2 <= r^2 + 100` and draws its sub-meshes whose word `+0x14` has bit `0x2`.
The packets come from the draw set `Environment_Load` builds at `0x816a3eb0` (call `0x81030a58`). That build passes the
target's surface context and a technique picker whose vtable is `0x81509564`. The picker (`0x813b98cc`) resolves every
packet to `g_nova_ship_occlusion_technique` (`0x815d169c`, `~crc32("NovaShipOcclusion")`, written at `0x8101d40e`). On
the road material `fc16_phong_AlphaSpec_Normal_Emissive.rcsmaterial`, `NovaShipOcclusion` is fragment #10 (`0x4ba0`):

```text
pa0 = texel of sampler 0 (lightmap) at interpolant 0
1  mov.f16 pa0.xyzw, pa0.wwww          ; write lightmap.a
```

Its vertex program #9 binds only `position`, `lightmapUV`, `world` and `viewProj`. `lightmap.a` is the road's baked sun
visibility: the road receiver above multiplies its sun terms by `lightmap.a * S`. The second site is the general
technique picker at `0x813c0638` (vtable `0x81509cf0`, slot 2, beside the string `Psp2.MaterialTable.inl`). It sends a
sub-mesh with the same bit `0x2` to the `DirectionalNovaTexture` ladder at `0x816a19f0` (string `0x81421b5c`): bit
`0x2` is "lightmapped". HD also draws vertex-coloured chunks into its map (`SunOcclusionVertex`). Whether 2048 does is
not settled. The env picker's guard on the material's `+0x60` word (`& 0x30` rejects, bit `0x1` required, `0x2`/`0x4`
rejected) is read, but its meaning is not.

**The clear value (confidence 80, two sites).** `Environment_Load` writes `g_ship_sun_occlusion_clear`:

- `1.0` in Zone (`DAT_816a4d80` set, `0x81030902`), where the pass does not run anyway (`ShipSunOcclusion_DrawAll`
  returns when `DAT_816a4d80` is set).
- `1.0` when the circuit's key (`[[0x8153fc40 + 0x1c0] + 0x74]`, read as the track key, confidence 65) equals one of
  `17_Track`, `18_Track`, `24_Track`, `23_Track`, `07_Track`, `15_Track` (strings `0x814227a8`-`0x814227e4`; compares at
  `0x81030bc4`-`0x81030c2e`).
- `0.0` otherwise, including when no key object exists (`0x81030c4a`).

Those six keys are Talon's Junction, Tech De Ra and Sol 2, forward and reversed (`crates/2048/src/frontend.rs`'s alias
table). They are the six names HD's `Shadow_RenderShipSunOcclusionMaps` clears to white
([ship-sun-occlusion.md](../ps3-hdfury-eu/ship-sun-occlusion.md), "The six names are three circuits"). So on every 2048
circuit a hull outside any lightmapped chunk's reach reads 0, which means no sun. On the three re-shipped HD circuits it
reads full sun.

**The hull samples it (confidence 80).** The craft is created by `Ship_LoadModelSet` (`0x811b6dae`, [zone-craft.md](zone-craft.md)) (it loads `ship_lod.vex` / `Ship.vex`
from `Data\art\published\hdships\...`) through `FUN_812888b0` with the flag word `0x988b | 0x40` (`0x9c8b | 0x40` when
its `local_88 == 0xe`). Both carry `0x8000` and `0x40`:

- `ModelInstance_Setup_q` (`0x8102c4b4`) keeps `0x40` only if the instance gets a probe. With no probe given it asks
  `FUN_8102064c` for a probe slot, which returns the first free of the eight craft slots in `g_light_probes`, not the
  nearest probe (`hull-colour.md`, 2026-12-08 `2048-hull-ibl`); on `-1` it clears `0x40` and stores `-1` at `+0x224`. **A
  craft that gets no slot (all eight taken) therefore drops this whole path.**
- With `0x8000` set, `ModelInstance_Setup_q` resolves five technique sets (light counts 0, 1, 2, 4, 6) through the picker at
  `0x813c0638`. For a sub-mesh with neither bit `0x1` nor `0x2`, that picker returns
  `DirectionalIBLOcclusion{,VL1,VL2,VL4,VL6}` from `0x816a19b8` when the instance has `0x40`. It returns `Directional*`
  (`0x816a1980`) otherwise.
- `ModelInstance_Draw_q` (`0x813be044`, called from `FUN_8102d2d8`) takes the `0x8000` branch at `0x813be326`. Per
  sub-mesh it binds `ibl` (`0x24`) and `paraboloidReflectionTex` (`0x25`) when `+0x224 != -1` (`0x813bea18` to
  `0x813bf6f8`, back to `0x813bea1c`). Then, when `+0xec != -1` (`0x813bea1e` to `0x813bf6d6`), it overrides two scene
  slots for that draw: `occlusionMap` (`0x69`) with `ShipSunOcclusion_Texture()` and `occlusionMatrix` (`0x6a`) with a
  copy of `craft + 0x48`. The non-`0x8000` branch
  (`0x813be52e`), `Craft_DrawWithTechnique_q` (`0x813c033e`) and the two garage draws `FUN_813bb284` /
  `FUN_813bc964` (`DirectionalNoGamma`, target 7) bind it the same way.
- This is a per-draw override of the global slots `ShipShadow_BuildLightMap` fills (`0x69` = the road's
  craft-shadow map, `0x6a` = its matrix), not a slot of its own. A craft beyond the nearest eight
  (`+0xec == -1`) gets no override and would sample the road map through the road matrix. That edge is open.

**How the hull's technique names its programs.** On `2048_Ship_Paint_Shiny_FINAL.rcsmaterial` the `0x30`-byte record
table ("How a Vita `.rcsmaterial` names its technique programs" above) gives `DirectionalIBLOcclusion` vertex
`0x4320` / fragment `0x4750`, and the four `...VL*` records fragment `0x5bf0`. With the base `0x5a0` the vertex lands on
#16 (`0x48c0`) exactly. The fragments land `0x10` short of #17 (`0x4d00`) and #21 (`0x61a0`). The `Directional` record's
fragment lands `0x10` short of #3 too, while `DirectionalVL*`'s lands on #5 exactly. The mapping is still unambiguous:
#17 and #21 are the only programs in the file that bind `occlusionMap`, and #16 is the one that binds
`occlusionMatrix`. `Directional*` (#3, #5) and `DirectionalIBL*` (#15, #19) bind neither. [hull-colour.md](hull-colour.md) ("The families read") reached the same split independently: the race hull
draws `#13` and later, and `occlusionMap` is declared from `#17`.

**The receiver (confidence 80, two programs agree).** `scripts/vita-gxp.py dump` on #17 gives
`pa10 = texel of sampler 2 (occlusionMap) at interpolant 2`, and `sa20` is `liveLighting0direction` (resource 20).
`scripts/vita-usse.py disasm` reads:

```text
18  dot.f16 pa0.x,  pa14.xyz0, sa20.xyz1   ; N . L(sun)
19  dot.f16 pa0.-y, sa20.xyz0, pa12.xyz1   ; R . L(sun)
20  max.f16 pa4.xy, c0.xx, pa0.xy          ; clamp both at 0
29  log2 / 30 mul by sa22 / 31 exp2         ; pa4.y = (R.L)^power
32  mul.f16 pa0.xy, pa10.xx, pa4.xy        ; S * N.L, S * lobe
39-44 mad ... sa0..sa10                    ; the six-direction IBL ambient (pa8, pa14), no S
45  mul.f16 pa2.xyz, sa14.yyy, pa2.xyz     ; ambient * probeOffsetAndDiffuse.y
46  mad.f16 pa2, pa0.xxxx, sa18, pa2       ; + S * N.L * liveLighting0diffuse
48  mul.f16 pa2.xyz, r0.xyz, sa16.xyz      ; specular colour * liveLighting0specular
49  mad.f16 pa2, pa2, pa0.yyyy, pa4        ; * S * lobe, + diffuse
51  mad.f16 pa2, pa6, r4.xxxx, pa2         ; + paraboloid reflection * Refbrightness, no S
```

#21 (the `VL` variant) has the same word 32, `mul.f16 pa0.xy, pa10.xx, pa6.xy`. So `S = occlusionMap.x` scales the sun's
diffuse and the sun's lobe. The IBL ambient and the reflection do not take it. One tap, no compare and no bias, so
**recipe step 4 ("the nine taps and bias") does not apply**.

**No self-shadow (confidence 80, census).** `scripts/vita-gxp.py grep <psarc>:Ships/materials shadowMap` finds no
program in `data.psarc` (0), `data1.psarc` (0), `data2.psarc` (0), `dlc1.psarc` (0) or `dlc2.psarc` (0). No archive has a
GXP program under `hdships` (`vita-gxp.py list <psarc>:hdships` is empty in all five), so the HD-derived craft draw
through `Ships/materials` too. `occlusionMap` is in 32, 61 and 64 respectively,
two programs per hull material (`Paint_*`, `Carbon_Fibre_Shiny`, `Plastic`, `TECH`, `glass_DG`, `ZoneFacing`,
`Shipshield_OLD`, ...). So unlike HD's hull (`ship-sun-occlusion.md`, "`+0`: the ship's own depth map") and Omega's
(below), **2048's hull is never shadowed by itself or by another craft.**

**What this means for ours.** Ours runs `HullShade::RoadMaskTimesSelf` on 2048, which is HD's two halves. The original
has the road half only. The road half is what `oag_render::shadow::occlusion` already draws for HD: the track in the
craft's sun column, from the sun, as `lightmap.a`, over a clear. So the wire is a `HullShade` variant without the self
term, plus 2048's clear table, its tile sizes, and its lightmapped-only caster rule. HD's own page already lists the
last two as unwired divergences for HD.

### Omega: checked, differs in mechanism, agrees in law and in lineage

- **Same technique ladder.** Omega's `eboot.bin` (base and patch) holds no technique strings. It does store
  `~crc32("NovaShipOcclusion")` (`0x32952c72`), `~crc32("DirectionalIBLOcclusion")` (`0x535e6e5c`), `DirectionalIBL`,
  `Directional`, `ShadowColour`, `DepthOnly` and `Ambient`, 528 times each (529 for `Ambient`), as x86
  `mov dword [rip+d], imm32` (`c7 05 .. .. .. .. 72 2c 95 32` at file offset `0x253c78`). That is a per-unit static
  initialiser like 2048's `0x8102dc6e`. A made-up name's hash occurs 0 times.
- **The track still draws `NovaShipOcclusion`.** In Omega's `data00`, `data01`, `data02` and `data04` (`.rcsmaterial`
  entries, hash census of the raw bytes), every material that carries the `NovaShipOcclusion` hash (1,100, 1,586, 2,513
  and 720) also carries `occlusionMatrix` and `lightmap`, as 2048's track does.
- **The hull samples a depth map instead.** Omega's ship materials (`Data/art/published/ships/materials/...`,
  `Data/materials/Ships/...`) carry the `DirectionalIBLOcclusion` hash, the hull ones (`2048_Ship_TECH_2`,
  `BasicMaterial`, ...) beside the `shadowMap` hash. No `.rcsmaterial` in the base package's `data00` to `data04` carries
  the `occlusionMap` hash (0 of 7,911; the patch archives were not walked). That is the per-craft depth map with nine compared taps that
  [track-shadow.md](../ps4-omega-eu/track-shadow.md) ("Wired") reads and ours draws as `CircuitAndSelf`.
- **The law agrees**: in both titles the per-craft map scales the sun's diffuse and the sun's lobe only.
- Not read: what Omega's `NovaShipOcclusion` fragments write and where that target is bound. The census is a hash
  presence count over the PS4 container, whose layout is unread (`rcsmaterial.md`), not a decoded program.

### Read live on Vita3K: the atlas is stored and read linear (2026-12-08, `hull-occl-encode`)

One boot, HD Campaign Vineta K race (`(505, 345)`, held accelerate from 6 s), three whole-guest dumps under `SIGSTOP`
(8 s, 10 s and 25 s after the HUD; `vita3k-mem.py`-style parent, `/proc/<pid>/mem`, guest address = host - `0x400000000`).
Layouts from Vita3K's own `renderer/gxm_types.h` (`SceGxmColorSurface` is its own record, not the hardware PBE words:
word 0 is `disabled:1, downscale:1, gamma:2`, then width, height, stride, data, format, type) and vita-headers `gxm.h`
(`SceGxmTexture` word 0: mip filter bit 9, min 10-11, mag 12-13, mip count 17-20, lod bias 21-26, gamma 27-28).

| Struct | Words read (identical in all three dumps) | Decoded |
| --- | --- | --- |
| colour surface `0x816c4084` | `0, 0x80, 0x80, 0x80, 0x61534aa0, 0x80800000, 0x4000000` | not disabled, no downscale, **gamma 0 (none)**, 128 x 128, stride 128, format `0x80800000`, type `0x4000000` |
| texture `0x816c40c8` | `0x03e01490, 0x8007f07f, 0x61534aa0, 0x80000000` | **gamma 0 (none)**, min and mag filter **1** (`SCE_GXM_TEXTURE_FILTER_LINEAR`), mip filter off, one level, u/v address mode 2, the surface's own data address |

**So 2048 does not encode the atlas, and the hull does not decode it: the byte the pass writes (`lightmap.a`, `mov.f16
pa0.xyzw, pa0.wwww`) is the byte the hull's one tap reads, linear to linear.** HD differs: its map is written through the
sRGB encode and read raw (`ship-sun-occlusion.md`, "Read live on RPCS3", `encode(12/255) * 255 = 61`). On 2048 a road
texel with alpha 12/255 gates the sun at 0.047, not 0.24, so a covered 2048 hull is darker than an HD one for the same
lightmap. `occlusion.wesl`'s encode must not apply to 2048. **Checked, differs** (HD). Confidence 80: the state is read
off the guest structs the game filled by calling the API, two links agree (surface write side and texture read side), it
was identical on three dumps of one boot; what is not read is a written texel (below), and the lightmap's own alpha on
a 2048 circuit.

**The filter (settled, confidence 85):** linear min and mag, no mips, clamp-style addressing (mode 2). The four `SceGxm`
NIDs need no resolving: the descriptor holds their result. So a tile's edges are bilinear-blurred by up to one atlas texel
(1/128 of the atlas), and a 32 x 32 tile samples at that blur too. Ours should sample the atlas bilinear.

**Clear and tile layout: read from a RenderDoc capture, see "Read from a RenderDoc capture" below.** The whole-guest dumps
could not see them (Vita3K never writes the render target back to guest memory, so the guest bytes stay zero).

**The instances (read, the player link unproven).** Forty `ModelInstance`-shaped records of stride `0x250` sit in the
executable's data, `0x815dc030` to `0x81601280`, in eight groups of five (`0x815dc030`, `0x815e15c0`, `0x815e6900`,
`0x815ebc40`, `0x815f0f80`, `0x815f62c0`, `0x815fb600`, `0x81600940`). **All forty carry `+0xf0 = 0x98cb`**, exactly
`0x988b | 0x40`: the probe was found, bit `0x40` kept, and bits `0x1` and `0x2` set (the slot sort takes them). `+0x224`
is the same in the five of a group and runs `0..7` over the groups (every craft has a probe). `+0xec` is `-1` or `0..4`.
The group at `0x81600940` is the eighth; the craft array's player (role word `0`) is its eighth entry, `0x876b0da0`, and
the first record of that group holds slot **0**. That fits "the craft nearest the camera takes tile 0 (128 x 64)", but no
pointer to any of these records was found in the ship object or anywhere in the dump (a whole-guest search for the
group addresses), and a world position or the `+0x48` matrix could not be matched to a ship (the `+0x48` block does
not read as a world-to-tile matrix). Slot values repeat across groups (`1, 0, 2, 3, 3, 2, 1, 0` on the first record of
each, `1, 1, 2, 1, 2, 1, 1, 4` on the fifth), so the records are not one sorted list of eight. **The slot-sort point and the
box (`craft + 0x48`) stay open**; what the read adds is that the flags and the probe are as predicted on every record.

### Read from a RenderDoc capture: the atlas texels (2026-12-08, `2048-atlas-renderdoc`)

**What was done.** `renderdoccmd capture -w` around Vita3K v0.2.1 4285-885f9168 (Vulkan, own `HOME` and config, the
weston + Xwayland `:94` pair of `vita3k-drive.py display`; **Xvfb was not tried for the game** (it has no DRI3, `vita3k-capture.md`),
and `qrenderdoc` itself segfaults on Xvfb), walked with `vita-2048-pair.py --walk` to the grid, one F12 (held key) on
the race. `scripts/vita3k-rdc-atlas.py` inside `qrenderdoc` lists every draw into the 128 x 128 target and saves its
texels. Captures: Moa Therma twice on one boot (grid, then ~3 minutes into the race), Ubermall once, Empire Climb once. The
two DLC circuits are the substituted HD Campaign node (`--rename-track`), as the pairs are.
**Boots: 9 Vita3K starts.** One ran with RenderDoc not applied (a `PATH` wrapper the harness's `PATH` reorder skipped), two
failed in the pair harness's `/proc/<pid>/mem` write (a `renderdoccmd capture` without `-w` forks and exits, so the game is
no longer a descendant and `ptrace_scope` refuses the write: **use `-w`**, and point the harness at the game's own pid),
three of the six boots that got that far stalled (the "Sony presents" card; the campaign map at ~1 fps under capture with the
node tap lost; Empire Climb's load stuck at 75 %), three produced a capture. The `REFUSED: the scenery clock` line of the pair
harness is harmless here (no clock needed; the race was up). The hull shake was not patched out (`--no-patch-hull-shake`).

**The target (read, confidence 90, four captures, three boots).** `R8_UNORM`, 128 x 128, one mip, colour attachment plus
sampled. One clear quad first (3-index draw, full 128 x 128 viewport and scissor, blend off, write mask RGBA, no
texture bound), then one draw per track sub-mesh with the 1024 x 1024 `BC3_UNORM` lightmap bound (no other texture), blend off
(one tile had one blended draw), **depth test always, depth write off, back faces culled** on every draw but the clear.
Viewports are y-flipped (Vita3K's own), so `vp.y` runs to the tile's bottom edge.

| (a) | Result |
| --- | --- |
| **Clear value (b)** | **0** in all four captures (Moa Therma twice, Ubermall, Empire Climb): the target is all `0x00` after the clear quad. Empire Climb is a native circuit; `Title::occlusion_clear` agrees (0.0 on all three circuits; none is among the 1.0 list). A 1.0 circuit (`17_Track` and others) was not captured. |
| **Tile layout (c)** | exactly the static table: slot 0 `(0, 0) 128 x 64`, slot 1 `(0, 64) 64 x 32`, then `32 x 32` at `(64, 64)`, `(96, 64)`, `(0, 96)`, `(32, 96)`, `(64, 96)`, `(96, 96)` (scissors equal viewports). **Draw order is not slot order**: on the Moa Therma grid frame slot 1 draws first, then the 32 x 32 tiles at `(64,64)`, `(96,96)`, `(96,64)`, `(32,96)`, `(64,96)`, `(0,96)`, and slot 0 last (the instance order). Confidence 90. |
| **Written texels (a)** | the lightmap alpha, one byte, as drawn: a tile reads 255 where the road is lit, 0 where baked dark or not drawn, ramps at the baked penumbra (Moa Therma grid, slot 0: 56 % of texels are 255, 16 % are 0, a diagonal soft edge cuts the corner). 7, 3, 6 and 7 draws feed slot 0 in the four captures (the Moa Therma grid frame: 612, 348, 1692, 444, 120, 60, 60 indices). |
| **Tiles drawn** | the eight on a full grid (Moa Therma, Ubermall); **only slot 0** in the two later or single-craft frames (Moa Therma race frame, Empire Climb). So slot 0 is the craft the chase camera follows at least in those two: the player link (**80**, the draw order of the grid frames cannot name it). |

**The layer-0 mask under the player's craft: original against ours' (the claim's D).** Ours: `OAG_DUMP_SUN_OCCLUSION`
(layer 0, 256 x 256 = the whole box) from the pair's own flags with `--shadows original`; the original: slot 0's tile (the
craft sits at the box centre, tile `(64, 32)`). The statistics below do not depend on any texel mapping.

| Pair (circuit) | Original slot 0 | Ours layer 0 | D under the craft |
| --- | --- | --- | --- |
| Empire Climb (native, `tower`) | all 255, mean 255.0 | centre 255, 82 % of texels 250 or more | **0** (both lit; consistent, does not test box or slot: any box over lit road reads 255) |
| Moa Therma (DLC1) | grid frame: mean 190.3, centre 9 x 9 mean 254.7, 56 % texels 255, 16 % 0; race frame: mean 250.7 | mean 18.7, **centre 9 x 9 mean 0**, 88 % texels 0, 1 % texels 250 or more | **~255** (original lit, ours black) |
| Ubermall (DLC1) | mean 253.8, centre 255.0, 87 % texels 255, none 0 | **every texel 0** (one distinct value) | **255** |

So the claim's D is the whole range: **where the original's player tile is lit road, ours' layer 0 is black.** Each circuit
was captured on one boot (Moa Therma on one boot, two frames), so each D is **seen once** (80, not the 85-90 of the layout, clear
and depth-state reads, which three boots agree on); ours' side is deterministic and was rerun several times with identical
dumps. That D is the hull residual's proximate cause: the mask gates the sun's diffuse and specular lobe (`mask` in
`shade.wesl`), so a 0 mask takes the hull to the ambient alone (window grey 59.8 against 89.9 `off` on Moa Therma, 105.7
against 133.1 on Ubermall) while the original's lit road leaves it at 92.6 and 123.9. Empire Climb's agreement (both uniformly
lit) is consistent with the law and tests nothing about the box or the slot placement. (Talons Junction was not captured: its
original hull is near black, ours barely moves, the opposite sign.)

**What differs: named, by isolating ours' pass (local uncommitted shader and pipeline edits, `oag-game` debug build, the pairs'
own flags, layer 0 dumped; each run deterministic).** The pass `occlusion.wesl` writes `mask = lightmap.a * sun_mask`:

| Variant | Moa Therma layer 0 (mean, centre 9 x 9) | Ubermall layer 0 |
| --- | --- | --- |
| as shipped | 18.7, centre 0 | every texel 0 |
| `cull_mode: None` | 11.9, centre 0 | every texel 0 |
| `mask = 1.0` (geometry only) | all 255 | all 255 |
| `mask = sun_mask` (vertex carrier only) | all 255 | all 255 |
| `mask = lightmap.a` | 12.9, centre 0 | every texel 0 |
| `mask = lightmap.r` | 27.7, centre 18.8 | 83.3, centre 86.9 |

- **Not the cull, the box, the placement or the caster set**: with the mask forced to 1 the geometry covers 100 % of the layer
  on both circuits, and `cull_mode: None` changes nothing on Ubermall. A census of the casters' own vertex slot bit (the
  `SECOND_IS_LIGHTMAP` bit the `LinearLightmapOnly` gate keys on) finds Ubermall's 35 lightmapped chunks inside the cylinder
  carrying it on every vertex, Moa Therma's 29, Empire Climb's 34: the filter keeps the road on all three. (The `slots=0x18` of
  the dump's lines is the material's, not the vertex's; do not read the bit off it.)
- **It is the lightmap's alpha channel**: the texture itself decodes (its red channel averages 86.9 over Ubermall's box) but
  **its alpha is 0 across the box on Ubermall and almost everywhere on Moa Therma**, while the original's host copy of the same
  lightmap is `BC3_UNORM` and its alpha under the craft is 255 (Ubermall's tile 0 is 87 % texels 255, none 0). Empire Climb's
  lightmap alpha is 255 under the craft in ours. So the two DLC circuits' `nova_mesh_combine_track_*-lmap.gxt` reach the occlusion
  pass with alpha 0 in ours: a format whose decode drops or zeroes alpha, or the pass binding a different image. The road's own
  main-pass lighting multiplies the same carrier (`baked.a * sun_mask`), so the same fault may be what makes the DLC road light
  read wrong ("the road light reading 15 to 20 percent strong" below). **Next: read the GXT format word of those lightmaps
  and `oag_texture`'s alpha for it** (a read, about an hour).
- The sun vector (`Lighting.Sun direction` against `Ship shadow direction`) is not the cause of the black layer here (a forced
  mask of 1 fills the box along either) but stays unread for the placement of a real mask.
The box's scale stays unread (its matrix sits behind a physical-storage-buffer pointer, `vita3k-capture.md`).

**Reproducing.** Wrapper (`bin/vita3k`, first in the pair script's launch via a `subprocess.Popen` hook, `vita3k-capture.md`,
"Under a pair script"): `renderdoccmd capture -w -c <dir>/title -d <cache> /usr/bin/vita3k "$@"`. Pair argv (Moa Therma; Ubermall
the same with `Ubermall`): `vita-2048-pair.py --walk --autopilot off --game-mode hd --node 510 340 --track
'Data\art\published\DLC1\environments\Moa_Therma\track.vex' --mode single_race --team Feisar --skip-craft-offset
--rename-track Vineta_K Moa_Therma --no-patch-hull-shake`; Empire Climb: `--walk --autopilot off --event "2048 - Event 1"
--node 190 25 --no-patch-hull-shake`. Then F12 held 0.4 s on the game window. Read:
`OAG_RDC=x.rdc OAG_RDC_OUT=out DISPLAY=:94 env -u WAYLAND_DISPLAY qrenderdoc --ui-python scripts/vita3k-rdc-atlas.py`
(`atlas_<id>.bin` is 128 x 128 bytes, row 0 first). Ours: `OAG_DUMP_SUN_OCCLUSION=<png> oag-game <PCSF00007> <the pair.json's
ours flags> --shadows original --screenshot <png>` (layer 0, 256 x 256).

**Overlap.** The state read is depth test *always*, depth write *off*: no draw is rejected, the later draw wins. Ours draws with
no depth test, as the static read said (settled, confidence 85).

**Omega: not checkable for this readout.** Its hull samples the depth map `CircuitAndSelf` draws, not a colour atlas
(`track-shadow.md`), so there is no atlas to read; RenderDoc on shadPS4 was not tried (it would show the depth map's pass,
not this mask, and a shadPS4 race frame is untrusted: the ruling on Omega race shots). The Omega **checked,
differs** above stands.

### Wired (2026-12-08, `hull-occl-wire`)

2048's `Title::hull_shade` is `HullShade::RoadMask` and its occlusion pass runs `MaskLaw::LinearLightmapOnly`
(`oag_render::shadow::occlusion`): the mask written as is (alpha 12 reads back 12, HD's encode 61), a surface without a
lightmap draws nothing into it, the layer's self-shadow depth map is cleared to far so the hull reads the road mask
alone, and the sun's diffuse and specular lobe take it (`mask` in `shade.wesl`) while the ambient and reflection do not.
Chosen, not measured: the tile size (every layer is 256 square), the box (HD's), the slot point, the lightmap-only
filter is ours' `SECOND_IS_LIGHTMAP` slot bit standing for the sub-mesh bit `0x2`. The probe gate (`0x40`) is not
modelled: the live read found a probe on every craft of the circuit it read, and ours has no 2048 probe to test.
Lineage: Omega **checked, differs** (its hull samples `shadowMap`, `HullShade::CircuitAndSelf`; Omega and HD frames
byte-identical before and after).

### The clear table, wired (2026-12-08, `occl-clear-wire`)

2048 and HD share one rule as `Title::occlusion_clear` data: `1.0` on `17_Track`, `18_Track`, `23_Track`, `24_Track`,
`07_Track`, `15_Track` and in Zone, `0.0` elsewhere. 2048 reaches its key through the disc: the circuit's `PI_Track` entry
(`Talons_Junction`, from the DLC definition or a pack manifest) by environment directory and direction, then
`CARD_TRACK_ALIASES` (`Talons_Junction` is `17_Track`); HD's ids are the keys. A ground-truth test walks every circuit each
declares (`shadow_ground_truth::the_sun_occlusion_map_clears_white_on_three_circuits_and_in_zone_on_hd_and_2048`). The `0.0`
on 2048's native circuits is read live now: 0 on Empire Climb, and on the two DLC circuits captured ("Read from a RenderDoc capture"; confidence 90, a 1.0 circuit not captured). Frames on 2048's `talons_junction` layer
0 differ in 12,464 map texels and the frame is identical (the hull's box sits on road).
**Omega: checked, differs.** Its hull reads a depth map (`CircuitAndSelf`), never a colour clear, and `OcclusionClear::BLACK`
leaves it untouched; the six `NN_Track` strings are in its `eboot.bin` (a key table), but no environment-load compare was read.
Pulse and Pure: black, frames pixel-identical (Pulse checked on a headless frame).

### Why ours' layer 0 reads black: the pass's draw order, not the lightmap decode (2026-12-08, `2048-lmap-alpha`)

**The claim "the DLC lightmaps decode with alpha 0" is false** (confidence 90; census in
[gxt.md](../../../formats/gxt.md#lightmaps-972--lmapgxt-all-ubc3-decode-with-alpha-2026-12-08)): all 82 Moa Therma and
Ubermall lightmaps are `UBC3` `0x87000000` like the native circuits and carry alpha. Ours' pass reads the right
texture (a `textureLoad` shows 1024 wide on every draw) at texels that are 255 on the CPU.

**What differs, measured on Ubermall** (`oag-game`, debug, the pair's flags, `--shadows original`, layer 0 of 256 x 256, debug
edits to the pass reverted):

| Draws into layer 0 | Mean | Texels 255 | Texels 0 |
| --- | ---: | ---: | ---: |
| all 36 lightmapped chunks in the cylinder, model order (ships) | 0.0 | 0 % | 100 % |
| the same, reverse order | 184.8 | 59.9 % | 19.7 % |
| a single chunk (the 4th in order) | 57.4 | 20.8 % | - |
| any of 5 other single chunks | 0.0 | 0 % | 100 % |
| the original's slot 0 | 253.8 | 87 % | 0 % |

With no depth test, **the last draw covering a texel wins**, and ours draws every chunk whose bounding sphere is in the
`RADIUS` cylinder in model order (36 lightmapped chunks, several with `r` over 300, in the mall's roof and floors), where
the original draws **7 sub-meshes** into slot 0 (612, 348, 1692, 444, 120, 60 and 60 indices on Moa Therma's grid
frame). A late chunk whose lightmap patch is shadowed (alpha 0) overwrites the lit road. ~~The original's own selection
(per sub-mesh, not per bounding sphere?) and order are unread~~ read since: "Which sub-meshes the pass draws" below.

### Which sub-meshes the pass draws: a name-flagged list, an authored sphere, table order (2026-12-08, `2048-occl-draw-set`)

**The law (confidence 85: static read of the build, the walk and every flag store, and three RenderDoc captures matched
draw for draw).** At load, `ShipSunOcclusion_BuildChunkList` (`0x8103ff9a`, called once from `Environment_Load` at
`0x810308e2`) walks the circuit model's mesh objects (`+0x28` count, `+0x2c` table, the header `oag_rcs`'s
`psp2::nodes::Layout::VITA` reads) and keeps, in table order, each whose instance record (`object + 0x0c`, the `0x70`-byte
record `Environment_Load` allocates) has bit `0x1` of its `+0x60` word and none of `0x36` (`(w & 1) != 0 && (w & 0x36) == 0`).
It stores the kept indices as `u16`s at `g_ship_sun_occlusion_chunks` (`0x8151c6e0`), their count at
`g_ship_sun_occlusion_chunk_count` (`0x8151c6dc`); `ShipSunOcclusion_ChunkCount` (`0x8103ff58`) and
`ShipSunOcclusion_ChunkList` (`0x8103ff64`) return them, `ShipSunOcclusion_FreeChunkList` (`0x8103ff70`, from `FUN_8102e876`)
frees them. Per craft, `ShipSunOcclusion_RenderForShip` (`0x8102d748`) walks that list in order, reads the object's sphere
from the model's `+0x30` array (`[x, y, z, r]`, 16 bytes per object), keeps it when `|cross(centre - craft, sun)|^2 <= r^2 +
100`, and draws each submesh in the object's own list (`object + 0x14` count, `+0x1c` list) whose submesh-object word `+0x14`
has bit `0x2`.

**The `+0x60` bits are the shape's name** (`Environment_Load`, every store to `+0x60` in its disassembly, strings at
`0x81422694..0x81422734`, each compared case-folded by `| 0x20`):

| Substring of the shape name | Bit | In the list's test |
| --- | ---: | --- |
| `wohdtrack` | `0x1` | required |
| `weapon_pad` | `0x2` | refused |
| `speedup_pad` | `0x4` | refused |
| `billboard` (in the material) | `0x8` | no |
| `wohdmeshreflect` | `0x10` | refused |
| `wohdmeshrefract` | `0x20` | refused |
| `elim_offensive`, `elim_defensive`, `offensive`, `defensive` (after `weapon_pad`) | `0x40`, `0x80`, `0x100`, `0x200` | no |
| `shellgeometry`, `wohdsecondaryfog` | `0x800`, `0x1000` | no |

So the casters are the shapes the exporter named `wohdtrack`, which is HD's track-surface prefix: the **native circuits use
it too** (Empire Climb, `tower`: 165 of 2,227 mesh objects kept; Altima 87 of 1,153), so the rule is one rule, not a DLC
special case. Census (`cargo run -p oag-rcs --example psp2_occlusion_census -- <psarc>`), mesh objects kept against those
with any lightmapped submesh: Moa Therma 159 kept / 665 lightmapped, Ubermall 66 / 773, Metropia 30 / 1,370, Tech De Ra
130 / 540, Sol 2 42 / 1,857. **The submesh bit is the lightmap**: the file's own submesh-object word (`record - 4`) has bit
`0x2` exactly when the material names a `lightmap` sampler, on every submesh of all 30 circuit models in the three packages
(no exception either way). **Order**: each object's submesh list is in record-address order on all 30 (0 exceptions), so
"object index, then the order the submeshes were emitted" is the original's order. The sphere array is the file's own:
its centres sit within a few units of each object's vertex box (Moa Therma's first objects: `-394.1, 5.0, -55.4` against
`-395.5, 1.8, -55.8`). It is not composed with a node-bound object's node, as the original does not.

**Matched against the captures** (`2048-atlas-renderdoc`'s RenderDoc reads, slot 0's draws in order, index counts), ours'
selection at ours' player on the same pair's grid frame:

| Circuit | Original slot 0 | Ours, this rule | Mesh objects |
| --- | --- | --- | --- |
| Moa Therma (DLC1) | 612, 348, 1692, 444, 120, 60, 60 | the same | `wohdtrack_000Shape1` (5), `000Shape11`, `000Shape21` |
| Ubermall (DLC1) | 72, 882, 174, 426, 2274, 144 | the same | one object, index 62 (6) |
| Empire Climb (native) | 240, 312, 120, 84, 18, 144, 108 | the same plus 24 between 18 and 144 | 1173 (2), 1177 (2), 1192, **1234**, 1238 (2) |

Empire Climb's original capture is a later single-craft race frame, not ours' grid frame; object 1234 (`r` 18.5) passes
ours' grid test by 427 against 442, a margin a fraction of a unit of craft position closes. Under the old rule (each draw's
own bounds, opaque then cutout then transparent) ours drew 42 draws on Moa Therma and over 50 on Ubermall at the same
pose.

**What it changes, measured** (`oag-game`, debug, each pair's recorded flags plus `--shadows original`, one binary built
with the list and one with its one-line fill removed, layer 0 dumped with `OAG_DUMP_SUN_OCCLUSION`; hull window x 300-690,
y 250-530 of 960 x 544, mean of the luma, original from the pair's `theirs.png`):

| Pair | Layer-0 centre 9 x 9, before / after | Original slot 0 centre | Hull window: original / before / after | Error before / after |
| --- | --- | ---: | --- | --- |
| moa-therma | 0.0 / 254.5 | 254.7 | 95.0 / 60.4 / 83.9 | 34.5 / 11.1 |
| ubermall | 0.0 / 255.0 | 255.0 | 124.8 / 105.4 / 128.1 | 19.4 / 3.3 |
| metropia | 0.0 / 0.0 | - | 28.9 / 23.0 / 23.0 | 5.9 / 5.9 |
| tech-de-ra | 0.2 / 0.2 | - | 35.4 / 33.0 / 33.0 | 2.4 / 2.4 |
| sol-2 | 208.6 / 208.6 | - | 67.2 / 61.6 / 61.6 | 5.6 / 5.6 |
| empire-climb | 255.0 / 255.0 | 255.0 | 125.3 / 123.3 / 123.3 | 2.0 / 2.0 |

Layer-0 whole-layer statistics after: Moa Therma mean 138.0 (43 % texels 255, 38 % 0; the original's 128 x 64 tile reads
190.3, 56 % and 16 %), Ubermall 184.5 (60 % and 20 %; original 253.8, 87 % and 0 %). The centre is the claim's number;
the whole-tile shares differ because ours' layer is a 256-square box and the original's tile is 128 x 64 over a box whose
fit is not read ("The open values"), so the two cover different ground. The window grey here is luma over the pair's
frames as committed; the "What `--shadows original` already draws" table above used another grey (92.6 for the same
Moa Therma original), so compare within one table.

**All 15 non-Zone pairs, the same method** (`|window mean - original's|`, so a bracket and not a per-pixel error; the pairs
are not pixel-aligned):

| Pair | Original | `off` | `original`, before | `original`, after |
| --- | ---: | ---: | ---: | ---: |
| 2048-pickup-missile | 95.6 | 79.7 | 78.9 | 78.9 |
| amphiseum | 37.0 | 43.2 | 42.6 | 42.6 |
| anulpha-pass | 38.4 | 45.8 | 41.3 | 41.3 |
| chenghou-project | 36.1 | 36.9 | 29.4 | 29.4 |
| dlc-vineta-k | 37.1 | 29.9 | 26.9 | 26.9 |
| empire-climb | 125.3 | 123.5 | 123.3 | 123.3 |
| mall | 80.1 | 82.3 | 81.2 | 79.7 |
| metropia | 28.9 | 47.5 | 23.0 | 23.0 |
| moa-therma | 95.0 | 92.2 | 60.4 | 83.9 |
| modesto-heights | 64.4 | 58.8 | 57.8 | 57.8 |
| sebenco-climb | 60.4 | 65.8 | 63.5 | 63.5 |
| sol-2 | 67.2 | 72.3 | 61.6 | 61.6 |
| talons-junction | 46.3 | 63.1 | 61.2 | 61.2 |
| tech-de-ra | 35.4 | 53.1 | 33.0 | 33.0 |
| ubermall | 124.8 | 134.0 | 105.4 | 128.1 |

Mean error: `off` 8.2, `original` before 9.2, **`original` after 6.5**. Against `off`, the fixed `original` is closer on
eight pairs (metropia 18.6 to 5.9, tech-de-ra 17.7 to 2.4, ubermall 9.2 to 3.3, anulpha-pass, sebenco-climb, talons-junction,
mall, amphiseum), further on four (moa-therma 2.8 to 11.1, chenghou-project 0.8 to 6.7, dlc-vineta-k 7.2 to 10.2,
modesto-heights 5.6 to 6.6) and within 1 grey on three. Moa Therma's hull still reads 11 grey under the original with the
layer centre matching (254.5 against 254.7), so its residual is not the mask under the craft: the box and tile fit, the
road light reading strong, or the camera offset of an unaligned pair are what is left.

**The same renders by per-pixel mean absolute grey over the window** (the metric of the "What `--shadows original` already
draws" table above, there 24.4 `off` against 23.6 `original`): `off` 24.8, `original` before 23.9, **after 21.9**; Moa Therma
30.3 / 40.8 / 24.9 and Ubermall 26.3 / 35.8 / 21.5 (`off` / before / after), so on this metric both DLC hulls are closer
than `off` after the fix. Metropia 29.3 / 14.9 / 14.9, Tech De Ra 23.3 / 14.7 / 14.7, Sol 2 29.7 / 22.6 / 22.6 and Empire Climb
22.4 / 22.3 / 22.3 do not move with the fix. Both metrics agree the fixed `original` tier is closer than `off` over the 15 pairs.

**Wired** (`oag_rcs::rcsmodel::psp2::nodes::MeshObject::sphere`, `oag_mesh::mesh::sun_occlusion`,
`Model::sun_occlusion_chunks`, `oag_render::shadow::occlusion::select`): a 2048 model lists its kept objects with their
spheres, and the pass walks them in order; a model with no list (HD, Pulse, Omega, whose PS4 sphere offset is not read)
keeps the per-draw test. Test: `sun_occlusion_draw_set_ground_truth` (both grid lists exact; dropping the list turns both
red with 42 and 50+ draws).

**HD: checked, differs in mechanism; the set it selects is unread.** HD's `Shadow_CompileSunOcclusionTrackRedraw` (`0x00401ba8`) walks a runtime `u16` chunk list
(renderer state `+0xa11c`, count `+0x2110`), skips a chunk whose bit in a bitmask at `+0xc180` is clear, and is PVS-gated
(`Pvs_IsUsable`); none of `wohdtrack`, `weapon_pad`, `speedup_pad`, `wohdmeshreflect`, `wohdmeshrefract` is a string in
HD's executable (`EBOOT-ps3-hdfury-eu-0251.elf`, 0 hits; 2048's has all five). So HD does not select by name; whether its
runtime list holds the same pieces (the track-flagged chunks, say) is unread: the next read is the writers of `+0xa11c` and
`+0xc180`. Ours on HD keeps the per-draw test unchanged, so it keeps the same exposure 2048 had: every chunk in reach, in
model order, the last over a texel winning.
**Omega: checked, differs.** Its hull reads a depth map (`CircuitAndSelf`), so this colour pass does not feed it, and its
`eboot.bin` (base and patch) holds `wohdmeshreflect` and `wohdmeshrefract` but not `wohdtrack`, `weapon_pad` or
`speedup_pad` as strings. It does flag `wohdtrack` (bit `0x1`, compared letter by letter in the code: `0x01602190`, 82);
whether a pass like this one walks that flag is unread. The PS4 header's sphere offset is not read (`Layout::PS4` has none), so an
Omega model carries no list.

### What `--shadows original` already draws on 2048, against the pairs (2026-12-08, `2048-original-shadow-tier`)

**`Title::original_shadows` is only the default.** `OriginalShadows::draws()` is read in two places, the render profile's
starting tier (`default_shadows`) and the CPU governor's authored tier; no pass keys on it. So an explicit `shadows =
"original"` (the compare pairs write it) already runs the craft shadow map and the road-mask hull occlusion on 2048: only a
player who never touched the setting gets `off`. `mapped` does not force `RoadMaskTimesSelf` on 2048 either:
`render_sun_occlusion` keeps `RoadMask` when the title says so (`mapped && hull_shade != RoadMask`); what `mapped` adds on
2048 is the craft's own depth-map self shadow on the hull, which the original does not have.

Method: the 15 non-Zone 2048 pairs (`data/reference/compare-page/2048-vita`, original frames as captured), ours re-rendered
fresh from each pair's recorded flags with `--shadows off|original|mapped`, one binary, two renders of three pairs
byte-identical (deterministic). The two Zone pairs are left out: the original's Zone frame is a palette shift, not a lit
hull, so a grey comparison means nothing there. **Camera and craft are not pixel-aligned in these pairs** (the pair notes
record hull centroids up to 30 px apart), so every number is a mean over a fixed hull window (x 300-690, y 250-530 of
960 x 544), a bracket and not a per-pixel error. Mean grey of the window:

| pair | original | ours `off` | ours `original` | pair | original | ours `off` | ours `original` |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| 2048-pickup-missile | 92.4 | 76.5 | 75.7 | sebenco-climb | 59.8 | 64.4 | 62.2 |
| amphiseum | 37.3 | 43.6 | 43.0 | sol-2 | 67.8 | 72.0 | 61.5 |
| anulpha-pass | 38.7 | 46.0 | 41.6 | talons-junction | 47.6 | 63.2 | 61.3 |
| chenghou-project | 36.3 | 37.1 | 29.9 | tech-de-ra | 36.7 | 52.7 | 34.1 |
| dlc-vineta-k | 37.3 | 29.9 | 27.1 | ubermall | 123.9 | 133.1 | 105.7 |
| empire-climb | 120.2 | 118.8 | 118.6 | metropia | 28.0 | 45.8 | 22.8 |
| mall | 76.9 | 78.8 | 77.8 | moa-therma | 92.6 | 89.9 | 59.8 |
| modesto-heights | 65.0 | 59.5 | 58.5 | | | | |

- **Window mean absolute error against the original:** `off` 24.4, `original` 23.6 grey (signed: `off` +3.4, `original`
  -5.4). The whole-window mean moves under 1 grey, which is noise; the movement is per pair. **Closer by 4 to 13 grey:**
  metropia 28.4 to 15.2, tech-de-ra 22.3 to 15.4, sol-2 30.0 to 23.0, anulpha-pass 23.2 to 19.4, sebenco-climb 24.6 to 22.8.
  **Further by 2 to 9 grey:** moa-therma 30.6 to 40.0, ubermall 27.0 to 35.9, talons-junction 23.5 to 25.3. Within 1 grey:
  the other seven (empire-climb, mall, pickup-missile, chenghou-project, dlc-vineta-k, amphiseum, modesto-heights).
- **Where the shade lands.** Under `original` the hull darkens where the road under the craft is baked dark, and on
  metropia, tech-de-ra, sol-2 and anulpha-pass the original's hull is dark too (the pixels `original` darkens average
  0.30 to 0.38 of `off` in ours and 0.39 to 0.55 in the original). On ubermall and moa-therma ours goes near black while the
  original's hull stays lit (read on the frames); on talons-junction the original's hull is nearly black and ours barely
  moves. **The residual is the mask under the craft, not the clear:** a local hack that clears every layer white
  (`OcclusionClear::value` returning `1.0`) renders all 15 frames with window means identical to the default clear. What
  is left to separate: the box and tile placement (chosen, HD's), the slot point, and which chunks count as casters
  (the sub-mesh `0x2` filter).
- **The road craft shadow** (the map's other half) is drawn already, from the same flag: outside the hull window
  `original` darkens the pixels it moves to 0.1 to 0.9 of `off` (30 to 25,000 px per pair: other craft and the player's
  rim). No per-pair ratio against the original is given: the footprint is chosen where ours darkens, so a ratio is biased
  low, and the pairs are not aligned. The 0.58 / 0.43 against 1.03 / 1.13 bracket above stands (ours stronger).
- **`mapped`** (the hull's own depth-map shadow on top of the road mask): over the pixels each tier moves, error against
  the original is 35.6 grey for `mapped` and 28.7 for `original` (15 pairs, footprints differ), so it is further from
  the original, as expected for a tier that adds what the original lacks.
- **Lineage:** Omega **checked, differs** (its `original_shadows` stays `Unbuilt`, its hull reads a depth map). HD is not
  touched: these are 2048 hulls on 2048 circuits.

### The box the atlas is fitted to: a cube of half-side 6 in the craft's frame (2026-12-08, `2048-occl-box-fit`)

**Claim (confidence 85).** `ShipSunOcclusion_BuildMatrices` (`0x81040136`, renamed from `_q`) fits each craft's tile to the
light-space x and y extent of the eight corners of a cube `(-6, -6, -6)..(6, 6, 6)` in the craft's own model frame, put
through the craft's drawn world matrix (which carries the hull's 0.75 scale), so about 9 world units across. The light view
turns with the craft about the sun's line; the depth is 1 to 140 from an eye 70 up the sun. This replaces the 12-unit square
ours took from HD.

**Read (headless decompile and disassembly of the v1.04 EU program).** The prototype is `(slot, sun, world, out_view_proj,
out_occlusion)`. Its one caller is `ShipSunOcclusion_RenderForShip` at `0x8102d778`:
`FUN_81040136(*(ship+0xec), sun, ship + 8, ship + 0x88, ship + 0x48)`. `ShipSunOcclusion_DrawAll` passes `ship + 8`, the
instance's world matrix (records `0x250` apart from `0x815d7d20`; rows at `+8`, `+0x18`, `+0x28`, translation at `+0x38`).

- **View** (`0x8104013e`..`0x810402b6`). `q0` is the sun (`r1`), `q1` the matrix's row 2 (`r2 + 0x20`), `q4` the translation
  (`r2 + 0x30`). The eye is `vmla q8 = translation + sun * 70` (`movt r1, #0x428c`, 70.0). The forward axis is `eye -
  translation`, normalised. The side axis is the cross product of row 2 and the sun, normalised (`vmul`/`vmls` and two
  `vrsqrte`/`vrsqrts` steps), and up is forward cross side. So the box's in-plane axes follow the craft's Z axis, not
  world up. That is HD's look-at too (`ps3-hdfury-eu/shadow-model-maps.md`).
- **Cube.** Two guarded statics: `0x816c4214..0x816c421c` hold `-6.0` (`0xc0c00000`, guard `0x816c420c`) and
  `0x816c4220..0x816c4228` hold `6.0` (`0x40c00000`, guard `0x816c4210`). An xref sweep finds them written and read only
  inside this function (`0x810403c6`..`0x81040514`), so the cube is a constant. **There is no bbox argument**, unlike HD's
  `Shadow_BuildShipShadowMatrices`, which takes the ship's bbox when it has one.
- **Extent.** The corners go through `view * world` (multiply-accumulates against `param_3`'s rows). A loop of 8 keeps min
  and max of x and y (the `fVar37 < ...` compares in the decompile). The orthographic takes `(min x, max x, min y, max y,
  1.0, 140.0)` (`0x3f800000` and `0x430c0000` inserted beside the extents).
- **Tile.** The second output scales and biases by the slot's viewport (`0x81425858 + 4 * slot` and the next three columns),
  times `1/128` (`0.0078125`), with the `-0.5` (`0xbf000000`) half-texel. That is the per-slot tile on the static table.

**Confirmed against the original's live atlas** (the RenderDoc texels of "Read from a RenderDoc capture": Moa Therma grid
frame, Ubermall grid frame, slot 0, Vita3K). Ours renders each pair's own flags with `--shadows original`, layer 0 dumped
(`OAG_DUMP_SUN_OCCLUSION`). Three boxes: HD's square ("before"), the cube put through the drawn matrix ("fix"), and the
cube with the matrix's scale divided out ("unscaled", a control):

| Circuit | Measure | Original tile 0 | before | fix | unscaled |
| --- | --- | ---: | ---: | ---: | ---: |
| Moa Therma | texels 255 / texels 0 | 56.1 % / 16.2 % | 43.4 % / 37.6 % | **57.1 % / 14.6 %** | 48.8 % / 27.2 % |
| Moa Therma | mean | 190.3 | 138.0 | **192.0** | 161.7 |
| Moa Therma | per-texel MAE to the tile, best of 8 flips | - | 54.3 | **18.6** | 35.3 |
| Ubermall | texels 255 / texels 0 | 87.4 % / 0.0 % | 59.9 % / 19.7 % | **87.9 % / 0.0 %** | 75.9 % / 0.8 % |
| Ubermall | mean | 253.8 | 184.5 | **254.2** | 238.4 |
| Ubermall | per-texel MAE to the tile, best of 8 flips | - | 69.5 | **0.8** | 16.1 |

The MAE resamples ours' 256 x 256 layer to the 128 x 64 tile and takes the best of the eight flips and transposes. The fix
wins on both circuits with the same transform, and the three boxes are told apart. Our craft model matrix has axes 0.750
long (logged), the `g_craft_scale` 0.75 the hull is drawn at, and only the scaled cube matches. So **the instance matrix at
`+8` carries the hull's scale** (confidence 80: inferred from the texels on two circuits, Ubermall's tile nearly uniform).
Our frames are each pair's tick (177, 180); the original's are the captured grid frames.

**Why 85 and not higher.** The 2048 decompile, HD's independently read function of the same shape (a second binary) and the
live atlas agree. **`craft + 0x48` itself was not read live**: the matrix sits behind a physical-storage-buffer pointer in
the capture (`vita3k-capture.md`) and the instance link is unproven. A PostVS solve on a fresh capture (clip position
against vertex input over the slot-0 draws) would give the matrix directly. That needs one Vita3K boot, and was not run.

**What it does not change: the hull.** The hull projects its own vertices through the same matrix it wrote with, so the
road texel a hull point reads is the same world point whichever box is used. Only the filtering, the resolution and hull
points outside the box differ. Hull window (x 300-690, y 250-530 of 960 x 544) over the 15 non-Zone pairs, `off` /
before / after: per-pixel MAE **24.82 / 21.86 / 21.86**, mean absolute window-mean difference **8.18 / 6.50 / 6.49**. Moa
Therma stays **83.9 against the original's 95.0** (MAE 24.9 both). Ubermall stays 128.1 against 124.8. Changed pixels are
848 on Moa Therma and 996 on Ubermall (at most 4 and 6 grey), 0 on Metropia and 4 on Empire Climb. Sol 2 has 4,326, all
on a background craft's hull. **So Moa Therma's 11 grey is not in the box.** Where it is not: the clear, the draw set
(matched draw for draw), the mask under the craft (centre 254.6 against 254.7) and now the box. Next to try: the hull's
other terms on that circuit, its IBL probe and ambient (`hull-colour.md`), and the DLC road light that reads 15 to 20
percent strong, the residual that shows in every number above.

**Wired.** `oag_title::Title::occlusion_box` (`OcclusionBox::CraftCube` on 2048, `Square` elsewhere), mapped to
`oag_render::shadow::occlusion::BoxFit`. `craft_cube_matrix` is the law. Tests:
`the_2048_box_is_the_craft_cube_and_not_the_square`, `the_2048_box_turns_with_the_craft_about_the_sun`,
`only_2048_fits_the_occlusion_box_to_the_craft_cube`, and the disc-backed
`vita_2048_sun_occlusion_box_ground_truth` (layer-0 lit share on both circuits). Each goes red with the fit reverted to
`Square` or the half-side set to 12. The layer stays 256 x 256 for every slot (the original's slot 0 is 128 x 64, the
rest smaller).

**HD: checked, differs.** HD's `Shadow_BuildShipShadowMatrices` (`0x003ec3e8`, `ps3-hdfury-eu/shadow-model-maps.md`) has
the same look-at, the same 8-corner extent and the same near 1 / far 140. It fits the ship's bbox (`*(ship+0x128) + 0x20`)
when present and this cube only when that is null. Ours on HD keeps the 12-unit square, which is neither. Moving HD needs
HD's bbox values (unread), so it is not wired.

**Omega: checked, differs.** Its craft map is the circuit-shade depth map (`CircuitAndSelf`), fitted to its own box, read
live at about 5.3 by 4.7 half-extents (`ps4-omega-eu/track-shadow.md`). That is smaller than any projected cube of
half-side 6 can be, and it does not go through this function's shape. `occlusion_box` is `Square` there and unused on its
path.

### The open values

- ~~The box `ShipSunOcclusion_BuildMatrices_q` fits~~ read ("The box the atlas is fitted to", 85): the craft's own cube
  of half-side 6, scaled with the hull. Still unread live: `craft + 0x48` itself (a PostVS solve would give it).
- ~~The atlas texture's filter~~ settled: linear (live read above).
- ~~Clear, tile layout, overlap, a written texel~~ read from RenderDoc (above): clear 0, layout as static, depth test always and write off, texels are the lightmap alpha. **Open instead: ours' lightmap alpha reads 0 on Moa Therma and Ubermall where the original's is 255** (the decode, above).
- What point `ShipSunOcclusion_AssignSlots` sorts by (its caller `FUN_8102d6d2`).
- ~~The encode.~~ Settled live (above): linear write, linear read, unlike HD. A 12/255 texel gates the sun at 0.047.
- **Overlap.** Target 2 has no depth surface, so where two chunks overlap in a tile the later draw wins (or the unread
  blend state decides), not the one nearer the sun. Ours also draws with no depth test (`oag_render::shadow::occlusion`,
  `depth_stencil: None`).
- The live check read the flags (`0x98cb`, as expected) and the probe index and settled the encode and the filter; the RenderDoc
  capture read the clear, the layout, the depth state and the texels. Still open: which instance record is the player's (slot 0
  is the lone tile of the single-craft frames, 80). ~~The box's scale~~: the cube through the drawn matrix, 0.75 (above).

## Open

- The depth pass: what `FUN_810431a0` draws into the 256 x 256 depth map, and the depth orientation
  that makes `stored - fragment < 0` the shadowed branch ("What the caster pass writes").
- The GXM NIDs in `FUN_812f7bc8`, `FUN_81042b0e` and `FUN_81042b92` (`F32CBF34`, `575958A8`,
  `C18B706B`, `14BD831F`), which would turn the clear's draw state from argument values into a read.
- Whether Vita3K can render this pass at all: read its handling of a
  depth-format render target sampled as a texture, or capture the original on
  a real Vita (none available). Until then no still can confirm the mechanism.
- `FUN_8101bc7a` (the per-frame scene setup) holds the dispatch for both passes
  and is unnamed.
- The hull's sun-occlusion atlas: ~~the DLC lightmaps' alpha decode (0 in ours)~~ (the draw set, read: "Which sub-meshes the pass draws"), the slot sort's point, a craft past the
  nearest eight ("Read from a RenderDoc capture", "The open values"); ~~the box's scale~~ read ("The box the atlas is fitted to").
- Omega's cast axis, from `FUN_015c63a0` or the `CastShipShadows` use at
  `0x016025e1` (settled since: the sun, `track-shadow.md`).
