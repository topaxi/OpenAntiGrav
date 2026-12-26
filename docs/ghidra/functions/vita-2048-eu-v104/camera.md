# 2048's chase-camera rig carries the same 0.75 craft scale (0.7 in Detonator)

2048 is HD's codebase retargeted (see [README.md](README.md)), and its camera rig
shows it: the same scale, set by the same mode test, read by the same shape of
rig. Read headless on 2026-10-01 against `eboot.elf` (v1.04), decompiler output;
[`ps3-hdfury-eu/camera.md`](../ps3-hdfury-eu/camera.md) has the instruction-level
reading of the PS3 original. **Static only**; nothing here ran. Names went into
[`names.tsv`](names.tsv) in the same change.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811bd89a` | `Ship_UpdateCameraRigs` | 78 |
| `0x8151fdd0` | `g_craft_scale` (data) | 82 |

## The write

The two craft constructors (`FUN_811b8806` and `FUN_811c82dc`, the ones that
build `"%s external close tripod"`/`"%s external far tripod"` through
`0x81493e18`/`0x81493e34`) both do, in the decompiler's words:

```c
DAT_8151fdf4 = 0x3f666666;          /* 0.9 */
DAT_8151fdd0 = 0.7;
if (DAT_8153fd24 != 0xe) {          /* the mode id; 14 is Detonator */
    DAT_8151fdd0 = 0.75;
    DAT_8151fdf4 = 0x3f800000;      /* 1.0 */
}
DAT_8151fdf8 = DAT_8151fdf4;
```

(`811b8eb6`/`811b8ec2` in the first, `811c8382`/`811c8360` in the second), which is
HD's constructor with the object's `+0x44` and `+0xa8..+0xb0` turned into globals:
`0.75`/`1.0`, or `0.7`/`0.9` in Detonator.

## The consumer

`FUN_811bd89a` reads `DAT_8151fdd0` four times (`0x811bdcda`, `0x811bdcf0`,
`0x811be0fc`, `0x811be114`) and reads the handling params block at
`*(iVar12+0x80)`: `+0x5c`, `+0x58`, `+0x50` (and, a few lines on, `+0x4c`, `+0x48`,
`+0x40`, the far block), the same layout as HD's. Each pair is

```c
auVar19 = FloatVectorSub(eye,  bodyPos);                  /* bodyPos = *(*(ship+0x5f84)+0x38) */
auVar19 = FloatVectorMultiplyAccumulate(auVar19, DAT_8151fdd0 splat, ...);
auVar19 = FloatVectorAdd(auVar19, ...);                   /* bodyPos added back */
```

for the eye and again for the look-at, which is `ship + (p - ship) * scale`.

Confidence **78** for the rig's name and the scale's use: the global's two
writers and four reads are certain, the params layout agrees with HD's, but the
NEON-flavoured decompile was read for its shape and the far block less closely
than the close one. The data row is **82**: its two writes are read directly.

Not read: the other readers of `DAT_8151fdd0` (`FUN_811a76b6`, `FUN_811d0f66`,
`FUN_811a9b74`, `FUN_812c64b4`, `FUN_812caf1c`, and three sites in no function), and
`head_tilt`, which the rig is not seen to read.

## The Quake's offset in every rig (2026-12-17)

Static, instruction level, v1.04 (disassembly of the text segment, strings and globals resolved). Nothing here ran.

A craft carries four rigs ("tripods"), named by the constructor's labels (`0x811c8e8e`, `0x811c8f04`, `0x811c8f3e`,
`0x811c8f78`). Every one adds the Quake's offset, `ship + 0x6060`, to **both** its points, the eye and the look-at:

| Rig | Function | Tripod | The adds (eye, look-at) | Eye kept at |
| --- | --- | --- | --- | --- |
| internal | `Ship_UpdateInternalCamera` `0x811be2b0` | `+0x5650` | `0x811be8d8`..`0x811be8ee` | `+0x5fd0` |
| backward | `Ship_UpdateBackwardCamera` `0x811be958` | `+0x56f0` | `0x811bea08`, `0x811bea28` | `+0x5fc0` |
| external close | `Ship_UpdateCameraRigs` `0x811bd89a`, first block | `+0x5790` | `0x811bdcfe`, `0x811bdd0c` | `+0x5ff0` |
| external far | the same, second block | `+0x5830` | `0x811be128`, `0x811be12c` | `+0x5fe0` |

Each then builds its tripod from the two points through `Tripod_SetLookAt` (`0x8121d5b0`; these four are its only callers).

- **The offset** is `normalize(craft up) * y`: `ship + 0x58f0` points at the up row of the body's matrix (`body + 0x18`,
  set at `0x811c0ea0`..`0x811c0ecc`). The frame is the world, the direction the craft's own up.
- **The order** in the external rigs: the springs (smoothed points at `+0x6000`, `+0x6010`) and the `g_craft_scale` shrink
  work about the **unlifted** body position (`*(ship + 0x5f84) + 0x38`), and the offset goes on last. So it is neither
  sprung nor scaled by `0.75`, and moving both points by one vector turns nothing.
- **The same tick's height.** The offset is written at `0x811c133a`, before `y` falls by `30 * dt` at `0x811c1e70`, and the
  rigs run later in the same function (`0x811c16e0` backward, `0x811c16ea` internal, `0x811c16f4` external): no frame of
  lag. The second craft path does the same: `Craft_UpdateQuakeLift` (`0x812cb0c4`, the law at `0x812cb0ee`..`0x812cb3d8`),
  then the rigs at `0x812cba4c`..`0x812cba60` in `Craft_Update` (`0x812cb4da`).
- The hull shake is applied to the internal rig after the offset (`0x811be926`,
  [hull-shake.md](hull-shake.md)), so the two add up.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811be2b0` | `Ship_UpdateInternalCamera` | 85 |
