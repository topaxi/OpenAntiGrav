# 2048's engine flame, exhaust ribbon and wingtip contrails

Read 2026-12-16 (lane `2048-exhaust-and-contrails`), statically, from `/2048/eboot-vita-2048-eu-v104.elf`
(EU v1.04), and checked against live reads of the running game in Vita3K. HD's side of each comparison is
[engine-trail.md](../ps3-hdfury-eu/engine-trail.md). The sprite glow on rivals is
[engine-flare.md](engine-flare.md) and is another law.

**2048 updates this at 30 Hz**, HD at 60 Hz. Most of what differs follows from that: the code is HD's, but a
quantity that moves "per update" moves at half HD's rate per second.

## Functions

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x812707dc` | `EngineFlare_PlaceShapes` | 85 | Called once from `EngineFlare_Update` (`0x8127143c`). Runs the two blends, writes the scales of `EF_Main`, `EF_Boost` and their spikes from `g_ShipEffectsTweaks`, as HD's function of the same name. |

## A native craft

2048's own craft (`GameVersion="2048"`, the `Ships\` roster) and the HD-derived ones (`hdships\`) run the same update
and take different branches of it on one byte, `ship+0x73fd`.

- **Set when:** ship setup writes it 1 where `*(*(ship+0x58e4) + 0xb0) == 1` (`0x811b9b18` to `0x811b9b34`), the team's
  game version. It is Omega's `ship+0x8ba1`, which the [engine light](engine-light.md) reads for the same choice.
  Live, all eight craft of a Queens Mall campaign race hold 1 (confidence 92).
- **The flame:** set, `EF_Main`'s width scale is 1.0 whatever the throttle and the boost do; its length and `EF_Boost`
  are untouched (`EngineFlare_PlaceShapes`, 85). Omega's `0x017366c0` has the same test (88).
- **The trail:** set, the trail importer registers no ribbon. See "The trail of a native craft".

**Wired** as `oag_title::flare::NativeCraft`, by roster directory, on 2048 and Omega.

## The flame

```text
n      = int(dt * 59.999996)                    substeps: 1, or 2 on a tenth of the updates, see below
thr    = craft throttle * 0.01                  analogue; 1.0 in Zone
n times: s += (thr - s) * 0.2
if timer > 0.2:  b = 1.0
n times: b *= 0.8                               in the same update, so a held boost is drawn at 0.8
EF_Main   xy = lerp(1.0, 1.5, s) + 1.4 b        z = lerp(0.25, 1.5, s) + 2.0 b
          xy = 1.0 on a native craft
