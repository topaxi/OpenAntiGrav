# Wipeout HD / Fury: the Quake - fired by state 2, a wave of fire and a lifted road

**Binary:** `EBOOT.elf` (`/hdfury/EBOOT-ps3-hdfury-eu.elf`), PowerPC, big endian. 2026-10-12, lane
`hd-quake-render`. Read with the Ghidra bridge, `scripts/ps3-toc.py` (every function in this
module takes TOC `0x008ad4d8`, so the decompiler's `PTR_*` loads are right), live memory on RPCS3
and a film of a fired Quake. Pulse's Quake is
[`../psp-pulse-usa/cannon-quake-leachbeam.md`](../psp-pulse-usa/cannon-quake-leachbeam.md); the
HD module is the same machine with a second way to move the road.

## Names

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x00147d18` | `QuakeManager_Fire` | 85 | Clears slot `+0x200` bit `0x8`, writes the spent state `-1` to slot `+0x204`, arms the Quake object at `manager + 0x6c` (`+0x40 = 1`, `+0x44` the firing craft, `+0x48` a fire counter), calls `Quake_Init` and a cue (`0x0012d8c8(2)`). State 2's handler sets that bit. Live: state 2 written, triangle pressed, a wave leaves. |
| `0x001560b0` | `Quake_Init` | 90 | Locates the craft on the track (`0x002d10f0` returns the `AI track data` resource), arms the launch span through `0x002d44c8` with a lead of `+-15.0` (`0x41700000`, the sign from the craft's heading; the CPU span alone, not the visible wave), takes the start node and the speed ("Where the wave stands"), and sets the busy byte `quake + 0x4c`. The Pulse `Quake_Init`'s shape. |
| `0x002d2a78` | `Quake_Update` | 75 | Per frame: age `+0x140 += dt`, the wave's `t` `+0x148` advanced by `dt * (+-270) / segment`, the two edge points from `Quake_SampleSpan`, then the first-frame `Psys` spawn of `WO_QUAKE` and `~QUAKETRAVEL` (both strings attribute to it through `ps3-toc.py attrib`). The decompile truncates at the AltiVec blocks (`halt_baddata`), so the matrix build is read from the disassembly only in part. |
| `0x002d2630` | `Quake_SampleSpan` | 92 | `(span, &A, &B, &scale, &valid)`: two points across the road at the wave's node, shifted `25 + 10 * age` along its tangent ("Where the wave stands"), the amplitude into `+0x380`. Piecewise: `age * 40` below `0.3`, then `12 - 12 (age - 0.3) / (5 - 0.3)` (constants `0x008b3c48/4c/50`: `0.3`, `12.0`, `40.0`). |
| `0x002d3760` | `Quake_UpdateSpan` | 70 | Walks a span record's packed `short3` vertices and adds or subtracts a displacement: Pulse's `Quake_UpdateSpan` on the same `0x80`-byte record (`+0x3a` vertex stride, `+0x3c` parameter stride, `+0x50` count). The constants are Pulse's (`12.0`, `0.3`, `50.0`, `25.0`: `0x008b3c4c/48/54/58`). |
| `0x00ae98c0` | `g_quake` (data) | 85 | The singleton `0x008b3c38` points at; layout below, measured live. |

`0x002d44c8` (`ArmSpan`), `0x002d10f0` (the track-data accessor) and the other fifteen functions
of `0x002d0f90..0x002d49dc` (`Quake_Importer.cpp` at `0x007a11d0` attributes `0x002d1178`,
`0x002d11c0`, `0x002d14e8`, `0x002d1840`, `0x002d1f98`) are read in outline and not renamed.

## Which held weapon is the Quake: state 2

`Weapon_FireFromSlot` (`0x0012d970`) indexes sixteen handlers (table `0x0012d9b8`). State 2's
(`0x0012daa0`) sets slot `+0x200` bit `0x8` and calls `0x00129048(2)`; `QuakeManager_Fire` is the
consumer of exactly that bit. Confidence 90, plus live: the Quake of `rpcs3-capture.md`'s
"state 2, unresolved" row (a burst `3.4 s` after the shot, filling half the frame) is this wave.

## The state, measured live: `g_quake` at `0x00ae98c0`

`scripts/rpcs3-hd-quake-poll.py`: `/proc/<pid>/mem` at about 100 Hz, no pause, a Quake fired from
the grid. Confidence 85 (one boot, 1,259 samples; every field below follows the same law the
Pulse page recovered).

| Offset | Value | Reading |
| ---: | --- | --- |
| `+0x70` | `5.0` | lifetime |
| `+0x140` | `0.0141 .. 5` | age, game seconds (the HUD clock's, not the host's) |
| `+0x148` | `0.4504 +` | the wave's `t` on its path; `0.45041 -> 0.51023` over `1.1234 s` is `270 u/s` over a `5,071`-unit path |
| `+0x150` | `270.0` | signed speed: `270.0` times the Quake's authored factor for the speed class, `1.0` on this Venom race ("Where the wave stands") |
| `+0x78` | `1` | spans in flight (`0..2`) |
| `+0x380` | `0.566, 11.965, 9.898` at ages `0.0141, 0.3138, 1.1234` | amplitude: `40 * age` to `0.3 s`, then `12 - 12 (age - 0.3) / 4.7`; every sampled value is within `0.005` of it |

## The road: a vertex program, and the registers it reads

Wipeout HD builds a `Static` and a `StaticQuake` permutation of a material's vertex program (the
class is the `[0]` half of the variant key, `docs/formats/rcsmaterial.md`). The two differ by a
displacement in front of the transform. Decoded with `scripts/ps3-microcode.py vp-file` from
`talons_junction/materials/track_surface.rcsmaterial`, vertex block 40 (confidence 85; every
instruction read, the registers' meaning confirmed live):

```text
P   = pos * c[210] + c[211]                 world position (positionScale, positionBias)
M   = (A + B) / 2                            A = c[208] quakePointA, B = c[207] quakePointB
d   = |(A - P) x c[209].xyz| / c[209].w      distance from the line AB   (quakeOffset)
lift = B.w * cos(min(d / A.w, pi/2)) * sqrt(saturate(1 - |M - P| / A.w))
P'  = P + c[206].xyz * lift                  quakeTrackUpNormal
```

`d` is `P`'s distance from the line through the two edge points, which runs across the road, so the
bump is a quarter cosine along the track, and the second factor clips it to a disc of radius `A.w`
round the midpoint. The normal is not touched.

**What the registers hold** (`scripts/rpcs3-hd-whiteout.py --quake --no-targets` with
`HOOK_RING_ONLY=1`, `scripts/hd-quake-uniforms.py`; two boots' frames, confidence 85):

| Register | Reading | Live values |
| --- | --- | --- |
| `c[207]` `quakePointB` | `xyz` a track-edge point at the wave, `w` the amplitude | `(251.09, -49.27, -162.18, 9.561)` and, a second frame, `(459.09, -32.61, -48.17, 10.772)` |
| `c[208]` `quakePointA` | `xyz` the other edge point, `w` the radius | `(252.89, -42.47, -201.26, 60.0)`; `A.w` was `60.0` in every frame (two moments of two waves), **constant** |
| `c[209]` `quakeOffset` | `xyz = B - A`, `w = |B - A|` | `(-1.80, -6.80, 39.08, 39.71)`: the road's width, `39.71`, equals `|B - A|` |
| `c[206]` `quakeTrackUpNormal` | the road's up at the wave | `(-0.044, 0.977, 0.207)` on a banked stretch, `(-0.069, 0.997, 0.047)` further on |

`B.w` is `g_quake + 0x380`, the amplitude above: in the second frame the eye (`x = 274.0`, the
camera, `c[465]` of the other programs) was `185` units from `B`, which at `270 u/s` from a `15`-unit
lead is age `0.63 s` and `amplitude(0.63) = 11.2` against `10.772` read; the craft had moved from
where the wave was fired, so the two agree to the capture's accuracy and no better. The two `StaticQuake` groups of one frame differ by `6.8` units in `B` and `0.064` in
`B.w`, about one and a half ticks: the registers are set per span, a span a frame ahead of its
neighbour, as Pulse's ripple page records.

**Which draws run it**: `scripts/hd-quake-vp-class.py` renders every vertex program a dumped
frame uploads and calls the one with a `COS` a `StaticQuake`. A frame with no wave: none. With the
wave 400 units from the eye, 8 of 596 scene-target draws; 190 units away, **50 of 596**, ten distinct
programs. Matching those programs' bytes against Talon's Junction's materials finds `track_wall`,
`track_surface`, the pad and glass families: walls and road both, not the road alone. The 50
draws of the second frame are **50 distinct chunks** (distinct index-buffer offset and batch), each
drawn once. Of the
disc's 1,632 materials, **381 ship a `StaticQuake` row** (`oag_rcs::rcsmaterial::Class`: 377 beside a
`Static` row, 4 alone); on Talon's Junction **281 of this project's 2,211 draws** are of such a
material. **Which chunks the original draws under that class is not established**: none in a frame
dumped right after the shot, 8 with the wave far, 50 with it near, so it is not "every flagged chunk
while a Quake is up"; the draw units differ (this project's `DrawCall` against the original's chunk
draws) and the flagged draws within a radius `R` of the second frame's midpoint, bounds included, are
`15, 21, 22, 22, 27, 30, 36, 53` at `R = 40, 60, 80, 100, 120, 150, 200, 300`, so no radius reproduces
50 cleanly. Ours lifts every vertex of a flagged material inside `A.w = 60` of the midpoint, which
is the program's own reach, and may lift chunks the original does not issue as `StaticQuake`.

## What a player sees, from the original (RPCS3, Talon's Junction, a craft at rest)

`scripts/rpcs3-hd-quake.py`: state 2 written, triangle pressed after the `GO`, filmed at 30 fps;
frames read at the HUD clock, the wave leaving a craft that stands on the grid.

- **At the shot (race clock `7.2`)**: a yellow-white wash across the whole picture with orange
  streaks, the green pipes turned lime and the hull orange. A fire band across the **full road
  width**, wall to wall, close to the craft.
- **`7.3` to `8.0`**: the band shrinks with distance down the straight and stays as wide as the
  road: an orange-yellow line of fire, sparks and debris, with a dusty smear behind it. It reaches
  the far gantry about `0.5 s` after the shot; at `270 u/s` that is the measured speed.
- **A wave that overtakes the craft** (`--ahead 110`: the craft moved forward after the shot, the
  wave arrives `0.4 s` later): the scene goes yellow and white for about a third of a second, the
  walls and pipes lean, and the camera rises and falls as the road under it does.

## What this project draws now

- **The ride** (2026-12-01): `oag_title::weapons::QuakeHit::WaveRise` is the law above.
  `oag_weapons::projectile::quake::rise_lift` keeps `Ship::quake_lift` as `offset`'s length, the
  hit reads it after the tick's fall, and the drawn hull, both chase rigs, the extra split-screen
  views and the cockpit eye are moved by it along the craft's up. The road and fire sit on the
  same line, the launch lead ahead of the wave. Ground truth, over every tick of a wave from 150
  units back:
  [`quake_orientation_ground_truth.rs`](../../../../crates/raceplay/tests/quake_orientation_ground_truth.rs)
  (eye at least 1.5 and hull origin at least 0.9 above the lifted road; before, `-3.4` and `-6.7`).
  **Ours differs:** **the hull stays drawn** at the top of the lift, where the original stops
  drawing it. The road, the fire, the ride, the hit and the mine trip share one line,
  `RaceSim::quake_line` ("Where the wave stands").

- **The fire** - `WO_QUAKE`, HD's own file (`DATA02.PSARC:/data/psys/wo_quake.pob`, five emitters:
  `WO_QUAKE`, `molten_debris_colliding`, `debris`, `FIRE_STREAKS`, `SPARKS`), is played with the
  **emitter extent law** Pulse's line emitter has (`oag_title::Effects::extents`, HD lists
  `WO_QUAKE`) and its own five `.gtf` sprites (`Effects::sprites`). Before, it was one offset
  blob of grey puffs. **Inherited from Pulse, matched to the film by eye**: a band as wide as the
  road, as bright, at the same speed; HD's own `ParticleSystem_EmitLine` is not read, so the law is
  not a measurement of HD. No confidence score.
- **The road** - `GpuVertex::quake`, `Scene::quake` and `crates/mesh-render/shaders/quake.wesl`: the
  program above, for the surfaces of materials that ship a `StaticQuake` row (2048 and Omega:
  the shapes the original flags as road, "Which chunks lift"), fed the two edge
  points the particle wave already rides, the track's up there, `oag_raceplay::quake_ripple::amplitude(age)`
  and `A.w = 60`. Ground truth: `crates/mesh-render/tests/hd_quake_lift.rs` (the GPU against the
  program's own arithmetic, one marked and one unmarked triangle, amplitude zero the identity) and
  `crates/raceplay/tests/quake_orientation_ground_truth.rs` (the flag on Talon's Junction's draws, and on
  none of Pulse's).
- **Pulse, Pure and the PS2 are pixel-identical** to `60e7c0706` with a Quake in flight (AE `0` at
  six, four and two ticks), and HD with no wave is too: nothing but a `StaticQuake` material
  carried the flag then.

## Open

- **The top item: which flagged chunks the original lifts.** The dump above shows a selection by
  something this page has not recovered (span membership is the likely rule: the table's batches are
  the ones `Quake_UpdateSpan` walks). If it is narrower than "flagged material within `A.w`", ours
  over-lifts (walls and pipes the original leaves still).
- **The stationary-craft pair does not show the lift matching.** At `7.3` the film's walls and road
  look straight where ours bends them; the evidence that the lift is real and large is the decoded
  program, the live registers and the overtaking film (`--ahead 110`), not that pair, which is too
  washed out beside the band to judge by eye.
- **The launch white-out and the scene-wide yellow tint.** Ours has the fire and no wash. The tint
  tints the HUD's translucent panels and the hull as well, so it is not a mesh effect; none of the
  twelve callers of `SpuLight_AddCandidate` (`0x006778c8`) is in this module, and `Quake_Update`'s
  callees (twenty-four, listed from its `bl` sites) include no flash. Not found.
- **The pale flat plane** ours draws on a wall in the first ticks is the `molten_debris_colliding`
  emitter's own sprite (`molten_debris_64x64.gtf`): with only that emitter's sprite kept it is the
  whole of it, and with it procedural it is gone. A "colliding" emitter's particles may lie on the
  surface they hit (flat decals) where ours billboards them; the film shows pale translucent planes
  of a similar kind on the walls at `7.3` to `7.7`, so it is unjudged, not wrong.
- **`Quake_UpdateSpan` (`0x002d3760`) on HD** rewrites packed `short3` positions on the CPU as
  Pulse's does, and every HD circuit authors a `Quake` node (class `0x3c7`, `Quake_Importer.cpp`)
  whose span table `oag_vex::quake::spans` cannot read: it is big-endian (`quake span records ends
  at 57985050080 but the file is 3066400 bytes` on Talon's Junction). Whether that CPU write also
  reaches what the RSX draws, in addition to the shader, is unmeasured.
- ~~**The launch lead, and our road wave trailing the original's**~~: closed 2026-12-24, "Where the wave
  stands".
- **The wave's light on the road and walls.** With the wave matched in place, the original's frame is
  washed orange around the fire and ours stays blue. A brightness question, not a position one.

- **The same ship and circuit.** The original film is the Fury campaign's first event (a dark delta
  hull no team here matches); ours is the default Assegai. The wave, not the craft, is compared.

## Where the wave stands (2026-12-24)

Read at instruction level and matched to the `StaticQuake` registers of the running original (RPCS3,
Talon's Junction). The centre law, the start and the walk: **94**. The class factor: **90**.

**Start** (`Quake_Init`, `0x001560b0`). The wave takes the craft's own track cursor (`craft + 0x7820`:
`+0x8` the node's index, `+0xc` the node) into `g_quake + 0x154`, with the distance past the node
`+0x15c = 0`. So it starts **on a node**, not at the craft.

**Speed** (`+0x150`). Outside an Eliminator, `270.0 * factor`, always forward, where the factor is the
Quake's `WeaponStats` float for the race's speed class (`[0x00936fe8 + 0xd4]`): `+0x74` Venom, `+0x78` Flash, `+0x7c`
Rapier, `+0x80` Phantom. The disc's table reads `1.0, 1.1, 1.3, 1.5` in memory. In an
Eliminator (mode 8 or 20, byte `0x009384e1` clear), `270.0` with no factor, signed by the way the craft faces. Live: `270.0` on
Venom, and `351.0` (`270 * 1.3`) with the class index set to 2.

**Walk** (`Quake_Update`, `0x002d2a78`). `+0x15c += speed * dt`, spent over the **straight chords between nodes**
(records of `0x70` bytes, positions in memory 3 units over the road). Past a path's last node it goes on at
the next path's node 0, and the gap between the two (5.97 and 6.25 units on this circuit) costs nothing. The walked
length equals `270 * age` to `0.01` in every sample of four runs, junctions included.

**Centre** (`Quake_SampleSpan`, `0x002d2630`):

```text
P      = lerp(node.pos, next.pos)                 node + 0x00
T, R   = lerp(tangent), lerp(lateral)             node + 0x10, node + 0x30
lead   = age * 50 / lifetime + 25                 50.0 at 0x008b3c54, 25.0 at 0x008b3c58, lifetime 5.0
centre = P + T * lead                             minus when the speed is negative
A, B   = centre - R * node[0x44], centre + R * node[0x48]
```

The lead runs straight along the tangent, so on a bend the line leaves the road's centre. This is
2048's and Omega's law to the constant. The fitted `28.1` of "The firer's own lift" is this law: `25`,
plus the `2.16` units from the craft on its grid slot to its node, plus `10` a second. The
`15.0` in `Quake_Init` arms the CPU span through `0x002d44c8` and does not move the visible wave.

**Who asks for the height.** `Quake_SpanIntensityAt` (`0x002d2068`) measures the 3D distance to the
infinite line `AB`, with the ends each extended by **half** of `|AB|` (`0.5` at `0x008b3ca4`). Beside
the craft's update it is called from `0x0011b034` (the Mine's module) and `0x0012ea74` (the Bomb's),
so both trip on the same query (80).

**Against the original**, the larger error of the two edge points in units, ours at the same age:

| Age (s) | Before | After |
| ---: | ---: | ---: |
| 0.583 | 9.08 | 0.01 |
| 0.976 | 5.95 | 0.01 |
| 1.182 | 8.09 | 0.02 |
| 1.493 | 22.26 | 0.11 |
| 2.375 | 26.89 | 0.14 |
| 2.479 | 28.77 | 0.07 |
| 2.681 | 32.72 | 0.35 |
| 3.647 | 57.08 | 0.41 |
| 3.767 | 58.54 | 0.03 |
| 3.980 | 60.54 | 0.02 |
| 3.996 | 60.72 | 0.05 |
| 4.069 | 61.48 | 0.01 |

Before, a Rapier or Phantom wave also ran at `270` for `351` and `405`.

**Ours**: `RaceSim::quake_start`, `quake_walked` and `quake_line`
([`single_instance.rs`](../../../../crates/raceplay/src/weapons/single_instance.rs)), for every title
whose `QuakeHit` is `WaveRise` (HD, 2048, Omega). Ground truth:
`the_road_wave_stands_where_the_running_original_puts_it`
([`quake_orientation_ground_truth.rs`](../../../../crates/raceplay/tests/quake_orientation_ground_truth.rs)).

**The firer's own lift is close, not exact**: from the grid ours reads `0.397 0.623 0.769 0.698 0.198 0`
against rest 1's `0.390 0.608 0.728 0.618 0.118 0`, at most `0.08` units over. The age of the
original's first tick is not known to better than a tick, which is a candidate (50).

**Not checked live on 2048 or Omega**: both are static reads.

## The lift's law (2026-12-01)

Read off `EBOOT.elf` with `llvm-objdump`, TOC constants resolved with `scripts/ps3-toc.py`, and
matched to the memory reads of the next section. Lane `hd-quake-camera`.

| Address | Name | Confidence | What it does |
| --- | --- | ---: | --- |
| `0x002d2590` | `Quake_ProximityToCraft` | 85 | Finds the craft by its index and hands its track cursor to `0x002d2068`; `0.0` when there is no craft. Pulse's function of the same name. |
| `0x002d2068` | `Quake_SpanIntensityAt` | 85 | The raw height at a craft: `amp * (1 - (d / 50)^2)` for a craft `d < 50` from the line across the road at the wave and between that line's ends, else `0`. `amp` is `g_quake + 0x380`; `50.0` at `0x008b3c54`, `0.02` at `0x008b3cc4`. |
| `0x002d17d8` | `Quake_CurrentAmplitude` | 85 | The amplitude at `g_quake`'s age, `0.0` with no wave armed. |

`Ship_UpdateEntity` (`0x000eadb8`) runs the rest for every craft that is not in state 6 and has a
hull (`0x000eb91c`..`0x000eba50`, `0x000ed0dc`..`0x000ed12c`). `y` is `ship + 0x6a74`:

```text
raw = Quake_ProximityToCraft(ship index)
if raw != 0:  y = clamp(y + raw, 0, Quake_CurrentAmplitude())
offset = normalize(*(ship + 0x62a0)) * y        ; ship + 0x6a20, the craft's up (ship-lean.md)
if y != 0:    y = clamp(y - 30.0 * dt, 0, Quake_CurrentAmplitude())     ; 30.0 at 0x008a8c7c
if y > 0.1 and craft is not the shooter:          ; 0.1 at 0x008a8abc
    shielded (slot + 0x200 bit 0x10): clear the latch
    else, on the latch's rising edge: slowdown, damage, hit cue (0x000ed1a8)
else: clear the latch (ship + 0x6a64 bit 0x40)
```

- **Confidence 90** for the height law. The first nonzero value read live, `2.534`, is
  `11.91 * (1 - (44.36 / 50)^2)`, and the craft stood 44.35 from the registers' midpoint in the
  same frame; the next, `6.422`, is `2.034 + 4.388`; the fall is `0.5` a tick.
- **The same value gates the hit** (85, static; the shield drops on the tick the value appears in
  both hit runs). It is Pulse's gate, latch and shield rule over a different height.
- **Who is moved by `offset`**: the drawn hull's matrix (`0x000ebc94`), both external rigs' eye
  and look-at (`Ship_UpdateCameraRigs`, `0x000d84d8`, `0x000d87f4`) (90, read and measured), and
  the two other rig updates called beside it, `0x000d4310` (the backward rig,
  [camera.md](../vita-2048-eu-v104/camera.md), "Omega and HD") and `0x000d6340` (70, read; no internal or look-back view was
  watched live).
- **The simulated body is not moved**: no store to the rigid body in the block.

## The camera and the drawn hull ride the wave; the body does not (2026-12-01)

Lane `hd-quake-camera`, from a report from play on this port: during a Quake hit the camera ends up
under the road and sees through the track. RPCS3, `hd-racebox-talons-venom-weapons-grid-rpcs3-20574`
(Talon's Junction, Venom, Feisar, Far view), `scripts/rpcs3-hd-quake-ride.py`: the player fires its
own Quake from the grid at `(-132.28, -49.60, -175.29)` and is put, at rest, 165 units ahead at
`(32.55, -49.72, -181.39)`, a pose settled there beforehand; the game is then stepped one lap-clock
tick at a time. In the first set **the player is the shooter, so no hit, damage or slowdown
lands**; a second set has a rival fire from the grid ("A rival's hit" below). Three runs (eye and hull clearances agree to 0.05 units on the frames both drew; the lift's
onset and release differ by up to one tick) and one control with no Quake (eye stays 6.95 to 7.00
above the floor).

Written before the capture: the claim "the original stays above the road while ours goes under" is
false if the original's eye also goes below the lifted road.

Per frame the eye, the drawn hull's world matrix (register 259) and the road's four `StaticQuake`
registers were read from the **same** command ring, and the lift evaluated with the program above.
Only every second stepped frame walks the whole ring (the others stop at 27 draws), and the ring
holds the state one stepped tick or two behind memory. The floor under each point is this
project's collision for Talon's Junction (`-53.74`; the craft rests 4.02 above it, ours 4.00).

### Memory: `ship + 0x6a24`

The vertical part of `offset` above, as it was first read live (the grid is level, so it equals
`y` before the tick's fall). Ages are `g_quake + 0x140`:

| age (s) | `+0x6a24` run 1 | amplitude(age) |
| ---: | ---: | ---: |
| 0.317 | 0.00 (run 2: 0.45) | 11.96 |
| 0.35 | 6.42 | 11.87 |
| 0.38 | 11.79 | 11.79 |
| 0.38 to 0.65 | the amplitude, flat | 11.8 to 11.1 |
| 0.72 | 9.10 | 10.94 |
| 0.85 | 5.11 | 10.60 |
| 1.02 | 0.11, then 0 | 10.17 |

It rises to the amplitude in about three ticks, holds it, and falls **linearly, 0.5 a tick (30
units/s)**. This is not Pulse's law (`h += (raw - h) * 8 dt`, a ratio of 0.867 a tick on the way
down). No kick: the body's position (`+0x200` of the rigid body) holds `-49.72` through the whole wave (90, three runs).

### What the drawn frame does

- **The chase eye rises** by the field, with a small spring lag: 7.0 above the floor at rest, 18.5
  at the peak. Its clearance over the lifted road at its own `x, z` is **never below zero**; the
  minimum is `+0.71` to `+0.72` at age 0.35, as the wave reaches it (90, three runs). At that moment the
  presented frames still show the road's near edge cut open along the bottom of the screen (two
  frames), so the original has a brief see-through of its own at the leading edge.
- **The drawn hull is lifted** by the field (hull `y` = body `y` + `+0x6a24`, to 0.09). On the
  frames that draw it, its origin never goes under the lifted road, but the minimum is `+0.04`
  against 4.02 at rest (age 0.35), so there the road does cut through the hull's underside.
- **The hull is not drawn at the top of the lift** (ages about 0.42 to 0.72): no world matrix for
  the player's craft appears in the ring, the draw count falls from about 900 to about 760, and the
  screenshots show no craft (three runs, 90 that it is not drawn). Why is **unread**; it is not
  in the lift's block, and a cull against the unlifted body's bounds is a guess (40).

So in HD the craft **rides** the wave on screen (hull and camera), while the simulated body does not.

### Ours before the wiring, at the same place

The same circuit and ship with our craft settled at `(32.55, -49.72, -181.42)`, the wave launched
from the grid with the player as shooter, heights from the registers `Race::quake_wave` feeds the
shader. Chase eye and body never rise (`quake_lift` reaches only the cockpit rig).

| view | eye below the drawn road | craft body below it |
| --- | --- | --- |
| Far | 3.84 units, 14 ticks (ages 0.46 to 0.68) | 6.73 units, 20 ticks |
| Close | 4.02 units, 14 ticks | the same |
| Internal | 1.82 units, 14 ticks (the eye rises by `h`, at most 7.15, against a lift of up to 12) | the same |

With a rival's wave (damage lands, craft on the grid, arriving from 60, 150 and 300 units back)
ours reads the same: eye 0.8 to 3.6 units under, body 5.3 to 7.1 under. Headless `oag-game`
frames of that setup (grid, a wave from 150 units back) show the underside of the track and the
clear colour below it, chase and cockpit alike. **The claim is true on the chase view**: ours puts
the eye under the road, the original keeps it above.

### A rival's hit

`--shooter rival`: a rival is put at the player's grid pose and its slot's Quake state and fire bit
are written, so the wave leaves from the same point and hits the player. Two runs, agreeing within a
tick (90 for the hit and the sink):

- Shield `140` to `125` at age about 0.33; the **body sinks** from `-49.72` to `-51.13`, deepest at
  age about 0.67 (the slowdown's hover sink).
- `+0x6a24` follows the same rise, hold and fall as under the player's own wave.
- The eye's clearance is least at age 0.32 to 0.33, before the lift has moved: `+0.28` and `+0.30`.
  It never goes below the road. The road lift here is the first set's registers matched by wave age
  (80): these boots' rings walk only 27 draws, so the road registers and the hull draw were not
  read, and whether the hull is drawn at the top of the lift under a hit is unmeasured.

### Not measured

- **The internal view on the original.** SELECT does not cycle the view in a race, and writing the
  player's camera mode and the profile's `OPT_FAR` string in memory hid the hull but left the eye on
  the chase rig.
- **The drawn hull under a rival's hit.**
- **Why the hull is not drawn at the top of the lift.**

## The firer's own lift, fired from the grid and while driving (2026-12-01)

Lane `quake-own-lift`, from a report from play on this port: "firing the Quake, our own ship gets
lifted shortly; is that the case in HD and later too?". Every earlier capture put the shooter 165
units ahead of the wave at rest, so the moment a wave leaves the craft that fired it was never read.

**Written before the capture.** If the original exempted the firer (or the wave left it outside the
`d < 50` disc), `ship + 0x6a20..0x6a28` and `+0x6a74` of the firer would stay exactly `0` on every
tick after `g_quake`'s age leaves `0`, and ours, which lifts the firer, would be wrong to. If it does
not, the values follow `y = clamp(y + amp (1 - (d/50)^2), 0, amp)` then the fall of `30 dt`, with `d`
the distance to the wave, and the capture gives `d`'s start.

**Method.** `scripts/rpcs3-hd-quake-own-fire.py` (RPCS3 0.0.43-20574 on the `hd-racebox-talons-venom-
weapons-grid-rpcs3-20574` state, Talon's Junction, Venom): nothing is teleported; the race starts, the
player either stays on the grid (`--rest`) or holds cross until the body's speed reaches `--speed`,
then state 2 is written to the slot and triangle pressed. Every game tick from the arming on is kept:
the lap-clock `dt`, the body pose and velocity, `g_quake`'s age and amplitude, the firer's `+0x6a20`
offset vector, `+0x6a74` and the latch `+0x6a64`. `scripts/quake-own-fire-analyse.py` runs the law
above over the measured body track and fits the one free number, the distance the wave starts from the
firer (`--fit`).

| Run | Speed at the fire | `dt` of a stepped tick | The firer's `\|+0x6a20\|` per tick from the first with a wave | Best-fit start distance |
| --- | ---: | ---: | --- | ---: |
| rest 1 | 0 | 1/60 | `0.39 0.61 0.73 0.62 0.12 0` | 28.1 (rms 0.008) |
| rest 2 | 0 | 1/30 | `0.61 0.39 0` | 28.1 (rms 0.007) |
| rest 3 | 0 | 1/30, then 1/60 | `0.61 0.61 0.51 0.01 0` | 28.7 (rms 0.029) |
| drive 1 | 117 | 1/30 | `0.88 1.40 1.86 1.82 1.40 0.40 0.40 0` | 19 to 27 |
| drive 2 | 117 | 1/30 | `0 0.82 1.42 0.96 0.20 0` | 23 to 31 |
| drive 3 | 73 | 1/30 | `0.87 0.87 1.26 0.27 0` | 21 to 26 |

- **The original lifts its own firer, a little and briefly.** The body's `y` does not move (`-49.598`
  throughout: no kick), the gate value `+0x6a74` rises above `0.1` (the hit gate; the shooter is
  exempt there only, so no hit lands) and the offset follows the law's rise and fall: at most `0.73`
  units from the grid, over five ticks (`0.08 s`); at most `1.9` units driving at `117` units/s, over
  eight rows. The falsifier did not fire. Confidence **85** for the law on the firer (three rest runs
  agree to the tick, `rms <= 0.03` of the fit; the gate and the fall read the same).
- **The wave starts about `28` units ahead of the firer, not `15`** (explained 2026-12-24: `25` plus the
  `2.16` from the craft to its track node, plus `10` a second; "Where the wave stands")**.** At rest all three runs fit
  `28.1` to `28.7`, and the wave's own slope reads `4.65` units a tick, `279` u/s against the `270`
  of `g_quake + 0x150`. The code's lead (`Quake_Init`'s `15.0`) is not the whole of it: about `13`
  more, whose cause (a cursor offset on the craft, or on the launch span) is **not read**. Confidence
  **80** for the figure at rest (`28.1 +- 0.6`). It also closes two earlier loose ends: the road
  wave sat 18 to 34 units behind the original's registers with 15 of lead (about `13` left), and the
  rival's wave of "A rival's hit" reached a craft 165 units ahead at age `0.33`, where `(165 - 50 -
  28.1) / 270 = 0.32` and `(165 - 50 - 15) / 270 = 0.37`.
- **Driving the fit is looser.** The emulator renders about 30 frames a second with the craft moving,
  so a stepped tick is two frames (`dt` 1/30), the lap clock's own step. The law adds `raw` once per
  update, so the lift **depends on the frame rate**: at 1/30 it peaks lower than at 1/60 for the same
  geometry. The fitted start is `19` to `31` depending on which row the body pose is taken from (one
  tick of travel at 117 units/s is `3.9`), so the driving runs bound the law, they do not pin the
  distance; the rest runs do. At 1/60 and a start of `28.1` the law gives, at `117` units/s, a peak of
  `3.1`.
- **Ours, before and after** (`crates/raceplay/src/tests/quake_lift.rs`, the firer at rest, 1/60 s
  ticks, the lift the hull and every camera ride): before (start 15), `0.57 1.09 1.94 2.67 3.33 4.00
  4.13 3.63 ... 0.13` over 15 ticks (peak **5.7 times** HD's), after (start 28.1), `0.383 0.599 0.715
  0.615 0.115 0`, within `0.013` of rest 1's `0.390 0.608 0.728 0.618 0.118 0`. That fitted start is replaced by the
  law of "Where the wave stands", which gives `0.397 0.623 0.769 0.698 0.198 0` from the same grid slot;
  Pulse and Pure, with MODERN QUAKE (QUAKE LIFTS SHIPS) off, lift the firer by `0` for the wave's first twenty
  ticks (the firer is `15` from a bump whose reach is `12.5`), and with it on draw HD's lift with
  HD's start, the same sequence as above.
- **Rivals' hits move too**: the bump is 13 units farther ahead of the firer, so a wave reaches a
  craft ahead of it about `13 / 270 = 0.05 s` sooner (the "A rival's hit" set above, hit at age 0.33,
  fits the new start, not the old). The wave on a Pulse or Pure circuit is untouched (its start stays 15).
- **The chase eye and the drawn hull**: not re-read per tick. The camera pick failed on these frames
  ("no frame-unique value loaded into both register 256 and 260"), so the first ticks' eye is the
  `hd-quake-camera` law above (the rigs add `+0x6a20`, 90) applied to these offsets: **at most 0.73
  units from the grid**.

## 2048 and Omega (2026-12-01)

Lane `quake-2048-omega`. Read statically with headless Ghidra over
`/2048/eboot-vita-2048-eu-v104.elf` and `/omega/eboot-ps4-omega-eu.bin`; neither was run. Nothing
renamed.

### The lift's law is HD's on both

| What | 2048 | Omega |
| --- | --- | --- |
| The raw height, `amp - amp * (d / 50)^2` for `d < 50` between the line's ends | `0x812934f2` (wrapped by `0x81293950`) | `0x0171cb00` (`50.0` at `0x018056d4`, `0.02` at `0x018056e8`) |
| `y = clamp(y + raw, 0, amp)` for a nonzero raw; `offset = normalize(up) * y`; then `y = clamp(y - 30 * dt, 0, amp)` for a nonzero `y` | per craft, `y` at `+0x60b4`, offset at `+0x6060` (`0x811c1246`..`0x811c1342`, `0x811c1e70`) | `y` at `+0x7204`, offset at `+0x71b0` (`0x012ec0d9`..`0x012ec27c`; `-30.0` at `0x01801790`) |
| `y > 0.1`, the craft not the shooter, a running Shield clearing the latch | `0x811c13bc`..`0x811c1408` | `0x012ec330`..`0x012ec38e` (`0.1` at `0x0180179c`) |
| The offset added to the translation of the craft's matrix | `0x811c15a4`..`0x811c15d4` | `0x012ec90b` |
| The offset added to camera rig points | eye and look-at of all four rigs: `0x811be2b0` internal, `0x811be958` backward, `0x811bd89a` close and far | eye and look-at too: `0x012f35d0` internal, `0x012f42d0` close and far, `0x012eca5b`..`0x012ecb41` backward |

Confidence **85** for the law and the gate on both (static, instruction level, the same constants
and order as HD's measured one). The matrix: **75** (the craft's own 4x4 at its start on 2048;
not confirmed live to be the drawn one). The rig points: **85** on 2048, **82** on Omega (2026-12-17, each from its own
executable): world frame, the craft's up, after the spring and the craft scale, in the same tick. Addresses, order and eye
heights per tick: [camera.md](../vita-2048-eu-v104/camera.md), "The Quake's offset in every rig".

### The road program and which chunks lift

- Both titles' `.rcsmaterial` files ship the vertex program: 465 of the 693 in 2048's
  `data.psarc` and 1,097 of the 2,993 in Omega's `data00.psarc` name `quakePointA`; billboard,
  weapon and sky materials among those that do not. 2048 registers `wo.VBE.StaticQuake` as a
  vertex class at `0x812020d8`.
- The uniforms are HD's: `0x81032b92` writes the two edge points, `60.0` into `A.w`, the amplitude
  into `B.w` and `B - A` with its length (confidence 80). The program's **arithmetic is not
  decoded** on either, so `quake.wesl` runs HD's: **inherited from HD**, no confidence.

### Which chunks lift (2026-12-17)

**A static mesh object whose name contains `wohdtrack`, in any case, and no other** (2048 85, Omega 82; static, instruction
level, the two executables agree). Two steps:

1. `Environment_Load` (2048 `0x8102f6d0`, Omega `0x015fb4c0`) sets bit `0x1` of the object's instance record (`+0x60`, Omega
   `+0xa0`) on that name. 2048 holds the string (`0x81422694`); Omega compares the nine letters inline
   (`0x01602190`..`0x01602203`, the bit at `0x01603205`), so no string search finds it.
2. `TrackPass_FilterSubmesh` (2048 `0x813b9670`, Omega `0x01605760`) picks the vertex class of every track draw:

| Object `+0x0b` (the high byte of its flags) | Record bit `0x1` | Class |
| --- | --- | --- |
| 2 (bound to a node) | any | `LocalTransform` |
| 3 (skinned) | any | `Skinning` |
| else | clear | `StaticTransform` (Omega: `LocalTransform` for 4 and 5) |
| else | set | **`StaticQuake`** (2048 `0x813b9782`, Omega `0x016057e6`) |

The material does not choose: every material of a 2048 circuit ships the program (2,817 of 2,817 draws on Altima), the
ground under the road included. The class is picked once per draw list, whether or not a wave runs; with no wave the amplitude is zero. Nothing about the
wave gates it: the active byte of a wave slot (`0x816a4e50`) has no reader that was found, and the uniforms are uploaded
unconditionally (`0x81018c68`..`0x81018c92`). Each source file keeps its own copy of the class hashes; the track pass reads
`0x815d15dc`, and the copy at `0x818ade28` is never read.

- Omega sets the bit on five more names (an exact ending: `pSphere47Shape`, `pSphere47Shape49`, `polySurfaceShape1`,
  `pasted__pSphere50Shape`, `pasted__pasted__pSphere50Shape`; `0x0160222c`..`0x01602333`), only in race modes 6, 13, 14 and
  21 with the race's `+0x21c` set (`0x015fb5da`..`0x015fb66b`). Not wired: the Zone colours read that bit too, and no
  race with a Quake runs there (70, the mode numbers are not all named).
- **Ours** follows it (`oag_mesh`'s `psp2::quake_lift`) on both titles. It used to lift every shape in Maya's `tracksurface:`
  namespace as well: the slots, the undersides, `nondriveable` pieces, gantries and lamps, up to 193 objects of a circuit
  (`square`), none on the HD circuits 2048's DLC re-ships. On `mall` the dark structure under the gaps in the road rose with
  it; now it stays. Altima lifts 63,432 triangles and leaves 15,897 it used to lift, `bridge` 66,557 and 16,341, Omega's
  Amphiseum 123,340 and 14,396. 2048's default circuit: 450 of 2,801 draws; Omega's: 177 of 4,720.
- Tests: `psp2::quake_lift`'s own and `psp2_circuit_pads_ground_truth` (the lifted triangles counted off the file). The old
  rule turns all three red.
- **Open, not a blocker**: a node-bound `wohdtrack` object exists on Omega's Ubermall alone (one), and stays still.
- **The wave's lights (2026-12-23).** 2048's `StaticQuake` vertex program takes the light vector from the lifted position
  and keeps the unlifted normal (80, [`weapon-lights.md`](../vita-2048-eu-v104/weapon-lights.md), "The Quake"). Omega's
  program was not disassembled for this question: open.
- **HD: checked, differs.** `wohdtrack` is no string in HD's executable, and its materials ship the class on 381 of 1,632;
  whether it compares inline as Omega does is unread.

### What ours draws, and the check

Ground truth
[`quake_orientation_ground_truth.rs`](../../../../crates/raceplay/tests/quake_orientation_ground_truth.rs):
on 2048's and Omega's default circuits, over every tick of a wave from 150 units back, the eye
stays at least `1.49` and the hull's origin at least `0.86` above the lifted road in the far,
close and internal views, and the road's lifting draw count stays in the road's range. With the
lift law at Pulse's (the road lifted) the same test reads the eye `-3.5` and the hull `-6.5` to `-6.7`.
Headless frames of that wave show the road and the camera rising together on both.

Scenery beside the road stays still, as both originals leave it ("Which chunks lift"). The fire is not 2048's or Omega's own
treatment: neither lists `WO_QUAKE` in `Effects::extents`.

## Cross-title

- **Omega and 2048: ported** (the law, the road flag): "2048 and Omega" above. Where the wave stands is **ported**
  too: all three executables shift the centre by `25 + 10 age` along the tangent and scale the speed by
  the Quake's class factor ([quake-wave.md](../vita-2048-eu-v104/quake-wave.md)), and ours runs one law.
- **Omega's fire**: `eboot.bin` names `WO_QUAKE.POB` (`0x01816d1c`); `data00.psarc` ships
  `Data/particles/WO_QUAKE.pob` (5.6 MB, a different file from HD's) and
  `quake_shockwaves_512x512_ALPHA*.gnf`. `oag-omega` and `oag-2048` list no `Effects::extents`:
  **checked, applies, not wired**.
- **Pulse and Pure**: unchanged; Pulse moves its road on the CPU
  (`oag_raceplay::quake_ripple`), Pure has no road lift.
