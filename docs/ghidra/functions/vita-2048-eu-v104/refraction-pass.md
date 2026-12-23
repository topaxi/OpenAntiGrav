# The refraction pass: which track meshes leave the main view

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image
base `0x81000000`. Recovered 2026-11-01 (`psp2-glass-re`) while chasing the
extra meshes seen in play in the 2048 and Omega Vineta K tunnels. Wipeout
HD keeps the same split in a file field, chunk render flag `0x10`
([ps3-hdfury-eu visibility](../ps3-hdfury-eu/visibility.md)). 2048 has no such
field: **the flag is derived at load from the mesh object's name.**

## The law

**Confidence: 82** (static, instruction level at every load-bearing step: the
loader, the filter and the target agree. No Vita3K capture yet.)

A mesh object of the **environment track model** whose name contains
`wohdmeshrefract` (case-insensitive substring) is **not drawn in the main
view**. It is drawn only into the half-resolution target that the glass
samples as `screenSpaceRefractionTex`. A name containing `wohdmeshreflect`
goes into that target too, but stays in the main view.

Applied to 2048 DLC1 `Vineta_K/track.rcsmodel` (1,833 mesh objects):

| tag | meshes | instance flag |
| --- | --- | --- |
| `wohdtrack` | 101 | `0x1` |
| `wohdsecondaryfog` | 237 | `0x1000` |
| `wohdmeshreflect` | 0 | `0x10` |
| `wohdmeshrefract` | **238** (left out of the main view) | `0x20` |
| `tunnel_understruts*` (no tag) | 172, **none tagged** | none |

The refract set is `metalsphincter*`, `newesttunnel*`, `trackouter_*`,
`newtunnel2pt2v*`, `tunnelentrance*`, `NEW_ROCK_arch*`, the pistonheads and
towers, and similar pieces. **The understruts are not in it.** So, unlike HD's
chunk 1574, the original 2048 draws the tunnel's dark strut band in its main
view. No mesh carries both `wohdtrack` and `wohdmeshrefract`, so the road is
never left out.

**Blast radius.** Over all 80 `track*.rcsmodel` under `environments/` in the
EU package's five archives (base, patch `data1`/`data2`, `dlc1`, `dlc2`), only
Vineta K carries the tag: forward 238 (`dlc1`; 238 of 1,833 in the base copy),
reversed 242 (243 in the base copy). Every other circuit has none, so the rule
moves no other circuit.

**What the 12 `trackouter_*` pieces are.** Their boxes hug the tunnels
(`trackouter_*4` spans x -877..-657, y -158..-135, z -61..395, around HD's
tunnel pose A at (-841, -144, 203)). They are the tunnel's outer skin, seen
from inside as a dark curved sheet across the roof. Frames before and after
the skip, at pose A and at autopilot ticks 900, 1200, 1800 and 3600 of
`oag-game data/extracted/vita/PCSF00007 --race --track
'Data\art\published\DLC1\environments\Vineta_K\track.vex' --autopilot
--ticks N --screenshot`: the sheet goes, and road and walls are unchanged in
every frame.

## `Environment_Load` - `0x8102f6d0` (named on [zone-environment-fallback.md](zone-environment-fallback.md))

