# 2048: the vertex lights the weapons raise

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`.
Read 2026-12-23 from the decompile and the disassembly, **no live run**, so nothing here is above 88.

The producer is `VertexLight_AddCandidate` (`0x8103731c`,
[engine-light.md](engine-light.md)): `(range, &position, &colour, owner)`, range in `s0`. The receiver
is `colour * max(0, N.L) * max(0, 1 - d / range)` per vertex, linear, with **no HD `w` exponent**.
`owner -1` lights everything. A record lives for one frame, so a producer resubmits it every frame it
wants to be seen. Each draw keeps the first six records whose sphere reaches its bound, in insertion
order, so a weapon light competes with the eight engine lights
([engine-light.md](engine-light.md), "The per-draw selection, wired"). `0x8103731c` has exactly 28
`xref`s and only `0x810373a8` (the clear) and the two selectors touch the count besides it, so no
producer inlines the append.

## Ready to wire

Colours are the raw values handed to the producer (they exceed 1 on purpose). `t` is seconds since
the phase started. Every row is `owner -1`.

| Weapon, phase | Trigger | Position | Range | Colour | Over time | Conf. |
| --- | --- | --- | --- | --- | --- | --- |
| Bomb blast, light 1 | each frame of the blast | the blast's translation | `40 s` | `(500, 100 + 100 s, 50)` | `s = (1 - t / 1.5)^2`, gone at 1.5 s | 85 |
| Bomb blast, light 2 | same | same | `100 s` | `(20, 5, 0.5)` | same `s` | 85 |
| Quake, light 1 | each frame, per wave in flight (up to 2) | wave centre `+ 10 up` | `100` | `(30, 6, 0.1)` | constant | 85 |
| Quake, light 2 | same | wave centre `- 30 tangent` | `23` | `(700, 50, 0)` | constant | 80 (values), 70 (sign of the offset) |
| Rocket in flight | each frame | the rocket, `+0x88` | `28` | `(7, 5, 1)` | constant | 85 |
| Rocket blast on the track | each frame of the blast, up to 3 at once | the blast matrix's translation | `60 f` | `(50, 20, 5)` | `f = (1 - t / 0.4)^2`, gone at 0.4 s | 80 |
| Rocket hit on a craft | the frame it is spawned (see below) | the craft, `y - 2.5` | `100` | `(7, 5, 1)` | one submission | 80 |

## The Bomb

`0x811da7bc` (`NormalBombBlast_Draw`) submits both, gated on `0x8151ff34 > 0`, at `0x811da902` and
`0x811da934`. The position is the three floats at `+0x470`, which `0x811da942`
(`NormalBombBlast_Start`) fills with the translation row of the matrix it is given (`vstmia` at
`0x811dab08`). The colour green is `100 + 100 * (+0x2d4)` (`vmla` at `0x811da8e6`), the ranges are
`40` and `100` times `0x8151ff34`.

`NormalBombBlast_Update` (`0x811d9cd0`, [bomb-and-hit-effects.md](bomb-and-hit-effects.md)) adds `dt`
to the clock at `+0x2c8` and resets the object once it passes `1.5` (`0x8151fe9c`; HD's events use
`3.0` at `0x8151fe98`). In 2048's events (`GameMode_IsHdLineage` false, `0x811da594`..`0x811da5c6`)
both `+0x2d4` and `0x8151ff34` are `powf(1 - t / 1.5, 2.0)`. HD's events instead hold them and fade over
the last `0.5` s. **The range and the green channel both shrink with `s`; the red and blue channels
do not**, so the fade is carried by the radius.

At `t = 0` the near light is `(500, 200, 50)` over 40 units, which saturates any surface within reach
to white, and the far light reaches 100 units in orange. No separate screen flash was found in this
function; whether one exists elsewhere is open.

## The Quake

`0x81293296` (`Quake_Draw`, `Quake_Importer.cpp`) submits two lights per wave entry at `0x81293354`
and `0x812933dc`, while `0x81948cb0 != 0`, the byte `0x81948c8c` is set and the entry count
`0x81948cb4` is not zero. Entry `i` is a matrix at `0x81948cd8 + 0x40 i`:

| Row | Content | Written by `Quake_Update` (`0x812929f4`) |
| --- | --- | --- |
| `+0x00` | right | `vst1.8 {d18,d19}, [r5]` at `0x81293056` |
| `+0x10` | up, the track's up (`-down`) orthogonalised | `0x81293042` |
| `+0x20` | forward axis `normalize(e x up)`, `e` = the wave's two ends | `0x81293034` |
| `+0x30` | centre, the midpoint of the two ends | `0x81293030` |

Light 1 is `centre + 10 * up`, range `100`, colour at `0x81948ed0` `(30, 6, 0.1)`. Light 2 is
`centre + 30 * forward`, range `23`, colour at `0x81948edc` `(700, 50, 0)`. `e` runs from the end
`half_width_left` against the node's lateral axis to the end `half_width_right` along it
(`0x8129264e`), so `e` is the lateral axis and `e x up = lateral x (-down) = -tangent` in the frame of
[track.md](../../../formats/track.md). Confidence 70 for the sign: it rests on the handedness of the
track frame, not on a live read. The wave's ends are both shifted **along** the travel direction
(`tangent * (50 t / length + 25)`), so light 2 trails the wave. Nothing in the draw varies with time.

The two lights explain the yellow-orange flood: the `(30, 6, 0.1)` light reaches 100 units and the
`(700, 50, 0)` light is red-orange and local.

## The Rocket

- **In flight**: `0x81204a86` (`Rocket_Draw`, `Rocket.cpp`) at `0x81204b14`: range `28.0`, colour
  `(7, 5, 1)`, position `+0x88`, constant.
- **Blast on the track**: `Rocket_Update` (`0x81204248`) calls the spawn pool `0x81207880` (at
  `0x81204992` and `0x81204a78`, string `WO_ROCKET_EXPLO_TRACK`), which allows three at once
  (`+0x144 < 3`) and calls `0x81205264`. That init submits the first light (`0x81205368`). The draw at
  `0x81205198` (no function in Ghidra there) resubmits at `0x81205256` while the flag `+0xc4` is set:
  range `60 * f` (`f` at `+0x14c`), colour `(50, 20, 5)`, position the matrix translation
  (`+0xf8 + view * 0x40`). The update (`0x812050e6`) adds `dt` to `+0x148` and, past `0.4`
  (`0x81520134`), resets; otherwise `f = powf(1 - t / 0.4, 2.0)`.
- **Hit on a craft**: `Rocket_SpawnCraftBlast` (`0x81206928`) submits range `100.0`, colour `(7, 5, 1)`
  at the point its caller passes (the victim's `+0x88` with `y - 2.5`), at `0x81206a6e`, with no
  resubmission: **one record per hit**. Whether it survives to a drawn frame depends on the order of
  this call and the clear (`0x810373a8`, called from `0x8101bc7a` and `0x8101cf42`) against the draw,
  which is unread.

## Not yet read

Plasma, Missile, Cannon, Leach Beam, EMP, the Detonator's two and the ship's own shield light also
call the producer; they are being added to this page.
