# The functions behind a native Zone circuit's paint

`eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`, Ghidra program
`/2048/eboot-vita-2048-eu-v104.elf`. Read statically 2026-12-16. What they add up to is on
[2048-zone-growing.md](../../../rendering/2048-zone-growing.md) and
[2048-zone-composite.md](../../../rendering/2048-zone-composite.md).

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x81044a4a` | `Zone_BuildGrowingPalettes` | 88 | Called at the end of `Zone_UpdateStage`. Fills the scenery's and the road's 32-texel ramps for rest, pulse or wave |
| `0x81044662` | `Zone_BuildPulseRamp` | 85 | One ramp: the stage's paint at texels 0 and 31, up to the next stage's in the middle, by the pulse's strength |
| `0x8104473c` | `Zone_BuildWaveRamp` | 85 | One ramp: the new paint, four white texels (27 to 30), the old stage's at 31 |
| `0x81043b1c` | `Zone_LoadGrowingTextures` | 85 | Loads the thirteen `data/Tex/zone2048_GrowingTexture_NN.gxt` |
| `0x81030dde` | `Environment_LoadTrackProbes` | 82 | Builds `<circuit>\track<set>.probes`, or `trackZonek<set>.probes` (no such file ships) for the native Zone family, and allocates a probe slot |

`Zone_UpdateStage` (`0x81044cfc`) holds the clocks: the radius `0x816c6bc4` and its speed `0x8151c704` (100
units a second squared), the wave flag `0x816c6bcc`, the pulse flag `0x816c6bd0`, the energy `0x816c6bb8` and the bloom
gate `0x8151c70c`. It compares the shown stage with `hud+0x634` and the last pulse with `(hud+0x638) / 5`. In
a native event `+0x638` is the whole seconds into the zone.

## The fins' parameters, the cube field's colour and the race start (2026-12-21)

Read statically, no run.

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x8104613c` | `Zone_GetFinDisplaceParams` | 88 | Returns the `float4` at `0x816c6ea8`; the upload (`0x8101ac94`) hands it to engine slot `0x65` (`0x8101acae`) |
| `0x81045da8` | `Zone_GetCubeGradientTexture` | 85 | Returns the texture `0x816c6fc0`; uploaded as slot `0x58` (`0x8101ab3c`) |
| `0x81045db2` | `Zone_GetCubeEmissive` | 85 | `lerp(stage[current] + 0x218, stage[next] + 0x218, 0x816c6bc8)` over the per-stage table `0x816c4778` (stride `0x2c8`); uploaded as slot `0x59` (`0x8101ab82`) |
| `0x81044846` | `Zone_BuildStageGradient` | 75 | Fills a texture with a three-stop ramp: rows `0` to `h/2` from stop 1 to stop 2, the rest from stop 2 to stop 3; each stop is the current stage's colour blended towards the next stage's by `0x816c6bc8`; each channel is times `256`, clamped to `0..255` and stored as a byte, so a stop above `1` saturates. Called four times at the head of `Zone_BuildGrowingPalettes` |
| `0x81043524` | `Zone_ResetStageState` | 80 | The same stores as `Zone_InitStageState` without its once-only guard: stage `0`, radius `0`, both flags clear, next `1`, previous `-1`. Called at the top of `Environment_Load` (`0x8102f6ea`) |

**The slots are the engine's own names.** `Render_RegisterEngineParams` registers slot `0x58` as
`Zone_CubeAnim_GradientTex_1` (`0x81509348`, call `0x8101e178`), `0x59` as `Zone_CubeAnim_Emissive_1`
(`0x81509364`, `0x8101e190`), `0x64` as `zoneGrowingTextureFactors` (`0x81509460`, `0x8101e2a0`) and `0x65`
as `zoneFinDisplaceParams` (`0x8150947c`, `0x8101e2b8`).

### `zoneFinDisplaceParams` (confidence 88)

`Zone_BuildGrowingPalettes` writes `0x816c6ea8` every frame, as two stores:

| Branch | Store | `x` | `y` | `z` | `w` |
| --- | --- | --- | --- | --- | --- |
| wave running (`0x816c6bcc` set) | `0x81044c38` | `50` | `r - 100` | `1 / 100` | `0.005` |
| otherwise (pulse or rest) | `0x81044cec` | `50 * clamp((1000 - r) / 1000, 0, 1)` | `r - 100` | `1 / 100` | `0.005` |

`r` is the radius `0x816c6bc4`, `100` the front's width `0x8151c700`, `0.005` the literal `0x3ba3d70a`. So
during a wave the amplitude stays `50` throughout; it does not fall off. `Environment_RegisterStageSchema`
(`0x8104b09e`) stores `(50, 100, 0.01, 0)` at load from the literal pool `0x8104b07c`/`0x8104b084`; that
function's store binds no key to the address, and the first frame overwrites it.

### The cube field's colour

