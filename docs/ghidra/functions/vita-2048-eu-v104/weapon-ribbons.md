# The weapon ribbons on 2048: `FatEffectManager`, the computed ramp and the mode gates

Read 2026-12-14 (static, Ghidra `/2048/eboot-vita-2048-eu-v104.elf` and capstone over the raw
bytes; `vita-usse.py` over the materials). No live frame. Confidence **85** for the pools, the
config blocks and the ramp; **80** for the mode gates and the strip's gain; **70** for the
head orbit (read off the decompiler's vector code, not traced instruction by instruction).

## The manager

`FatEffectManager_Construct` (`0x81275c78`, source file `System/Render/FatEffectManager.cpp`)
builds nine pools of one element class and loads the four ribbon models HD's
`RibbonEffects_Construct` loads (`rockettrail_triangle`, `waketrail_triangle`,
`leachbeam_triangle`, `RocketTrail_Shadow_triangle`, each `.vex` and `.rcsmodel` under
`Data\RibbonEffects\`):

| pool (offset) | elements | config block | texture | user |
| --- | --- | --- | --- | --- |
| `+0x4c` | 6 | `0x81521ca0` | `data/Tex/ThickLine_Red.gxt` | Missile stub, HD-lineage modes |
| `+0x58` | 6 | `0x81521cd8` | `ThickLine_Red` | Missile helix, HD-lineage modes |
| `+0x64` | 6 | `0x81521d10` | `ThickLine_Yellow` | Missile stub, 2048's modes |
| `+0x70` | 6 | `0x81521d48` | `ThickLine_Yellow` | Missile helix, 2048's modes |
| `+0x7c` | 20 | `0x81521d80` | `ThickLine_bighalo` | Missile explosion streaks |
| `+0x88` | 18 | `0x81521db8` | `smoke_trails_frame1_ALPHA` | wingtip contrails (HD's pool `+0x74`) |
| `+0x94` | 9 x 0x190 | `0x814ca610` | (the ribbon model) | Rocket smoke |
| `+0xa0` | 1 | `0x81521df0` | `ThickLine.gxt` | LeachBeam launch element, HD-lineage modes |
| `+0xac` | 1 | `0x81521e28` | `data/Tex/LeachBeam.gxt` | LeachBeam launch element, 2048's modes |

Offsets are the pool's element count word; elements and flags follow. The blocks use HD's
`FatLine` layout ([missile-ribbon.md](../ps3-hdfury-eu/missile-ribbon.md)): width at birth
and death, lifetime, `u` per unit, texture, chains, capacity, phase step, radius, ramp flag.
`+0x50`, `+0x5c` and `+0x68` of HD are byte-for-byte `+0x4c`, `+0x58` and `+0x7c` here; the
yellow helix differs from the red one only in its texture and **one chain instead of three**.
The Rocket block at `0x814ca610` reads 1.85 / 0.03 / 0.4 / 2.0 / 140 / 3, HD's
`0x00766c4c`.

## The pool colour

A block's first 16 bytes are zero in the image. A static initialiser (`0x81276a00`..`0x81276a90`)
writes them at boot:

| pool | 2048 | Omega (`0x01744120`) |
| --- | --- | --- |
| Missile stub, red | `(1, 0.2, 0, 1)` | `(2, 0.4, 0, 2)` |
| Missile helix, red | `(1, 0.2, 0.1, 1)` | `(2, 0.4, 0.2, 2)` |
| Missile stub and helix, yellow | `(1, 1, 1, 1)` | `(6, 6, 6, 6)` |
| explosion streaks | `(1, 0.25, 0.1, 1)` | same |
| wingtip smoke | `(1, 1, 1, 0.3)` | same |
| `ThickLine` | `(0.729, 1, 1, 1)` | same |
| `LeachBeam` | `(1, 1, 1, 1)` | same |

`FatLine_Init` (`0x8127a650`) copies the block into the element, the line builder keeps the
vector at `+0x30` (`0x81276d3e`) and the flush uploads it (`0x81277074`) as `vBaseColour`, HD's
law ([wingtip-vortices.md](../ps3-hdfury-eu/wingtip-vortices.md), "The colour"). Confidence **85**.

Wired (2026-12-15): every pool's vector, as `MissileTrail::colours` (`[stub, helix]`) and
`BlastStreak::colour`: 2048's yellow pair is white, HD's red pair `(1, 0.2, 0)` and
`(1, 0.2, 0.1)`, Omega's twice that, and the explosion streaks `(1, 0.25, 0.1)` on all three
(HD's were white). Omega's values above 1 pass through: the beam vertex colour is `Float32x4`
and the scene target `Rgba16Float`; only HD's encoded store clamps (`target_out`), and HD's
vectors are inside 0..1. Alpha (`w`) is never read: the element writes its own.

**Against HD's picture.** A headless HD Missile in flight (Talon's Junction, `--give missile`,
fired at tick 421, frames at 450 and 480) draws the red wavy ribbon, more saturated red than the
white-tinted one it replaces; `missile-ribbon.md` names the original's pair "thin red sinuous
ribbons". No original frame of the in-flight pair is kept (the `hd-weapons-2` pair is gone), and
no RPCS3 grab was taken, so the match is the doc's description, not a paired measurement.

## The ramp

No `.tga` ramp ships on 2048 or Omega. The constructor ends with `0x81288e4c` on
`0x819462f8`: `table[i] = trunc(255 * (1 - i * 0.003921569)^3)`, the float cube also kept at
`+0x100`. `RibbonNode` ageing (`0x81279684`) reads it through `0x81288ea4` as
`table[trunc((1 - t) * 255)]`, `t = life / lifetime`, and otherwise matches HD's
`Ribbon_AgeSamples` (width `death + (birth - death) t`, `u` frozen at the first update, both
ends alpha 0). HD's shipped `smoke_trails_opacity_ramp.tga` differs from this table in 234
of 256 entries, so HD keeps its file.

## The mode gates (`GameMode_IsHdLineage`, `0x81000930`, mode `< 0x17`)

| what | below `0x17` | `0x17` and up (2048's own events) |
| --- | --- | --- |
| `Missile` ctor `0x811f547e` | loads two `HD_missile_ball_bloomring` heads | **no heads** |
| launch, `0x811f5992` | pools `+0x4c`/`+0x58` (red) | pools `+0x64`/`+0x70` (yellow) |
| explosion ctor `0x811f6e82` | loads `HD_missile_explosion` | **no model** (wired 2026-12-15: 2048 names none; the streaks and the blast's light stay) |
| explosion spawn, `0x811f7ac8` | ten streaks from `+0x7c` | ten streaks from `+0x7c` |
| LeachBeam launch, `0x811e9984` | element of `+0xa0`, pushed at `0.4` | element of `+0xac`, pushed at `0.4` |
| LeachBeam ball, `0x811ebda8` | the ball model | `WO_LEACHBEAM_BALL` |

`Missile_Update` (`0x811f5ef6`) pushes one node per head into each of its two elements
(`FatLine_PushChains`, `0x8127a952`, chains 0, `+0x17c`; 1, `+0x184`). The Rocket's ribbon push
in its update (`0x812046f8`) has no mode gate. **HD takes 16 streaks per explosion, 2048 takes
10** (`0x811f7ac8`, `cmp r4, #0xa`).

**The head orbit.** The same update lays head `A` at `+` and head `B` at `-`
`r (right sin(15 age) + up cos(15 age))`, `r = 2 min(age / 0.5, 1)` (`0x815200b8` = `0.5`,
`0x815200bc` = `2.0`). This is not Pulse's two anchors, which HD's ribbons use here.

## The LeachBeam launch element

`LeachBeam_Update` (`0x811e9984`), state 2 (the ball's flight, clock under `0x3ecccccd` = 0.4):
the ball's place is `0x811ef50a` at `1 - 2.5 clock` (target 0, shooter 1), the element is taken
from `FatEffectManager`'s pool `+0xac` (one element, `0x811e9b88`) where `GameMode_IsHdLineage`
(`0x81000930`) is clear and from `+0xa0` where it is set (`0x811e9ec4`), a basis is built from the
ball's step (`0x812735f8`) and `FatLine_PushChains` (`0x8127a952`) runs with `f1 = 0.4`
(`0x811e9bec`). Confidence 75 for the trigger and the cadence (disassembled with capstone over
the raw bytes, not traced live), 80 for the node sitting on the ball's own point: the basis
routine `0x812735f8` stores its first argument (the ball's point) at `out+0x30`, the matrix's
translation row, and its second (the step) at `out+0x20` (`0x81273602..0x8127361a`); the
config's radius is 0, so only the origin matters.

The block `0x81521e28` (raw read): colour `(1, 1, 1, 1)`, widths 0.34 and 0.1, life 0.67, `u` 0.2,
`data/Tex/LeachBeam.gxt`, one chain, 30 nodes, phase step 0, radius 0, ramp flag clear. HD's
`+0xa0` block (`0x81521df0`, `ThickLine.gxt`) carries the same numbers.

Wired for 2048 only: `MissileTrail::leach_launch`, `Race::push_leach_launch`, a pipeline
beside the Missile's. The blend is **chosen** (additive, as the other `FatLine` pools; the
pool's state was not read). Where the title draws no strip, no ball point exists and nothing
is laid. A headless capture (`--force-leach-lock`) shows a thin white streak near the rival,
small against a 960x544 frame: the element is 0.34 units wide at birth.

**Omega and HD: checked, applies, not wired.** Omega builds the same nine pools (`0x017445d0`),
and HD-lineage modes take the `+0xa0` element; their push in `LeachBeam_Update` was not read
(`0x001535f8` and Omega's), and HD's own ball model rides the same flight.

## The LeachBeam strip's program

`leachbeam_triangle.rcsmodel` names `hd_leechbeam.gxt` (128x32) and
`hd_waketrail_clouds.gxt`, not HD's 256x256 `hd_leechbeam_glow`. Every fragment variant of
`HD_Leachbeam.rcsmaterial` (patch `data2`) is HD's `noise^2 * 2` UV offset and
`glow.rgb * vertex.rgb`, but its alpha is `glow.a * |n . v| * 8.0 * vertex.a` (an `f16`
literal `0x4800`), with no `saturate(window_z * 0.75)`. HD's program over 2048's glow is
nearly invisible (largest pixel change 37 of 255 in a paired capture of ours); with the gain
it reads as a wavy white-cyan line from the firer to the target.

## Omega

**Ported** for the Rocket, the Missile and the LeachBeam strip: `eboot-ps4-omega-eu-v107.bin`
builds the same nine pools (`0x017445d0`; configs at `0x01744120`, `.gnf` names), the same ramp
loop, the same Rocket block (`0x018a46d4`) and ten explosion streaks (`cmp rcx, 0xa` at
`0x0138081a`). Every mode this project launches on Omega is HD-lineage, so it takes the red
pair and the Missile's ball heads (gate `0x0137bb70`, [Omega's programs](../../../rendering/hd-unlit-programs.md#the-weapon-glows-on-omega)).
Omega's head orbit was not read.

**The strip's gain is Omega's own.** `HD_Leachbeam`'s GCN (`cargo run -p oag-rcs --example
gcn_dump -- <data00|data08>.psarc data/ribboneffects/materials/hd_leachbeam.rcsmaterial`)
multiplies alpha by the literal `0x41000000` (`8.0`) in every pixel program, in the base and the
patch copy: the unlit one is `tex.a * |n . v| * vertex.a * 8`. Confidence 85.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x81275c78` | `FatEffectManager_Construct` | 85 |
| `0x81288e4c` | `OpacityRamp_Build` | 85 |
| `0x81279684` | `RibbonNode_AgeSamples` | 80 |
| `0x8127a952` | `FatLine_PushChains` | 80 |
| `0x811f547e` | `Missile_Construct` | 80 |
| `0x811e9984` | `LeachBeam_Update` | 75 |