| `0x811be958` | `Ship_UpdateBackwardCamera` | 85 |
| `0x8121d5b0` | `Tripod_SetLookAt` | 75 |
| `0x812cb0c4` | `Craft_UpdateQuakeLift` | 75 |

**Ours agrees in the far, close and internal views** and nothing was changed: `wave_ride` is `body.up() * quake_lift`, added
to the finished view (`ridden_view`) or to the cockpit's eye and aim. Tests: `raceplay`'s `tests::quake_lift`
(`every_2048_and_omega_rig_moves_by_the_craft_up_times_the_lift_and_does_not_turn` on a banked craft,
`the_chase_spring_never_sees_the_lift`) and, on the disc, `quake_orientation_ground_truth`. Eye height over the craft at
rest on 2048's default circuit, per tick from the wave's start, with the craft's lift (a rival's wave from 150 units back;
the player's own from the grid):

| Tick (rival's) | Lift | Far | Close | Internal | Tick (own) | Lift | Every view |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 1.99 | 1.99 | 1.99 | 1.99 | 0 | 0.38 | 0.38 |
| 17 | 5.46 | 5.46 | 5.46 | 5.46 | 1 | 0.60 | 0.60 |
| 18 | 10.58 | 10.57 | 10.57 | 10.56 | 2 | 0.71 | 0.71 |
| 19 | 11.91 | 11.90 | 11.90 | 11.88 | 3 | 0.61 | 0.61 |
| 30 | 11.45 | 11.08 | 11.06 | 10.93 | 4 | 0.11 | 0.11 |
| 40 | 9.59 | 9.05 | 9.03 | 9.03 | 5 | 0 | 0 |
| 50 | 4.59 | 4.28 | 4.29 | 4.40 | | | |
| 59 | 0.09 | 0.07 | 0.09 | 0.18 | | | |

The columns part from the lift because the hit also moves the body under the rig; against the same rig with no lift the eye
rides the whole vector within `0.005` at every tick.

**The backward rig has its own rise and lift axis**, ported: [look-back.md](../psp-pulse-usa/look-back.md), "The rig's per-title terms".

### Omega and HD

**Omega: checked, applies, ported** (static, 82; the base eboot). `Ship_UpdateInternalCamera` (`0x012f35d0`) adds `+0x71b0`
to eye and look-at (`0x012f3cf4`..`0x012f3d0f`, the eye kept at `+0x7120`), `Ship_UpdateCameraRigs` (`0x012f42d0`) to both
points of both external rigs (`0x012f4689`, `0x012f4a49`), and the backward rig stands inline in the ship's update
(`0x012eca5b`..`0x012ecb41`). The same tests cover it.

| Address | Binary | Name | Confidence |
| --- | --- | --- | --- |
| `0x012f35d0` | Omega | `Ship_UpdateInternalCamera` | 82 |
| `0x012f42d0` | Omega | `Ship_UpdateCameraRigs` | 82 |
| `0x000d4310` | HD/Fury | `Ship_UpdateBackwardCamera` | 82 |

HD's `0x000d4310` is the backward rig by the same shape (length `+0x38`, pitch `+0x3c`, `ship + 0x6a20` on both points).
`0x000d6340` is its internal rig by elimination only (not read in full, not named).

## The external rigs' lift over a loop

2048 and Omega lift the external eye by `up * (s * pos_height + stats)` (stats
doubled far), where `s` ramps to `-1` only while `up.y < 0` and the hover-contact
bit is clear. Same law as HD, not Pulse's `up.y`:
[Pulse's camera page](../psp-pulse-usa/camera.md#what-each-title-does-with-the-lift).