`zonefc07_cube_animation_1`'s fragment programs (#1, #3, #5 of the material) sample
`Zone_CubeAnim_GradientTex_1` at a coordinate taken from the vertex program's `VertexColour1`, square it,
and add `Zone_CubeAnim_Emissive_1` times it to the ambient-lit colour, under the fog
(`scripts/vita-usse.py disasm <data2.psarc>:zonefc07_cube_animation_1 1`, 11 instructions). Neither program
names a time, `zoneShipPos` or the front. So the cube field's look moves only with the stage blend
`0x816c6bc8`; it has no clock and no music term. The coordinate is `VertexColour1.r`: on Tower and Sol every
cube vertex is grey (`0`, `25`, `51` .. `229`, `254`), Altima's carry other colours too, so the lane matters
there. Program #1 has no sun term: `ramp(coordinate)^2 * (constantAmbientColour + Emissive)`, fogged by the
vertex fog factor. Two instruction constants, `c1.y` (the coordinate scale) and `c15.y` (the final
multiply), are taken as `1.0` and unread.

Wired 2026-12-21 (`mesh::rcs::psp2::cube`, `shade.wesl`, `Zone::cube`), with each stop and the emissive
cross-faded like the `Zone_Colour<k>` values and clamped to `0..1`. The gradient's three stops are read from the per-stage
table at `+0x1e8` (`0x816c4960 - 0x816c4778`); that they are the effectSettings keys
`Cube Animation Colour 1.Gradient 1..3` and `+0x218` is `Emissive` is inferred from the key strings
(`0x8150a394`..`0x8150a418`) and the shape, not traced through the schema's table (confidence 70).

### The race start (confidence 75)

`Zone_UpdateStage` (`0x81044cfc`) starts a wave, and posts `ZONE_Wave` (`0x81044f12`), whenever the HUD's
stage word `hud+0x634`, clamped to 0..12, differs from the current stage `0x816c6bac` and no wave runs.
`Environment_Load` resets `0x816c6bac` to `0` (`Zone_ResetStageState`), and the grid at zone 0 shows stage 1
([2048-zone-frame.md](../../../rendering/2048-zone-frame.md), "Guest words": `0x816c6bac` read `0` only under
the loading card). So the first frame on which `hud` exists and `hud+0x634` reads `1` starts a wave and posts
the cue, and the stage word only becomes `1` when that wave passes `5000` units.

The front's clock is real time: `dt` is the process clock (`FUN_812e7d54`, microseconds times `1e-6`)
minus a function-static stamp `0x816c765c`, set the first time the block runs in a boot and updated only
while `r <= 5000`. Nothing resets the stamp. Consequences, read, not run:

- On the **first Zone race of a boot** (the per-frame call is gated on the Zone flag `0x816a4d80`, so only a
  Zone environment advances the stamp) the start wave takes its 9.9 seconds of real time; whether it finishes
  before the grid is shown is not read. The one live reading of the start (Altima, after a Retry, so not a
  boot's first Zone race) had stage `1` by the grid, which fits either branch below.
- On **any later Zone race** the stamp is as old as the end of the last front in the previous race, and
  `Zone_ResetStageState` has set `r = 0`, so the first frame's integration step is minutes long. If
  `hud+0x634` already reads `1` on that frame, the wave ends one frame after it starts: the cue posts and the
  picture snaps to stage 1. If it reads `0` first, that step only carries `r` past `5000` and refreshes the
  stamp, and the wave that follows runs its 9.9 s. Which of the two happens is not read.
- `0x8153fc24` (read by `SoundManager_Update`, `PlayerInput_Update` and the lens flare; probably the pause
  flag) skips the whole update, so after a pause the first step covers the paused time too.

Ours wires the first-race reading (2026-12-21,
[2048-zone-growing.md](../../../rendering/2048-zone-growing.md)).

Whether `ZONE_Wave` is heard at the start depends on whether the sound manager plays under the loading card;
not read. To time it live: break on `0x81044f12`, and watch `0x816c6bac`, `0x816c6bcc`, `0x816c6bc4`,
`0x816c765c` and `[0x8151f0ec]+0x634` from the race load to GO.

**The zone step after a wave** (the "unread" on [2048-zone-growing.md](../../../rendering/2048-zone-growing.md),
"When the front runs"): the last-pulse word `0x816c6bb4` takes the new `(hud+0x638) / 5` without a pulse
whenever `r > 1000` and no pulse runs, a wave included. So a five-second step during a wave's last 5.5
seconds is absorbed. The wave ends at 9.95 s and clears its flag in the same frame, so the step at 10 s is not
absorbed and starts a pulse (confidence 75).

**Omega: checked, applies, not wired.** `zoneFinDisplaceParams` (`0x0188de3c`) and both `Zone_CubeAnim_*`
names are in `eboot-ps4-omega-eu-v107.bin`; the fin name is referenced from `FUN_015ef4e0` (`0x015f2347`), its
writer not traced; `ZONE_Wave` is posted from `FUN_016787b0` (`0x01678873`). Ours passes Omega's `trackZone`
over, so none of the cube ramp, the fin parameters or the start wave is wired there (the cube ramp and the
fins would draw nothing; the start wave is a `ZonePulse` law Omega's race does not have).
