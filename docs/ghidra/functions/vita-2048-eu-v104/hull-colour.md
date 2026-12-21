# 2048's hull programs: the baked occlusion colour, and the lighting that is still unread

Read 2026-12-07, lane `ec-craft`, statically: `scripts/vita-gxp.py dump` and `scripts/vita-usse.py disasm` on
`data/art/published/Ships/materials/*.rcsmaterial` of the base `data.psarc`, and Ghidra on
`/2048/eboot-vita-2048-eu-v104.elf`. No emulator was booted. Omega's side of the same finding is
[hull-tone.md](../ps4-omega-eu/hull-tone.md), "The vertex colour".

## Summary

| Question | Answer | Confidence |
| --- | --- | --- |
| Does the Vita hull multiply `VertexColour1` into its light? | **Yes, on the three lit families read:** `2048_ship_paint_shiny_final`, `2048_ship_tech`, `2048_ship_plastic` (the shape read in full on paint `#3`, `#5`, `#13`, tech `#3`, `#13`, plastic `#3`, `#13`; in every other lit fragment program of the three files a `mul` reads `pa0.xyz`, checked by a scan over `vita-usse.py disasm`). The vertex program passes the attribute on as interpolant 0, whose `rgb` the pixel program multiplies into `Diffuse_Texture^2` and into the specular | 80 |
| What is the stream? | A grey baked-occlusion byte per vertex, alpha 255 on most: `feisar2048\3` submeshes mean 0.43 (tech) to 0.84 (paint, some plastic), 0 to 255 range | 90 (the data, `psp2_hull_vertex_colour_ground_truth`) |
| Is the texel decoded before the multiply? | Squared: `albedo = VC1.rgb * T.rgb * T.rgb`. Ours takes the sampler's own decode, which is the same law for the diffuse; not changed here | 80 |
| Is `.probes` the hull's light? | **Yes (overturned 2026-12-08).** `track.probes` is three planar arrays, not 1,112-byte records: a 16-byte header, `n` `vec4` positions, `n` six-face RGB colour sets (`0x48` bytes), `n` `64x32` PVRTC-II images (`0x400`), `16 + 2606 * (16 + 72 + 1024) = 2,897,888` bytes on Empire Climb. Its colours are the `ibl` cube, its images the reflection. The loader `FUN_81030dde` puts `.pvs` and `.probes` in two separate objects. Evidence: "The `ibl` writer" below | 85 |
| What lights the paint past `constantAmbientColour + sun * N.L`? | **The craft's own blend of the circuit's probes**: `ibl` = `2 * lerp` of the six colours of the two nearest probe segments at the hull's bounding-sphere centre, times `Ship diffuse brightness`; plus a reflection from the same probes' images. Writer, law and Empire Climb grid values: "The `ibl` writer" below | 90 the writer and the law (16 live slot cubes agree within 0.013), 90 the grid values (read live) |

## The law, read off the programs

Vertex program `#2` of `2048_Ship_Paint_Shiny_FINAL.rcsmaterial` (`vita-usse.py disasm`): attributes `position`,
`normal`, `tangent`, `Uv1`, `VertexColour1` (resource 16); line 1 `mov o4.xy, pa16.xy`, line 27 `or.u32 o6, pa18, #0`,
line 28 `pck.f32.f16 o6.-y, pa0.-x` (the fog visibility into the same output). Fragment program `#3` (ambient plus one
sun, no vertex light) and `#5` (with the vertex light) declare `constantAmbientColour`, `liveLighting0specular`,
`liveLighting0diffuse`, `liveLighting0direction`, `ShipSpecularScale2048`, `fogColour` and samplers `Diffuse_Texture` and
`Normal_Map`; their input table lists interpolant 0 as two words (four halves, `pa0`), and line 29 of `#3` lerps the fog
with `pa0.w`, so interpolant 0 is `(VertexColour1.rgb, fog)`:

```text
18  mul pa2.xyz, pa0.xyz, pa6.xyz        VC1 * texel
19  mul pa2.xyz, pa2.xyz, pa6.xyz        * texel          (albedo = VC1 * T^2)
20  mad pa4, pa8.xxxx, sa4, sa0          constantAmbientColour + sun * N.L      (#3; #5 adds the vertex light)
21  mul pa4.xyz, pa2.xyz, pa4.xyz        albedo * light
25  mul pa0.xyz, pa0.xyz, sa2.xyz        VC1 * liveLighting0specular
26  mul pa0.xyz, pa0.xyz, pa6.www        * texel.a
27  mad pa2, pa0, pa2.xxxx, pa4          + spec * pow(R.L, ShipSpecularScale2048)
29  fog lerp by pa0.w
```

So the colour is a factor on the albedo (hence on ambient, sun and vertex light alike) **and on the specular**: `shade.wesl`'s
`colour_factor` arm (HD's law) multiplies both, which is this program. Omega's multiplies the diffuse only
([hull-tone.md](../ps4-omega-eu/hull-tone.md), "Static").

## The families read

| File stem | Lit programs read | Shape |
| --- | --- | --- |
| `2048_ship_paint_shiny_final` | `#3`, `#5`, `#13`, `#15`, `#17`, `#19`, `#21` (in full: `#3`, `#5`, `#13`) | `pa0.xyz` (VC1) multiplies the texel pair and the specular |
| `2048_ship_tech` | `#3`, `#5`, `#13`, `#14`, `#16`, `#17`, `#19` (in full: `#3`, `#13`) | the same, `SpecScale` for `ShipSpecularScale2048` |
| `2048_ship_plastic` | `#3`, `#5`, `#13`, `#14`, `#16`, `#17`, `#19` (in full: `#3`, `#13`) | the same, no normal map |
| `2048_ship_paint_matt` | `#3`, `#5`, `#13`, `#14`, ... (declare no `liveLighting*`) | **unlit**: `pa0 * pa4 * pa2`, texel squared times VC1, no light. The base file's early programs; the race draws `diffuse_vcol`'s ("The HD-lineage hull") |
| `2048_engine_additive` | not read | alpha 96, not a hull |

The first three are wired, and since 2026-12-17 the HD-lineage files of "The HD-lineage hull" below
(`hull_colour::VITA_FAMILIES`). `2048_ship_lights` and `2048_ship_glass_dg` carry no
`VertexColour1`.

## What is still unread: the race variants' light

The race hull does not draw `#3`/`#5`. Programs `#13` and later of each family declare `ibl` (an array of six `vec3`),
`probeOffsetAndDiffuse` (`vec2`), `Refbrightness`, `paraboloidReflectionTex` and, from `#17`, `occlusionMap`; the engine's
technique names are `DirectionalIBL[Occlusion][VL1|2|4|6]` (`0x81418cd4` and copies). Paint `#13`, read in full:

```text
n     = normalise(Normal_Map-perturbed normal)
cube  = max(n, 0)^2 . {ibl0, ibl2 + ibl3, ibl4}  +  max(-n, 0)^2 . {ibl1, ibl3, ibl5}   (an axis ambient cube; the secondary
        program pre-adds ibl2 + ibl3 for the +Y face, `add sa4.xyz, sa4.xyz, sa6.xyz`)
light = cube * probeOffsetAndDiffuse.y  +  liveLighting0diffuse * max(N.L, 0)      (lines 34-41; corrected 2026-12-08, see below)
out   = VC1 * T^2 * light  +  VC1 * liveLighting0specular * T.a * pow(R.L, ShipSpecularScale2048)
        +  sky(paraboloidReflectionTex, reflection vector) * Refbrightness * T.a                      (lines 25-31, 46-48)
```

Confidence 70 for the shape (the ambient-cube accumulation, the sun term and the reflection are all on screen in the
listing; which `ibl` index is which face is inferred from the `n^2` squaring pairs, not proved). The engine registers
the uniforms in `Render_RegisterEngineParams` (`0x8101d068`, [lighting-schema.md](lighting-schema.md)): `ibl` is slot `0x24`
(registration at `0x8101dc76`, count 6), `probeOffsetAndDiffuse` slot `0x6b` (`0x8101e342`), `Refbrightness` `0x6d`. ~~The
writer of slot `0x24` is not found; candidates are the sky paraboloid or the constant ambient.~~ Found 2026-12-08: the
circuit's `track.probes`, blended per craft, bound per draw (not through `EngineParams_SetSlot`); the reflection is the
same probes' images, not `skyParaboloid.gxt`. See "The `ibl` writer" below.

The effect on the pair, whole frame `overlap.mean_grey` against `theirs.png` and the hull box (300-665 x 255-530 of
960x544), signed bias theirs minus ours R/G/B:

| Pair | | frame | hull box error | hull box bias |
| --- | --- | --- | --- | --- |
| `2048-vita/empire-climb` | before | 19.20 | 27.08 | +8.7 / +4.6 / +2.3 |
| | VC1 wired | 19.18 | 26.89 | +21.3 / +15.4 / +10.8 |
| `2048-vita/mall` | before | 22.11 | 27.45 | -19.6 / -11.2 / -6.1 |
| | VC1 wired | 21.17 | 22.50 | -6.8 / +0.9 / +3.3 |

Reading it: the occlusion bake removes the structure error on both circuits (the vents, the plate, the engine bay go dark as
in the original), and Queens Mall's hull, which ours drew too bright without it, lands inside 7 levels. Empire Climb's
hull is then **darker than the original by 21 / 15 / 11**: the original lights its paint beyond what ours' constant ambient
and sun give, which is the unread cube and sky term, not the occlusion. Empire Climb's own sunset sky (warm, high
`Sky brightness`) is the likely reason the sign differs between the two circuits.

### The engine-parameter slots and the live read that did not run (2026-12-07, `ec-craft`)

Ghidra, `/2048/eboot-vita-2048-eu-v104.elf`, decompiled:

- `EngineParams_RegisterSlot` (`0x812f3f8c`, confidence 80): `(table, slot, name, type, count, elements)` writes the 0x18-byte entry
  `table->entries[slot]`: `~hash(name)` at +0, the name pointer at +8, the value pointer at +0xc (0), the element count at +0x10,
  the size in words at +0x12 and the type at +0x14. `Render_RegisterEngineParams` (`0x8101d068`) calls it once per slot.
- `EngineParams_SetSlot` (`0x812ee0c0`, confidence 80): `(params, slot, src)` copies `size * 4` bytes into the frame arena and stores
  the pointer at `entries[slot] + 0xc` (bumping the byte at +6). It is the only setter; `Environment_UploadLightingParams`
  (`0x81018792`) calls it 29 times and never with slot `0x24`.