EF_Boost  z  = 2.0 b
```

| Quantity | HD | 2048 | How read | Confidence | Equal |
| --- | --- | --- | --- | ---: | --- |
| `EF_Main` width, rest to full throttle, native craft | 1.0 to 1.5 | **1.0 throughout** | code, "A native craft" | 85 | **no** |
| `EF_Main` width on an HD-era craft | 1.0 to 1.5 | 1.0 to 1.5 | `Data/ships/shipeffectstweaks.txt` and the code; rest drawn at 0.75 x 1.0 live | 92 | yes |
| `EF_Main` length, rest to full throttle | 0.25 to 1.5 | 0.25 to 1.5 | the same; rest drawn at 0.75 x 0.25 live | 92 | yes |
| What a boost adds to `EF_Main` | 1.4 wide, 2.0 long, times `b` | the same; **no width on a native craft** | file and code | 88 | HD-era craft only |
| `EF_Boost` length | 2.0 `b` | 2.0 `b` | file and code | 88 | yes |
| `b` while the boost runs | 1.0 | **0.8** (0.64 on a double step) | code; live, every sample with the timer above 0.2 read 0.8 (about nine in ten) or 0.64, none read 1.0 | 92 | **no** |
| Chase and decay per second | 120 steps of 0.2 | **33 steps of 0.2** | code and the clock below; live 0.54 to 0.56 steps per 1/60 s against 0.552 computed | 90 | **no** |
| The throttle `s` chases | on or off | **how far it is open** | code; live, rivals read part-open values and up to 1.12 | 88 | **no** |
| When the boost side shows | timer above 0.2 | the same | code, live | 90 | yes |
| Blend | `SrcAlpha`, `One` | `SrcAlpha`, `One` | RenderDoc pixel history, [hull-colour.md](hull-colour.md) | 90 | yes |
| Colour | `flame_test` | `tap^2 * rgb_Scale * vertex alpha` | [hull-colour.md](hull-colour.md), "The program, closed" | 80 | no, wired before |

So on a full boost `EF_Main` peaks at 3.1 long against HD's 3.5 and `EF_Boost` at 1.6 against 2.0, and both take
about four times as long to fade once the timer runs out. At rest the two games draw the same size.

**Why 33 and not 60.** `dt` is measured, on a clock that ticks every 512 us: the flare's own time (`+0x100`, the sum
of every `dt`) moves by 33.279 ms an update, or by 33.79 ms (335 intervals of three runs; over four updates it is
133.12 or 133.63 ms, never between). 65 ticks truncate to one step and 66 to two. At 30 updates a second 10.4 % read 66
ticks, so 1.104 steps an update, which is what the live blends show (8 to 13 % at 0.64). A 59.94 Hz panel would read 66
ticks on 17 % of the updates, 35 steps a second; no console has been measured. Confidence 90 for the rate on the emulator,
75 for the console.

**Wired** as `oag_title::flare::FlameLaw`: one step of `1 - 0.8^0.552` per 60 Hz tick, the boost held at 0.8, the
throttle analogue. HD keeps its own.

**Omega: ported.** Its `EngineFlare_Update` (`0x017366c0`, 1.07) is the same code: `int(dt * 59.999996)` steps, the
blend set to 1 and decayed in the same update, `throttle * 0.01`. Omega updates at 60 Hz, so its law is one step of 0.2 a
tick with the boost held at 0.8 (static, 65: how its `dt` is clocked is unread, and at 60 Hz a `dt` just under 1/60 truncates to no step).

## The trail of a native craft

**HD's exhaust ribbon is not on 2048's own craft.** The trail importer's constructor (`0x8129d844`) registers the
ribbon only where `ship+0x73fd` is clear; where it is set it takes two slots of another system, the turbulence trail.
Confidence 92: the branch is read, live the eight native craft of a Queens Mall race hold no ribbon slot, and no
Vita3K frame of a native craft at speed or on a pad shows the ribbon. The two red streaks that run from the nozzles to
the bottom of those frames are the flame: `EF_Main` at its full length, already there at 21 units/s, with no ribbon slot
in use. No ribbon slot also means no trail to fly into.

| Title, craft | Trail | How read | Confidence |
| --- | --- | --- | ---: |
| HD/Fury, every craft | ribbon | [engine-trail.md](../ps3-hdfury-eu/engine-trail.md) | 95 |
| 2048, native | turbulence trail, no ribbon | `0x8129d844`, live | 92 |
| 2048, HD-derived | ribbon | `0x8129d844` | 85 |
| Omega, native | **neither** | `0x01739980`: the same test skips the ribbon and leaves both turbulence handles at -1 | 88 |
| Omega, HD-era | ribbon | `0x01739980` | 88 |

Omega's renderer still walks the turbulence slots and stops on the assert "TurbulenceTrail::Allocate - Legacy
turbulence trails not yet converted to the PS4" (`0x0189017a`, in `0x0167a020`) if one is in use. Nothing allocates one.

**Wired:** a native craft's ribbon is never fed on 2048 (`oag_title::flare::NativeCraft::ribbon`).

**Omega: checked, applies, not wired.** The branch is read and no picture confirms it, so its native craft keep the
ribbon. The one frame of the original with a native craft at speed (Feisar2048, Zone, Capital Reach, zone 5, on the PC
port) cannot decide it: from the player's camera the ribbon stands edge-on and fades, and ours with and without it differ by
0.04 % there. A rival's native craft seen from the side at speed would. The same frame does show the flame's streaks
close beside the name plate, where the fixed width puts them, and not further out, where HD's growing width does.

## The turbulence trail

What a native craft lays instead: two streams of hot air that redraw the scene behind them. Programs
`TurbulenceTrail_vp` and `TurbulenceTrail_fp`.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x810331c8` | `TurbulenceTrail_Init` | 85 | Looks up `eyePos`, `viewProj`, `depth_scalar`; builds the vertex layout (`IN.position`, `nposition`, `distdir`, `colour`, `fcolour`), the 720 indices and 16 slots of `0x8d4` bytes. |
| `0x810335e4` | `TurbulenceTrail_Allocate` | 88 | Takes the first free slot of 16, or -1. Omega's assert names it. |
| `0x81033636` | `TurbulenceTrail_Reset` | 85 | Copies the newest point's place and motion over the other 61. |
| `0x810336a8` | `TurbulenceTrail_Age` | 82 | The update with nothing added: the two newest points get no width and no strength. |
| `0x81033762` | `TurbulenceTrail_Push` | 88 | The update: shifts by two, moves, fades, adds one point and its midpoint. |
| `0x81033954` | `TurbulenceTrail_Build` | 88 | The strip: 60 segments of three vertices. |
| `0x81033c84` | `TurbulenceTrail_Draw` | 85 | Two textures: the scene and its depth. Called at `0x810043d0`, between the transparent pass and the effects. |
| `0x8127045e` | `EngineFlare_PushTurbulence` | 88 | Where the two points go, from speed and throttle. Called at `0x81270b76`. |
| `0x81271d6a` | `EngineFlare_ResetTurbulence` | 85 | Pushes one point and resets both streams. Called every update in state 0 (`0x812cb7d2`) and at a respawn (`0x811bb094`). |

