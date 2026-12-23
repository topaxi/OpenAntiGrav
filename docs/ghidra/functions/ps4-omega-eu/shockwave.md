# The shockwave rings bend the picture: a ripple written into the distortion buffer

2026-12-23, `omega-rings`. `eboot.bin` (WipEout: Omega Collection, PS4, EU). **Static evidence
only** (no PS4 emulator in the toolchain), so every score is capped at 84 by the
[rubric](../../../reverse-engineering/confidence-rubric.md). The pixel program was also run on one
lane (below). The structure was read on the **base** program
(`/omega/eboot-ps4-omega-eu.bin`, v1.00) and every number, call site and program on the **1.07
patch** eboot, which is what runs ([patch-v107-addresses.md](patch-v107-addresses.md)). Each address
below names its build.

A ring is a flat quad annulus that faces the camera. It draws **no colour and no light**: it writes a
screen-space offset into the composite's `DistortionTexture`, the buffer the heat-haze particles
write ([heat-haze.md](heat-haze.md)), and the composite resamples the scene at
`uv + 0.0100021 * (16/9 * d.x, d.y)`. So a ring is a travelling ripple that bends what is behind it.

## The path

| Step | Base | Patch 1.07 | What |
| --- | --- | --- | --- |
| Programs | vertex blob `0x01953f50` (`Shdr` file `0x952064`), pixel blob `0x01953b70` (`0x951c84`); records registered by `FUN_01605be0` as `Shockwave_vp`/`Shockwave_fp` | vertex `Shdr` `0x9c7154`, pixel `0x9c6d74` | The vertex programs are identical; the pixel programs differ by one redundant `exec` mask instruction. |
| Setup | `ParticleRenderer_Construct` (`0x016d3bf0`) | not read | 32 segments of four circles, `0x240` indices, 24 slots of `0x60` bytes; blend colour `(One, Add, One)`, alpha write zero. |
| Add, position copied | `Shockwave_AddAt` (`0x01605f50`) | `0x01632cc0` | A full pool raises none. |
| Add, position by pointer | `Shockwave_Add` (`0x01606280`) | `0x01632ff0` | The ring rides what the pointer points at. |
| Update | `Shockwave_Update` (`0x016d3280`) | `0x0171b0e0` | Counts the delay down, then builds the vertices. |
| Draw | `FUN_0161d3f0`, from `Game_Main` | writes the same pool | Opens draw segment **9**, the distortion pass, before the particles. Skipped when the environment settings' byte `+0x30d` is clear; its constructor (`FUN_015c2850`, base) sets it to 1. Whether a circuit's file overrides it is not read. |

Confidence **82** for the path: the draw's pass number, the two adds and the pool are read in both
builds, and the programs are the executable's own.

## The parameter block (`0x60` bytes)

| Offset | What |
| --- | --- |
| `+0x00`, `+0x14` | strength `c0`, from and to |
| `+0x04..0x10`, `+0x18..0x24` | the four radii in world units, from and to |
| `+0x28`, `+0x2c` | delay, life |
| `+0x30`, `+0x34`, `+0x38` | fade-in time, fade-out time, alpha |
| `+0x3c`, `+0x40` | exponents of the radii and of `c0` (each kept at 0.01 or more; used as `t^(1/e)`) |
| `+0x44` | depth bias |
| `+0x48` | `-1` to run; any other value holds the time left there |
| `+0x4c` | ripple frequency `f` |
| `+0x50`, `+0x54` | wave number `c1`, damping `c2` |

`Shockwave_Update` is 2048's ([bomb-and-hit-effects.md](../vita-2048-eu-v104/bomb-and-hit-effects.md),
"The shockwave ring"): `t = 1 - left / life`, radii and `c0` run from start to end along their
exponents, each radius kept `0.0001` over the one inside it; the fade-out is tested first. The two
middle circles carry the alpha, the inner and outer circle zero. The phase is
`2 pi f * shown / life`, accumulated a tick at a time.

## The programs

Vertex: `p = view * origin + (pos.x, pos.y, 0)`, `clip = projection * p`. It passes the screen `uv`
(`0.5 x/w + 0.5`, `-0.5 y/w + 0.5`), the vertex alpha `s`, the radial coordinate `r` (0, 1/3, 2/3, 1
from the inner circle out), the view position `P = (x, y, w)` and the ring-local `D = (pos.x, pos.y)`.

