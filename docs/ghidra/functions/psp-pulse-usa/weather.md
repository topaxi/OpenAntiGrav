# Pulse's weather: what `Weather_Update` does with the rain, the snow and the lens

2026-10-02. Read off the decompile and checked against PPSSPP 1.20.4 (software
renderer) on Fort Gale White and Outpost 7 White. Ported in
`oag_raceplay::scenery_fx::{weather, lens}`, `oag_vex::weather` and
`oag_fx::psys::field`. The node and trigger are in
[placed-particle-systems.md](placed-particle-systems.md).

## Corrections to earlier pages

- **`weatherPos` (`0x3da`) IS the weather's placement anchor.** An earlier reading
  said it does not place rain or snow. It does not name the effect, but
  `WeatherPos_Init` stores each node at its section's `+0x64`, and `Weather_Update`
  reads that node's world matrix when the camera is in a covered section.
- `FUN_08912930` is a per-section lookup of that anchor, not a camera-matrix source.
- The effect is **not hidden** under cover. Instance flag `0x200000` selects a
  world-anchored frame instead of the view-space one.

## The functions

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x0892c528` | `WeatherPos_Init` | 85 | The class's `+0x7c` slot. Walks up to the nearest ancestor that parents a `section` node (`ancestor+0x54`), collects that section node, writes the `weatherPos` to `section+0x64` and its world matrix to `weatherPos+0x60`. |
| `0x0887866c` | `Section_IsCovered` | 85 | A section `< 0`, or a bit set in the 64-bit mask `DAT_08b3bfd0`/`d4`. `Vex_LoadModel` sets bit `i` for each `section` whose `+0x64` is filled. Live mask on Fort Gale `0x43fc78001c`; `oag_vex::weather` reproduces it from the file. |
| `0x08878644` | `Camera_PublishSection` | 80 | `DAT_08ab10a4 = DAT_08ab10a0; DAT_08ab10a0 = section`: last frame's and this frame's. `Weather_Update` does nothing unless they differ. |
| `0x088f1570` | `Weather_UpdateWind` | 85 | Two filtered Perlin noises: heading (`2 pi` swing, `0.06` Hz) and strength (`WindRange`, `0.15` Hz) on `WindBase`. Wind `= (cos a, 0, sin a) * strength`, `DriftY` added to `y`. Matches live: heading `-0.156`, strength `5 - 4.02`, `(0.9678, -10, -0.1525)`. Also `node+0x420 = atan(-wx / wy)` of the wind in the camera frame, the lens azimuth (live `0.0155` against `0.0152` predicted). |
| `0x088fb11c` | `Modifier_WrapBox` | 80 | Modifier type `0x13`, authored by `WO_RAIN` and `WO_SNOW`. `params[0..3]` is the wind (`Weather_Update` writes `0.3 *` the wind every frame), `params[4] = 50` the box half-extent. Per particle: hold the world still against the camera's move (view-space instance), add the wind, wrap a whole `2e` on any axis that left. With flag `0x200000` the wind is added raw and the camera is ignored. |
| `0x088fbcec` | `ParticleSystem_EmitRect` | 85 | Shape 2: `(U(-1,1) * ex, 0, U(-1,1) * ez)`, `ex`, `ez` the scaled `+0x34`, `+0x38`; velocity from `ParticleSystem_AimedVelocity` with a fixed `(0,0,1)`. |
| `0x088f2918` | `Perlin_Noise1` | 85 | Perlin's one-dimensional gradient noise on a 256-entry permutation. |
| `0x088f2aa4` | `Perlin_Fractal` | 85 | `sum 0.5^(k-1) * noise(k * (clock * freq + phase))`, times `amp`. The table is filled from `rand()` on first use. |
| `0x088fa0a0` | `WeatherMist_Construct` | 85 | Built by `Weather_Construct` on a `0x2c0`-byte node with `[Alpha, AspectRatio, TexScale, DisplayScale, Tex]` (the config words `0x40`, `0x43`, `0x41`, `0x42` and the `Tex` string, read off the caller's copy loop). Stores them at `+0x94`, `+0x84`, `+0xb0`, `+0x90`; `+0x88 = 0.02`, `+0x8c = 1.0`; the two layers' phases `0` and `0.5`; four `Psys_RandFloatRange(0, 0.99)` UV offsets; two four-vertex quads at clip `(1,-1) (1,1) (-1,-1) (-1,1)`; a texture node (`FUN_089277ac`) for `Tex` at `+0x190`. Vtable `0x08ad0f44`. |
| `0x088f99f8` | `WeatherMist_Update` | 80 | Vtable `+0x24`. Derives `+0xc4 = TexScale`, `+0xc8 = TexScale * AspectRatio`, `+0xc0 = 1`, `+0xbc = AspectRatio`, samples the camera's motion (`CameraMotion_Sample_q`), and when that reports motion and `+0x94 > 0` steps both layers. |
| `0x088f9a88` | `WeatherMist_Enqueue` | 75 | Vtable `+0x34`: `Gfx_Enqueue(g_display, this, 0x4f000000)`. |
| `0x088f9ab4` | `WeatherMist_Draw` | 85 | Vtable `+0x44`. Nothing when `+0x94 <= 0`. Identity projection and view, texture `+0x190` bound with repeat wrap, depth test, culling and lighting off, blend `Gu_BlendFunc(ADD, SRC_ALPHA, FIX, 0, 0xffffff)` (additive), then two `Gu_DrawArray(TRIANGLE_STRIP, 0x183, 4)` quads (float UV, float XYZ), each in the colour at `+0x170`/`+0x180`. |
| `0x088fa38c` | `WeatherMist_UpdateLayer` | 85 | One layer's step, below. Live-checked: UV extents and colour alpha match the formula to four places. |
| `0x088f959c` | `CameraMotion_Sample` | 88 | Read to the instruction and recomputed live (2026-10-04, below). `f12` is the update virtual's `dt` in seconds (`WeatherMist_Update` never writes it before the call; live `1/60`). Copies the view matrix (`0x08b32d00`) and the camera node's (`DAT_08ab10b0`) matrix `+0x40` (axes as columns, `-eye` in the fourth row). Out: the move `cur - prev` of `-eye`, minus `drift * dt`, put in view axes by `vtfm3.t C000,E100,C200` on the view rows (`y` then negated) at `+0xf0..`; the yaw and pitch steps of the back axis at `+0x110`/`+0x114`; `g_camera_roll` at `+0x118`. Returns 0 only when the view or the back axis is zero. |
| `0x0897ed98` | `acosf` | 90 | libm wrapper; its error path names `"acosf"` (`0x08a91830`). |
| `0x08ab10a8` | `g_camera_roll` (data) | 88 | Written by `Camera_SubmitScene` (`0x08878fe8`): `acosf` of the `y` of the camera's up with its horizontal-back part removed, negated when that vector leans against the horizontal right. Live: matches the value recomputed from the camera matrix to `0.004` rad. `CloudGroup_Draw` turns its sprites by `g_camera_roll - phase`, checked live on 28 sprites (`clouds.md`, 2026-10-04). |
| `0x088f9494` | `Quad_RotateScaleUv` | 80 | Rotates a vertex's `(u, v)` about a centre by an angle and scales it about the same centre. |
| `0x0897f388` | `fmodf` | 90 | libm wrapper; its error path names `"fmodf"` (`0x08a91880`). |
| `0x0897eed0` | `asinf` | 90 | Same shape, names `"asinf"`. |
| `0x0897f008` | `atan2f` | 90 | Same shape, names `"atan2f"`. |

## What a player sees

- **In the open** the env effect's `32` rain drops (8 a tick, 4 ticks of life, read live)
  fill a 100-unit cube `60` units ahead of the camera (`res+0x98`). The world holds still
  under it, so drops streak with the camera's own motion plus a fall of `0.3 * DriftY` a
  tick (`3` on Fort Gale, `0.45` on Outpost 7).
- **Under cover** (a section with a `weatherPos`) the same cube sits at that anchor in the
  world. Fort Gale's anchors cover 16 sections, Outpost 7's 20.
- **The lens** (Fort Gale): droplets on the glass, `6` units ahead, a `10 x 5.625`
  rectangle, running down the screen along the wind. See
  [`lens.rs`](../../../../crates/raceplay/src/scenery_fx/lens.rs) for the cover edge's
  lifetimes (`80/40`), drag (`0.97`) and speed factor (`0.3`). The original puts the
  lifetime back only when its `0.3` s timer expires and the speed factor never; ported as read.
- The switch is edge-triggered on the published section, and both sections start at `-1`
  (covered).

## The snow's draw (2026-10-04)

Read off the pool draw and measured on PPSSPP 1.20.4 (software renderer), Outpost 7
White, Venom. Ported: `oag_fx::psys` now honours flag `0x800`.

- **The flakes never die.** `WO_SNOW`'s emitter authors flags `0x5001805` (the loaded
  resource reads `0x5101805`), a one-tick duration, one burst of `64`, and a
  `5`-tick life. Flag `0x800` makes `ParticleSystem_InitParticle` store `FLT_MAX`
  instead (see [particle-system.md](particle-system.md)). Read live: every one of the
  `64` pool particles carries `FLT_MAX` at particle `+0x88`/`+0x8c`, and the pool holds
  `64` throughout. Ours ignored the flag, so its flakes died five ticks in and the
  pool stayed empty for the rest of the race. That was the whole of the 2026-10-03
  mismatch. Confidence **90**.
- **How they are drawn** (`ParticleSystem_DrawEmitterPool` `0x08918bf8`, then
  `ParticleSystem_DrawRolledQuads` `0x089178c0`, render index `res+0xb8 = 2`). Under
  resource flag `0x1000000` and in the open (instance flag `0x200000` clear), the
  particle matrix is identity with translation `(0, 0, -res+0x98)`, so a flake at box
  position `p` is drawn at view-space `p - (0, 0, 45)`. Under cover it is the instance
  matrix times the view. Each flake is a rolled square of half-size `12` (the size
  channel, `x` times `res+0x4c8`), colour `0x64ffffff` (white at `100/255`),
  depth-tested, additive. A breakpoint on the `Gu_DrawArray` at `0x08917c5c` read
  `384` vertices (`64 x 6`) a frame, view `z` in `[-93, 4]`.
- **Why they are faint.** The sprite is a `128 x 64` sheet, a 2 x 2 atlas of opaque
  black cells with small grey specks (brightest texel `147`). Additive at `100/255`,
  the most a speck can add is about `58`. Each flake is a scatter of faint specks, not a
  white blob.
- **The 2026-10-03 reading was wrong.** "The original shows no flakes" missed this faint
  additive signal. Measured A/B at one stationary pose: section-mask forced open at the
  start line, frames with `res+0xb8` set to `2` and to `9` (a draw index that draws
  nothing). The difference is a field of faint specks over the upper half of the screen,
  invisible in the full frame at player size. Ours at the same pose and mode gives the
  same picture: its largest per-pixel difference is `58`, the bound above. Scratch frames:
  `t3-*.png`, `ours2/start-*.png`, `cmp-start*.png`.

## The mist overlay (2026-10-04)

`Weather_Construct` builds it from `Tex`, `Alpha`, `TexScale`, `DisplayScale` and
`AspectRatio`. Both circuits author it (`Data\Tex\ScreenFX\Mist.mip`; `Alpha 0.3`,
`TexScale 3.1`, `DisplayScale 0.8`, `AspectRatio 0.5625`, `DriftMistMult 6` on Fort Gale; Outpost 7's
`Alpha` read live as `0.3`). Two layers of the same texture, additive over the
whole screen, zooming towards the camera as it moves forward and crossfading so the
zoom never visibly restarts.

**The trigger.** The weather node holds the overlay's opacity at `+0x450` and a
target at `+0x454`. `Weather_UpdateWind` eases it `+= (target - it) * 0.1` once per
whole `1/60` s in the frame. On the edge into the open the target becomes `Alpha` and
on the edge into cover `0`, both only while `MistInside` (an int, `Xml_AttributeAsInt`)
is `0`. A non-zero `MistInside` leaves the target alone on both edges. Being an int,
Outpost 7's authored `MistInside="0.2"` reads `0`: live on its start line (section 1,
covered, mask `0x400c79f47f`) the target is `0` and the opacity `4e-8`. Each frame
`Weather_Update` writes `+0x450` into the overlay's `+0x94` and
`-(0.3 * wind) * DriftMistMult` into its drift `+0xa0`. Live on Outpost 7: `+0x450`
climbs to `0.30` in open section 18 and falls toward `0` in covered sections 2 and 16.
Confidence **85**.

**One layer's step** (`WeatherMist_UpdateLayer`, layer `L` = 0 or 1, `s = 0.02`):

```text
phase_L = fmodf(phase_L + dz * s, 1)  (+1 if negative)      ; dz: camera's forward move, view axes
t = 1 - phase_L                     ; a wrap of more than 0.5 re-rolls the layer's UV offsets
scroll_u += dx * t * s * TexScale;  scroll_v += dy * t * s * TexScale * Aspect
yaw_u    += dyaw * Aspect * t * TexScale; pitch_v += dpitch * t * TexScale * Aspect
alpha_L = (t < 0.5 ? 2t : 2 - 2t) * opacity
u0 = rand_u + (1 - t) * TexScale / 2 + fmodf(yaw_u + scroll_u, 1)
v0 = rand_v + (1 - t) * TexScale * Aspect / 2 + fmodf(pitch_v + scroll_v, 1)
quad UVs (u0, v0) (u0, v1) (u1, v0) (u1, v1), u1 = u0 + t * TexScale, v1 = v0 + t * TexScale * Aspect
each UV rotated by the camera roll about the quad's UV centre and scaled by DisplayScale * tan_half_fov
```

The quad's corners are clip-space `(1,-1) (1,1) (-1,-1) (-1,1)`: `u0` is on the right.
Layer 1 starts half a phase on, so one layer fades in as the other fades out. Live
check, Outpost 7 (`TexScale 3.1`, `Aspect 0.5625`, `DisplayScale 0.8`,
`tan_half_fov 0.6249`): at `t = 0.684` the predicted `u` extent `1.060` and `v` extent
`0.596` match the vertices read, and at `t = 0.184` `0.285`. The colour alpha matched
`(2 - 2t) * opacity` (`0.00515` read, `0.00515` predicted). Confidence **85** for the
layer law; the camera-motion terms **88**, checked against a live turn below.

### The camera motion, read to the instruction and checked live (2026-10-04, `pulse-mist`)

`CameraMotion_Sample` (`0x088f959c`) keeps its state at `mist+0x1a0` (`S`): the camera
node at `S+0`, the view matrix at `S+0x10`, this frame's node matrix at `S+0x50` and
last frame's at `S+0x90`. The node matrix stores the camera's axes as **columns** and
`-eye` as its fourth row ([camera.md](camera.md)). So `S+0xd0..d8` = `(m02, m12, m22)`
is the camera's **back** axis in the world, and `S+0xdc..e4` is last frame's.

```text
yaw_c   = -atan2f(back.x, back.z)            S+0x104 ; prev at S+0x10c
pitch_c = -asinf(back.y)                     S+0x100 ; prev at S+0x108
dyaw    = -wrap(yaw_c - yaw_p)               S+0x110 ; wrap folds into (-pi, pi]
dpitch  =  wrap(pitch_c - pitch_p)           S+0x114
m       = (-eye_c) - (-eye_p) - drift * dt  ; drift = mist+0xa0, dt = f12, seconds
(dx, dy', dz) = view rotation applied to m  ; vtfm3.t C000,E100,C200 at 0x088f9964
dy      = -dy'                               S+0xf0, S+0xf4, S+0xf8
roll    = g_camera_roll (0x08ab10a8)         S+0x118
```

The view rotation is settled by a second call site: `Camera_SubmitScene` builds the
view matrix's translation from `-eye` with the **same** instruction on the same rows
(`vtfm3.t C000,E100,C200` at `0x08878b50`), so `m` lands in exactly the space the eye
does. In our terms, with `right`, `up`, `back` the camera's axes:
`dx = m . right`, `dy = -(m . up)`, `dz = m . back`. Driving forward, `m` is
`+back * speed`, so `dz > 0`.

**Live, Fort Gale White, Assegai, Time Trial, PPSSPP software renderer, 23 pauses**
(a throwaway script, not kept, `check.py`, `fg-turn1.json`):

- **Yaw and pitch recompute exactly** (to five places, every sample) from the back axes
  left in `S+0xd0..e4`. Holding **left**, `dyaw` is **positive** (`+0.008` to
  `+0.025` a frame) while `atan2(back.x, back.z)` grows; holding **right** it is
  negative (`-0.014` to `-0.024`). A climb was not driven; `dpitch` is checked by the
  recomputation only, on a small natural slope (`-0.001` to `+0.002`).
- **The drift and `dt`**: at the start line, before the craft moves,
  `(dx, dy, dz) = (-0.087, 0.302, 0.041)` against `view(drift) = (5.30, 17.81, 2.84)`:
  `dy = (up . drift) * dt` with `dt = 0.0170`, `1/60`. `dx` has the sign
  `-(right . drift) * dt` predicts. Fort Gale's drift is `-(0.3 * wind) * 6`, so the
  `DriftY` fall reads `17.8` units a second in the view's up.
- **The roll** matches `g_camera_roll` recomputed from the node matrix to `0.004` rad.
- Confidence **88** for the sampler. Not 94: a climb or a dive was not driven, and the
  first call's previous state (the node's initial bytes) was not read.

**The first call.** The sampler compares against whatever `S+0x90..` holds, and nothing
seeds it, so the first step is a one-off jump. It only moves the layers' phases and
scrolls by an arbitrary amount.

### Where the mist draws, and with what (2026-10-04, `pulse-mist`)

- **Under the HUD.** A live dump of the render queue (`display+0x16a0`, count at
  `+0x5520`, `g_display = *0x08abf5d4`) on Fort Gale holds the mist node
  (vtable `0x08ad0f44`) at key `0x4f000000`. The HUD's `Image` widgets (vtable
  `0x08acce34`, [head2head.md](head2head.md)) sit at `0x58......`, and the 3-D widget
  views (`Mode3D_EnterView`, `0x52000001`/`0x60000001`/`0x65000001`) above that. The
  bloom (`0x08ad148c`) is last, at `0x70......`. The queue sorts ascending
  (`Gfx_CompareQueueKeys`), so the mist draws after every world layer
  (`0x30`..`0x4d`), in the screen flash's own layer, and before the HUD. Read live, **88**.
- **The glow mask is protected.** `WeatherMist_Draw` calls
  `Bloom_SetGlowMaskWritable(g_bloom, 0)` (`0x08907828`) before drawing, as
  `ScreenFlash_Draw` does: the mist never feeds the bloom.
- **The texture.** `Data\Tex\ScreenFX\Mist.mip` is a `128 x 64` 8-bit paletted image
  whose palette is white with a ramped alpha. The frame's texture function is
  `GU_TFX_MODULATE`/`GU_TCC_RGBA` ([mesh-draw.md](mesh-draw.md)) and its filter is
  bilinear on magnification, so a layer adds `texel alpha * vertex alpha` of white.
  The vertex colour is the float colour truncated to bytes.
- **The opacity's start.** `Weather_Construct` sets both `+0x450` and its target
  `+0x454` to `Alpha`, and the ease is `n = (int)(dt / 0.016666668)` steps of
  `+= (target - it) * 0.1`.

### Played, and checked against the original (2026-10-04, `pulse-mist`)

`oag_fx::mist` (the law and the pipeline) and `oag_raceplay::scenery_fx::mist`
(the opacity, the drift and the edges). Off the disc's own `Mist.mip` and `<Weather>`
values; a circuit whose `Tex` does not decode draws no mist and says so in the load report.

**The draw law against the original's pixels.** At a stationary pose, the original's
opacity was poked to `0` and back, and its
added light was predicted from the quad UVs and colours dumped in the same pause, the
unswizzled `Mist.mip` alpha, bilinear repeat sampling and the byte-truncated alpha
(`predict.py`). Masked to pixels the rest of the scene left alone:

| Pose | Predicted mean | Measured mean | Median residual | Correlation |
| --- | ---: | ---: | ---: | ---: |
| Fort Gale White start line | 29.7 | 30.2 | 3.0 | 0.84 |
| Outpost 7 White, section 2 forced open | 27.8 | 25.4 | 1.0 | 0.92 |
| Ours, Fort Gale start, from our own dumped UVs | 39.5 | 37.2 | 0.4 | 0.96 |

The same check with the quad mirrored in `u`, `v` or both gives correlations of
`-0.36`, `0.03` and `-0.28`, so the corner mapping is measured rather than assumed.
The original's residual includes the drift between the dump and the frame grab.
Ours draws a different random offset and phase, so its mean differs per frame (texel
sampling, not a gain): `37` at our start against the original's `30`.

**Frames at player size**: `cmp-start.png` (original
left, ours right) and `cmp-start-diff.png` (each one's on/off difference, times 3);
`cmp-fg-run.png` (Fort Gale driving: open, tunnel, a left turn, original left);
`cmp-o7-and-turn.png`: Outpost 7's start line, a matched stationary pose, both
without mist (covered section 1); then the original forced open beside ours in open
sections 7 and 11 (`--autopilot`, opacity `0.30` and `0.29`, mean add `32` and `28`);
then a held left turn. In both games the open reads as a soft white haze over the whole
world and none of the HUD, and a covered section (Fort Gale's tunnel, Outpost 7's start
and sections 1 to 6) shows none.

**Not matched, and why.** The frames are not a matched pose while driving: the
original's craft hit walls and its random offsets differ, so the haze's pattern differs
frame to frame. The first sampler step and the layers' starting `t` are chosen (see
`oag_fx::mist`). Not compared: a climb or a dive, and Fort Gale's rain lens over
the mist.

## The enhanced weather (ours, 2026-10-29)

**Chosen, not measured; no confidence score.** The original's drops and flakes never
touch geometry (`Modifier_WrapBox` only wraps and blows them), so it has no splash.
`[render_profiles.<title>] weather` (menu row WEATHER, `--weather`) is `original`
(the default, the frame as above, byte-identical to a build without the row) or
`enhanced`. The row is offered where `Title::weather` says the weather is played
(Pulse, both pressings; hidden elsewhere).

- **Hits.** Once a tick, in the open only (no hits while the box sits at a covered
  section's anchor, as the original's cover says, and **none whose own point lies in a
  covered section**: `RaceView::point_is_under_cover` takes the section of the spline sample
  nearest the hit and tests it with `Section_IsCovered`'s mask, so the drops the open
  box throws past a tunnel mouth splash nowhere under the roof; a point the spline cannot
  place counts as open, chosen), each live drop's last move in the
  world (`[p - wind, p]`, `oag_fx::psys::System::world_positions` and the pool's wind
  step) is cast against the circuit's collision with the same read-only floor cast the
  blob shadows use (`RaceSim::floor_crossing`, hoverable surfaces, from above). The pool is
  not touched and the simulation never knows.
- **Rain**: a ring flat on the road, fading over 0.35 s, and three droplets thrown up
  and back under a chosen gravity. Sizes (chosen; a quarter of the first version's, on a
  play report of 2026-10-29): `RING_RADIUS` 0.125 to 0.65, `DROPLET_SIZE` 0.075,
  `FLAKE_SIZE` 0.16 (see "Snow melt"), `LIFT` 0.03, `SPRAY_UP` 1.75 to 3.0, `SPRAY_OUT` 1.0, `GRAVITY`
  13.75 (speeds and gravity scale with the lengths, so a droplet's flight time is as before). **Snow**: one flake that settles on the road and
  melts over 0.8 s ("Snow melt" below). At most `splash::CAPACITY` (48) alive; a hit past it is
  dropped. Own `Rng` seed, so the drops' stream is the original's either way.
- **Art.** The disc has no splash sprite, so the ring and the dot are this project's:
  `assets/fallback/Data/Psys/Tex/OAGSplash.oagmask` (`scripts/gen-fallback-splash-art.py`),
  served by the fallback layer ([asset-layers.md](../../../architecture/asset-layers.md))
  and placed on the particle sheet after every effect's sprite. The loader report
  says `weather: splash art ... (ours)`.
- **The wet road** (`oag_mesh` `wet.wesl`, `Fog::wet`, `Race::wet_road`). The original has no
  wet road either, so this is ours too. At `enhanced`, a rain circuit's road is darkened
  and given a Fresnel reflection of the sky (the circuit's own fog colour), growing
  linearly over `WET_RAMP_SECONDS` (40 s of weather clock) from dry to full. The road is
  the batches whose texture label contains `surface` (`Dsurface6_*` on Fort Gale; 9
  textures, 185 of 1,394 draws), marked per vertex in `GpuVertex::texcoord2.x`
  (`ROAD_MARK`) at load: a name test on the artists' own naming, chosen because no field on
  the disc says "road". Snow stays dry. **Cover is decided per draw at load, not by the camera**:
  `scenery_fx::weather::dry_covered_road` clears `ROAD_MARK` on every vertex of a draw
  whose scene node a covered section governs (`oag_vex::pvs::governing_sections`, the
  rule the PVS places draws by; Fort Gale: 12,867 of 34,150 marked vertices), so roofed
  road is dry wherever the camera is and the open road seen from inside a tunnel is wet.
  A tunnel's road in a section with no `weatherPos` anchor stays open, as in the
  original's own cover test. The other circuits' road texture names are unchecked
  (Outpost 7 is snow and unaffected).
  Constants (`WET_DARKEN` 0.42, grazing sky share 0.85, face-on 0.06) are chosen, not
  measured. At `original` `Fog::wet` is exactly `0.0`; the shader takes a branch on it, so
  the frame is byte-identical (8 of 8 `cmp` on `14_Track` and `07_Track` at ticks 600,
  1000, 1500 and 2000).
- **The road spray** (`scenery_fx::spray`, `RaceView::spray_emitters`). The original's craft
  throw no spray off a wet road either; ours (chosen, not measured, no confidence score).
  At `enhanced` every racing craft, player and AI, throws small translucent droplets from
  the road under its two rear corners (a ray along its own down axis within 2.5 hull
  heights, so a craft off a jump throws none), at `MAX_PER_TICK` (5) times the road's
  `wet_road()` times its speed over `FULL_SPEED_KMH` (600 km/h) per tick, none below 60 km/h.
  Droplets are born anywhere along the path the craft covered that tick, carry a tenth of
  its speed and are stopped by drag, kick up 1 to 3 units a second and live 0.35 s at
  0.15 half-size and at most 0.4 alpha: a fine mist, not a cloud. Dry road (rain not yet
  fallen, snow, or a covered section by `RaceView::point_is_under_cover`) throws nothing.
  Capped at `spray::CAPACITY` (320 droplets, 1,920 vertices against the particle buffer's
  49,152), own random stream, drawn through the splash art's dot cell into the alpha list
  from the craft's between-ticks pose; nothing runs at `original`. The spawn is stepped per
  tick, only the pose it reads is interpolated. Cost on `14_Track` (same recipe as above,
  seed 1): CPU p50 5.51 and 5.51 ms before, 5.87 and 5.54 ms after (the unchanged build
  moves 0.0 to 0.4 ms between runs); final state hash the same.
  **The mist** (`spray::Spray::mist`, chosen, not measured, no confidence score), added
  because the droplets die under the hull and the far chase camera never saw a craft's own
  spray: at `MIST_MAX_PER_TICK` (1) per craft per tick on the droplets' wet-and-speed rule,
  from the same emitters (so none on a covered section), the soft dot of the splash art as a
  puff of 0.8 growing to 3 half-size, alpha at most 0.12 (in over the first 8 % of its 1.4 s,
  out over the rest), born above the road at the rear corners, rising 2 to 4 units a second
  with a 4-unit sideways spread and carried at 98 % of the craft's speed (so it trails the
  craft instead of being left behind the camera in a tenth of a second). Capped at
  `MIST_CAPACITY` (240 puffs), own random stream apart from the droplets' (the droplets are
  unchanged). A close or cockpit view mostly sees none: the camera sits inside the gap the
  puffs open.
- **Cost**, whole-race bench recipe (`OAG_RENDER_BENCH_RACE`, single race, seed 1,
  autopilot, 1280x720, first 3,000 ticks, debug profile at opt-level 2, taken under the gate lock,
  load average 2 to 10 at start, adapter RADV). CPU ms a frame, p50 (mean): Fort Gale
  `14_Track\track.vex` before 4.30 to 4.33 (4.45 to 4.51), `original` 4.36 (4.47), `enhanced`
  4.40 (4.54); Outpost 7 `07_Track\track.vex` before 5.67 (5.74 to 5.75), `original` 5.61 (5.71),
  `enhanced` 5.63 (5.68). Two runs of the unchanged build differ by about 0.07 ms, so
  `enhanced` is within a tenth of a millisecond of `original`; GPU p50 is unchanged
  (0.305 and 0.389 ms) and the final state hash is the same in all runs. The `original`
  path runs nothing. Not measured on a Deck or a phone.
- **Evidence.** `crates/raceplay/tests/weather_splash_ground_truth.rs`: an original and
  an enhanced race stepped together hash identically every tick, the enhanced draw lists
  begin with the original's byte for byte, every splash lies on a floor, and the enhanced
  race throws splashes on 1,041 of 1,500 ticks on Fort Gale and 569 on Outpost 7.
- **PS2** loads the same circuits' weather (`circuit_weather`) and the art (a load test on
  `14_Track`); inherited from the PSP, not seen on a PS2 frame.

### Snow melt (ours, 2026-11-12)

**Chosen, not measured; no confidence score.** The request was for flakes that hit
the track and melt, very subtly. The hits were already found (Outpost 7, 1,500 ticks of
`PlayerInputs::none()` under the autopilot: 61 flakes settle, 51 of them ahead of the
craft); what failed was the flake's own life, `splash::flake`:

- **A craft passes a flake it has met in 0.3 s (median, 18 ticks) and at most 0.65 s
  (39 ticks)**, at 450 km/h. The old flake faded in over 0.4 s (a quarter of 1.6 s), so
  none of the 51 flakes landing ahead of the craft had reached 80 % of its peak alpha
  before the craft passed it (0 of 51); the 1.6 s of fade-out then played behind the
  camera. What a player saw: one to two pixel specks (measured in 1280x720 crops), brightest at +186 per pixel
  on a 255 scale at mid-life, more than three times the falling snow's own +58
  bound (above), on 10 of 22 frames of a 25-tick grid over ticks 825 to 1350.
- **Now**: in over 0.06 s (4 ticks), out to nothing over 0.8 s while the half-size
  shrinks from 0.16 to 0.6 of that; peak alpha 0.35 (`SNOW_PEAK`, additive, about +80 per
  pixel against the +58 of a falling flake's speck). 40 of the 51 flakes landing ahead
  reach 80 % of the peak before the craft passes them; the other 11 are passed within a few ticks of landing (not measured further).
  The same grid: 187 pixels differ from `original` before, 303 after; brightest 186 before,
  81 after; the same 10 of 22 frames carry a flake, because hits are rare (one per 25 ticks
  in the open) and none land before tick about 800 (the start sits under cover, where the
  pool is held at the anchor).
- Alpha and shrink end at nothing together, so nothing pops.
- **Test.** `splash::tests::a_snow_hit_shows_within_two_ticks` and
  `a_flake_melts_away_to_nothing_and_shrinks_as_it_goes` (red on the old constants), and
  `weather_splash_ground_truth::snow_settles_on_outpost_7s_road_and_original_draws_none`
  (the 40 of 51, `0 of 51` on the old constants).
- **Reproduce.** `oag-game --no-audio --race --track 'Data\Environments\07_Track\track.vex'
  --team FEISAR --autopilot --weather enhanced|original --ticks N --size 1280x720
  --screenshot F <pulse-psp-usa.chd>` for N in 825, 850 ... 1350, then diff each
  enhanced frame against its `original` twin.
- **Cross-title.** Only Pulse plays weather (`Title::weather`: `Played` on Pulse, PSP and
  PS2; `Unplayed` on Pure, HD, 2048 and Omega). HD authors no `WO_SNOW`
  (`hd_does_not_ask_for_the_effects_its_disc_does_not_author`). Pulse PS2 EU on `07_Track`
  loads the same `WO_SNOW` and splash art and draws flakes (15 pixels differ from
  `original` at tick 1075): **ported**. 2048 and Omega: not checkable, their weather is
  not played and no snow effect was read there.

### The lens drops slide outward while boosting (ours, 2026-10-31)

**Chosen, not measured; the original has no such behaviour.** At `enhanced`, while the
viewed craft's speed-pad timer (`pad_timer`) or Turbo timer (`turbo_timer`) runs, every live
`WO_RAIN_LENS` droplet is pushed outward on the glass: each tick its position in the glass's
x-z plane moves by `2.0 * ease * dt` of its own offset from the screen centre, so drops near
the centre move slowest and the edge drops fastest. `ease` rises toward 1 at 10 per second
while boosting and falls toward 0 at 5 per second afterwards (a few ticks either way); at 0
the lens runs the original's law with nothing added. Render-side only: no `World` field, no
hash input (`Lens::set_boosting`, `crates/raceplay/src/scenery_fx/lens.rs`). At `original` the
caller never sets it, so the lens is the original's. A mod-driven weather forces the enhanced
extras on and so this too. The single lens follows the viewed craft (the player's, or the
spectated one); a split seat's lens is not separate in this code.
Evidence: `weather_ground_truth::the_lens_drops_slide_outward_while_boosting` (never-asked
and told-`false` lenses hash alike bit for bit; a boosting one's mean radius is more than
1.3 times the plain one's; it settles to 0).
Title check: HD, 2048 and Omega: not checkable here, the lens is Pulse-only code.

## Not done, and why

- **The noise clock** is the manager's `0x08ab224c` (seconds, measured: it ran `0.57` per
  wall second under a slow emulator); ours is the race clock and a seeded table.
- **The original updates at its frame rate**: the wind step is not scaled by `dt`, so on the
  PSP's 30 fps the fall is half as fast in time. Ours is 60 Hz.
- **Other titles.** The PS2 disc authors `<Weather>` on `07`, `11` (not on the PSP disc) and
  `14`; since 2026-10-17 it is loaded and reported there (`circuit_weather`). Compared on PS2 frames
  2026-12-26: ours draws no mist on that disc ("Where PS2 keeps it in memory"). Wipeout HD carries
  neither effect.
- **The PS2 executable has the same law** (2026-10-04, static, confidence **75**). In
  `SCES_547.48` the `TrackStartup` parser `FUN_00146668` reads the same attribute list
  (`MistInside` at `0x002a46f8`, referenced at `0x00146870`). Under the same gate
  (`DAT_002dabd0 < 0xe || DAT_002dab08 < 5`, and not mode `6`), it builds a `0x890`-byte
  node through `FUN_001c4b58`. That node has the PSP `Weather_Construct`'s shape: a
  `0x2c0`-byte mist node (`FUN_001ccb28`), the `EnvPsys` spawned as `FXW1` and the
  `ScreenPsys` as `FXW2` in mode `2`. PS2 `WO_SNOW` sets `0x800` as well (flags
  `0x5041805`). Nothing PS2-specific was run live. PS2 is corroboration only, so if the
  PS2 weather is wired, it plays the PSP law. Not wired: the PS2 port's circuits
  load no weather here.

## Switching the weather off in a running race (2026-12-26)

`ParticleSystem_DrawEmitterPool` (`0x08918bf8`) keeps the instance in `s0` and reads its resource at
instance `+0x20`, then switches on resource `+0xb8`. The lens instance is node `+0x84`, the rain or snow instance
node `+0x88`: writing `9` to each resource's `+0xb8` draws neither. The mist is switched off by writing `0` to
the node's opacity and target (`+0x450`/`+0x454`) before `Weather_Update` runs, which copies the opacity into the
overlay's `+0x94`. Checked on PPSSPP (software renderer): between two frames of one state at one stop, with and
without the writes, the difference is the mist veil and the drops alone (`docs/tools/compare-page.md`, "Weather in
a pair"). Confidence **90**.


## Where PS2 keeps it in memory (2026-12-26)

Read out of the EE RAM of 39 PCSX2 savestates on circuits `07`, `11` and `14` (`SCES_547.48`); `scripts/ps2_weather.py`
finds it by shape. The overlay is the PSP's (constants `0.02, 1.0, 0.8` at `+0x88`, opacity `+0x94`, the layer fields
at the PSP offsets), and the node holds the lens at `+0x84`, the rain or snow at `+0x88` and the overlay at `+0x90` as
on PSP, but the opacity is at `+0x444` and its target at `+0x448`. Under a roof the target reads `0` and the lens is
dry, as on PSP. Writing both to `0` and each effect resource's draw index to `9` removes the mist, rain, snow and
drops from the frame. Confidence **85** for the node and the writes.

Every state's two layers still hold what `WeatherMist_Construct` sets (phases `0` and `0.5`, no scroll, no turn), after
the craft had been flown along the lap. So either the PS2 mist does not move, or its step keeps its state elsewhere;
not read. The mist itself is very faint in the PS2 frame: about 0.5 of 255 in flat areas at opacity `0.3`.