```text
each 30 Hz update, per stream:
  every point:  place += motion;  motion.y += 0.001;  glow *= 0.8
  new point:    place  = craft - 4.5 fwd + 0.5 up +- 0.8 right - fwd * throttle     rows scaled 0.75
                motion = -0.1 fwd * throttle,  x += (rand(1024) - 512) * 1.953e-5,  y += 0.02 * (1 - size)
                size   = clamp(km/h * 0.01, 0.2, 0.8)          half width
                alpha  = 1, or rand(1024) / 1023 where size < 0.5
                glow   = 2 * rand(32) / 31
  and the mean of it and the last point, so 62 points cover a second

drawn, point k of 0..60:
  r      = min(0.2 + 0.04 k, 1)
  A      = alpha * r * (1 - (k/60)^3) * (0, 0, 0.1, 0.2, 0.4, 0.6, 0.8, 1...)[k]
  side   = size * r along cross(next - this, this - eye)
  centre   colour (0.5, 0.5, 1, A),  glow (glow, glow, glow, A)
  edges    colour (1, 1, 1, 0),      glow 0

per pixel:
  near   = clamp(0.2 * (depth - near plane))
  soft   = clamp(10 * ((scene depth - depth) * w + 0.06))
  bend   = 1 - (1 - colour.a)^4
  uv     = lerp(the centre line's place on screen, the pixel's own, bend)
  out    = (colour * scene(uv) * near * bend + glow * near * (1 - (1 - glow.a)^4)) * soft
  out.a  = near * bend * soft                                   blend One, OneMinusSrcAlpha
```

**There is no depth test.** The draw's state word is 0 under the mask `0xffe3` (`0x81033c84`), and the packet player
(`0x812f32de`) reads bit `0x8` as the depth function, `LESS_EQUAL` where it is set and `ALWAYS` where it is not, bit `0x4`
as depth writes and bit `0x10` as culling (92). So `soft` alone hides the streams, and its 0.06 (`depth_scalar`, the
constants 0.2, 10 and 0.06 at `0x8103452c`) lets them show up to about 6 % of their distance behind a surface.

**The tint is taken in linear light.** The scene target is a float surface in the programs' gamma-2 linear space, and the square
root comes in the race composite ([exposure.md](exposure.md)). The program samples it and writes it with no conversion. Ours
stores the same space and draws the wake into the same target.

**On the grid and after a respawn** `EngineFlare_ResetTurbulence` does a full push and then the reset. Three things follow:

1. The push is at speed 0 and throttle 0, whatever the craft does (88).
2. Its matrix is `*(ship+0x5f84)+8`, the physics body's, not the drawn node's of the in-race push. The body's rows have unit
   length (read live on the grid and in the race, 92), so the gathered place is 4.5 behind, 0.5 up and 0.8 aside in world units,
   and the points after GO start at 0.75 of that.
3. The reset copies place and motion alone (90). Width, strength and glow stay each point's own, so the 62 points that set off
   together at GO differ in strength and hold a glow that is already fading.

Which of the two places `bend` picks is read off the program's own input table: registers 0 to 3 are `TEXCOORD1`, the
centre line, and 4 to 7 `TEXCOORD2`, the vertex.

| Quantity | HD | 2048 | Confidence |
| --- | --- | --- | ---: |
| What a native craft leaves | no such craft | this, 1.0 s long | 92 |
| Length | - | 60 points a 60th of a second apart | 88 |
| Width | - | 0.4 units at rest to 1.6 from 80 km/h on, reached at the 20th point | 88 |
| Colour, blend | - | the scene times (0.5, 0.5, 1), plus a white glow gone in a third of a second | 88 |
| What speed does | - | width; below 50 km/h the strength flickers | 88 |
| What the throttle does | - | pushes the streams back by up to 0.75 units and 2.25 units/s | 85 |
| What a boost does | - | nothing of its own | 85 |
| When it shows | - | from GO on; on the grid the streams are reset every update, so they are one point | 92 |