Pixel, with `T` the phase, `z` the scene's linear depth and `b` the bias:

```text
discard if r > T or z - (w + b) < 0.001
dt     = T - r
slope  = s * c0 * exp(c2 dt) * (c1 cos(c1 dt) + c2 sin(c1 dt))     the slope of a damped ripple
n      = normalize(cross(P, (D.x, D.y, 0)))
ray    = normalize(P - slope * cross(n, P))
Q      = P + ray * (z - (w + b))
out.rg = uv(Q) - uv                                                 (b, a = 0)
```

`uv(Q) = (Hx Q.x / Q.z + 0.5, Hy Q.y / Q.z + 0.5)` with `Hx = P00 / 2`, `Hy = -P11 / 2`; `b` is the
block's `+0x44`. The program forms `Q`'s `uv + 0.5 - uv_in`, and `uv_in` carries its own `+ 0.5`, so
the exported value is the signed offset, centred on zero. The target is `R8G8_SNORM`
([heat-haze.md](heat-haze.md), "Half closed: the distortion target"), so a write saturates at
`[-1, 1]`, and `c0` up to 300 reaches that.

**Checked by emulation**: the 1.07 pixel program's 90 instructions run on one lane for 3000 random
inputs agree with the law above, both gates included, to a relative `1.1e-5` (2936 drawn, 64
discarded). Confidence **82**.

## The blocks (patch 1.07)

Constant-filled by the weapon constructors (`+0x48` is `-1` everywhere). Confidence **80** for the
numbers: stores replayed from the disassembly.

| Block | Address | `c0` | Radii, from → to | Delay, life | Fades | Exponents (radii, `c0`) | `f`, `c1`, `c2` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Mine | `0x01a87e80` | 150 | 5, 7, 10, 15 → 7, 12, 15, 20 | 0.1, 0.5 | 0, 0.1 | 1.5, 0.9 | 25, 0.05, -0.06 |
| Missile, wall bounce | `0x01a88140` | 100 | 0, 1, 2, 3 → 5, 8, 10, 12 | 0, 0.7 | 0, 0.15 | 1.5, 1.0 | 20, 0.3, -0.125 |
| Missile, explosion | `0x01a882c0` | 30 → 40 | 0, 1, 2, 3 → 15, 16, 16, 20 | 0, 1.0 | 0, 0.15 | 1.5, 0.9 | 20, 0.3, -0.05 |
| Bomb, first | `0x01a86300` | 250 | 0, 0.5, 1, 1.5 → 5, 7, 15, 17 | 0, 0.5 | 0, 0.1 | 1.0, 0.9 | 20, 0.1, -0.05 |
| Bomb, second | `0x01a86360` | 300 → 250 | 0, 3, 6, 8 → 25, 26, 31, 32 | 0.4, 1.3 | 0.15, 0.25 | 1.5, 0.9 | 20, 0.05, -0.06 |
| Plasma hit | `0x01a899a0` | 100 | 0, 1, 2, 3 → 63.33, 64, 65.33, 66.66 | 0.05, 1.0 | 0, 0.1 | 1.5, 0.9 | 25, 0.5, -0.05 |
| Rocket, explosion | `0x01a891c0` | 100 | 7, 10, 15, 20 → 10, 15, 25, 30 | 0.1, 0.5 | 0, 0.1 | 1.5, 0.9 | 25, 0.05, -0.06 |
| Plasma launch, outside | `0x01a88710` | 30 | 0, 4, 4, 5 → 0, 1, 1, 5 | 0, 1.2 | 0.3, 0.3 | 0.7, 0.4 | 20, 0.3, -0.05 |
| Plasma launch, inside | `0x01a886b0` | 150 | 0, 0.5, 0.5, 1.5 → 0, 1, 1, 1.5 | 0, 1.2 | 0.3, 0.3 | 0.7, 0.4 | 20, 0.3, -0.05 |
| Absorb | `0x02196170` | 0 → 1 | 0, 0.75, 0.75, 1 → 0, 0.2, 0.2, 0.2 | 0, 0.6 | 0.2, 0.2 | 0.1, 0.6 | 20, 0.3, -0.05 |
| A craft's end (two static copies) | `0x019b8bd0`, `0x019a7858` | 1 | 0 → 10, 20, 30, 40 | 0, 3 | 0, 0.2 | 1.2, 3 | 20, 0.3, -0.05 |