After it allocates one 0x70-byte instance record per mesh object
(`g_track_mesh_instances` at `0x8151c574`, count = model header `+0x28`, mesh
table `+0x2c`), it writes the record's address into mesh object `+0x0c`, then
substring-matches mesh object `+0x10` (the shape's name) against a run of
strings at `0x81422694..0x81422734`, with each byte `| 0x20` on both sides. Each
hit ORs a bit into record `+0x60`:

```text
0x81422694 wohdtrack        -> 0x1     (81030494..8103049a region, LAB_8103049e)
0x814226a0 shellgeometry    -> 0x800   (81030490)
0x814226b0 wohdsecondaryfog -> 0x1000  (81030482)
0x814226c4 weapon_pad       -> 0x2     (810304ac)
0x81422708 speedup_pad      -> 0x4     (81030474)
0x81422714 wohdmeshreflect  -> 0x10    (81030466: orrs r1,r1,#0x10)
0x81422724 wohdmeshrefract  -> 0x20    (8103043e: orrs r1,r1,#0x20)
"billboard" in a material   -> 0x8
```

It then builds the draw lists with `DrawList_BuildForTarget` (`0x812edd14`),
using a context `{vtable 0x81509550, ..., kind @+8, sub-index @+0xc}`. Kinds
were read from the stores, not the decompiler's slot names:

- Lists `0x816a3b98`, `+0x24`, `+0x48`, `+0x90`, `+0xd8`: kind `r7 = 0` stored
  at `sp+0x310` (`81030c76: strd r7,r7,[sp,#0x310]`), sub-indices 0,1,2,4,6.
  The target is `Render_GetMainTarget` (`0x810362b2` -> `0x816ae340`).
- List `0x816a3c94` (`g_refraction_draw_list`): kind `r9 = 1`
  (`810306e8: mov.w r9,#0x1`, stored at `81030d60: strd r9,r7,[sp,#0x320]`).
  The target is `Render_GetRefractionTarget` (`0x810363ae` -> `0x816ae750`).

In Zone mode (`0x816a4d80` set) the lists use kinds 2, 3 and 4 instead. **None
of them rejects `0x20`** (read 2026-11-01, `omega-glass-re`). At
`813b96e6..813b96f4`, kinds 0 and 1, or a mesh with flags `0x6`/`0xe`, go to
`813b983e`. Only kind 1 (`0x30`) and kind 0 (`0x20`) are tested there, and
every other kind draws. So a Zone race keeps these meshes in its main view, and
this project skips them outside Zone only.

## `TrackPass_FilterSubmesh` - `0x813b9670`

Slot `+8` of context vtable `0x81509550`. `DrawList_WalkSubmeshes`
(`0x812f3fec`) iterates every mesh object (`+0x28`/`+0x2c`) and every submesh
(`+0x14`/`+0x1c`). For each one it calls wrapper vtable `0x81517298` slot `+8`
(`0x813f045d`), which forwards to this function. A zero return leaves the
submesh out of the list. A non-zero return is the program pairing the walker
looks up. Instruction-level:

```text
813b9696 ldr r11,[r4,#0xc]      ; mesh object +0x0c -> instance record
813b969c ldr r10,[r11,#0x60]    ; its flags
813b96aa ldr r7,[r0,#0x8]       ; context kind
813b96c8 str lr,[sp,#0x4]       ; lr = 0: the reject return value
813b983e cmp r7,#1 ; bne 813b9890
813b9842 ands r2,r10,#0x30 ; beq 813b989a   ; kind 1: only reflect|refract meshes
813b9890 cmp r7,#0 ; bne 813b9848
813b9894 ands r2,r10,#0x20 ; beq 813b9848   ; kind 0: refract meshes ...
813b989a ldr r0,[sp,#0x4]                   ; ... return 0, not drawn
```

## The target is the refraction texture

In `FUN_81035b10` (render-target setup), target `0x816ae750` is created at
`(width >> 1, height >> 1)` of the main surface, with colour surface
`0x816ae770`. Texture `0x816ae7d8` is made from that surface
(`FUN_812f7592(&0x816ae7d8, &0x816ae770)`) and returned by
`Render_GetRefractionTexture` (`0x810363a4`). The per-frame renderer
`FUN_8101bc7a` binds it to material slot `0x27` (`screenSpaceReflectionTex`) and
slot `0x28` (`screenSpaceRefractionTex`): `FUN_812ee0a4(ctx, 0x28,
FUN_810363a4())`. The slot names come from the registration table in
`FUN_8101d068`. HD's glass target is 640x360, half of 1280x720, so the halving
matches HD.

## Omega: ported

`eboot.bin`'s `Environment_Load` (`0x015fb4c0`) runs the same case-insensitive
substring loop over the mesh name (PS4 mesh object `+0x18`) against
`wohdsecondaryfog` (`0x0182ba21`), `wohdmeshreflect` (`0x0182ba54`) and
`wohdmeshrefract` (`0x0182ba64`). It ORs `0x1000`, `0x10` and `0x20` into the
per-mesh record at `+0xa0`: the same bits as the Vita.

Its `TrackPass_FilterSubmesh` (`0x01605760`, slot `+0x10` of context vtable
`0x01926470`) makes the same two tests:
- kind 0 rejects `0x20` (`0160584e TEST R14B,0x20`);
- kind 1 requires `0x30` (`01605841 TEST R14B,0x30`).

The 1.07 patch eboot carries the same body. Confidence 80. The evidence and
the census are on [the Omega page](../ps4-omega-eu/refraction-pass.md): 212
meshes on `01_vineta_k/track.final.rcsmodel` of 2,878, and one on Sebenco
Climb, which the Vita's copy lacks. The skip runs on both titles, outside Zone
only: Omega's Zone kinds (3 to 5) never test `0x20` either.

## The target is drawn here (2026-11-01, `psp2-refraction-target`)

The 238 left-out meshes, with the `wohdmeshreflect` ones (none on Vineta K), are built as the model
the target draws (`psp2::refraction_only::split_refraction_target`, the main view's own decode
partitioned, vertices compacted), drawn into a **480x272** target (with the circuit's sky only above the water plane, "The job that draws it") before the
main view (`oag_raceplay`'s `scene::behind_glass`, HD's pass). Outside Zone only: in Zone nothing is
left out and no target exists.

| part | value | source |
| --- | --- | --- |
| which meshes | `wohdmeshrefract` and `wohdmeshreflect` names, flags `0x30` | this page, 82 |
| size | half of the 960x544 main surface | `FUN_81035b10` per this page; 960x544 per [exposure.md](exposure.md); the loader keeps it fixed as HD does |
| camera | the main camera with the clip `x` and `y` rows times 0.75 | `FUN_81019fc6`, below (`0x3f400000`), 85; HD's 4/3 wider tangent |
| culling | the main view's PVS and frustum, single-sided | **inherited from HD**; the Vita's cull state in the target is unread |
| fog | 2048: the alternate pair on the meshes named `wohdsecondaryfog`, the primary on the rest | "The alternate fog", below, 90. Omega: the primary alone |
| behind the meshes | black, and no sky, while the eye is at or below the water plane; the sky above it | "The job that draws it", below, 85 |
| what the glass takes of a texel | the square of the stored linear value, on 2048 | "The target holds linear light and the glass squares it", below, 88 |

**The glass** is `mt_tunnelrefraction` (26 submeshes on Vineta K, the only material of the whole
package that declares `screenSpaceRefractionTex`; `data.psarc` and `dlc1.psarc` alike, `dlc2` none).
Its two cached fragment permutations end on (the GXP containers at `0x2a40` and `0x3460` of
`Vineta_K/materials/mt_tunnelrefraction.rcsmaterial`, SHA-256 `150f15764b10...` and
`a008c8f2ca9d...`; Vita3K's SPIR-V under `~/.cache/Vita3K/shaders/PCSF00007/eboot.bin/vk13-<sha>.spv`,
walked symbolically as in [2048-material-params.md](../../../formats/2048-material-params.md),
"Vertex-lit and lightmapped combines"; formulas written by hand)

```text
out = mix(fogColour, W * 2.0039 * D.a * G^2 + spec + lit * D^2, fog visibility)
```

`W` is parameter `0x78575769` (`[0.2, 0.6, 0.6]`, HD's value), `D` the diffuse picture
(`mt_tunnelhex_d`, PVRTC, alpha mean 0.83), `G` the target texel. That is HD's law
(`fog(C + grab * W)`, `W = D.a * weight`, `mesh::rcs::refraction`) with the constant `2.00390625`
(half `0x4002`) multiplied in; HD's picture-weighted program has none. Confidence 80 for the
program. **The sample
coordinate** is in "The sample coordinate" below.

### The sample coordinate (2026-12-23)

Confidence 88 (static at instruction level, and the pair's silhouettes agree once drawn). Read with
`scripts/vita-usse.py` on vertex program #51 and fragment program #14 of the file
(`StaticTransform DirectionalNovaTexture`), and on #12:

```text
uv = distortion.w * scale * P.xy / P.w + distortion.xy
P  = refractProject * (pos - distortion.z * N')
N' = normalize(x * T + y * B + z * N)
x  = NormalAndSpecular.a * 2 - 1
y  = NormalAndSpecular.g * 2 - 1
z  = sqrt(1 - x^2 - y^2)
```

- `distortion` is `(0, 0, -1, 1)` on Vineta K, so the point is one unit along `N'`: HD's law.
- Instruction 1 takes `.wy` of the map's texel, sampled at the diffuse coordinate. Instructions 3 to 7
  rebuild `z`, and its multiplier (`sa44.x`) is the literal `1.0`: there is no strength factor.
- `T` is interpolant 7 (the authored tangent), `B` interpolant 1 (the vertex program's
  `cross(N, T) * tangent.w`, the frame `hull_normal.wesl` already builds) and `N` interpolant 5.
- The same `N'` is what the program lights with (instructions 37 to 41).
- **The interpolants** are #51's outputs in order: the occlusion coordinates (0), `cross(N, T) * w`
  in `o8` to `o11` (1), the eye vector (2), the base UV (3), the lightmap UV (4), the normal (5), the
  world position (6) and the tangent from `o26` (7). So `pa0` is `B`, `pa8` is `N` and `pa12` is `T`.
- **The literals** are the program's records counted from `sa36` (`sa42` is `distortion.w`'s
  `(1, -1)` factor): `sa44.x` is f16 `1.0`, `sa50.x` is `1.0` under the square root, and `sa46.x`
  comes out as f16 `32.0`, the specular exponent, which supports the base.

**Wired** (`psp2::refraction`, `shade.wesl`, `refraction.wesl`): the map is bound third, the submesh's
authored tangents are packed, and both the light and the sample point take `N'`. `cl_tunnelrefraction`
is unread and keeps the vertex normal. The terrain and sea behind the Vineta K panes now have the
original's wavy outlines on the `2048-dlc-vineta-k-speed-pad` pair (mean grey 14.88 to 14.77, edge score
0.20 to 0.21); the other 26 pairs of 2048 score as before. Tests:
`vita_glass_grab_lit_path::a_tilted_normal_map_texel_moves_the_texel_the_glass_grabs`,
`psp2_glow_ground_truth::vineta_ks_glass_weights_its_grab_by_the_pictures_alpha` (tangents and map bound).

**Omega: ported.** Its program reads the same map the same way ([the Omega page](../ps4-omega-eu/refraction-pass.md)).
**HD: not touched**; its program's map offset is still not drawn.

**Where the glass shows**: the mask render (the glass's colour replaced by magenta) puts 69,166 pixels
of the tick-900 frame on glass, 66,059 at 1200, 1,743 at 1800 and 11,728 at 3600 (960x540), so most of
the visible ceiling of a Vineta K tunnel is this material. Medians over exactly those pixels, before
(the skip only) and after: tick 900 (2, 1, 2) to (3, 4, 5); 1200 (0, 0, 0) to (1, 2, 2); 1800 (9, 8, 8)
to (10, 11, 11); 3600 (9, 9, 9) to (12, 15, 16). The panes look up at the dark rock and sky of the
target, weighted by `W`, so the change was small. The tunnel's capture (`2048-dlc-vineta-k-speed-pad`) later showed bright
cyan panes: "The alternate fog" below.

**`D.a` was the red lane until 2026-12-21.** Those medians were measured with the weight reading the
wrong channel: a Vita submesh takes the picture's alpha as its own only where `vita_alpha_lane_slots`
asks for it (alpha test or blend), and the glass is opaque, so its slot word kept the default red lane.
`mt_tunnelhex_d`'s red is the dark picture (about 0.1 on the panes, alpha about 1), so `W * D.a` was
about a tenth of the law's and the panes drew near black. Probes at a photo pose on the DLC copy
(`grab` alone, `grab * 4`, the shaded alpha against the raw texel alpha) showed the target picture
sampled at a sensible coordinate and only the weight wrong. The glass now carries `slots::DEFAULT`
where its weight reads the picture (`psp2::refraction::Plan::reads_picture_alpha`), and the panes show
the sea, the dunes and the sky behind them. Test:
`psp2_glow_ground_truth::vineta_ks_glass_weights_its_grab_by_the_pictures_alpha`.
**Omega: ported**: its builder gives every material the alpha lane, so its glass read `D.a` all
along; test `psp2_glow_ground_truth::omegas_vineta_k_glass_weights_its_grab_by_the_pictures_alpha`.

**Omega: ported with a gap.** Omega's `eboot` makes the same kind-0 and kind-1 tests
([the Omega page](../ps4-omega-eu/refraction-pass.md)), so the same split is drawn at 960x540 (half
of 1920x1080, **inherited**: the Omega target's size is untraced). Its `mt_tunnelrefraction` records
are 2048's exactly (same two samplers, same two parameters and values) and take the Vita's law,
labelled inherited; its GCN programs are unread. Omega's `cl_tunnelrefraction` (3 submeshes, no
2048 counterpart) takes HD's picture-less law: its one sampler (`cl_tunnelhex_specv3`, a specular map) is not bound as a picture, the lit term is tinted by `DiffuseColour`, as HD's. Outside the target (Zone, or a circuit without tagged meshes) the glass keeps the generic reading: the refraction bit is cleared at load. **`rt_icetunnel` on Sebenco Climb** (Omega only, 2048 has no such material) is read and wired with its own law, `2 * Constant1 * a * G`, `a` the vertex colour: [the Omega page](../ps4-omega-eu/refraction-pass.md), "`rt_icetunnel`".

## The job that draws it (2026-12-23, `vineta-k-2048`)

Static, program `/2048/eboot-vita-2048-eu-v104.elf`.

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x81019fc6` | `Refraction_RenderJob` | 85 | Runs outside Zone while the eye's `y` is at or below `Water.Water plane height` (`FUN_8101bc7a` tests `EnvInfo+0x4b4`; Vineta K authors 100, its tunnel eye is at -138). Selects target 5, scales the projection's `x` and `y` by `0x3f400000` (0.75), sets `distortion` to `(0, 0, EnvInfo+0x4b0, 1)` (`Water.Refract distortion`) and draws `g_refraction_draw_list` through `TrackPass_DrawRefractionTarget`. **It draws no sky.** |
| `0x81019988` | `Reflection_RenderJob` | 80 | The other branch, eye above the plane. Draws the sky (`FUN_81019016`), then the reflected list |
| `0x81036742` | `RenderTarget_BeginRefraction` | 85 | Begins target `0x816ae750` and clears it to colour `(0, 0, 0, 0)`, depth 1.0. Called by the pass player `FUN_8103f11e` for passes 4 and 5 |
| `0x813b3990` | `TrackPass_DrawRefractionTarget` | 85 | The target's per-submesh draw; binds each mesh's `fogColour`, next section |

So while the eye is at or below the plane the original shows black behind the target's meshes. **Wired** (2026-12-23,
`2048-glass-sky`): `Looks::glass_sky_only_above_water` (2048) makes `scene::behind_glass` draw the sky only while the eye is
above the circuit's `Water plane height`, so above it the target takes the sky as the `Reflection_RenderJob` branch does.
Ours does not mirror that branch's list, and it keeps drawing the refraction meshes above the plane. Vineta K has no
`wohdmeshreflect` mesh, so by these reads the original's target above the plane holds the sky alone. No racing frame seen reaches it:
over 12,000 ticks of the autopilot in each direction the craft stays at `y <= 55` against the plane's 100. The pre-race
flyby and photo cameras' heights are unchecked. The gate reads the drawn camera's eye: posed at `y = 150` the dumped target
is 0% clear, at `y = 50` 75%.

**What it changes.** The dumped target at tick 2100 goes from 0% clear to 73% clear. The frames barely move, since the panes
rarely look into a hole: over 24 frames (ticks 600 to 4200, both directions) 0 to 615 pixels of 960x544 differ. On the
speed-pad pair the box `x` 100..860, `y` 0..200 reads RMSE 0.156978 before and 0.156975 after (10 pixels differ), and the
grid pairs of Vineta K and Sol 2 are pixel-identical. Tests:
`hd_behind_glass_frame_ground_truth::vineta_ks_2048_glass_target_takes_no_sky_under_the_water`,
`psp2_refraction_only_ground_truth::vineta_k_leaves_its_refraction_only_meshes_out_of_the_main_view`.

**Omega: not checked.** Its own job is unread ([the Omega page](../ps4-omega-eu/refraction-pass.md)), so it keeps the sky.

## The alternate fog (2026-12-23, `vineta-k-2048`)

**Confidence 90** (static at every step, and the capture's colours agree). `Environment_RegisterLightingSchema` binds the
key `"Lighting.Fog Alternate Color"` (`0x8150871c`) to `g_fog_alternate_colour` (`0x815cbbb8`, four floats:
`810179e4`..`810179ee`). The frame setup copies it and stores the copy's pointer at `0x815195cc` (`8101c3a2`..`8101c3b6`).
`TrackPass_DrawRefractionTarget` overrides engine slot `0xa`, which `Render_RegisterEngineParams` registers as `fogColour`,
with that pointer for a mesh with instance flag `0x1000`, the name tag `wohdsecondaryfog`; every other mesh gets the
primary pair (`0x815195d0`).

Vineta K's DLC1 `track.EnvSettings` and `track_reversed.EnvSettings` author `0.152941 0.937255 0.945098 0.004500`, a dense
bright cyan, against the primary `0.682353 0.686275 0.819608 0.000400`. Every other circuit that authors the key has four
zeros and no tagged mesh. 236 of the 238 refract meshes carry the tag, the sea seen from below included: at a distance they
fog out to flat cyan, and that is the "sky" the panes show.

**The main view uses it too.** The main view's draw `FUN_813b7fc4` makes the same `0x1000` choice. One tagged mesh stays in
the forward circuit's main view (`tunnel_glasstube0_1_3__wohdsecondaryfogShape`), two in the reversed
(`wohdsecondaryfog_Cave11Shape`). **Wired** (2026-12-23): their vertices carry `slots::SECOND_FOG` and the model holds the
pair under the same exp2 curve. The bit is also the road's Zone flag, which only a stage grade reads, so it is dropped
from the rest of that model. A Zone race does not split the model; **a Detonator is graded by stage too, so it keeps the
road's flag and fogs these meshes with the primary pair** (open: a second-fog bit of its own, or the pick in the frame). Test:
`psp2_refraction_only_ground_truth::vineta_k_leaves_its_refraction_only_meshes_out_of_the_main_view` (forward circuit).
The speed-pad pair does not see the mesh.

**Omega: checked, differs.** Neither of its executables contains the key, and its circuits do not author it. What its draw
does with flag `0x1000` is unread; its 200 tagged meshes keep the primary pair.

## The target holds linear light and the glass squares it (2026-12-23, `vineta-k-2048`)

**Confidence 88** (static, and four pane pixels of the capture).

`FUN_81035b10` creates the target with colour format `0x100000`: 8 bits a channel, no gamma mode (the executable's one
`sceGxmColorSurfaceSetGammaMode` call is the video-screen atlas's, [hull-colour.md](hull-colour.md)). The main surface is
the float format `0x41000000`. The programs write linear light to both, so a target texel `G` is the linear value clamped
to white, and the glass's `G^2` is a real square, not the undoing of an encode. Ours read the linear value back and added it
once, which left the panes too light and the terrain behind them grey.

Single pixels of the speed-pad pair (sRGB):

| pixel | original | primary fog, no square | alternate fog, no square | both |
| --- | --- | --- | --- | --- |
| (850, 110) sky | 21, 186, 189 | near black | 49, 202, 204 | 20, 189, 191 |
| (410, 120) sky | 22, 177, 179 | near black | 49, 203, 204 | 22, 182, 184 |
| (750, 100) terrain | 4, 30, 31 | near black | 21, 80, 81 | 4, 32, 33 |
| (640, 60) terrain | 3, 24, 25 | near black | 19, 72, 74 | 3, 24, 25 |

Test: `vita_glass_grab_lit_path::only_2048s_glass_squares_the_texel_it_grabs`.

**Omega: checked, differs.** `MT_tunnelRefraction.rcsmaterial`'s pixel program at `0x8f64` (`gcn_dump`; sample at `0x318`,
sum at `0x3ac`..`0x3d8`) is `2 * refractioncolour * D.a * G + lit * D + spec`: the Vita's law with neither square, since its
texture units decode. So Omega keeps `G` itself, confidence 82, and its glass law is now read, not inherited.

## The warm light in the speed-pad capture is a weapon effect (2026-12-23, `vineta-k-2048`)

The stored original was replaced the same day (`altima-vineta-originals`) by one with no weapon light.
Its profile is on the far chase camera (the replaced frame was on the close one), so ours draws the far
rig ([vita3k-capture.md](../../../reverse-engineering/vita3k-capture.md), "The chase camera is the
profile's") with Pilot Assist off on both sides: RMSE 0.080 and edge correlation 0.22, against 0.144
and 0.19 for the replaced frame.

`2048-dlc-vineta-k-speed-pad` shows an orange pool on the road and the arch at the tunnel's far end. It is not the
circuit's. Vita3K was walked to the same event with the player's body held at the same pose, and eight frames taken 0.55 s
apart, race clock 18.16 to 21.99: **none has it**, and the arch and road there are the dark concrete ours draws. In the
stored frame (clock 17.36) flat glowing rings lie around the rival at the pool's centre and only the wall section beside it
is lit, which is how the per-draw light selection lights an effect's light. Which weapon it was is not identified.

Measured on the box x 100..860, y 0..200, as its share of the frame's mean grey: 5.22 against the stored original, of which
the warm light is 2.91, and **2.17** against the recaptured one at 19.25. The recapture's chase camera had eased back from
the recorded pose, so ours was drawn at a fitted camera there (3.5 units back, 0.25 down, tilted 0.105 rad up; the three
numbers minimise the box, nothing else was fitted). At the recorded pose the same frame reads 10.33, all of it offset.

## Evidence still owed

A Vita3K capture of the refraction target's draws at the tunnel, tied to submeshes by
vertex-buffer offset as HD's RPCS3 census did, would take the law from 82 to 90+.
