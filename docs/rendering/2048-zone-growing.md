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
(`fc01_dummy.rcsmaterial`, fragment programs #35 and #33; the file's technique table names the
second slot `ZoneMode2048`,
[2048-material-params.md](../formats/2048-material-params.md), "The Zone screens"):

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
  what is left of it is `clamp((1000 - r) / 1000, 0, 1)`. A running wave holds it off. The zone
  step right after a wave starts one ([below](#the-cues)); ours does.
- The wave takes 9.9 seconds, the pulse 4.4. Their cues are [below](#the-cues).
- The thirteen textures `data/Tex/zone2048_GrowingTexture_NN.gxt` (`0x81043b1c`) roughen the front's edge.
  At rest the texture moves nothing, since both ends of the ramp are one colour.

## The cues

`Zone_UpdateStage` posts `ZONE_Wave` as a wave starts and `ZONE_Pulse` as a pulse starts, each at volume
`1.0` to the sound manager with the ship bank (`Ship_NGP_Zone.bnk` in Zone), no emitter and no variables
(decompile of `0x81044cfc`, 2026-12-21, confidence 85). Ours raises `Cue::ZoneWave` and `Cue::ZonePulse`
(`oag_raceplay::zone_waves`) on the ticks the front starts: a wave at each stage step, a pulse at every five
seconds of a zone and at each zone step that is not a stage step, none through a wave's zone, and a wave on the
race's first tick with no pulse while it runs. They load only
from the grade's own law, so only 2048's own circuits (the law with a pulse) post them.

The bank's records, read off `Ship_NGP_Zone.bnk` (both key two waveforms at tick `0`, at `90` and `270`
degrees, one-shot):

| Cue | Flags | Instance limit | Cue volume |
| --- | --- | --- | --- |
| `ZONE_Wave` | `0x1d` | 2 copies, cuts the quietest | 126 |
| `ZONE_Pulse` | `0x04` | none | 127 |

Ours plays both voices, one hard right and one hard left. Level: in a headless Altima Zone race
(`--seed 1 --autopilot`, `--no-soundtrack`, `--dump-audio`) the difference against the same run with the
cues removed (2026-12-21) starts on ticks 1 (the opening wave, heard to tick 188), 871, 1171, 1471 (the
stage wave), 2071 and 2371, peak `0.85`, well above the engine there. Nothing was compared with the
original by ear.

**A wave at the race's start: read 2026-12-21 (confidence 75), not timed; wired 2026-12-21.** `Environment_Load`
resets the current stage to `0` (`Zone_ResetStageState`, `0x81043524`), and the grid at zone 0 shows stage 1
([2048-zone-frame.md](2048-zone-frame.md)). So the first `Zone_UpdateStage` that finds the HUD's stage word
at `1` starts a wave and posts `ZONE_Wave`; the shown stage becomes `1` only when that wave passes 5,000
units. The front's clock is real time with a stamp nothing resets, so on a boot's first Zone race the wave
runs its 9.9 s, and on a later one it may end one frame after it starts. The one live start (after a Retry)
had stage 1 by the grid; whether a first race's wave finishes before the grid is shown is not read. Details
and the live watch list: [zone-paint.md](../ghidra/functions/vita-2048-eu-v104/zone-paint.md), "The race
start".

Ours runs the first-race reading on the race's own tick count, through the countdown, and posts `ZONE_Wave`
on the first tick (`oag_title::ZonePulse::opens_with_wave`; where it sits on our tick line and the full 9.9 s
run are **chosen, not measured**). The five-second step of zone 0 falls inside the wave and pulses nothing.
Unread: whether the original's cue is heard under the loading card. Seen on Altima
(`--race --mode zone --autopilot --seed 1`): a white band beside the craft at tick 30, the roughened front
ahead of the grid at tick 120, gone by tick 200.

**The zone step after a wave** (read 2026-12-21): a five-second step during a wave's last 5.5 s is
absorbed without a pulse, and the step at 10 s, after the wave ends at 9.95 s, starts one (confidence 75,
same page). Ours does the same.

**Omega: checked, applies, not wired.** Its stage update posts both names
([zone-speed-class-ladder.md](../ghidra/functions/ps4-omega-eu/zone-speed-class-ladder.md)), but Omega's
race has no `zone_transition` law and whether its Wwise banks hold either event is unread.

## The fins (wired with the read front, 2026-12-21)

`Environment_Load` sets bit `0x800` on every instance whose name contains `shellgeometry`: quads standing on
the scenery (1,317 submeshes on Altima), drawn with `ZoneFin2048` over each material's own colour. Read from
the vertex program of `zonefc06_colour_emissive_scalar_01` (program #32, the `world` permutation; #60 is
the same with the model baked and #87 adds the Quake) and its fragment program #33, by
`scripts/vita-usse.py disasm` (confidence 85, the listing read instruction by instruction):

```text
d    = distance(world position, eyePositionWorldSpace)      the camera, before the rise
b    = 1 - min(1, abs(d - P.y) * P.z)                       a tent round the front's radius
rise = P.x * P.w * b * d * (1 - y) - lift
out  = world position + world normal * rise                 (the normal is not renormalised)
fog  = min(c, exp2(-(density * clip depth)^2 * k))          scales the add; no fog colour is mixed in
frag = lit colour * (y * b)^2, alpha 0                      added to the frame
```

`P` is the uniform `zoneFinDisplaceParams`, all four lanes read from it (`sa36` to `sa39`; #32's three
literals are a fog constant and two ones, so the `0.005` of the first reading is not a literal); `y` and `lift` are lanes of the per-vertex `user_zone2048_dataset`: three
`f32` at `+16` (stride 36) or `+20` (stride 32), `(lift, y, 0)`. The fragment light is the material's own
(`Zone_Colour * (ambient + sun * max(N.L, 0)) + emissive * Zone_Colour`). A fin is a quad whose far edge
(`y = 0`) carries the lift, `10` on Altima's, and sits **that far along its normal from the near edge**: at
rest the rise is `-lift` and the quad folds flat onto its near edge, so a fin draws nothing at rest by its
shape as well as by `(y * b)^2`, and stands up only where `amplitude * scale * b * d` passes the lift.

**Ours** (`crates/mesh/src/mesh/rcs/psp2/road.rs`, `crates/mesh-render/shaders/zone.wesl`'s `zone_fin`):
`oag_rcs` decodes the dataset, the loader marks a fin vertex with `texcoord2 = (lift, 16 + y)`
(`zone_tags::ZONE_FIN_LANE`), and the fin submeshes are routed into the blended list as additive draws that
write no depth (no shadow, prepass or glow stamp reaches the list). The vertex shader lifts them from
`scene.zone.fin` (`Zone::fin`, written each frame from `zone_growing::Front`) and hands `y * b` on; the
fragment adds `lit * (y * b)^2` times the fog's clear fraction.

**`P`, read 2026-12-21 (confidence 88).** `Zone_BuildGrowingPalettes` writes it every frame and engine slot
`0x65` uploads it ([zone-paint.md](../ghidra/functions/vita-2048-eu-v104/zone-paint.md), "`zoneFinDisplaceParams`"):

| | `P.x` amplitude | `P.y` tent centre | `P.z` | `P.w` |
| --- | --- | --- | --- | --- |
| a wave | `50`, the whole wave | `r - 100` | `1 / 100` | `0.005` |
| a pulse, or at rest | `50 * clamp((1000 - r) / 1000, 0, 1)` | `r - 100` | `1 / 100` | `0.005` |

`r` is the front's radius and `100` its width, so the tent is centred on the front's trailing edge, not on
`r`. At rest `r` is past 1,000 and the amplitude is `0`.

**Ours runs the read values** (wired 2026-12-21, `oag_raceplay::zone_growing::fins`). Before, it used a tent
at `r` and an amplitude of `20` falling through a wave. With lift `10` (Altima), at `r = 300` (strength `0.7`),
at the far edge (`y = 0`) of a fin at its tent's peak (`b = 1`), the peak is at `d = 200`: a pulse stands it
`50 * 0.7 * 0.005 * 200 - 10 = 25` units and a wave `50 * 0.005 * 200 - 10 = 40`. At Altima tick 1560 the
wave's fins and window streaks stand out more than before. No frame of the original to set beside it.

Checked against Omega: **checked, applies, not wired.** Omega's executable carries the uniform name
`zoneFinDisplaceParams` (`eboot.bin`, file offset `0x82fb01`, one string) and its own `Environment_Load` page lists the
same name-to-bit loop for `wohdsecondaryfog`, but a plain string search finds neither `shellgeometry` nor
`wohdtrack` in it (so where it holds those names is unread), and ours passes its `trackZone` over, so no
fin loads there. Its programs are recompiled and unread.

Seen (`oag-game ... --race --mode zone --autopilot`, Altima, 1440x816): at rest (tick 120) the frame is
**pixel-identical** to the build without this change. The first stage wave starts near tick 1470 (zone 2);
at tick 1560 (front 118 units) the buildings' window rows and wall tops ahead stand out as streaks, localised
to the front's distance (487,526 pixels differ from the build without fins, bloom included). At ticks 1620
and 1680 (321 and 625 units) the tunnel's scenery carries the glow of the same fins farther off. There is
no frame of the original to set beside them.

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

## The cube field's light (2026-12-22)

The cubes are `ramp^2 * (ambient + sun * max(N.L, 0) + Emissive)`, the `ZoneMode2048` program
([zone-paint.md](../ghidra/functions/vita-2048-eu-v104/zone-paint.md), "The cube field's colour"). Ours left
the sun out before this date. On Tower (`--race --mode zone --autopilot --seed 1`, tick 4200, zone 6,
960x544) the change brightens only the cubes and their bloom; no frame of the original to set beside it.

| Box (`x,y wxh`) | Before | After |
| --- | --- | --- |
| `100,30 80x50` | `255 190 166` | `255 228 241` |
| `278,132 40x30` | `238 255 53` | `255 255 94` |
| `660,132 30x30` | `255 255 56` | `255 255 81` |
| `370,2 40x20` | `255 243 137` | `255 254 188` |

## Omega

**Checked, applies, not wired.** Omega's executable names the same palettes, `Track Paint` and `trackZone`, and its
`environments2048` ships the tables and the models, but ours passes its `trackZone` over, so nothing draws
the surface there. Its programs are recompiled and unread.