**Live** (Vita3K, Queens Mall, Event 2). On the grid the picture has no wake, and none until GO. 0.5 s after it each rival
leaves a grey smear near its start place, the points that were on the grid and set off together, and the craft beside the
player a white streak. Ours shows the same at the same place and second. At the player's own camera, 8.25 units behind
the craft, the wake passes the eye at speed and is not seen.

On a craft held still by memory writes in a running race (Queens Mall speed pad, throttle state unknown) two smears stand over
the hull's shoulders, 0.6 units to either side in the scaled rows, and drag the hull's yellow into a dark blue-grey. Ours
stands at the same place and has the same tint (80): the tint is `(0.5, 0.5, 1)` of what lies behind, so it reads pale over a
white panel and dark over the dark ones. Ours first stood 25 pixels of 544 too high over white panels, because a capture that
holds our craft let the physics lift it 0.35 units before each point was laid (`Race::place_player` now takes the newest point
along).

Two differences in the pictures are open, and neither is fitted:

- The original's held smears go on about 25 pixels further down and out (y 400 to 420, 73 pixels from the centre line). That
  is where the law puts young points at full throttle (y 414, 61 pixels and the half width), ours was held with none.
- In the first frame after GO the original shows a grey haze at the outer edge of both intakes, (405, 415) and (532, 416) of
  960x544. The newest points project to (419, 414) and (541, 414) in ours, and ours shows a haze there 8 to 10 ticks after GO,
  fainter. The original's picture lags the memory read by an unknown count of updates and each strength is a random draw, so
  no frame of ours is known to be the same one.

The streams' own places would settle both: `0x816a504c + slot * 0x8d4`, place at `+4`, motion at `+0x10`, glow, size and
alpha at `+0x1c`, 62 points of `0x24`.

**Wired** as `oag_fx::exhaust::wake` behind `oag_title::flare::NativeCraft::wake`. Ours evaluates each point's motion and
fade at its real age instead of once an update, so the wake moves between ticks. The glow's scale is the original's only
because 2048's output scale is 1 in ours.

The pass copies the resolved scene once, only on a frame that has a wake. No other copy could serve: the refraction
pass's target ([refraction-pass.md](refraction-pass.md)) holds the tagged meshes alone at half size, and the bloom's
first target is made from the scene with the wake in it.

Its cost on the AMD desktop GPU, eight craft at 58 ticks after GO: 41 us for the copy and 29 us for the strips at 1920x1080,
163 us and 94 us at 3840x2160 (span medians of 200 submits, `OAG_RENDER_GPU_BENCH`). With the ribbon gone and the flame
narrower the whole frame's spans grow by 80 us and 250 us.

**Omega: checked, differs.** Its code for this is not converted and nothing allocates a slot (above), so no Omega craft
has a wake.

## The ribbon of an HD-era craft