Every alpha is 1 and every bias is `-1`: a ring still bends a surface up to one unit nearer than
itself.

## Who raises one (patch 1.07)

All eleven calls of the two adds in the patch. **No call site tests the HD-lineage split
`mode < 0x17`** (`0x0201280c`), so both the HD modes and 2048's raise them. The Missile and the
craft's end have tests of other mode ranges (`0x10..0x16`) earlier in their functions that do not
guard the ring call. Confidence **75** (static, and the callers of the virtual methods were not all
traced).

| Event | Call | Place |
| --- | --- | --- |
| Mine explosion | `0x013793ad` (`WO_MINE_EXPLO`, tag `MIEX`) | copy of the blast point |
| Missile off a wall | `0x0137dbba` (`WO_MISSILE_BOUNCE`, `MIBO`) | copy |
| Missile explosion | `0x0138083e` (`WO_MISSILE_EXPLO`) | copy |
| every Bomb blast, two rings | `0x01385f1c`, `0x01385f2b` | copy |
| Plasma's hit | `0x013a25bb` (`WO_PLASMA_LIGHTNING_EXPAND`) | copy |
| Rocket explosion | `0x0139c1af` (the Rocket manager's) | copy |
| Plasma's charge starting, two rings | `0x0138b7b5`, `0x0138b7c4` | rides the bolt (`+0x1f0`) |
| each weapon absorb burst as its start delay runs out | `0x0176e2ed` (the class that loads `WO_WEAPON_ABSORB`, `0x0176e8c0`) | rides `+0xc0` |
| the player's craft coming apart | `0x013119f1` (ship state 6) and `0x017c60ea` (a virtual method, no direct caller; its position is a stack address passed by pointer) | rides the body |

**Which alpha the launch pair takes.** `FUN_0138a0d0` writes the two blocks' `+0x38` each update:
craft `+0x6983` clear, outside 1 and inside 0; set, the other way round. The absorb's `+0x38` is 0
while its craft's `+0x6984` is set (`FUN_0176e1c0`). Both as 2048's, the bytes read as the view from
inside (60).

No Quake raises a ring (2048's does).

## The other titles

- **2048: checked, differs.** Its rings carry a colour, add two displaced samples of the scene and go
  to the composite's alpha layer; its blocks are `0x70` bytes with its own numbers, and its Quake
  raises them ([bomb-and-hit-effects.md](../vita-2048-eu-v104/bomb-and-hit-effects.md)).
- **HD: checked, differs.** HD's rings add their samples as light
  (`crates/hd/src/shockwave.rs`, [plasma.md](../ps3-hdfury-eu/plasma.md)).

## Names

| Address (base) | Name | Confidence |
| --- | --- | --- |
| `0x01605f50` | `Shockwave_AddAt` | 80 |
| `0x01606280` | `Shockwave_Add` | 80 |
| `0x016d3280` | `Shockwave_Update` | 82 |

## Ours

`oag_title::shockwave::Ripple` holds a block and its law, `oag_omega` the numbers,
`oag_raceplay`'s ring pool raises them on the events above (the craft's end on the same condition
as the other titles'), and `oag_post::omega_tonemap::Ripple` draws them with 2048's ring mesh into
the distortion target.

What differs: the target is `Rg16Float` with the offset clamped per ring, where the original's
signed bytes saturate after each add; the depth is read off the depth buffer, not an `R16F` copy; a
split screen draws no offsets, so no ring (the original has no split screen).

Checked on the port: `oag_post::omega_tonemap::rings` (the pixel law on a real device),
`omega_ripples_ground_truth` (a real race's Bomb, Mine and Plasma are raised; it draws nothing).
The window builds its own scene: `drive_ground_truth::stereo_modern` checks that it arms the pass,
not the pixels. On 2026-12-23 a driven window showed the Plasma launch's ring bend the picture in
2D, at MSAA 4x and in packed 3D, where at depth 0 the eyes are one picture.

## Open

- Nothing was watched running.
- The env byte `+0x30d`'s key.
- The scene's `R16F` depth: planar or radial is unread ([heat-haze.md](heat-haze.md)).
