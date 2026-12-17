# 2048's Zone paint: how a native circuit's road and scenery take the stage's colours (2026-12-16)

A Zone race on one of 2048's own ten circuits draws `trackZone.rcsmodel`, whose road and most of whose
scenery is the material `fc01_dummy`. This page is what paints it. The colours are the circuit's own
`ZoneMode2048.effectSettings`; all ten author every key below for all their stages
(`every_native_2048_circuit_authors_its_paint_its_edges_and_its_light`).

Read statically from `/2048/eboot-vita-2048-eu-v104.elf` and the disc's `.gxp` programs, and compared with
the four Altima pairs ([2048-zone-frame.md](2048-zone-frame.md)). Those pairs are an HD Campaign cell with its
circuit renamed, so the original drew the **ordinary race model** there: its walls and kerbs differ from
the `trackZone` model ours draws, and only the road, the hills and the sky compare.

## The surface (confidence 90)

`Environment_Load` (`0x8102f5d8`) sets bit `0x1` on every mesh instance whose name contains `wohdtrack`,
in any case. Those draw with the technique `ZoneTrack2048`, the rest with `ZoneScene2048`
(`fc01_dummy.rcsmaterial`, fragment programs #35 and #33):

```text
u     = zoneGrowingTexture(uv * zoneGrowingTextureScale).r
        + (distance(position, craft) - zoneGrowingTextureFactors.x) / 100
paint = zoneGrowingPalette{Track,Scene}(u)
light = Lighting ambient + Lighting sun * max(N.L, 0)
q     = (1 - max(N.V, 0))^2
out   = light * paint^2 * (road: q^2 + q, scenery: 1)
```

- Both programs multiply the palette's texel in **twice** (#33 lines 15 and 16, #35 lines 26 and 27). A
  stage's authored paint is therefore darker on screen than in the table.
- The result is a display value, not linear light: see
  [2048-zone-composite.md](2048-zone-composite.md).
- Neither program binds an occlusion map, so **no craft shadow falls on a Zone surface**.
- The stage's `Track Fog` (road) and `Environment Fog` (the rest) go over it.

The other Zone surfaces, the `Zone_Colour<k>` materials (`zonefc06_colour_emissive_scalar_01` #35), are
`colour * (ambient + sun * max(N.L, 0)) + emissive * colour`, not squared.

## The two palettes (confidence 88)

The tail of `Zone_UpdateStage` (`0x81044a4a`) rebuilds two 32-texel ramps each frame. Texel 0 paints
everything nearer than the front, texel 31 everything past it; the front is 100 units wide (`0x8151c700`).

| State | Scenery | Road |
| --- | --- | --- |
| at rest | `Background.Diffuse Colour` | `Track Paint.Primary Colour` |
| pulse (`0x81044662`) | the stage's at both ends, up to the next stage's in the middle | the same |
| stage wave (`0x8104473c`) | new stage, to half of it, 4 white texels, old stage | new primary, to `Secondary Colour`, 4 white texels, old primary |

## When the front runs (confidence 85)

- **A stage step** starts a wave: `r = 0.5 + 5t + 50t^2`, ending at 5000 units.
- **Every five seconds of a zone** starts a pulse at the same speed: five seconds in, and at each zone step
  that is not a stage step. `Zone_UpdateStage` (`0x81044cfc`) starts one when `(hud+0x638) / 5` changes, and
  that word is the whole seconds into the zone, off `GameModeZoneRace_Update`'s clock
  ([pickup-icon-uv-table.md](../ghidra/functions/vita-2048-eu-v104/pickup-icon-uv-table.md)). It ends at 1000;
  what is left of it is `clamp((1000 - r) / 1000, 0, 1)`. A running wave holds it off. Unread: whether the zone
  step right after a wave starts one, since the wave ends at 9.95 s and the step comes at 10; ours does.
- The wave takes 9.9 seconds, the pulse 4.4. Their cues `ZONE_Wave` and `ZONE_Pulse` are not played by ours.
- The thirteen textures `data/Tex/zone2048_GrowingTexture_NN.gxt` (`0x81043b1c`) roughen the front's edge.
  At rest the texture moves nothing, since both ends of the ramp are one colour.

## The fins (read, not drawn)

`Environment_Load` sets bit `0x800` on every instance whose name contains `shellgeometry`: quads standing on
the scenery (1,317 submeshes on Altima), drawn with `ZoneFin2048`. The vertex program raises them by
`amplitude * b * distance * 0.005 * (1 - y)` and the fragment program adds `(y * b)^2`, with `b` the front's
strength at the vertex, so they show **only where a wave's front passes** and draw nothing at rest
(confidence 75, read from the programs alone). Ours hides them. Wiring them needs an additive vertex-displaced batch fed by the same front; the
arrays are `user_zone2048_dataset`'s.

Also unread: the sparks' white streaks beside the craft in the z2 and z7 originals.

## Ours against the original

Mean RGB of the same box, `theirs / ours`:

| Pair | Near road | Far road | Sky | Hills |
| --- | --- | --- | --- | --- |
| z0 | `178 2 52` / `187 6 50` | `160 0 18` / `156 0 16` | | |
| z2 | `167 229 44` / `168 228 42` | `49 242 203` / `51 242 201` | `188 189 187` / `177 174 188` | |
| z5 | `155 152 135` / `169 169 145` | `148 144 138` / `154 150 143` | | `123 11 47` / `178 20 49` |
| z7 | `239 163 90` / `232 150 82` | `53 30 24` / `62 35 28` | | `26 27 40` / `47 19 38` |

Whole-frame RMSE against the original, before and after: z0 0.247 to 0.228, z2 0.332 to 0.232, z5 0.270 to
0.226, z7 0.222 to 0.174. z5's hills are brighter than the original's; the cause is unread.

## Omega

**Checked, applies, not wired.** Omega's executable names the same palettes, `Track Paint` and `trackZone`, and its
`environments2048` ships the tables and the models, but ours passes its `trackZone` over, so nothing draws
the surface there. Its programs are recompiled and unread.
