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
| Is `.probes` the hull's light? | **No.** `track.probes` is read beside `track.pvs` by one loader (`FUN_81030dde`, `0x81030dde`, formats `%s\%strack%s.probes` and the Zone `...trackZonek%s.probes` beside `...track%s.pvs`) and its records are polylines of `vec4` positions (Empire Climb: 2,606 records of 1,112 bytes, floats 0 to 63 of the first record are positions `(x, y, z, 0)`), a visibility sample set. It carries no colour | 75 |
| What lights the paint past `constantAmbientColour + sun * N.L`? | **An ambient cube and a sky reflection, in the race variants** (below). Their inputs are the engine's `ibl` uniform array (6 `vec3`) and `probeOffsetAndDiffuse`; their producer is **not read** | 80 that the variants carry these terms, 0 for the values |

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
| `2048_ship_paint_matt` | `#3`, `#5`, `#13`, `#14`, ... (declare no `liveLighting*`) | **unlit**: `pa0 * pa4 * pa2`, texel squared times VC1, no light. Not admitted: ours draws it lit, and which craft use it is not wired here |
| `2048_engine_additive` | not read | alpha 96, not a hull |

Only the first three are wired (`hull_colour::VITA_FAMILIES`). `2048_ship_lights` and `2048_ship_glass_dg` carry no
`VertexColour1`.

## What is still unread: the race variants' light

The race hull does not draw `#3`/`#5`. Programs `#13` and later of each family declare `ibl` (an array of six `vec3`),
`probeOffsetAndDiffuse` (`vec2`), `Refbrightness`, `paraboloidReflectionTex` and, from `#17`, `occlusionMap`; the engine's
technique names are `DirectionalIBL[Occlusion][VL1|2|4|6]` (`0x81418cd4` and copies). Paint `#13`, read in full:

```text
n     = normalise(Normal_Map-perturbed normal)
cube  = max(n, 0)^2 . {ibl0, ibl2 + ibl3, ibl4}  +  max(-n, 0)^2 . {ibl1, ibl3, ibl5}   (an axis ambient cube; the secondary
        program pre-adds ibl2 + ibl3 for the +Y face, `add sa4.xyz, sa4.xyz, sa6.xyz`)
light = cube * probeOffsetAndDiffuse.y  +  liveLighting0diffuse * N.L * probeOffsetAndDiffuse.x      (lines 34-41, ordering read, axis names inferred)
out   = VC1 * T^2 * light  +  VC1 * liveLighting0specular * T.a * pow(R.L, ShipSpecularScale2048)
        +  sky(paraboloidReflectionTex, reflection vector) * Refbrightness * T.a                      (lines 25-31, 46-48)
```

Confidence 70 for the shape (the ambient-cube accumulation, the sun term and the reflection are all on screen in the
listing; which `ibl` index is which face is inferred from the `n^2` squaring pairs, not proved). The engine registers
the uniforms in `Render_RegisterEngineParams` (`0x8101d068`, [lighting-schema.md](lighting-schema.md)): `ibl` is slot `0x24`
(registration at `0x8101dc76`, count 6), `probeOffsetAndDiffuse` slot `0x6b` (`0x8101e342`), `Refbrightness` `0x6d`. **The
writer of slot `0x24` is not found** (28 `movs r1, #0x24` sites in the image, none read). The envsettings has no key of
that shape (`Lighting.Constant ambient colour`, `Sky brightness 1.4`, `Ship reflect brightness 1.5`, `Ship diffuse
brightness 1.2` on Empire Climb); candidates for the cube's source are the sky paraboloid
(`skyParaboloid.gxt`, 64x32-class) filtered on the CPU, or the constant ambient.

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
  pointer, reads the entry's value pointer and the 6 halves/floats behind it). The walk part ran; **every one of about fourteen
  boots on this machine froze on the title or on the Game Mode grid** (frames identical, taps ignored; load average 5 to 60), the
  documented guest hang (`docs/reverse-engineering/vita3k-capture.md`), at a rate far above that page's one in two. So the six
  colours and `probeOffsetAndDiffuse` are **not read**, and nothing of the cube is wired.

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
- **Omega's ambient cube: checked, differs.** Omega's race hull reads `shCoeffs` (nine-term SH from `track.shprobes`); 2048's
  reads `ibl` (six colours) and a paraboloid sky. Same role, a different uniform and a different source.
