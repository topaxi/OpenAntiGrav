# An HD-lineage circuit's Zone surface takes half the stage ambient and no sun

Addresses in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base
`0x81000000`. Read statically on 2026-12-22 and checked against six Vita3K frames of
Vineta K, in display values only: the scene target was not read back. No live breakpoint.

## The frame's write (`0x8101bc7a`, confidence 85)

In the render function at `0x8101bc7a`, when the race is in the Zone family
(`0x816a4d80` set: modes 6, 13, 14, 21) and the circuit has no environment tree of its own
(`0x816a4d84` clear):

```c
DAT_815d13e0 = DAT_815d3240 * 0.5;   // Lighting.Constant ambient colour, constant 0.5 quad
```

- `0x815d3240` is the stage's `Lighting.Constant Ambient Colour` (stage record `0x8151a048`,
  stride `0x240`), lerped across a stage change by `Zone_BlendStageWipe` (`0x8102865c`).
- `0x815d13e0` is what `Environment_UploadLightingParams` (`0x81018792`) converts to half
  floats, with no scale, and sets as parameter slot 9, `constantAmbientColour`
  (`Render_RegisterEngineParams`, `0x8101d068`).
- The same block writes the stage's fog colour and density and its sun colour into the
  frame's lighting globals.

## The programs (confidence 80)

DLC1 Vineta K's Zone variants (read on `diffuse_normal_specular_emmissive.rcsmaterial` with
`scripts/vita-usse.py`):

| Programs | Output before fog |
| --- | --- |
| #33, #64 | `(anisoLookup(abs(N.V)) + zoneEffectInner) * constantAmbientColour` |
| #38, #68 | `(zoneTex * zoneEffect + rim) * constantAmbientColour + glow` |
| #35, #40, #66, #70 | their Inner/Outer transition twins |

None declares a light direction, a sun colour or a specular term. So the sun the stage writes
into the frame does not reach these surfaces, and `constantAmbientColour` scales the whole
surface.

### Which chunk takes which (confidence 90)

A material's technique table names both shapes. A record is `(vertex class, technique, ?, ?, vertex
pointer, fragment pointer)`, both hashes `crc32` of the string; all 84 records of each of four Vineta K
materials land on programs, and every program in the file is used.

| Technique | Fragment (`diffuse_normal_specular_emmissive`) | Zone textures it declares |
| --- | --- | --- |
| `ZoneDirectional` | #33, #64 | none but the rim lookup: flat, no glow |
| `ZoneDirectionalTrack` | #38, #68 | `zoneTexInner`, `zoneTexInnerNearest`: art and glow |
| `ZoneTransDirectional`, `ZoneTransDirectionalTrack` | #35 / #66, #40 / #70 | the twins for a stage change |

`diffuse_normal_specular`, its `_emmissive_alpha` sibling and `fc06_lambert_simple` split the same way.
The technique pick (`0x813b9670`) takes the Track one on bit 0 of the instance's word, set on a shape name
containing `wohdtrack` ([zone-environment-fallback.md](zone-environment-fallback.md)).

So a wall's cap (`TRACK_<n>Shape`) is flat scenery, and its face (`wohdtrack`) carries the lattice. The
frames show it, with no lattice on any cap. At the top edge of z12's right cap, x 880, the original reads
`134 27 20`, ours `149 35 19`, and ours on the Track set read `255 64 20`. z3's cap turns from blue
(`142 177 255`) to the original's pink-white. That pair's rmse still rises, 0.223 to 0.226: the thin bright strip
sits a few rows off the original's, and pink misses by more than blue did.

The rim is a 64-texel lookup baked by `0x81024774` / `0x81024612`:
`Base Colour Highlight * r^10 + Base Colour * r^5` with `r = 1 - abs(N.V)`, the law HD's
programs compute in the shader. A second path (`0x8102443e`, taken when `0x815d30e8` is set)
bakes aniso ramps for the DLC3 arenas and is not covered here.

## The picture

Display values, `2048-vita` Vineta K pairs, original against ours with the law wired:

| Pair | Pixel | Original | Ours | Ours before (composite only) |
| --- | --- | --- | --- | --- |
| dlc z5 | (940, 10) | `107 139 37` | `96 132 0` | yellow, clipped |
| dlc z5 | (940, 40) | `105 140 4` | `105 140 2` | yellow, clipped |
| dlc z5 | (900, 20) | `107 141 12` | `106 141 2` | yellow, clipped |
| z2 | (20, 10) | `81 166 3` | `81 165 1` | |
| z6 | (940, 10) | `96 132 0` | `96 133 0` | |
| z8 | (940, 10) | `195 191 192` | `197 192 192` | white, clipped |

Red and green of these wall pixels are within 11 display levels, most within 1. Blue is not
everywhere: at dlc z5 it is short by 37 at (940, 10) and 17 at (800, 60). The original's blue
edge line runs next to (955, 5) and ours is framed differently, so bloom from it is a likely
cause; it has not been shown.

Still different on a wall or the sky:

- dlc z5 sky at (20, 10): `89 89 89` against ours `73 73 73`.
- z12 upper right at (880, 120): the original's `125 23 17` is the lower edge of something overhead, ours'
  `86 4 22` the building behind it. The original's frame sits about 50 rows lower there (the wall cap
  below it does), so the overhead part is probably above ours' frame; its chunk is not identified.
- z3 at (880, 120) reads `24 29 70` against `84 75 134`, but ours has a lit strip crossing
  that pixel where the original's runs lower: framing, the dark wall around it matches.

## In this engine

`oag_title::ZoneFrame::surface_ambient_scale` and `surface_sun_scale`: HD keeps `1.0` / `1.0`,
2048 takes `0.5` / `0.0`. They reach only a chunk on its Zone program in a race the fallback
table grades (`Zone::surface_light_cut`). Hulls and plain chunks keep the circuit's rig; a
native circuit, HD and Omega are unchanged. Law test:
`a_zone_surface_takes_the_titles_share_of_ambient_and_sun` (`oag-mesh-render`).

Open:

- A plain (non-Zone-program) chunk in such a race: its program is unread.
- Detonator multiplies the ambient the same way, but ours builds no 2048 frame for it
  (`ZoneFrame::detonator_arm`), so it is not wired.
- The hull: white in the original, and which `ibl` its draw binds is unread.

## Omega

**The half ambient: checked, applies, not wired** (confidence 70). `eboot-ps4-omega-eu-v107.bin`
`FUN_015f2d30` writes `0x01eb4800` (the global registered as
`Lighting.Constant ambient colour`) as `0x0221aba0 * 0.5` (`0x015f4c68`, constant at
`0x01856020`) unless `0x02009385` is set, which the loader sets for an `environments2048`
tree (`0x0162a8d2`); then the circuit's own `0x020e8280` is copied unscaled. The gate on the
Zone family above that branch is unread. Omega's surface programs are unread, so whether
they drop the sun is unknown, and `oag_omega` inherits HD's frame unchanged.

**The Track flag: checked, applies, not wired.** Omega's loader sets the same bit on the same name
(`0x015fb4c0`). Ours keeps the wider name rule (`track` anywhere) on Omega's race models, because its
Zone surface programs are unread and neither group's law gives its road's colour yet.