- Slot names (read off the registrar's string order, `0x81508ea0` onward): `0x1f novaScaleBiasPower`, `0x20 quakeOffset`,
  `0x21 quakePointA`, `0x22 quakePointB`, `0x23 quakeTrackUpNormal`, **`0x24 ibl`**, `0x25 paraboloidReflectionTex`, then an
  `iblS...` name (read as `iblScalePower`, slot `0x26`, set to `(1, 1, 1)` with the `DAT_815cbd00` pair by the upload).
  No `mov`/`movs` of `#0x24` sits in front of a call of `0x812ee0c0` anywhere in the image, so the `ibl` writer passes the slot
  another way (a computed index or a table walk). Not found.
- The live read: `scripts/vita-2048-param-probe.py` (walks to the Empire Climb grid, scans guest memory for the `ibl` name
  pointer, reads the entry's value pointer and the 6 halves/floats behind it). The walk part ran; **every one of about forty
  boots on this machine froze on the title or on the Game Mode grid** (frames identical, taps ignored; load average 5 to 60), the
  documented guest hang (`docs/reverse-engineering/vita3k-capture.md`), at a rate far above that page's one in two. So the six
  colours and `probeOffsetAndDiffuse` are **not read**, and nothing of the cube is wired.

### The `ibl` writer: the circuit's `track.probes`, blended per craft (2026-12-08, `2048-hull-ibl`)

Read statically: Ghidra headless (`analyzeHeadless ... -readOnly -noanalysis` with a decompile/xref/grep script) on
`/2048/eboot-vita-2048-eu-v104.elf`, `scripts/vita-usse.py disasm` on the three hull families, and the file itself
(`scripts/psarc.py cat <data.psarc> data/art/published/environments/tower/track.probes`), then **confirmed live** on Vita3K
(below, "Read live").

**Why `EngineParams_SetSlot` never sees slot `0x24`.** The `ibl` cube is not a scene parameter. It is a **per-draw
override**: `DrawParams_OverrideSlot` (`0x812f3766`, confidence 80) appends `{slot, pointer, flag}` to the draw's override
list (`draw->list[count++]`, 12-byte entries at `+0xc`; `+0xe` is the flag). Of the 28 `movs r1, #0x24` sites, the ones
that matter are the four draw functions that call it with `0x24`, then `0x25` with `ProbeReflection_AtlasTexture()`:
`ModelInstance_Draw_q` (`0x813be044`, sites `0x813be516`, `0x813bf6fc`), `Craft_DrawWithTechnique_q` (`0x813bfe54`, `0x813c031a`),
and the two garage draws `0x813bb284` (`0x813bb75c`, `0x813bc91e`) and `0x813bc964` (`0x813bce3c`, `0x813bdffe`). All four
build the pointer the same way: when the instance's probe slot (`instance + 0x224`) is not `-1`, copy the six `half4` at
`LightProbes_SlotCube(g_light_probes, slot)` (`0x81020dbe`: `probes + 0xa8 + slot * 0x30`) into the frame arena and bind it
as `0x24`. Four independent call sites agree (confidence 90). The other 22 `#0x24` sites pass `0x24` to unrelated callees (allocation sizes, list
setup); they were listed, not each read.

**The file** (`LightProbes_Parse`, `0x8102040c`, confidence 85, reached from `LightProbes_LoadFile` `0x8102061c`): a
16-byte header whose first word is the node count `n`, then three planar arrays, each read in one stream call:

| Array | Bytes | Kept at | Use |
| --- | --- | --- | --- |
| positions | `n * 16` (`vec4`, `w` 0) | `probes + 0x10` | node `2i` and `2i + 1` are the ends of **segment `i`**; a kd-tree of the `n / 2` midpoints (`(a + b) * 0.5`) is built over them (`FUN_813ba770`, `FUN_813ba120`) |
| colours | `n * 0x48` (six `f32` RGB) | `probes + 0x14` | the six cube faces at each node |
| images | `n * 0x400` | `probes + 0x18` (GPU memory) | one `64x32` image per node, `sceGxmTextureInitSwizzled(..., 0x83004000, 64, 32, 0)` (`FUN_81020322`, NID `0xD572D547`): `SCE_GXM_TEXTURE_FORMAT_PVRTII4BPP_1BGR`, **PVRTC-II 4 bpp, not BC1** |

Empire Climb (`tower/track.probes`): `n = 2606`, `16 + 2606 * (16 + 72 + 1024) = 2,897,888` bytes, the file's size exactly;
the header reads `(2606, 2, ...)`. The earlier "2,606 records of 1,112 bytes, a polyline of positions" was the
first array read as interleaved records; the bytes it read are the first 16 nodes' positions.

**The loader** `FUN_81030dde` (unchanged reading above) puts `track.pvs` in the `0x34`-byte object at `DAT_8151c57c` and
`track.probes` in the `0x630`-byte object `g_light_probes` (`0x8151c580`, confidence 90) built by `LightProbes_Construct`
(`0x81020258`). Two objects, two files: the probes are not PVS data.

**The slot.** `g_light_probes` holds **eight slots** (`+0x20` an in-use byte each, `+0x28 + s*0x10` a position, `+0xa8 +
s*0x30` six `half4`, `+0x228 + s*0x60` four image weights, `+0x238 + s*0x60` four texture descriptors).
`LightProbes_AllocSlot` (`0x8102064c`) returns the first free slot or `-1` (no file loaded, or all eight taken);
`LightProbes_FreeSlot` (`0x81020676`) clears it. `ModelInstance_Setup_q` (`0x8102c4b4`) asks for one when the instance's flag
word has `0x40` and stores it at `+0x224` (with `-1` it clears `0x40`, which turns the `DirectionalIBL*` technique off:
[ship-shadows.md](ship-shadows.md), "The hull samples it"). The craft are created with `0x40`; the live read on that page
found `+0x224` running `0..7` over the eight craft groups, so on a full grid every craft has a slot.

**The per-frame law** (`LightProbes_UpdateSlots`, `0x8102068c`, confidence 85, live below; run by `ModelInstance_UpdateAll`
`0x8102d6d2` after every instance's `ModelInstance_UpdateBounds` `0x8102d404` has stored its point with
`LightProbes_SetSlotPosition` `0x81020680`):

```text
P      = instance matrix * instance+0xc8        (the model's bounding-sphere centre, Model_ComputeBoundingSphere_q 0x8102ed36)
A, B   = the two segments whose midpoints are nearest P   (kd query 0x813bac40, k = 2 at 0x81020738, max distance FLT_MAX)
tA     = clamp(dot(P - A0, A1 - A0) / |A1 - A0|^2, 0, 1)    pA = A0 + tA (A1 - A0)      (same for B)
w      = clamp(dot(P - pA, pB - pA) / |pB - pA|^2, 0, 1)
face f = 2.0 * ( (1 - w) * lerp(cA0[f], cA1[f], tA)  +  w * lerp(cB0[f], cB1[f], tB) )        f = 0..5
store  half4(face f, 0) at probes + 0xa8 + slot*0x30 + f*8
```

`2.0` is `g_light_probe_scale` (`0x8151961c`, `0x40000000`, read off the image, confidence 85 that it is this multiply's
operand: the decompile's `DAT_8151961c` in the final `* K` of each channel). The four image weights at `+0x228..0x234` are
`(1-w)(1-tA)`, `(1-w) tA`, `w (1-tB)`, `w tB` for the images of `A0`, `A1`, `B0`, `B1` ("The reflection row" below).

**`probeOffsetAndDiffuse` (`0x6b`), bound beside it** (`0x813bb284`'s `local_88`, set in `ModelInstance_Setup_q`): `.x` =
`slot * 0.125` as a half (`0` with no slot), `.y` = `EnvInfo + 0x45c` as a half. `Environment_RegisterLightingSchema`
binds `+0x45c` to `Lighting.Ship diffuse brightness`: `0x81017b74 add.w r1, r9, #0x5c`, `0x81017b78 movw r2, #0x88e4` / `0x81017b80 movt r2, #0x8150`
(the key string at `0x815088e4`), `0x81017b7c adds.w r1, r1, #0x400`, `0x81017b88 bl 0x812f9c74`. Empire Climb: 1.2. Confidence 85.

**The shader, corrected.** Paint `#13` (`vita-usse.py disasm`), registers in 32-bit words (`ibl` resource 0 is `sa0..sa11`,
two per face; `Refbrightness` `sa12`; `probeOffsetAndDiffuse` `sa14`):

```text
secondary 0  pck sa12.-y, sa14.-x             probeOffsetAndDiffuse.x beside Refbrightness
secondary 1  add sa4.xyz, sa4.xyz, sa6.xyz    ibl2 += ibl3 (per draw)
34-39  cube = max(n,0)^2 . {ibl0, ibl2 + ibl3, ibl4}  +  max(-n,0)^2 . {ibl1, ibl3, ibl5}
40     cube *= probeOffsetAndDiffuse.y                    (Ship diffuse brightness)
41     light = cube + max(N.L, 0) * liveLighting0diffuse  (the sun is NOT scaled by .x)
26-32  uv = paraboloid(R) + (0, probeOffsetAndDiffuse.x); smp2d paraboloidReflectionTex
```

So `.x` is the craft's **row in the reflection atlas**, not a sun weight. A wirer who multiplied the sun by `.x` would zero
the sun on slot 0. The secondary `add sa4, sa4, sa6` is in every fragment IBL program of the three families
(paint `#13`, `#15`, `#17`, `#19`, `#21`; tech and plastic `#13`, `#14`, `#16`, `#17`, `#19`), so the +Y face is `ibl2 + ibl3`
(confidence 85 since 2026-12-09: two decoders, ours and Vita3K's own `.dsm` of paint `#13`, which reads `VF16ADD sa4.xyz sa4.xyz sa6.xyz` for the secondary and `VF16MAD2 pa2.xyzw r0.yyyy sa4.xyzw` / `pa12.yyyy sa6.xyzw` for the two `y` terms, and 15 programs agree). Line 33 of `#13` multiplies `VC1 * T` once, where `#3`
squares the texel (lines 18-19 above); not chased here.

**The reflection is on the same path** (confidence 80). `ProbeReflection_CreateAtlas` (`0x8103455c`) makes a `64 x 256`
colour target (eight `64x32` rows) whose texture `g_probe_reflection_atlas` (`0x816adf6c`) is what
`ProbeReflection_AtlasTexture` (`0x81034bd6`) returns for slot `0x25`. The same function looks up a `wo_blendprobe` program
pair (registered in `FUN_81034be0`) with a `blendweights` uniform and four samplers; each frame each slot's four node images
(segments A and B, both ends, `+0x238..+0x274`, data set by `sceGxmTextureSetData` in `LightProbes_UpdateSlots`) are blended
by the `+0x228` weights into the slot's row. So `paraboloidReflectionTex * Refbrightness` is the probes' own images, not
`skyParaboloid.gxt`. The blend pass's draw is not read.

**Empire Climb at the grid** (pose `295.8662, 8.2813, 1223.1191`, the posed pair's player; computed from the file by the
law above at the pose; moving the point 2 m in x or z, or 1 m in y, changes no face by more than 0.01; the live slot at
the grid, below, agrees within 0.008 per channel):

| Face (shader) | Original: `2 * blend` | Ours today (nearest node `464`, raw) |
| --- | --- | --- |
| +X `ibl0` | 0.315, 0.297, 0.277 | 0.153, 0.142, 0.130 |
| -X `ibl1` | 0.351, 0.373, 0.355 | 0.177, 0.188, 0.181 |
| +Y `ibl2 + ibl3` | **0.897, 0.945, 0.901** | 0.200, 0.200, 0.188 |
| -Y `ibl3` | 0.497, 0.544, 0.524 | 0.251, 0.274, 0.263 |
| +Z `ibl4` | 0.434, 0.435, 0.396 | 0.216, 0.216, 0.196 |
| -Z `ibl5` | 0.385, 0.402, 0.378 | 0.192, 0.200, 0.188 |

Segments 232 and 822, midpoints 10.4 and 10.9 from the pose, `tA 0.087`, `tB 0.060`, `w 0.413`. Both sides then take
`* 1.2`. Ours' `sh_hull_ambient` 2048 arm (`shade.wesl`, `weights.z == 2`) evaluates the same six-face cube but from one
node, without the `2.0` and without `ibl3` on +Y: half the original on five faces and under a quarter on the upward face.
That is the size and sign of Empire Climb's `+21 / +15 / +11` hull bias. Confidence 90 for the values (read live).

**Read live (2026-12-08, Vita3K, one boot).** A scratch reader reusing `scripts/vita-2048-param-probe.py`'s walk (Empire
Climb, Single Race, no input after the start) stopped the guest twice, a second apart, and read `g_light_probes` directly
(guest `0x8151c580` = `0x87529020`; `+0x1c` = 2606, the file's node count), its eight slots (in-use byte, point, six
`half4`, four weights) and every `ModelInstance` record with `0 <= +0x224 < 8` (`+0xf0 = 0x98cb` on all; `+0xe8` =
`probeOffsetAndDiffuse` = `(slot * 0.125, 1.2002)`, the half of `Ship diffuse brightness` 1.2). The AI craft had left the
grid; the craft that had not (slot 7, point `295.78, 9.54, 1223.26` then `295.85, 10.37, 1223.35`) is at the player's grid
pose. For all 16 slot reads the law above, evaluated at the slot's own stored point, matches the live cube within
**0.013** (mean ratio 0.993, mean difference -0.003); with one segment (`w = 0`) the worst is 0.057. Slot 7 live
against the table: `+X 0.308,0.294,0.271`, `-X 0.347,0.369,0.348`, `ibl2 0.400,0.396,0.377`, `-Y 0.497,0.544,0.523`,
`+Z 0.427,0.427,0.389`, `-Z 0.385,0.398,0.375` (each within 0.008). The small low bias (about 0.7 %) is not explained;
the half rounding and the projection's reciprocal estimate (`vrecpe` plus two Newton steps) are the candidates.
Recipe, for another circuit: read the word at `0x8151c580`, then `probes + 0x20 + s` (in use), `probes + 0x28 + s * 0x10`
(point), `probes + 0xa8 + s * 0x30` (six `half4`), `probes + 0x228 + s * 0x60` (four weights); `scripts/vita3k-mem.py`
documents the guest-to-host mapping (`host = guest + 0x400000000`).

**Wired (2026-12-08, `2048-hull-ibl-wire`).** `Psp2Probes::hull_cube` and `sh_probes::hull_faces`; ours' cube at the grid pose matches the live slot within 0.02 per channel (`hd_env_probes_ground_truth`). The posed pairs' hull box moves with it (Moa Therma bias +9.9,+10.8,+9.5 to +4.4,+3.1,+1.8) but Empire Climb and Mall overshoot by about 15; numbers and the `+Y` A/B in the thread `2048-grid-dark-bias-is-the-craft-not-a-frame-term`.

### The hull texel is not decoded by the texture unit (2026-12-09, `2048-hull-ibl-wire`)

The `+Y = ibl2 + ibl3` term is right (above, confidence 85). The texture unit does not decode any race texture (live read,
below) and the scene colour surface is not gamma-encoded (below). The hull is still decoded: **the race's programs square
the texel themselves**, and the base file's `#13` read here first is not what the race draws ("The race draws the patch's
programs", below).

**Read live (2026-12-09, Vita3K, one boot, Empire Climb grid).** The guest was stopped at the grid and its memory scanned:
404 Feisar 2048 and `environments/tower` textures found by their level-0 texels, then every 16-byte descriptor whose texel
address points at one, with the loader's LOD bias (raw 19). Word 0 bits 27-28 (`gamma_mode`): **0 on all of them**. Hull
diffuse 159 descriptors (98 of them queued `SetState`/`Texture` binds, the Feisar Speed livery `feisar2048/3`, which is ours'
default craft too, and the Combat livery `feisar2048/1`), hull normal maps 71, track lightmaps 2,298, other track textures
2,891. Four unqueued track-texture words read 1: stray words, no bind. So no 2048 race texture read is gamma-decoded by the
texture unit, the hull's included, and the loader's `+4` flag is clear for them. Recipe: the thread
`2048-grid-dark-bias-is-the-craft-not-a-frame-term`, "live attempt". Confidence 85 (one boot, every descriptor agrees).

- **Superseded (the census below read the base file only): "The race draws `#13`, not `#17`."** Vita3K names each translated program by the SHA-256 of its GXP blob. Paint `#13`
  (`5430a87a382f...`), tech `#13` (`93e3f93ce873...`) and plastic `#13` (`8cd9e0f9f478...`) are in the maintainer's Vita3K
  shader log and SPIR-V cache for `PCSF00007`. No `#15`, `#17`, `#19`, `#21` (the `VL` and `Occlusion` variants) and no
  `#3`/`#5` appears in any Vita3K log or cache on the machine (`~/.cache/Vita3K` and every profile under `data/`). Confidence 80: the cache only holds what was
  translated in logged sessions. It still holds paint `#13` and no other lit paint program.
- **`#13` multiplies the texel once** (line 33, `mul pa4.xyz, pa0.xyz, pa6.xyz` = `VC1 * T`; Vita3K's `.dsm` reads the same
  `VF16MUL pa4.xyz pa0.xyz pa6.xyz`). Tech `#13` line 25 is the same instruction. `#17` squares it (lines 15-16, `VC1 * T`
  then `* T`), and its `occlusionMap` scales only `N.L` and the specular (line 32), not the cube. `#3` squares it too.
- **The GXT loader can switch on the texture unit's gamma decode (it does not for any race texture read live, below).** `GxtLoader_LoadTexture` (`0x812f0ec4`,
  [gxt-loader.md](gxt-loader.md)) calls `sceGxmTextureSetGammaMode` (NID `0xA6D9F4DA`, import `SceGxm_A6D9F4DA` at
  `0x813f25b0`) at `0x812f1172`, before the six filter calls that page lists. The mode is `0x08000000` (word 0 bit 27,
  Vita3K's `gamma_mode`, colour only and alpha raw) when the load parameter's `+4` word is non-zero (`0x812f0ece ldr r3,[r3,#0x4]`,
  `0x812f0eea cbz r3`, `0x812f0ef0 str lr,[sp,#0x74]`, `0x812f1166 cbz r3`, `0x812f1168 movs r0,#0x8000000`), else 0. The NID was read
  off Vita3K's own NID-to-name switch in `/usr/bin/vita3k` (`cmp edi, nid; jne; lea rax, name`). The same read gives
  `0xFA695FD7` = `sceGxmTextureSetMagFilter`, matching gxt-loader.md. Who sets the `+4` word was not traced: the loader is
  reached through the resource vtable at `0x81517618` (slot `+0xc` = `0x812f0ec5`). Confidence 70 for the call and its argument.
- **The frame agrees with a decode (a fit, reverted).** Decoding the hull texel (ours' `srgb_decode`; that Vita3K honours a gamma-mode texture with the sRGB
  curve is inferred from its error string `Trying to use gamma correction with non-compatible format`, its source not read) turns ours' pale-grey upper plates and grilles into the original's saturated yellow and near-black.
  Hull box (`300-665 x 255-530`, mean grey error, signed bias theirs minus ours R/G/B), main / branch before / fix:
  `empire-climb` 21.77 / 26.69 / **24.46** (+8.7,+8.0,+5.2), `mall` 20.42 / 25.15 / **18.54** (+7.2,+7.8,+8.1). A/B: the square
  instead of the sRGB curve gives 23.58 and 17.15. It is not taken: the residual is ours-dark from other terms (below), so
  the brighter curve would be a tune.
- **Not live-confirmed.** The decisive read is bits 27-28 of word 0 of the bound hull `Diffuse_Texture` in a race. A probe
  (walk to the Empire Climb grid, `SIGSTOP`, find the Feisar 2048 texels in guest memory by three 32-byte windows of level 0,
  then every 16-byte descriptor whose word 2 points there and the queued `SetState`/`Texture` binds,
  [vita3k-capture.md](../../../reverse-engineering/vita3k-capture.md), "Which textures a frame binds") reached the grid once.
  Its uncapped scan was stopped for memory (the windows matched flat regions everywhere), and three capped boots hung on the
  intro movie. (Superseded by the live read above.)
- **Against: the authored flag does not separate the hull from the track.** Each `.rcsmodel` sampler record (`0x18` bytes,
  kind `0x12`, `crates/rcs/src/rcsmodel/psp2/material.rs`) carries a word at `+0x14` whose bit `0x2000` is set on every
  colour map and clear on every normal map, over the base `data.psarc`: `lightmap` 22,994, `DiffuseMap` 11,949,
  `Diffuse_Texture` 521 and every other colour sampler set; `NormalMap` 566, `Normal_Map` 331, `Normal_Texture` 105, `norm` 96
  clear. The hull's `Diffuse_Texture` is `0x122000`, its `Normal_Map` `0x120000`. If that bit fed the loader's gamma mode, the
  lightmapped track's `DiffuseMap` would be decoded twice (its program squares the texel, [exposure.md](exposure.md)), and
  ours' track, squared once, matches its pairs. So either the bit is not the loader's flag, or the track's square is on a
  texel the unit already decoded; the live read settles it: the bit is not the loader's flag (every texture reads gamma 0).
- **The scene colour surface is not gamma-encoded.** The binary has one call to `sceGxmColorSurfaceSetGammaMode` (NID
  `0xF5C89643`, import `0x813f2880`): `0x81015a5c` in `FUN_810159aa` (`0x81015a58 movs.w r1,#0x1000`, the BGR encode), on the
  global surface `0x815c3c3c`, initialised just before by the surface-init wrapper `0x812f7016` (`0x81015a52`) at `0x100`
  wide and `0x600` high (`0x81015a3e`, `0x81015a1a`). It is the **video-screen atlas**: twelve 256x128 cells stacked,
  each cut out as its own texture with no gamma mode, which the `videobillboardN` screens sample
  ([2048-material-params.md](../../../formats/2048-material-params.md), "The video screens' brightness"). Its whole-surface view
  `0x815c3c5c` gets the matching texture decode (`0x81015a68`, `sceGxmTextureSetGammaMode` `0x08000000`); the screens are
  bound to the per-cell textures instead (`FUN_81015006`), which set no gamma mode, so they see the encoded values. The advert-card models are drawn into the same surface (`FUN_810152ce`,
  `0x81015352`, 12 slots of `0x970` bytes at `0x815c3d88`). The 16 other calls to `0x812f7016` (`Environment_LoadHDFuryContent`,
  `FUN_81043b1c` and others) set no gamma mode. Confidence 80 (static census of the one import, not live-read).
- **Next: a term of ours on the hull that is too bright.** With the raw texel, Empire Climb and Mall overshoot ours'
  main by about 5 (26.69 and 25.15 against 21.77 and 20.42) while Moa Therma improves, so the extra light is circuit
  dependent: the `+Y` cube term from `ibl2 + ibl3` scales with each circuit's probe. Recipe: on the branch, dump ours' hull
  terms (`albedo * ambient`, the cube reflection, the specular, the engine light) at the box centre on the three circuits,
  and compare with the same terms computed from the live probe slot at the grid (`hd_env_probes_ground_truth`'s read) and
  `#13`'s register file; the term whose Empire Climb and Mall share exceeds the original's is the cause. About 1 h.
- **Left on Empire Climb with the decode** (24.46 against main's 21.77; ours 5 to 9 dark). Upper bounds by pasting the original's
  pixels into ours' frame and re-scoring the box: the centre spine behind the cockpit (`443-492 x 330-455`; the original
  bright yellow, ours dark olive, bias +59,+53,+27) drops it 3.49 to 20.97; the two red-lit intake panels (`400-442` and
  `508-540 x 435-468`, bias +76,+41,+24) drop it 1.25 to 23.22. Neither is explained; the original's own 4 to 6 px hull
  wander (`pair.json`'s `hull_centroid_range_px`) is in both. Reflection off moves the box 1.3 to 1.0,
  the specular 0.2, the engine light 2.2 to 2.4 (A/Bs on the branch).

With the decode, every other 2048 race pair kept its numbers and the front end's Select Team pair rendered byte-identical: it reached only mode-41 race draws (2048's own hull families; the HD-derived
craft and the Zone frames draw other programs). Moa Therma's 25.91 to 23.73 is the cube alone and stays. `2048-pickup-missile`
moves 45.95 to 48.17, but its original is on lap 2 at another point of the circuit from ours' lap 1, so its hull box compares
different scenes.

### The race draws the patch's programs (2026-12-09, `2048-hull-ibl-wire`)

**The census that named `#13` read the wrong file.** It hashed the programs of the base package's
`2048_Ship_Paint_Shiny_FINAL.rcsmaterial`; the v1.04 patch ships its own copy in `data1.psarc` and `data2.psarc` with more
programs and a different order. A fresh Vita3K profile driven to the Empire Climb grid (the live read above, boot 2,
`grid.png` shows the player's Feisar on the grid) logged 229 programs; matched against every `.rcsmaterial` of all three
archives, the hull's lit fragment programs it drew are `data2.psarc`'s paint `#20` (`7405f42e7fa0...`) and `#25`
(`68251b990517...`, the same 59 instructions, another header), with vertex `#19`, `#22`, `#24`, and tech `#21`, `#24`, `#27`.
Base `#13` (`5430a87a382f...`) is not among the 229; the maintainer's older cache holds it and none of these. Confidence 85
(one logged run at the grid, every hull family agreeing).

Paint `#20` (`vita-usse.py disasm data2.psarc:2048_Ship_Paint_Shiny_FINAL 20`; inputs `pa0` VC1, `pa6` `Diffuse_Texture`,
`pa10` `occlusionMap` at interpolant 3, `pa4` interpolant 4):

```text
18  mul pa2.xyz, pa0.xyz, pa6.xyz       VC1 * T
19  mul r4.xyz, pa2.xyz, pa6.xyz        * T           albedo = VC1 * T^2
20  mul r2.xyz, pa0.xyz, pa6.www        VC1 * T.a
35  mul pa0.xy, pa10.xx, pa6.xy         (N.L, R.L^p) * occlusion
42-48  cube as #13, * probeOffsetAndDiffuse.y
49  mad pa2, pa0.xxxx, sa18, pa2        + liveLighting0diffuse * N.L * occlusion
50  add pa2.xyz, pa2.xyz, pa4.xyz       + the vertex program's light (the VL variants)
51  mul pa4.xyz, r4.xyz, pa2.xyz        albedo * light
52-53  + VC1 * T.a * liveLighting0specular * R.L^p * occlusion
55  + paraboloidReflectionTex * Refbrightness * T.a
```

Tech `#21`, `#24`, `#27` square it the same way (lines 38-39) and `#19` (no occlusion) at 34-35. **So the hull albedo is
`VC1 * T^2`, which is 2048's `decode`** (`square_decode`), and ours' mode 41, which lit the raw texel
(`albedo_linear = texel.rgb`, from the `#13` reading, landed with the ship probes without an evidence line), now takes the
decode like every other 2048 draw (`shade.wesl`; test `vita_hull_albedo_lit_path`, red with the raw texel, green with the
decode). Confidence 85.

**Pairs, hull box** (`300-665 x 255-530`, mean grey error), main / branch before / with the decode:

| Pair | main | before | decode | What the images show (original against ours with the decode) |
| --- | --- | --- | --- | --- |
| `empire-climb` | 21.77 | 26.69 | 23.58 | The cowl, pods and side rails regain the original's saturated yellow (before: pale, washed). Still different: the centre spine behind the cockpit is dark olive in ours, bright yellow in the original; the red intake glow either side of the spine is missing in ours; the white side panels are mid-grey in ours, near white in the original. |
| `mall` | 20.42 | 25.15 | 17.15 | The same craft and the same three differences: yellow now right, spine dark, no red intakes, side panels grey-blue where the original's are white. |
| `moa-therma` | 25.91 | 23.73 | 23.73 | Unchanged (this craft draws no mode 41). Ours' exhaust nozzles and engine bay are chrome-bright where the original's are dark; the teal and yellow panels match. |

Every other race pair keeps its number; `2048-pickup-missile` 45.95 to 47.66 (its original is on lap 2 elsewhere, not a
hull comparison). Mean of the 15 race pairs: main 22.40, before 21.96, with the decode 21.33.

**Where each hull term's value comes from** (mode 41, `shade.wesl` and `oag_raceplay::sh_probes`):

| Term | Ours | Source |
| --- | --- | --- |
| Albedo | `VC1 * decode(T)` | measured: `#20` lines 18-19 (this section) |
| Ambient cube | six faces, `+Y = ibl2 + ibl3`, `* 2` | measured: `g_light_probe_scale`, live slot read (above, 85 / 90) |
| Cube weight | `Ship diffuse brightness` | measured: `probeOffsetAndDiffuse.y`, live 1.2 (above, 85) |
| Sun | `sun * N.L * mask` | the colour is `liveLighting0diffuse`; the `occlusionMap` factor is wired (corrected 2026-12-09): the road mask atlas, [ship-shadows.md](ship-shadows.md) "Wired" and "Read from a RenderDoc capture" |
| Vertex light | `spu` (engine lights, uncapped) | the term is measured (line 50); ours sums every light, the original the first six ([engine-light.md](engine-light.md)) |
| Specular | `sun_specular * T.a * VC1 * mask * R.L^p` | measured: `#20` lines 20, 35 and 52-53; `p` is `ShipSpecularScale2048` = `Lighting.Ship specular power` (200 on every 2048 circuit read), from the probe row, no longer the chosen 60 ("The occlusion map and the exponent" below). `liveLighting0specular` is the sun colour times `Ship specular brightness` (3.0), read off the uniform of every hull program: applied ("The intake draw") |
| Specular, tech and plastic | same lobe, `p` the material's own `SpecScale` (5.0 and 10.0 on `feisar2048/3`) | measured: tech `#21` lines 25-27 and 41-43, plastic `#20` ("Tech and plastic take their own exponent"); no reflection term |
| Reflection | probe `* T.a * reflect_k` | measured (line 55, `Refbrightness`); the probe is the craft's four-image blend since 2026-12-17 ("The reflection row") |
| `T.a` | the picture's alpha lane | measured (`pa6.www`); until 2026-12-17 ours read the picture's **red** here ("The gloss was the red lane") |

No term was found fitted against the old half-strength cube. The raw albedo was a misread of the wrong program, not a fit;
the exponent 60 was the one chosen value and is replaced below, and it was not where the error is. The remaining differences are local: the spine
and the intakes (paste bounds 3.49 and 1.25 on Empire Climb, above) and the white panels. Next: ~~the `occlusionMap` (which
texture binds it at interpolant 3, and whether ours' hull has it)~~ (answered below: it is the road mask atlas and ours has it); the red intakes (an emissive or a `2048_Ship_Lights`
draw, not mode 41); the white panels (not `2048_Ship_glass_DG`: the canopy; see "Tech and plastic take their own exponent").

### The occlusion map and the exponent (2026-12-09, `2048-hull-occlusion`)

**`occlusionMap` is not a disc texture, and ours already draws it.** Paint `#20`'s sampler 2 is read in the iterator phase
(`pa10`, "texel of sampler 2 (occlusionMap) at interpolant 3"); no `.rcsmodel` of the ship binds one (`strings` over
`Ships/feisar2048/1/ship.rcsmodel`: only the livery, `tech_template`, `glass_spec`, `flame_01`, `colours_flashing_glow` and
`facing_gradient` textures). The engine overrides the global slot `0x69` per draw with the one-channel 128 x 128 road-mask
atlas `ShipSunOcclusion_Texture()` ([ship-shadows.md](ship-shadows.md), "The hull samples it"), which ours wired as
`HullShade::RoadMask` (`hull-occl-wire`): `mask = baked.a * hull_shadow` multiplies the sun's `N.L` and, in mode 41, the
specular. This page's earlier "missing in ours" row was stale. Knockout on the posed pairs (hull box, mean grey error), main /
`mask = 1` / `mask = 0`: `empire-climb` 23.58 / 23.58 / 31.18, `mall` 17.15 / 17.71 / 28.04, `moa-therma` 23.73 / 23.73 /
34.77. Empire Climb's atlas reads 255 under the craft, so the term is 1 there (see ship-shadows.md, "layer-0 mask"); Queens
Mall's atlas darkens the hull a little and the term moves it 0.56 toward the original (17.71 without it). Confidence 85.

**The spine cannot come from this term**: an occlusion factor only darkens, and the spine is already darker in ours than in
the original (bias +59 on Empire Climb). It is not explained here.

**The exponent** is `ShipSpecularScale2048` (`sa22`, `pow` as `exp2(sa22 * log2(R.L))`, `#20` lines 32-34), registered at
slot `0x6e` from `EnvInfo +0x450` = `Lighting.Ship specular power` ([lighting-schema.md](lighting-schema.md)). Every 2048
circuit read authors 200 (Empire Climb, Queens Mall, Moa Therma; Chrome ship specular power is another key). Ours' row
already carried it (`specular_power`, written to the row's texel 6 `.y`) and the shader now reads it instead of the literal
60; `VC1` (lines 20, 52) scales the lobe as it scales the paint's, which the override had dropped. Hull box, main / exponent /
exponent + `VC1`: `empire-climb` 23.58 / 23.55 / 23.54, `mall` 17.15 / 17.15 / 17.15, `moa-therma` 23.73 / 23.73 / 23.73: a lobe
at `0.98^200` is a thirtieth of the one at `0.98^60`, and switching the specular off moves the box 0.2, so the change is
sub-visible; the pair images (original, main, branch) read the same on all three, the spine, the red intakes and the white
panels being the differences that remain. `Ship specular brightness` (3.0 on Empire Climb and Mall) was left unapplied here and is
applied since the capture of "The intake draw" (the uniform of every hull program carries it).

**Omega: checked, differs.** The occlusion side is `CircuitAndSelf` (a depth map, [ship-shadows.md](ship-shadows.md), "Omega").
The exponent: Omega's hull environment record carries `+28 specular power` ([hull-tone.md](../ps4-omega-eu/hull-tone.md)) and
its `diffuse_with_specular_from_alpha_n_vcol` takes `sat(r.dir)^p` with a blur-narrowed `p`; a power of 60 against 1 moves its
box by less than the frame noise there, so no value is wired from this finding. The change is in mode 41 only.

### Tech and plastic take their own exponent (2026-12-09, `2048-hull-panels`)

**Which draw covers which region of the Feisar 2048 hull** (`ships/feisar2048/3/ship.rcsmodel`, six materials; knockout
with `OAG_SKIP_MATERIAL=<stem>` on `empire-climb`, mean grey change over the crop `380-560 x 300-500`, main as the base):
`2048_ship_paint_shiny_final` 53.4 (the cowl, pods' yellow and the whole upper spine: every yellow plate), `2048_ship_tech` 12.0
(the vents, the pod housings and the rear plate under the ring), `2048_ship_plastic` 7.3 (the dark side slopes and the intake
panels), `2048_ship_glass_dg` 0.8, `2048_ship_lights` 0.004. So **`2048_ship_glass_dg` is not the side panels**: sub 20 is 82
triangles in a box `x -1..1, y 1, z -4..0`, the canopy. The panels the brief called near-white are tech and paint. The lights draw
changes no pixel in ours (confidence 90, knockout).

**The tech and plastic fragment programs name `SpecScale`, not `ShipSpecularScale2048`** (`vita-gxp.py dump` of data2.psarc
`2048_Ship_TECH` `#21` and `2048_Ship_Plastic` `#20`: uniforms `ibl`, `probeOffsetAndDiffuse`, `liveLighting0specular`,
`liveLighting0diffuse`, `liveLighting0direction`, `SpecScale` at resource 20, `fogColour`; only the paint `#20` declares
`ShipSpecularScale2048`, resource 22, and `Refbrightness`). The exponent is `exp2(SpecScale * log2(R.L))` (tech `#21` lines
25-27, plastic `#20` lines 18-20). `SpecScale` is the material's own parameter `0x4232e459` ([rcsmaterial.md](../../../formats/rcsmaterial.md),
`SPEC_EXPONENT`), which `feisar2048/3` authors as **5.0 on tech and 10.0 on plastic** (`psp2_material_dump`), against the
circuit's 200. The lobe is `VC1 * T.a * liveLighting0specular * R.L^SpecScale * occlusion` (tech `#21` lines 41-43), added to
`albedo * light`; neither has a reflection term. Confidence 85 (two programs read in full, the uniform names and the authored
values agree).

Ours drew no lobe at all on tech and plastic: the specular arm was gated on the paint's row (`tint.x`). It now draws it with the
material's exponent (`vita_slots::vita_ship_paint_slots`, `tint.y`; no authored exponent, no lobe; `shade.wesl`, mode 41).

| Region (px box) | Original | main | branch | What the pair shows |
| --- | --- | --- | --- | --- |
| `empire-climb` rear plate `445-490 x 442-456` | 229,222,165 | 104,91,74 | 186,163,121 | the cream plate under the ring brightens to most of the way; the original is whiter |
| `empire-climb` spine `443-492 x 330-455` | 184,168,106 | 129,119,79 | 157,142,94 | brighter, still darker than the original |
| `empire-climb` pods `445-490 x 400-425` | 148,131,95 | 95,83,63 | 131,112,80 | closer |
| `empire-climb` intakes `400-442` / `508-540 x 435-468` | 136,94,72 / 142,92,68 | 66,59,53 / 59,55,49 | 78,69,58 / 72,66,56 | the specular adds grey, not the original's red |
| `mall` plate `445-490 x 442-456` | 95,83,71 | 83,74,63 | 83,74,63 | unchanged: the sun is off the mirror direction there, as in the original |

Hull box (`300-665 x 255-530`, mean grey error), main / branch: `empire-climb` 23.54 / **21.89** (bias +6.0,+5.3,+3.4 to
+1.9,+1.7,+1.2), `mall` 17.15 / **17.03**, `moa-therma` 23.73 / 23.73 (no mode 41). Every other of the 17 pairs is within 0.2 of
main (`2048-pickup-missile` 47.66 / 47.49, a different lap) or identical. The pair images: Empire Climb's plate, spine and pods
visibly brighten toward the original's cream-yellow; **the red intake glow is still missing on both circuits**, and the original's
side panels are still brighter than ours.

**What this does not explain, with the evidence read so far.**

- **The red intakes** (original `136,94,72` against ours `78,69,58`, excess R:G:B about 58:25:14 on Empire Climb and Mall alike).
  Not the sun lobe (it is neutral on these panels), not `Ship specular brightness`, not the vertex colour (a grey bake). The
  excess ratio is the engine light's `(3.0, 0.5, 0.1)`, but the same page's gain measurement says ours' lights already add 15 to
  20 percent too much on the road, so a weak light is not the cause either. The other candidate is the `2048_ship_lights` draw
  (sub 6, 140 triangles, box `x -2..2, y 0..1, z -4..2`, state 121, texture `colours_flashing_glow`): its fragment program `#20`
  outputs `Emissive_Texture` as the colour (unlit, `Bloom` and `fogColour` uniforms) and its vertex program takes `time` and
  `Speed_multiplier`, so it scrolls through the strip's columns; **ours draws it invisible** (knockout 0.004, and
  `OAG_ONLY_MATERIAL` shows nothing of it on the hull). Open: which strip column is red at the pair's tick, and why ours draws
  nothing. Read recipe: `psp2_material_dump data/art/published/Ships/feisar2048/3/ship.rcsmodel` for sub 6's uv range
  (`0.60-0.76 x 0.78-0.92`), `vita-gxp.py dump ...2048_Ship_Lights.rcsmaterial 19` for the vertex program's `time` use.
- **`Ship specular brightness` (3.0), superseded by "The intake draw" below**: the engine-parameter upload was read as writing `liveLighting0specular` straight from
  `Lighting.Sun specular colour` (`DAT_815d1390`, [lighting-schema.md](lighting-schema.md), "Environment_UploadLightingParams"); its
  slot table (`0xf`, `0x6c`..`0x6e`) has no brightness key. As a diagnostic only, three times the lobe turned Empire Climb's
  plate `212,207,164` (original `229,222,165`) and left the box at 21.88: it is **not applied** (a fit, and no uniform carries it).
  The whiter plate is the lobe's residual. Confidence 75 (one table).
- **Moa Therma's chrome-bright engine bay** (ours `125,133,146` on the pods, original `69,86,101`): this craft draws no mode 41,
  so none of this reaches it; it is on another family and stays open.

**Omega: checked, differs.** Omega's `diffuse_with_specular_from_alpha_n_vcol` hull takes its exponent from its own material
record (`+28 specular power`, [hull-tone.md](../ps4-omega-eu/hull-tone.md)), not an engine global, and mode 41 is never assigned on
a PS4 model, so this change does not reach it. Whether Omega ships the `2048_ship_lights` material: its 2048-era craft
(`Feisar2048\3`) re-ship the 2048 material names; the draw was not checked there.

### The ship lights scroll (2026-12-09, `2048-hull-panels`)

**`2048_ship_lights` is not the intakes' red.** Its programs (data2.psarc `2048_Ship_Lights`, vertex `#19`, fragment `#20`):
the fragment program outputs `Emissive_Texture^2` under fog (`mad pa2 = T * T - fog`, then a fog mix, `Bloom` unused in the
instructions), with no light term, so the draw is unlit. The vertex program adds `time * Speed_multiplier` to the coordinate's
`v` (`mul sa2.y = sa54.y * sa54.x`, `add pa8.y += sa2.y`, then `or o12, pa8`); the material authors `Speed_multiplier` 1.0
(hash `0x68292521`, the same hash HD's `emissive_bloom` and `emissive_lights` shapes scroll `v` by) and `time` 1.0. The sign is
the add's (confidence 70: the instruction is read, the unit of `time` is the engine clock as on HD). The picture
`colours_flashing_glow.gxt` is 16 x 16, opaque in alpha, with cyan, white, pink and dark-red columns.

Ours drew these submeshes lit by the sun and the engine light with no scroll, which is near black. They now take the existing
mechanisms: `vita_slots::is_vita_unlit_emissive` (no ambient, no sun) and a `vertex_scroll::SHAPES` row (`v` by
`Speed_multiplier`, family `2048_ship_lights`; `2048_Ship_Lights_Non_Flashy` is not read and not admitted). Test
`the_raced_2048_craft_scrolls_its_unlit_ship_lights` (ground truth; reverting either half gives 0 vertices). **The pixels barely
move**: with every other ship material skipped the lights draw changes about 140 pixels of the whole frame, none on the intake
panels, and the pair boxes stay 21.89 and 17.03. The three lights submeshes are small flashers (96, 140 and 106 triangles), not
the panels, so the intakes' red glow is **still unexplained**: not the sun lobe, not the vertex colour, not a weak engine light
(above) and not this draw. Candidates left: the plastic and tech lit light sum itself (the original sums the first six engine
lights per draw, [engine-light.md](engine-light.md)), or a draw not in the model (`2048_engine_additive`, the flare sprite).
Read recipe for the next step: render the pair with the original's six-light cap on the hull draws and compare the intake
excess R:G:B (58:25:14); or capture the original's draw list (`vita3k-capture.md`, "Which textures a frame binds") at the grid.

**Omega: checked, differs.** Omega ships `2048_Ship_Lights_2` and `2048_Ship_Lights_Non_Flashy_2` (data00, data05, data08), not the
unsuffixed names, and its programs are GCN; the family stem `2048_ship_lights` does not match them and nothing is wired there.

### The six-light cap does not make the intakes red (2026-12-09, `2048-hull-panels`)

Experiment (a scratch filter on the hull's light list, not kept): drop engine lights from the hull draws and re-score the posed
pairs. The original's per-draw rule keeps the first six candidates ([engine-light.md](engine-light.md), "The per-draw
selection"), so on a draw whose bound overlaps all eight grid lights it drops ours' slots 7 and 0 (the player's own, last in
the grid order). Hull box and intake means (R,G,B), original `empire-climb` intakes `136,94,72` / `142,92,68`, `mall` `105,70,58` /
`124,78,64`:

| Hull lights | `empire-climb` box | intakes | `mall` box | intakes |
| --- | --- | --- | --- | --- |
| all eight (today) | 21.89 | 78,69,58 / 72,66,56 | 17.03 | 56,50,45 / 55,47,42 |
| first six (drop 7 and 0) | 22.39 | 74,67,57 / 66,63,54 | 17.99 | 51,48,44 / 50,45,41 |
| the player's own only | 21.88 | 78,69,58 / 71,65,55 | 17.18 | 56,50,45 / 55,47,42 |
| none | 22.39 | 74,67,57 / 66,63,54 | 17.99 | 51,48,44 / 50,45,41 |

**The whole engine light moves the intakes by 4 to 6 levels, against the 55 to 70 the original shows**, and the cap can only
remove light, so it moves the boxes away from the original (+0.5 and +0.96). The cap is not wired on the hull (it is measured on
the road, where it matters, and wired there). The excess R:G:B (58:25:14, `1 : 0.43 : 0.24`) is also not the engine light's
`(3.0, 0.5, 0.1)` (`1 : 0.17 : 0.03`): it is orange, the sun-specular hue `(2.0, 1.27, 0.32)` or a red emissive. Confidence 85 (two
pairs, every variant read).

**What is left, and the capture that settles it.** A draw the model does not carry (the engine flare's sprite or
`2048_engine_additive`, both drawn by the engine from `EngineFlare.vex`, ours' flare is HD's inherited law), or a hull term the
programs read here do not show. Recipe: boot Vita3K on a private profile (load average under 20), stop at the Empire Climb grid,
and read the frame's draw list (`vita3k-capture.md`, "Which textures a frame binds"): the draws whose vertex range falls on the
intake panels (screen box `400-442 x 435-468`) and their programs' hashes against `seen_materials.py`'s method (the
`shaderlog` hashes matched against `.rcsmaterial` programs). One boot, about 1.5 h, needs a model no weaker than the one that
read the programs; the answer is a material name, then a program read.

### The intake draw: one capture at the Empire Climb grid (2026-12-09, `2048-hull-intake-capture`)

One RenderDoc capture of Vita3K at the Empire Climb grid (a 451 MB `.rdc`, frame 3902, the burst frame 19, boot 1 of 2, load 3.2;
recipe: [vita3k-capture.md](../../../reverse-engineering/vita3k-capture.md), "The intake draw under RenderDoc"). Pixel history on the
960 x 544 `R16G16B16A16_FLOAT` scene target at (420, 450) and six pixels around it, the scene, bloom and composite targets dumped.

**Falsifier written first:** the orange is a hull draw only if the scene target already holds it at the pixel and a passing draw
outside the known hull programs lifts it. **Result: the intake pixel is lit by an ordinary hull draw, not an extra one.** Event 2207
(762 indices, scene target) writes `(1.052, 0.705, 0.266)` over the road; the only later passing draw is a 32 x 32 additive glow
(`blend src-alpha, one`, `+0.09` red). The program is the hull's normal-mapped one: SPIR-V `391fcea82ed6...` (sha256 of the bytes
RenderDoc extracts), samplers `Diffuse_Texture` (512 x 512, the grey tech-panel sheet), `Normal_Map` (1024 x 1024), `occlusionMap`
(the 128 x 128 sun-occlusion atlas), and `SpecScale` 5.0 in its uniforms: **`2048_Ship_TECH`'s lit program**. Its guest GXP hash is
not recovered (the shader cache holds 869 programs; this SPIR-V variant, with the `f_mask` discard image, is in none of them, 284 of
961 draws of the frame are unmapped the same way). Mapped programs (`78e90e98f21f` is cache hash `27b499d3...`) draw the neighbouring
paint pixels, brown and dull. Neighbouring intake pixels are the normal-mapped relief: scene values from `0.08, 0.06, 0.02`
to `1.9, 1.27, 0.66` pixel to pixel, so the panel's mean is made of bright orange specular peaks. Confidence 85 (pixel history, the
program's samplers, the uniform).

**What the uniform says.** The hull programs keep their constants behind `renderFragInfo.buffer_addresses[0]`; RenderDoc's
buffer `gpuAddress` resolves the pointer into the 116 MB host buffer, and the 96 bytes are halves (the program unpacks `pa`/`sa` as
f16 pairs). Every hull draw read (tech 2207, 2134, plastic 2198 and 2253, paint 2224 `SpecScale` 10, 2129 and 2229 `SpecScale` 200):

| Uniform (halves) | Value | Is |
| --- | --- | --- |
| `liveLighting0direction` | `(0, 0.574, 0.819)` | the sun direction, equal to the file's |
| `liveLighting0diffuse` | `(3.0, 1.729, 0.977)` | the sun diffuse colour, equal to the file's, unscaled |
| `liveLighting0specular` | **`(6.0, 3.812, 0.965)`** | **3.0 x the file's `(2.0, 1.271, 0.322)`** on every hull program |
| `SpecScale` | 5.0 tech, 10.0 plastic, 200 paint | as read statically above |

`Lighting.Ship specular brightness` is 3.0 on Empire Climb and Mall, so the lobe's colour is the sun specular colour times the
brightness; the earlier reading that the upload copies `DAT_815d1390` raw and carries no brightness was the road's (the road's
programs were measured, the hull's were not). The upload for a ship draw therefore multiplies (a ship-draw override of the slot,
`DrawParams_OverrideSlot` is the candidate; not read here). Confidence 90 (seven draws, three programs, three components agree to
a half's resolution).

**Wired:** the mode-41 lobe (`shade.wesl`) takes `spec_params.x`, the circuit's brightness the probe row already carried; a file
with no key takes 1.0, so nothing outside 2048's hull moves. Hull box error (`compare-rerender-ours`, the 17 posed 2048 pairs, main
binary of 16:09 against this branch): Empire Climb 21.89 to 21.88, Mall 17.03 to 17.02, every other pair identical to two digits
(pickup-missile 47.49 both). Means (R,G,B):

| Box | Original | main | branch |
| --- | --- | --- | --- |
| EC intakes `400-442 x 435-468` | 136,94,72 | 78,69,58 | 101,89,70 |
| EC rear plate `445-490 x 442-456` | 229,222,165 | 186,163,121 | 212,207,164 |
| Mall intakes | 105,70,58 | 56,50,45 | 59,53,47 |
| Mall rear plate | 95,83,71 | 83,74,63 | 85,76,65 |

Quad (original | main | branch | 3 x diff): the rear plate whitens to the original's, the intakes redden partway; the original's
panels stay a saturated red and ours' a muted brown. The box error does not move because the sun lobe lights the relief's
peaks and the original's peaks are wider than ours'. **Not closed:** the intakes still miss `35, 5, 2` (orange, `1 : 0.14 : 0.06`), an
orange the sun lobe at brightness 3 cannot add without green. **Next read:** the same uniform record carries the engine lights
(the `VL` variants) only through other buffers; read the first six engine light records of event 2207 from the same capture
(`buffer_addresses` of the vertex stage, or the `lights` block of the program's reflection) and compare their sum on the panel with the
scene value `(1.052, 0.705, 0.266)`. The capture stays under the lane's scratch until the lead merges.

**Omega: checked, differs.** Omega's hull lobe colour is `Sun specular colour x Sun specular intensity` (`light.rs`) with its own
exponent per material; it has no `Ship specular brightness` key in the files read, and mode 41 is never assigned on a PS4 model.
Not measured on a PS4 draw (no memory readout of a live Omega uniform).

### The intake pixel decomposed, from the same capture (2026-12-09, `2048-hull-intake-capture`, no boot)

`DebugPixel` in `qrenderdoc` on event 2207 at (420, 450) replays the program and reproduces the scene value (`1.0605, 0.7114,
0.2681`; the trace is SSA temporaries, unnamed). Interpolants at the pixel: `VertexColour1` grey `0.804` (the baked occlusion at
this vertex, not the 0.43 tech mean), diffuse/normal uv `(0.2676, 0.223)`. The uniforms are the six `sa` vec4s of "The intake
draw": `ibl` (about `0.3` grey), sun diffuse `(3.0, 1.729, 0.977)`, sun specular times brightness `(6.0, 3.812, 0.965)`.
Solving the pixel as `a * diffuse + b * specular + c * ibl` (three channels, three unknowns, `ibl` taken grey `0.3`) gives
`a = 0.012`, **`b = 0.153`**, `c = 0.35`: the lobe weight (`VC1 * T.a * R.L^5 * occlusion`) is 0.15 and carries `0.92 of
1.06` red, `0.58 of 0.71` green, `0.15 of 0.27` blue; the sun diffuse carries `0.04` red; `c` matches the cube (0.3 to 0.37),
which leaves **no room for an engine-light term above about 0.03 of the red** (an engine light adds `(3.0, 0.5, 0.1)` per unit
weight). Confidence 70 (a three-unknown fit, no decoded instruction).

So the original's orange on the intake panels is the sun lobe at brightness 3 on the normal-mapped relief, not the engine
lights, an emissive or a second draw. On the pair frames the original's panel pixels are saturated (`172,87,54`, `149,68,40`),
ours' after the wiring are `72,66,51`, `68,55,38`: ours' lobe is weaker or sparser per pixel than 0.15. Not decided from one
pixel: ours' `R.L` from the mapped normal, `T.a` (the normal map's alpha as the gloss), and the occlusion texel against the
original's at the same pixel. **Next read (a capture-free one):** decode tech `#21`'s lobe instructions
(`vita-usse.py disasm`) at lines 25-27 and 41-43 against the trace's `(R.L)`, or render ours with the capture's exact hull
pose (`--place`) and read the same pixel's lobe weight; the capture frame is not the pair's frame (no shake patch), so pair pixels
cannot stand in for it.

### Tech `#21`'s lobe decoded line by line, and the pixel's terms (2026-12-09, `2048-hull-intake-capture`, no boot)

`vita-usse.py disasm` of `2048_Ship_TECH` `#21` (data2 patch), set against the `DebugPixel` trace of event 2207 (same capture):

| Lines | Instruction | Meaning |
| --- | --- | --- |
| 1-9 | `mad` of the interpolants with the Normal_Map texel, `rsq` | the perturbed normal `n`, normalised (tangent frame from the interpolants) |
| 15-18 | `pa12 * sa26.z`, `rsq`, `mul` | the view vector, renormalised (the scale cancels) |
| 19-21 | `dot(n, V)`, `sa26.x * that`, `mad` with `n`, minus `V` | the reflection vector `R = k * (n.V) n - V` |
| 22-24 | `dot(n, sa18)`, `dot(sa18, R)`, `max 0` | `N.L` and `R.L`, `sa18` the sun direction |
| 25-27 | `log2`, `* sa20.x`, `exp2` | `(R.L)^SpecScale`, `sa20.x` = `SpecScale` (5.0) |
| 28 | `mul` by `pa10.x` | **both** `N.L` and the lobe times the occlusion texel |
| 29-37 | six `mad` with `ibl`, `* sa12.y`, `+ sa16 * N.L * occ` | cube ambient times `probeOffsetAndDiffuse.y`, plus sun diffuse times `N.L * occ` |
| 38-40 | `VC1 * pa6.xyz * pa6.xyz * light` | albedo `VC1 * T^2`, times the light |
| 41-43 | `VC1 * pa6.w`, `* sa14.xyz`, `mad` with the lobe | **`VC1 * T.a * liveLighting0specular * lobe`**, added; `pa6.w` is the diffuse texel's alpha |

So the lobe has no half vector, no Fresnel and no mask other than `T.a` and the occlusion, and ours' law (`VC1 * T.a * sun_specular
* R.L^p * occ`, `shade.wesl`) is the same expression. The trace's texels at (420, 450): diffuse `(0.422, 0.419, 0.363, a 0.319)`,
Normal_Map `(0.497, 0.493, 1.0, 1.0)` (a flat normal here), `VC1` 0.804. With the fit's lobe weight 0.153, `occ * (R.L)^5 =
0.60`. Not decided: `k` of the reflection vector (`sa26.x`; the draws read carry 0, 0.125, 0.875 and 1.5 in the lane that could be it,
so it may not be that lane), and whether ours' `R` matches; the unperturbed `n` and `V` of the trace give `R.L` 0.85 (`k` = 2) or
0.79 (`k` = 0.875), `occ` then above 1, so the interpolant reading is not settled either. **Nothing is wired from this read**: the
law is already ours'. Confidence 85 for the line table (the listing), 40 for the `R` construction.

**Not done, with reasons:** no render of ours at the capture's hull pose (the pose of the capture is not read: the pair script's pose
read needs the guest's memory, which a wrapped game does not give, and the capture has no matrix of its own in a form our `--place`
takes without a transcription I could not check); that read is the next step: read event 2207's vertex-stage matrix block with
`rdc_ubo2.py`'s method (`GetConstantBlock(Vertex, ...)`) and feed it to ours' `--pose-from`, then compare ours' lobe weight at the same
pixel (about 1.5 h, sonnet is enough).

### The lobe's factors over the intake box, original against ours (2026-12-09, `2048-hull-intake-capture`, no boot)

**The capture's camera and hull are read from the vertex stage.** Event 2207's `renderVertInfo` pointer resolves (RenderDoc
`gpuAddress`) to 32-bit floats: rows 0-3 are the drawn hull's world matrix (scale 0.75, translation `(295.812, 8.226, 1223.098)`,
the pair's pose to within 0.1), rows 4-7 the view-projection (the `w` column gives the forward `(-0.0427, -0.2271, 0.9729)`, the `y`
scale a vertical fov of **60.001 degrees**, the eye `(296.21, 11.185, 1214.92)`: 2.96 up and 8.18 behind the hull, the close chase
rig of `vita-2048-pair.py`). Confidence 90 (the fov lands on 60 and the eye on the rig).

**The reflection is the standard one.** The trace's chain `log2 -> * 5 -> exp2` at (420, 450) gives `R.L = 0.8516`, `pow = 0.4483`;
and `(0.078, 0.976)` of the earlier read was the occlusion uv, not a normal. The trace's unit vectors are `V = (-0.082, 0.554, -0.829)` (to the eye), `R = (0.448, 0.266, 0.854)` and `n = normalise(R + V) = (0.408, 0.913, 0.027)`, which is what `R = 2 (n.V) n - V` needs, so
`k` is 2 and ours' `reflect(-to_eye, n_hull)` is the same construction (confidence 85). Lobe terms at (420, 450): `VC1` 0.804,
`T.a` 0.319, `pow` 0.448, occlusion 0.854, the colour before the fog blend is the lobe (0.588, 0.374, 0.095) plus the lit albedo; the
final adds `fogColour (0.165, 0.149, 0.137)` (uniform row 5) through `fog + w (c - fog)` (lines 44-45).

**Over 21 covered pixels of the box** (`DebugPixel` grid, x 404-436 step 8, y 438-462 step 6): `VC1` 0.57 to 0.80 (mean 0.72), occlusion
**0.81 to 0.88**, `R.L^5` **0.41 to 0.54** at all but three pixels (`R.L` 0.85 to 0.90: the panels' normals are close to the flat
normal), `T.a` 0.005 to 0.33 (the texture). The original's lobe factor `VC1 * pow * occ` is therefore nearly constant, about 0.27,
across the intake region, and the red comes from `T.a` times 3 times the sun colour.

**Ours over the same box, corrected** (a scratch build that writes a factor out as grey; the output of this target is `lit_linear` itself, with a soft
shoulder above about 0.8, so the values are raw, not `^2.2`: a first pass decoded them with the gamma and its numbers, `R.L` 0.54 and `R.L^5`
0.05, were wrong). Raw: `R.L` median 0.757 (10 to 90 percent: 0.51 to 1.0), `R.L^5` median 0.20 against the original's 0.45 (at 18 pixels, `R.L`
0.74 to 0.91); mask times rig 0.86 against the occlusion's 0.85 (equal). The original's normals over the box are `(0.42, 0.91, 0.03)` on the
top panel and `(0.8, 0.6, 0.01)` at its outer edge; ours' normal at the same screen pixels reads `x` 0 to 0.4, `y` 0.3 to 0.9 and **`z` -0.5 to 0**
(the original's `z` is 0.03), through an apparatus good to about 0.15 (its own `V` reads `(0.00, 0.67, -0.73)` against `(-0.08, 0.55, -0.83)`).
So ours' normal leans toward `-z` by up to 30 degrees where the original's is flat in `z`, which would take `R.L` from 0.85 to 0.75. **Not
attributable yet**: the same screen pixel is not the same surface point (ours' pose is 1.5 units and 2 degrees off, its camera is the spline's
chase), and ours' `n_hull` equals its geometric `n` there (no bump moved it), so the tangent frame is not what tilts it.

**Not wired, with the reason:** the law is the same expression; the factor that differs is an input (the mapped normal or
`to_eye`), and no decoded law says what it should be. A render of ours at the capture's pose cannot be pinned: `--pose-from`
refuses `--camera-pose`, and `--pose` plus `--camera-pose` carries only the spline attitude (the hull comes out pitched against
the original's level one). **Next (about 1 h, a code change, sonnet is enough):** let `--pose-from` take `--camera-pose` (today they conflict), so ours renders at the capture's exact hull matrix and camera; then print ours' `n`, `V`, `L` at the grid pixels (V and L already agree with the trace to 0.1) and compare per pixel with the grid in the capture (`n` from `normalise(R + V)`). If ours' `n` still leans to `-z`, the cause is the model's vertex normals or the world matrix's use, not a shading rule.

### Ours at the capture's pose and camera, normal by normal (2026-12-09, `2048-hull-intake-capture`, no boot)

`--pose-from` now takes `--camera-pose` (the camera replaces the trace row's), so ours is drawn at the capture's hull matrix and camera
(the matrix and the eye read from event 2207's vertex block; fov 60). The silhouettes agree to one pixel.

- **The original's normal is the vertex normal, turned and renormalised.** Event 2207's vertex buffer (stride 28: position `f32x3`, normal
  `snorm8x3` at 12, tangent `snorm8x4`, `VertexColour1` `unorm8x4`, `Uv1` `f16x2`; 422 vertices, 254 triangles) with the world matrix
  gives, at the pixel's front triangle, a normal that matches the trace's `normalise(R + V)` to cos 1.000 at 7 of 7 pixels. No normal-map
  perturbation (the texel is flat) and no extra transform.
- **Ours' vertex data is the same**: `feisar2048/3/ship.rcsmodel` submesh 17 (`2048_ship_tech`, 254 triangles, 422 vertices) has positions
  within `2e-7` and normals identical, vertex for vertex (max difference 0).
- **Ours' normal at those pixels is not**: across the intake box the median `z` of ours' interpolated normal is -0.2 where the model gives
  0.0 to 0.02 (cos median 0.92, 25th percentile 0.74), and `n_hull` equals the geometric `n` (no bump moves it). The vertex stage
  normalises (`mesh.wesl`: cofactor times the node matrix, then the model matrix, uniform scale 0.75) and the fragment stage normalises again.
- **Ruled out:** back-face culling (forcing `Face::Back` on every hull draw changes no pixel), the tangent frame, the vertex data, the
  normal transform.
- **Left:** which surface is front. At (422, 450) the model has three shells within 0.4 percent of the same depth: tech submesh 17's top face
  (depth 4.117), its underside (4.133, normal `-0.51, -0.86, -0.01`) and the plastic rear wall (4.140, normal `0.05, 0.02, -1.0`); the
  original's depth test is LessEqual on a `D32S8` target with no depth bias and culls back faces. Ours picks a different front surface at some
  pixels (the lean toward `-z` is the rear wall's normal mixed into a per-pixel pattern). **Next (about 1 h):** per-submesh knockout in ours at
  those pixels (which submesh is front), then ours' depth format, `biased_clip(..., in.depth_bias)` and draw order against the original's
  (`depth_bias` of the hull's draws, the order 2017 ... 2273 of the capture). Confidence 60 that this is the cause.

### Depth state and the reflection, ours against the capture (2026-12-09, `2048-hull-intake-capture`, no boot)

The original's hull draw (event 2207): back-face culled, depth test and write on, **LessEqual**, `D32S8`, no depth bias, viewport depth 0 to 1,
projection near 1.083 and far 20026 (read off the view-projection). Ours' hull: culled by the material's state bit, `Depth32Float`,
compare **Less** (`mesh_render.rs`, `Depth::Scene`), `depth_bias` 0 on the rcs path, near 1.0. Each readable difference was tried with
ours at the capture's pose and camera, the intake box's normal and reflection read out as above:

| Change in ours | Effect on the box |
| --- | --- |
| compare `Less` to `LessEqual` | none (every number identical to the digit) |
| `Face::Back` forced on every hull draw | none |
| plastic skipped (`OAG_SKIP_MATERIAL`) | none on the tech pixels |

So the front surface and the depth state are not the cause. **What is left, read with an apparatus good to about 0.1** (grey output of one
shader variable, calibrated with constants 0.25, 0.5, 0.75): over the box ours' `R.L` is **0.64** where the model's own `n`, the capture's
eye and the sun give **0.85** (tech submesh 17; paint 0.57 against 0.77, plastic 0.34 against 0.52), a factor of about 0.75 on every
submesh, and ours' own measured `n`, `V` and `L` at one pixel give `R.L` 0.83 against the 0.70 its shader reports. Those two do not
agree, which is the apparatus' limit, not a finding: the 8-bit grey output is too coarse for a vector quantity.
**Next (about 1.5 h, no boot):** capture ours with RenderDoc (`oag-game` is Vulkan; `renderdoccmd capture` on the weston display, the
same pose and camera flags) and run `DebugPixel` on its hull fragment at the same pixels: exact `n`, `to_eye`, `L`, `r`, `rdl` and the
lobe, against the original's trace values (`n` `0.416, 0.909, 0.017`, `V` `-0.082, 0.554, -0.829`, `R` `0.448, 0.266, 0.854`).

### The red is the engine flame draws, not the hull (2026-12-09, `2048-hull-intake-capture`, ours captured under RenderDoc)

**Ours under RenderDoc** (`renderdoccmd capture` of a windowed `oag-game` on the weston display, `--pose-from` plus `--camera-pose`
at the capture's matrix and camera, 1440 x 816 so pixels scale by 1.5): `PixelHistory` of ours' scene target at the grid pixels.
**Where the original's tech draw (event 2207) writes, ours' own scene value agrees**: 39 grid pixels, e.g. `(416, 454)` 1.13 against
1.16, `(422, 446)` 0.83 against 0.87, `(422, 450)` 1.14 against 1.30 (mean 0.35 against 0.43). So **the hull lobe, the brightness 3, the
normals and the depth state are right**; the earlier ratio of 0.75 came from the 8-bit grey readout.

**What differs is drawn after the hull.** At the original's red pixel (439, 450) the scene goes `0.195, 0.128, 0.043` (hull, event 2207) to
`1.574, 0.258, 0.043`: **eight additive draws add 1.38 red and 0.13 green** (events 4605, 4635, 4643, 4647 x3, blend `SrcAlpha, One`, the
shader outputs `0.17..0.75` red, `0.01..0.08` green, 0 blue: a ratio of the engine light colour, `(3.0, 0.5, 0.1)`). The program of
events 4600 to 4647 (12 draws, 180 to 864 indices each, textures 47199 (32 x 32) and 47201 (64 x 64)) is `0113e573ba50...`, whose SPIR-V
hash is the cache's `688cc8c7e9f9...`, whose guest program hash is **`2048_Engine_Additive.rcsmaterial` `#3` fragment** (found in the base
and both patches). Event 4605 (228 indices = the hull's own submesh 19, 76 triangles, `2048_engine_additive`) is a program variant of the
same material (`4f9a898d7de8`, not in the cache). Ours at the same pixel: the hull's bright value is overwritten by later hull
submeshes (final `0.23, 0.15, 0.05`) and the only blended draw after them (event 1574) outputs `0.049, 0.003, 0.0` at alpha 0.13, about a
fifteenth of the original's.

The intake panels' red (`192,92,60` on the plastic submesh 18's pixels, `237,116,66` at (439, 450); ours `73,68,53`) is therefore the
**engine additive draws of the eight craft over the hull**, in the original, with an intensity ours does not reach. Confidence 85
(pixel history on both sides, the program identified by hash).
**Next (about 1.5 h, no boot):** read `2048_Engine_Additive` `#3` and its vertex program (`vita-gxp.py dump`, `vita-usse.py disasm`) for what
the colour and the alpha are (a texel times a uniform, the 32 x 32 texture is not the picture: `SaveTexture` returned a blurred copy of
the scene, so it may be sampled with the screen coordinate), then ours' engine-additive path (`oag_mesh_render::mesh_render::encode`, `flame.wesl`,
`oag_fx` exhaust) at event 1574: what geometry the original draws (180 to 864 indices, 12 draws) that ours draws smaller. Owner of that
path: the lane that wired the flare (`flare-wire`); the engine additive lines are in `hull-colour.md`, "What is left, and the capture that
settles it".

### The engine additive draws: placement and what is still unread

Read off the two RenderDoc captures (original `title_frame3902.rdc` events 4600-4647, ours
`ours_frame10321.rdc`), 2026-12-09, one boot each (confidence 70).

- **Geometry.** The twelve draws are hull submesh 19 (event 4605, variant `4f9a898d7de8`) plus the
  eight `EngineFlare` shapes of `feisar2048/3` (one material, `2048_engine_additive`; 80, 288, 80,
  60, 60, 60, 128 and 256 triangles). Texture units: `flame_01` (32x32, a real texel) and
  `facing_gradient` (64x64, a real gradient). Blend `SrcAlpha, One`, depth write off.
- **Uniforms** (from the capture's fragment block): `Speed` 3.0 (`0x31182e0d`), `rgb_Scale` 10.0
  (`0x17d9b3d3`), `time` (`0x906b67ba`). At pixel (439,450) event 4643 outputs
  (0.753, 0.079, 0.000) with alpha 0.734, adding about +0.55 red where ours adds under 0.13.
- **Ours places the eight flare shapes wrongly.** `crates/livery/src/flare.rs` hangs every 2048
  shape at the `Engine Flare` locator, but the Vita build bakes each static shape at its node's
  bind matrix (`+0.52,-0.03,-5.34`, `0,-0.03,-5.29`, `0,0.59,-6.0` ...). Rendered with the
  capture's pose, ours' draws land at y 750-1218 px against the original's 429-517; moving each
  shape's origin to its bind translation puts ours' bounding boxes within 2 px of the original's
  on all six measured draws. (Patch kept in scratch, not committed: with the placement alone the
  Empire Climb intake box goes 101,89,70 -> 94.7,81.8,64.0 against the original 135.9,94.5,72.5,
  so it is no better until the program is wired.)
- **The program, closed (confidence 80; one capture, one pixel chain plus the USSE listing of
  `2048_engine_additive` #3).** `scroll = Speed * time`; `noise = flame_01(u, v + scroll).a`;
  `tap = flame_01(2u, 2v + noise).rgb` (HD's two taps exactly); `facing = normalize(n) . normalize(v)`;
  `alpha = facing_gradient(facing, facing).a`; `colour = tap^2 * rgb_Scale * vertexAlpha * alpha`, blended
  toward `fogColour` by a factor that is 0.9995 here. At event 4643, pixel (439,450): tap
  (0.3741, 0.1212, 0), alpha 0.7339, vertex alpha 0.7333 (`VertexColour1`'s `0xbb`), `rgb_Scale` 10,
  so red = 0.3741^2 * 10 * 0.7333 * 0.7339 = 0.753 against the captured 0.7529.
- **Wired.** `mesh::Flame::from_psp2_material` reads `Speed` and `rgb_Scale` off the material and
  `flare.rs` binds `facing_gradient` as the second picture; the vertex alpha rides the colour's
  alpha for the material; the draws cull back faces (capture: cull Back on event 4647, ours drew
  both sides, six pixel hits against the original's three); the shapes sit at their node binds.
  The fog blend is unwired (factor 0.9995 at this range).
- **Numbers** (intake box 400-442 x 435-468, mean RGB, original | before | after): Empire Climb
  135.9,94.5,72.5 | 101.0,89.0,69.6 | 113.1,88.9,68.3; Mall 104.7,70.1,58.4 | 58.6,52.5,47.2 |
  85.3,61.6,51.2. Hull-box error improves on all 17 posed pairs (mean 26.91 to 26.69; Empire
  Climb 21.88 to 21.21, Mall 17.02 to 16.46); the whole-frame grey error rises on Empire Climb
  (13.99 to 14.50) and falls on 16 others.
- **The spike shapes** were still short after that wiring (event 4635: ours' box y 434-463 against 438-473); see below.
- **Omega (the flame program):** checked, applies, not verified: Omega's flare goes through the same reader and
  `flare.rs` branch, so the program is wired for it when its material declares `Speed`,
  `rgb_Scale` and the gradient; no Omega draw was read.

### The spike shapes

Read off `title_frame3902.rdc` (original, Empire Climb grid, throttle at rest) by fitting each draw's matrix from its
vertex-shader input and output positions (the w row's norm is the shape's uniform scale times the hull's), 2026-12-10,
one frame of eight craft. Confidence 90 for the at-rest law on the captured craft, from the capture and the executable's
name strings together; nothing at thrust or boost was captured.

- **No flicker and no group scale on the captured craft.** All 24 spike draws (events 4227-4596 and 4631/4635/4639, 180
  indices each) carry the hull's own 0.7500 (0.7493 to 0.7504). A per-frame random factor on any of them would not give
  24 equal values. The `EF_Main` body draws (4643/4647) carry the body law instead: x, y at 0.75 and z at 0.1875, that is
  `lerp(0.25, 1.5, 0)` on z, the same rest scale HD has.
- **No per-draw alpha term either.** The same 24 draws' fragment constants (read through `renderFragInfo`'s
  `buffer_addresses`) are equal: `time` 56.9327, `Speed` 3.0, `rgb_Scale` 10.0 and the fog colour. The one word that
  differs is the alignment gap before the fog colour. What moves on these shapes is the noise tap scrolling with `time`.
- **Why: the names.** The eboot (`patch-v104/eboot.elf`) holds `ef_Spikes1Shape` to `ef_Spikes3Shape`,
  `ef_SpikesLeftShape`, `ef_SpikesRightShape` and no `ef_SpikesShape<N>`. Every native craft (`Ships\<team>2048\<n>`)
  names its three spikes `ef_SpikesShape1..3` (census of every `EngineFlare.vex` in the base and patch archives; the
  re-shipped `hdships\` roster uses the bound spelling except `Feisar_c1`/`Feisar_n1`). So the lookup never finds them
  and they are drawn at their node's matrix, HD's Feisar Fury case.
- **Ours had two faults.** The loader read no node tree for the Vita container, so `ef_SpikesShape<N>` was never split
  out of `EF_Main` and took its 0.25 z scale at rest, and bound spikes were all treated as unbound. Both are fixed:
  `oag_2048`'s flare names the alternate spelling, and the tree is read for both containers.
- **After, same capture pose (`ours_frame7094.rdc`):** spike boxes (960x544) against the original's, x then y:

  | Original event | Original | Ours before | Ours after |
  | --- | --- | --- | --- |
  | 4631 | 520-549, 437-478 | 518-546, 440-461 | 520-549, 437-478 |
  | 4635 | 415-450, 438-473 | 416-449, 434-463 | 414-449, 438-473 |
  | 4639 | 433-442, 441-450 | 433-442, 443-450 | 433-442, 441-450 |

  Posed pairs, intake box 400-442 x 435-468 mean RGB (original | before | after): Empire Climb 135.9,94.5,72.5 |
  113.1,88.9,68.3 | 115.1,89.3,68.3; Mall 104.7,70.1,58.4 | 85.3,61.6,51.2 | 89.4,62.7,51.2. The intakes still
  miss red.
- **Bound shapes are inherited from HD.** `ef_Spikes<N>Shape` take `lerp(1, 1.5, s) + lerp(1, 2.0, b)` times a draw in
  0.65-0.85. 2048's executable registers the same tuning keys at the same block offsets (`+0x42c` to `+0x438`, at
  `0x81299f92` on) and its `Ships\ShipEffectsTweaks.txt` holds the same values, but the Vita code that applies them was
  not read, and no 2048 frame of a bound craft was captured. Before this change ours drew the HD roster's main spikes on
  2048 and Omega static at the hull's scale (the empty tree read every slot as unbound); they now grow 1.3 to 1.7 times
  at rest and flicker.
- **The three `EF_Boost` shapes at rest:** drawn flat (z scaled to 0) and measured to add nothing to the intakes; see
  "The boost sheets add no pixel to the intakes" below.
- **Omega: ported.** Its `eboot.bin` holds the same bound names, its files spell the same two ways and read through the
  same loader branch, so it had the same two faults; `an_omega_craft_takes_the_same_two_spike_laws`
  (`hd_flare_spike_names_ground_truth.rs`) covers both laws. No Omega draw was read.
- **Which files fall where** (census of every `EngineFlare.vex`, by directory under `art/published`):

  | Group | 2048 | Omega |
  | --- | --- | --- |
  | Unbound `ef_SpikesShape<N>`, static at hull scale | `Ships/{ag_systems,auricom,feisar,piranha,qirex}2048/1-4`, `hdships/Feisar_c1`, `Feisar_n1` (22) | the same 22 and `Ships/vr_2048/1-4` (26) |
  | Bound `ef_Spikes<N>Shape`, HD's law, inherited | every other `hdships/` directory, Zone and Detonator included (36) | the same 36 and `hdships/{Detonator_VR,Tigron,Tigron_X,VR_Fury,VR_Fury_n1,VR_HD,Zone_VR}` (43) |

  Omega, unbound spelling: ported (`feisar_c1` in the test). Omega, bound spelling: ported (`Qirex` in the test),
  inherited from HD.

### The boost sheets add no pixel to the intakes (2026-12-12, `2048-boost-sheets`)

**Claim tested:** the three `EF_Boost` shapes, drawn at rest as flat sheets, carry a measurable share of the red at the
intakes, so ours (which draws them only once the boost blend rises) misses part of the red. **False: zero pixels, confidence
85** (two captures of one boot, one pose each; the mechanism is depth, below).

Method. Two fresh RenderDoc captures of Vita3K (`renderdoccmd capture -w`, the recipe of `docs/reverse-engineering/vita3k-capture.md`,
"The intake draw under RenderDoc"), Empire Climb, the player's craft at rest, one boot: the settled grid (frame 6410) and the
race a few seconds later (frame 8849, a different camera and craft pose). In each the craft's flare group is eight draws in
this order: three `EF_Boost` shapes (240, 864, 240 indices), three spikes (180 each), the `EF_Main` body (384, 768). The
sheets are the first three. In `qrenderdoc --ui-python` `PixelHistory` on the 960 x 544 `R16G16B16A16_FLOAT` scene target
lists every draw that touched a pixel with its pass/fail flags. Falsifier written before the capture: the sheets count as
non-zero if any pixel of the intake box has a sheet write that passes and survives later draws above 1/255 in R.

| Capture | Intake box (960 x 544) | Sheet footprint overlapping it | Pixels read | Sheet writes that passed |
| --- | --- | --- | --- | --- |
| frame 6410 (grid) | 413-455 x 431-465 | x 448-465, y 447-465 (events 4631, 4635) | 360 (full res, x 440-457, y 446-465) | 0 of 223 (139 depth-test failed, 84 back-face culled) |
| frame 8849 (race) | 406-448 x 418-451 | x 442-459, y 433-452 (events 2294, 2298) | 242 (full res, x 440-450, y 432-453) | 0 of 186 (116 depth-test failed, 70 back-face culled) |

Each box is the earlier lane's 42 x 33 intake box (400-442 x 435-468) moved with the craft: the sheet's left edge sits 6 px
inside the box's right edge in the lane's own capture, and the boxes above keep that offset (13 and -6 px in x against the
old frame; the camera is not at the old frame's settle point). The third sheet (4639 / 2302, x 518-542) lies right of the
craft's centre line and outside both boxes; a 72-pixel read of it (frame 8849, x 518-535, step 2) also found every write
depth-test failed. In the same reads other draws pass (event 4617 / 801, an earlier draw that is not one of the flare group's eight, probably the hull; the spikes; the `EF_Main` body), so
the instrument sees a pass when there is one.

Why (a reading of the flags, not a separate measurement): the sheets fail the depth test against what was drawn before them (event 4617 / 801 passes at the same pixels), so they never reach the scene target there; the sheets that face the other way are culled. The upper bound from the
sheets' screen footprint alone (the earlier capture's post-vertex-shader positions, convex hull of the vertices) was 50 of
1,386 box pixels, at most about 4 of the 21 R of the intake gap, and the pixel history shows the real value is 0.

Consequence: nothing is wired. The intake red gap (Empire Climb 115,89,68 against 136,94,72; Mall 89,63,51 against
105,70,58) is not closed by drawing the `EF_Boost` sheets at rest, and ours drawing them at zero blend is the same picture as
the original's in the intake box. The remaining red is not a flare shape on 2048's grid.

**Omega: checked, applies, not wired (nothing to wire).** Every Omega `engineflare.vex` under `hdships` hangs an `EF_Boost`
group except `Harimau` (as on 2048), with `ef_BoostLeftShape`, `ef_BoostRightShape` and `ef_DiamondsShape` (some also
`ef_SpikesLeftShape`/`ef_SpikesRightShape`); `Zone` carries `ef_DiamondsShape` alone; `ag_systems` and `mirage` carry no
Diamonds; census test `every_omega_flare_hangs_ef_boost_with_the_named_shapes`
(`crates/raceplay/tests/hd_flare_spike_names_ground_truth.rs`). Omega re-cooks the models, but the tree is the same. No
Omega draw was read, so whether Omega's own draws are occluded the same way is unmeasured.

### The HD-lineage hull (2026-12-17)

The teams the DLC brings (`data/art/published/hdships/<Team>/ship.rcsmodel`; the craft of every DLC1 grid pair) do not carry
the `2048_ship_*` files but HD's ship materials recompiled for the Vita. On Feisar: `Diffuse_With_Specular_From_Alpha_N_Vcol` (the
paint, 3,005 triangles), `Diffuse_Vcol` (the rest of the hull and the engine, 18,953), then glass, emissive bloom and
alpha parts. Ours drew the first two as plain lit pictures: no occlusion colour, no normal map, no reflection, and a lobe at the
generic exponent.

| File stem | Occlusion colour | Normal map | Reflection | Lobe exponent |
| --- | --- | --- | --- | --- |
| `2048_ship_paint_shiny_final` | yes | yes | yes | the circuit's (`ShipSpecularScale2048`) |
| `2048_ship_paint_shiny` | yes | yes | yes | the material's `SpecScale` |
| `diffuse_with_specular_from_alpha_n_vcol` | yes | yes | yes | the material's `SpecScale` (Feisar 235) |
| `diffuse_with_specular_from_alpha_n` | no (declares none) | yes | yes | the material's `SpecScale` |
| `2048_ship_tech`, `2048_ship_plastic` | yes | tech only | no | the material's `SpecScale` |
| `diffuse_vcol` | yes | no | no | none: no specular uniform |

The race's lit fragment program of `..._n_vcol` is paint `#20`'s law with `SpecScale` in place of `ShipSpecularScale2048`:
`VC1 * T^2 * light + VC1 * T.a * liveLighting0specular * occ * (R.L)^SpecScale + reflection * Refbrightness * T.a`. `2048_ship_paint_shiny`'s
last program is instruction for instruction the same, and `..._from_alpha_n` is it without the colour. Read with
`scripts/vita-usse.py disasm`; that the race draws these programs is from Vita3K's shader logs, which hold their hashes. Confidence 85.
The multiplier of line 55 is the uniform `Refbrightness` (`sa12.x`). The material authors the same parameter (`0xab31c2b1`, Feisar 0.2), but
`Craft_DrawWithTechnique_q` (`0x813bfe54`) overrides its slot `0x6d` per draw from `EnvInfo +0x44c`, the circuit's `Ship reflect brightness`
(80). One craft differs: where the byte `0x815d7f59 + craft * 0x250` is set, slot `0x6e` takes `+0x454` (`Chrome ship specular
power`, 15 on Ubermall) and `0x6d` takes `+0x44c * +0x458` (`Chrome ship reflect scale`). `FUN_812c9a00`, the ship's model loader, writes that byte as
`skin == 2`, the chrome livery `Unlock_Chrome_Skins` gives (85); ours does not draw the chrome terms.

**`2048_ship_paint_matt` is not unlit in a race.** The race program of v1.04's file and `detonator_diffuse_vcol`'s are the same program as
`diffuse_vcol`'s (shader census key `6a5fc5248fbf0b28`: `ibl`, `liveLighting0diffuse`, `occlusionMap`), 456 chunks of the craft against `diffuse_vcol`'s 108; the
"unlit" row of "The families read" is the base file's. Every fragment program's primary code words agree between the three files, in all
five `ibl` variants and all three archive copies (`data`, `data1`, `data2`; secondary code not compared). Confidence 90. Wired
2026-12-17 as the dull row (`hull_program`, `VITA_FAMILIES`). No race pair holds a craft that carries either file, so the 17 race pairs do
not move. The Zone craft does: its two engine struts, which the original draws dark, no longer light up (`zone-altima-z0`,
mean grey 23.45 to 23.40). The six Vineta K Zone pairs rise by at most 0.036, where the whole frame, hull included, is already
too dark in ours. **Omega: checked, differs**: its reader decides off the program's own shape
(`omega_vertex_colour_factor_ground_truth.rs` lists both files).

Two circuits carry a ship material: Sol 2's flying taxis and one moving part of Chenghou Project use `diffuse_with_specular_from_alpha_n`. They take the gloss
lane and the normal map like a hull, but no probe row is bound for scenery, so they draw no reflection.

Wired: `hull_program` (`psp2/vita_slots.rs`), `VITA_FAMILIES` and the `Normal_Map` row of `psp2/normal_map.rs`.
Tests: `psp2_hull_vertex_colour_ground_truth::the_hd_lineage_hull_draws_its_own_programs`,
`psp2_hull_vertex_colour_ground_truth::the_matt_paint_and_the_detonator_hull_are_the_dull_program`,
`vita_hull_albedo_lit_path::an_hd_lineage_paint_takes_its_own_exponent_and_its_gloss_from_the_alpha`.

### The gloss was the red lane (2026-12-17)

`T.a` scales both the lobe and the reflection. Ours' slot word chooses which lane of the picture the shader sees as `texel.a`, and a
zero word is **red**; on 2048 only an alpha-tested or blended material was given the alpha lane
(`vita_alpha_lane_slots`), and a hull is opaque. So every mode-41 hull's gloss was its paint's red channel: high on yellow and
white, near nothing on teal. Feisar's `FeisarHD_Skin_1024.gxt` has a mean alpha of 0.23, and 0.30 on its yellow where red is about 0.7.
This is why the reflection of "The reflection row" alone washed yellow paint to white, on this hull and on `feisar2048`. The
hull slots now carry `slots::DEFAULT` (the alpha lane). Confidence 95 (the program's `pa6.www`, and the pairs below).

### The reflection row (2026-12-17)

Each craft's reflection is one `64x32` row of a `64x256` atlas, drawn every frame:

| Step | Read | Confidence |
| --- | --- | --- |
| Target and images | `ProbeReflection_CreateAtlas` (`0x8103455c`) makes both colour surface and texture with gamma mode 0: nothing is sRGB decoded or encoded | 85 |
| Blend | `ProbeReflection_DrawRow` (`0x81034866`, `(row, {weights[4], textures[4]})`): a quad from NDC `y = 1 - row/4` to `1 - row/4 - 1/4`, `v` 0 at its top, through `wo_blendprobe_fp`, the plain sum of the four samples by `blendweights` | 85 |
| Weights | `LightProbes_UpdateSlots` (`0x8102068c`) writes `(1-w)(1-tA)`, `(1-w) tA`, `w (1-tB)`, `w tB` beside the images of `A0`, `A1`, `B0`, `B1` (`t`, `w` as "The `ibl` writer") | 85 |
| Lookup | `_n_vcol` `#24`'s literals: `u = 0.75 + R.z/4` for `R.x > 0`, else `0.25 - R.z/4`; `v = (R.y + 1)/16 + row/8`, which is **`0.5 + 0.5 R.y`** of the row. HD's own hull reads `0.5 - 0.5 R.y` | 85 |

The direction of `v` and the raw texel have an independent check in the data: a node's image and its six-colour cube describe the same
surroundings. Over three circuits the image's `+Y` side correlates 0.93 to 0.97 with `ibl` `+Y` under `v = 0.5 + 0.5 R.y` and -0.09 to 0.32 under the
other, and the raw texels stand at 0.93 to 1.13 of the cube's level where a 2.2 decode leaves 0.16 to 0.47
(`sh_probes_ground_truth::a_2048_reflection_image_is_raw_and_up_is_its_last_row`).

Ours uploaded the single nearest node's image, decoded as sRGB and upside down. It now blends the four
(`Psp2Probes::taps`, `oag_raceplay::sh_probes`), raw, and stores the row bottom up so HD's lookup serves both.

**The grid pairs, hull box** (x300-665 y255-530 of 960x544: its share of the frame's mean grey error, and ours less theirs):

| Pair | Before | Programs and colour | Plus row and gloss |
| --- | --- | --- | --- |
| `2048-pickup-missile` | 9.57 / -17.91 | 9.57 / -17.91 | 9.35 / -15.03 |
| `amphiseum` | 2.08 / +0.24 | 1.96 / -1.51 | 1.70 / +1.74 |
| `anulpha-pass` | 3.59 / +5.95 | 3.32 / +1.16 | 3.29 / +1.74 |
| `chenghou-project` | 2.32 / -1.83 | 1.88 / -4.89 | 1.50 / -1.24 |
| `dlc-vineta-k` | 1.91 / -3.98 | 1.90 / -4.51 | 1.64 / -1.88 |
| `dlc-vineta-k-speed-pad` | 2.32 / -8.98 | 2.35 / -9.41 | 2.25 / -8.36 |
| `empire-climb` | 4.14 / +4.27 | 4.14 / +4.27 | 3.97 / +3.64 |
| `mall` | 3.38 / -2.77 | 3.38 / -2.77 | 3.02 / +0.13 |
| `mall-speed-pad` | 5.37 / +9.31 | 5.37 / +9.31 | 5.18 / +11.24 |
| `metropia` | 1.94 / +1.90 | 1.53 / -1.17 | 1.31 / +1.30 |
| `moa-therma` | 2.76 / +7.46 | 2.01 / +2.22 | 1.85 / +1.67 |
| `modesto-heights` | 3.73 / -8.92 | 3.71 / -11.46 | 3.46 / -9.27 |
| `sebenco-climb` | 3.64 / +1.34 | 3.38 / -5.16 | 3.17 / -1.42 |
| `sol-2` | 2.12 / -4.02 | 2.14 / -6.60 | 1.92 / -5.31 |
| `talons-junction` | 4.18 / +14.17 | 3.27 / +7.94 | 3.37 / +8.61 |
| `tech-de-ra` | 2.39 / +0.23 | 2.05 / -2.60 | 2.00 / -0.75 |
| `ubermall` | 3.69 / +8.31 | 2.91 / +0.42 | 2.82 / +2.50 |

`feisar2048` (Mall, Empire Climb) moves on the row and the gloss alone. The native and HD-lineage Zone pairs do not move: a Zone hull has its
own programs. What is left in the box on the HD hull, seen on the images: the engine light's range wanders from frame to frame
(`engine-light.md`), so the blue engine bay is lit in one picture of a pair and dark in the other, both ways round; the
canopy glass; the orange strip on the wing tip, darker in the original. Nothing was fitted.

**The amplitude has its own check in the pairs.** Rendering each pair with the reflection at 0 and fitting `theirs = zero + c * (ours - zero)`
over the hull box gives the share of the circuit's `Ship reflect brightness` the original shows: `c` is 0.77 to 1.52 on 12 of 14 pairs, median 1.1, on
circuits that author 1.0, 1.5, 1.7 and 2.0. The material's 0.2 would give 0.1 to 0.2. The two outside are Anulpha Pass (1.8) and Talons
Junction (negative), where the reflection touches a quarter of the pixels of the others and the engine light differs. Without the reflection the 17 race pairs' mean grey sum rises by 4.45.
With the red lane still in place the same fit gave 0.16 to 1.0, which is what pointed at `T.a`. The fit is a check; nothing is set from it.

**Not confirmed live.** Two Vita3K boots stalled on the publisher card, so the atlas row and `Refbrightness` were not read off a
running frame. The recipe is `docs/reverse-engineering/vita3k-capture.md`, "The intake draw under RenderDoc", on the Vineta K DLC
event: read the 64x256 atlas and the `sa` words of the `_n_vcol` draw.

**Omega: checked, differs.** Its hull takes nine-term SH and sRGB-typed texels, and its builder already gives every material
the alpha lane and reads the occlusion colour by program, so none of the four faults above exists there; `vita_ship_paint_slots`
returns nothing on a PS4 model. **HD: checked, differs** in the row's direction and the sRGB decode (its own microcode, "Hull
brightness" of [hd-ship-materials.md](../../../rendering/hd-ship-materials.md)).

### The probes on Omega, and the names

**Omega: checked, differs.** Omega's `eboot.bin` (1.07 patch) names only `%s\%strack%s.shprobes` (and keeps the
`wo_blendprobe` and `probeOffsetAndDiffuse` strings); no archive of the base package or the patch ships a `.probes`
([hd-probes.md](../../../formats/hd-probes.md), "Cross-title"). Its hull ambient is nine-term SH from `track.shprobes`
([hull-tone.md](../ps4-omega-eu/hull-tone.md), "The probe file"): same role, a different file and law.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812f3766` | `DrawParams_OverrideSlot` | 80 |
| `0x81020258` | `LightProbes_Construct` | 75 |
| `0x8102061c` | `LightProbes_LoadFile` | 85 |
| `0x8102040c` | `LightProbes_Parse` | 85 |
| `0x81020322` | `LightProbes_ResetSlots` | 75 |
| `0x8102064c` | `LightProbes_AllocSlot` | 85 |
| `0x81020676` | `LightProbes_FreeSlot` | 85 |
| `0x81020680` | `LightProbes_SetSlotPosition` | 80 |
| `0x8102068c` | `LightProbes_UpdateSlots` | 85 |
| `0x81020dbe` | `LightProbes_SlotCube` | 90 |
| `0x8102d404` | `ModelInstance_UpdateBounds` | 65 |
| `0x8102d6d2` | `ModelInstance_UpdateAll` | 70 |
| `0x8102ed36` | `Model_ComputeBoundingSphere` | 60 |
| `0x8103455c` | `ProbeReflection_CreateAtlas` | 75 |
| `0x81034bd6` | `ProbeReflection_AtlasTexture` | 85 |
| `0x81034866` | `ProbeReflection_DrawRow` | 85 |
| `0x8151c580` | `g_light_probes` (data) | 90 |
| `0x8151961c` | `g_light_probe_scale` (data) | 85 |
| `0x816adf6c` | `g_probe_reflection_atlas` (data) | 80 |

## The engine light on the grid

With the colour wired, the rear plate is still red in ours (`+13 / +29 / +27`: theirs greener and bluer) and is dark grey
(`+54 / +45 / +38`) with the engine light switched off. The original's plate is neutral grey. 2048's engine light is the
`(3.0, 0.5, 0.1)` colour at range 30 ([engine-light.md](engine-light.md), confidence 70 for which flag selects it), and
the plate is the surface nearest its anchor. So the original's grid plate either does not receive that light at that
strength or receives a higher neutral ambient (the cube) that hides it. Not settled; the cube's values decide it.

## Lineage

- **Omega: ported.** Omega's PS4 hull path already multiplies `VertexColour1` (`psp2::hull_colour`, `input_is_factor`, `hull-tone.md`),
  with its own census; its 2048-era craft (`Feisar2048\3`) take the same path. The Vita side now has the same behaviour, keyed
  by family because the GXP operands are read here by hand, not by a decoder.
- **The decoded hull texel (2026-12-09): checked, differs in curve, same role.** 2048's race hull programs square the
  texel (`VC1 * T^2`, "The race draws the patch's programs"), which ours' 2048 `decode` is. Omega's texels are sRGB-typed
  and its scene decodes every texel with the sRGB curve (`srgb_texels`, [hd-track-tone.md](../../../rendering/hd-track-tone.md),
  "Omega's texels decode with the sRGB curve"), its hull included; mode 41 is never assigned on a PS4 model
  (`vita_ship_paint_slots` returns nothing there), so the change does not reach Omega.
- **Omega's ambient cube: checked, differs.** Omega's race hull reads `shCoeffs` (nine-term SH from `track.shprobes`); 2048's
  reads `ibl` (six colours) and a reflection, both from the circuit's `track.probes` ("The `ibl` writer" above). Same role,
  a different uniform and a different source.