The DLC's `hdships\` craft keep HD's ribbon: the same three fins on the same centre line
([engine-trail.md](../ps3-hdfury-eu/engine-trail.md)), from the same `enginetrail_bluered_triangle` template. 2048 builds it on
the CPU where HD has an SPU job. All of it is read statically; the live runs had no HD-era craft on the grid, except where a row
says live.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x812a119c` | `Trail_UpdateRing` | 85 | Twenty samples of 64 bytes at the head of a `0x720` slot, two written per update (the new one and its midpoint with the last), then twenty rings of vertices. Named 60 on [trail-hits.md](trail-hits.md) before the body was read. |

| Quantity | HD | 2048 | Omega | Confidence (2048) | Equal |
| --- | --- | --- | --- | ---: | --- |
| Samples | 54 | **20** | 54 | 88 | **no** |
| Samples per second | 60 | 60, two per 30 Hz update | **180**, three per update | 88 | yes |
| Length in time | 0.9 s | **0.33 s** | **0.3 s** | 88 | **no** |
| Head | follows the path flown | **laid along the nozzle's axis**: each sample is pulled onto it by `0.9^k` | the same pull | 85 | **no** |
| Width | three fins, half width 0.5, no taper | the same | the same | 85 | yes |
| Texture stretch | `1 - 0.6 speed01`, shrinking by 4 over the ring count | the same | the same | 85 | yes |
| Scroll | 0.08 to 0.1 an update, 4.8 to 6 a second | **2.4 to 3 a second**, the same step at 30 Hz | HD's | 85 | **no** |
| Tint | head to tail over the first half | the same | the same | 85 | yes |
| Alpha along it | rises over a tenth, falls to 0 | the same | the same | 85 | yes |
| What speed does | `(field - 100) / 500`, field = km/h x 1.5 | the same on **field = km/h** (live, on the flare of eight native craft) | not checkable, HD's kept: no memory readout | 85 | **no** |
| What a boost does | nothing of its own | nothing of its own | the same | 80 | yes |
| Edge-on fade | `ClampMax` 0.15 | 0.15 in the model file | 0.15 | 88 | yes |
| Window-depth fade | `z * 0.75` | **none** | **none** | 85 | **no** |
| Texture decode | sRGB on fetch | **squared** in the program | sRGB-typed `.gnf` | 85 | **no** |
| Fog | none | towards `fogColour`; 0.4 % at 30 units, 4 % at 100 on the foggiest circuit | the same | 85 | **no**, not wired: under what the fades leave |
| Blend | `SrcAlpha`, `One` | inherited: the material's state word names no factors and no HD-era craft was captured | inherited | 40 | unread |

`speed01` adds the throttle's quarter after the clamp on 2048 and before it on HD. The two part only above 750 km/h, so it is
not wired.

**Open: the blend.** A frame capture of a race with an HD or Fury craft (the DLC3 packs) on the grid reads it off the ribbon's draw.

**Wired** as `oag_title::exhaust::RibbonLaw` on 2048 and Omega; the decode and the missing depth fade follow the scene store
(`crates/fx-render/shaders/exhaust.wesl`). **Omega: ported**, ring update `0x0173fec0`.

## The wingtip contrails

HD's `ShipWingtipVortices` node and `VortexLine` element
([wingtip-vortices.md](../ps3-hdfury-eu/wingtip-vortices.md)), function for function: importer `0x813e7d34`, vtable
`0x815156d8`, constructor `0x8129ad28`.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x8129ade6` | `ShipWingtipVortices_Update` | 88 | Reached through the importer's vtable. Pad force time or the Turbo flag sets `+0xe4` to 1.3 outside states 4 to 6; strength 0 below 50 units/s, `(v - 50) * 0.006`, 0.3 from 100, times timer / 1.3. |
| `0x8127b0ea` | `VortexLine_Push` | 88 | Called by the update alone. Three nodes 60 degrees apart, velocity `-2.5` along the fan, life and birth width from the config at `0x81521db8`; the phase gains the step once a chain. |
| `0x8127b280` | `VortexLine_Ctor` | 80 | Installs vtable `0x81514f58`, whose update is `0x8127b06e`. |
| `0x8127a650` | `FatLine_Init` | 80 | The base constructor the above calls; same config fields, same order as HD's. |
| `0x8127a712` | `FatLine_Update` | 80 | Ages every node, drops the dead, then the element's own update. |
| `0x8127a8ac` | `FatLine_Render` | 80 | The line builder `0x81276ae8` for each chain pair; the pool's flush is `0x81276fba`. |

| Quantity | HD | 2048 | How read | Confidence | Equal |
| --- | --- | --- | --- | ---: | --- |
| When it shows | a pad's force time or a Turbo, then 1.3 s | the same | `0x8129ade6` | 88 | yes |
| Strength against speed | 0 under 50, 0.3 from 100 units/s | the same | `0x8129ade6` | 88 | yes |
| Fade | strength falls with the timer, linear | the same | `0x8129ade6` | 88 | yes |
| Width | 0.05 at birth, 1.5 at death, 0.7 s | the same | config, byte for byte | 92 | yes |
| Drift | 2.5 units/s | the same | `0x8127b0ea` | 88 | yes |
| Segments | 60 nodes a second on three chains | **30 a second** | one push an update at 30 Hz | 85 | **no**, not visible: the chains are straight between nodes |
| Fan's turn | 0.06 a chain, 10.8 rad/s | **5.4 rad/s** | the same step, half the updates | 85 | **no** |
| Colour and texture | white, `smoke_trails_frame1_alpha` | the same | config | 92 | yes |
| Blend | `SrcAlpha`, `OneMinusSrcAlpha` | the same | flush `0x81276fba` | 80 | yes |

**The original draws them by default, on every craft.** So does ours on 2048: `graphics.wingtip_contrails` only lends
them to Pulse and Pure, which have none.

**Wired** as `oag_title::wingtip::Wingtip::updated_at(30.0)`: this engine keeps its 60 pushes a second and turns the
fan by half a step.

**Omega: checked, HD's.** `ShipWingtipVortices_Update` is `0x01773000` (vtable `0x01995228`): the same trigger, 1.3 s,
50 and 100 units/s, `(v - 50) * 0.0046153846` (0.006 / 1.3), drift 2.5 and one push an update, at 60 Hz (85). The last
gap in its lineage, the update and the push, is closed, so its numbers are now `Measured`.
