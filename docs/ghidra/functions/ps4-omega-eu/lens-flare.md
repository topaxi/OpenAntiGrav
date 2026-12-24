# The 2048-lineage sun lens flare (`LensFlare.cpp`), Omega and 2048

Read 2026-12-04 (lanes `empire-climb`, then `flare-read` for the programs, occlusion and gates) from Omega's `eboot.bin` (EU, base build, `/omega/eboot-ps4-omega-eu.bin`) and
2048's `eboot.elf` (EU v1.04, `/2048/eboot-vita-2048-eu-v104.elf`). Static read only: no live capture. Confidence per
claim, rubric in [`confidence-rubric.md`](../../../reverse-engineering/confidence-rubric.md). Pure's flare (a different,
older law) is [`docs/rendering/lens-flare.md`](../../../rendering/lens-flare.md).

## Why this was read

The sun flare is the largest error shared by Omega's `empire-climb-2048` pair and 2048's `2048-vita/empire-climb` pair.
Luma, both frames blurred by 12 px at 1920 scale, ours minus theirs, in rings round the brightest blob of the original
(Omega `(931, 168)`, 2048 `(466, 57)`, radii at 1920 scale):

| r (px) | Omega bias, ours / theirs | 2048 bias, ours / theirs |
| --- | --- | --- |
| 0-50 | -127.0, 121 / 248 | -116.3, 98 / 219 |
| 50-100 | -118.7, 103 / 221 | -48.0, 84 / 131 |
| 100-200 | -91.7, 90 / 182 | -43.9, 71 / 115 |
| 200-300 | -37.8, 91 / 128 | -4.5, 61 / 65 |
| 300-450 | -11.7 | +3.5 |
| 450-600 | +0.4 | +0.6 |

The deficit is centred on the sun and gone by 300 px, so it is a sun-centred draw and not a frame-wide term (the far sky is
within 2 to 12 grey). Inside 300 px it is about 29 % of Omega's low-frequency error sum (whole frame LF 27.7) and about
23 % of 2048's (LF 20.2). On a 4x4 grid the top-middle cells lead both pairs (Omega 16.4 % and 9.9 % of LF, 2048 10.6 % and
9.4 %). The original draws a large warm glow on Omega and a blue horizontal ray (the H ray, below) on 2048; ours draws neither.
`Sky rotation` is already applied on both titles, so a misplaced sun in the sky cube is not the cause.

**Attribution, confidence 70:** the deficit is the flare draw. Not ruled out: a sun disc in the sky cube plus bloom that
ours renders too dark (ours shows no sun disc at all at the pose). The falsifier is a census pair whose circuit has
`Use Lens Flare=0` with the sun in view; none was looked for.

Both circuits author the flare (`track.EnvSettings`, `tower`): `Lighting.Use Lens Flare=1`, `Use Lens Flare H Ray=1`,
`H Ray Min Width 0.2`, `Max Width 1.2`, `Height 0.06`, `Max Brightness 2`. Omega adds `Lens Flare Scale 14`, `Sun Scale 0`,
`Brightness 1`, `Sun Brightness 1.085`, `Flicker 0`. 2048's executable has no string for those five.

## Where it lives

| What | Omega | 2048 | Confidence |
| --- | --- | --- | ---: |
| Constructor: tag `LensFlare.cpp`, loads `LensflareComponents_256x256`, `_Rays`, `Component_Ray2`, a 64-quad index buffer, vertex inputs `IN.position`, `IN.colour` (2048), `IN.texCoord`, `IN.splitOffset`; samplers `texture` and `occlusion` (Omega) | inlined in `FUN_0138b360` (renderer init) at `0x0138e7bb`..`0x0138f16f`, built only when `Use Lens Flare` (`0x01e3c270`) is set | `LensFlare_Construct` `0x8127db28` | 90 |
| The object's global | `g_LensFlare` `0x020e2b98` | `g_LensFlare` `0x815247e0` | 90 |
| Per-frame update and draw | inlined three times in `FUN_0161d3f0` (scene render): visibility `0x0161d404`.., sun quad from `0x0161e213`, rings from `0x0161e87e` | `LensFlare_Draw` `0x8127ebde` (from the pass runners `FUN_8103f11e` case 6 and `FUN_8103f5a4`); sun quad `LensFlare_DrawSunQuad` `0x8127e658` (from `FUN_8101bc7a`) | 85 |
| Ring table, 6 entries x 32 bytes | `LensFlare_RingTable` `0x0183ec00` | `LensFlare_RingTable` `0x815247e4` | 90 |
| Ring size cycle, 4 `f32` | `LensFlare_RingSizeCycle` `0x01800a90` | `LensFlare_RingSizeCycle` `0x814d018c` | 85 |
| Settings object | `EnvSettings_RegisterKeys` `0x015c1f20` on `0x01e3c0d0` | `Environment_RegisterLightingSchema` `0x810175fc` on `0x815cb528` | 90 |

**Both tables are byte-identical in the two executables** (192 and 16 bytes compared), and the ring loop has the same
constants in both compiles: that agreement is this page's corroboration.

Settings offsets (`+` from the object):

| Key | Omega | 2048 | 2048 default |
| --- | --- | --- | --- |
| `Sun color` (RGB, the flare's tint) | `+0x140` (`0x01e3c210`) | `+0x428` | `(1.5, 1.3, 1.0)` |
| `Physical Sun direction` (where the flare is; falls back to `Sun direction` when its length squared is under 0.0001) | `+0x190` | `+0x470` | 0 |
| `Use Lens Flare` | `+0x1a0` | `+0x480` | |
| `Use Lens Flare H Ray` | `+0x1a1` | `+0x481` | |
| `H Ray Min Width`, `Max Width`, `Height`, `Max Brightness` | `+0x1a4`..`+0x1b0` | `+0x484`..`+0x490` | 0.5, 1.6, 0.14, 0.275 |
| `Lens Flare Sun Scale`, `Scale`, `Sun Brightness`, `Brightness`, `Flicker` | `+0x1b4`, `+0x1b8`, `+0x1bc`, `+0x1c0`, `+0x1c4` | absent | |

**Omega never reads the H Ray keys** (confidence 80). An instruction search for operands containing `1e3c2` returns 53
hits: readers of `+0x140` (`Sun color`), `+0x190`, `+0x1a0` (the constructor's `Use Lens Flare` test, `0x0138e7bb`) and
`+0x1b4`..`+0x1c4`, and nothing that reads `+0x1a1` or `+0x1a4`..`+0x1b0` (a register-relative read off the object's base
would not show). The frames agree: Omega's original Empire Climb frame shows no horizontal ray, 2048's shows the blue one. **2048's `Sun color` consumer** (open on [`lighting-schema.md`](../vita-2048-eu-v104/lighting-schema.md))
is this flare: `LensFlare_Draw` and `LensFlare_DrawSunQuad` read `+0x428` (confidence 85).

## The law, as far as read

`d` is `normalize(Physical Sun direction)`. The sun point is `camera position + 1000 d`, projected; `(x, y)` below is that
point in NDC, `a` is the aspect correction both compiles divide x by (`1 / (proj[1][1] / proj[0][0])`-shaped; exact source
not traced).

1. **Visibility** (Omega `0x0161d404`.., 2048 `LensFlare_UpdateVisibility` `0x8127e30a`; confidence 88, the second
   binary agreeing): `c = dot(d, -forward)`; nothing when `c <= 0`; else clamp `c` to `+-0.999`, `t = acos(c)^4` (2048:
   libm, then `pow(.., 4.0)` with `vmov.f32 s1, 0x40800000` at `0x8127e5b0`); `intensity = 1 - t` when `t <= 1`,
   else off. Omega stores it at `+0x78`, with `+0x7c = 1.0` (on) or 0; 2048 at `+0x40`.
   **Pure's law is `1 - acos(c)`, linear; this lineage raises the angle to the fourth power.** 2048's `+0x44` is not a
   second intensity: it is the smoothed occlusion ("Occlusion on 2048" below); `+0x44 < 0.01` skips 2048's draw.
2. **Alpha base:** `A = on * intensity * 0.85` on Omega (the `+0x7c * 0.85 * +0x78` product before `0x0161ecbc`,
   confidence 85); `A = vis * intensity * 0.85` on 2048 (`local_138 = +0x44 * +0x40 * 0.85`, confidence 85), so 2048's
   occlusion is a CPU factor inside `A` and Omega's is a per-fragment multiply (below).
3. **Glow quad**, the first quad of `LensFlare_Draw` and of Omega's ring block (both, confidence 80): half-height `s = (sqrt(1 + k) - |S|) * 0.18 + 0.02` in NDC y (`k` is a per-run
   constant both compiles cache once; `|S|` the sun's NDC distance from the centre), half-width `s / a`, atlas cell 0
   (`u, v` in `0..0.5`), colour `Sun color * 0.6 * A^2 * Sun Brightness` on Omega (`0x0161ecbc`); on 2048 `Sun color * 0.6 * A^2`
   with vertex alpha 1.0 (confidence 80: the disassembly at `0x8127f264` and `0x8127f5b4`..`0x8127f5c8` multiplies the
   three `Sun color` lanes by `0.6 * A^2` and stores 1.0 in the fourth; the decompile's `A^2 * 0.6 * A` was the alpha
   lane misread). So the glow grows as the sun nears the screen centre.
   **A second, different quad:** `LensFlare_DrawSunQuad` (2048, drawn from the scene pass `FUN_8101bc7a`) and Omega's block
   from `0x0161e213` write one quad at the sun, depth 0.9, atlas `u` 0.5..1, `v` 0..0.5, half-height 0.2 on 2048 and
   `Sun Scale * 0.2` on Omega (0 on Empire Climb, so zero area there), coloured `Sun color` (2048) or `Sun color * Sun
   Brightness` (Omega). **It does not feed occlusion on either title** (confidence 85): Omega's occlusion is a separate
   depth-only render of the scene into its own target, and 2048's is a GPU visibility query on its own primitive (both
   below). On Omega the sun-quad block binds the `occlusion` texture itself (`0x0161e848`, between the block's start
   `0x0161e213` and the ring block `0x0161e87e`), so occlusion attenuates the sun quad; on 2048 `LensFlare_DrawSunQuad` is
   gated by `+0x48` (sun behind the camera) only and relies on its depth test. So Empire Climb's `Sun Scale 0` removes
   Omega's sun quad and leaves the glow and rings, which is what the original shows.
4. **H ray, 2048 only** (`LensFlare_Draw`, `+0x481` set, confidence 85 on the gate, 70 on the quad): drawn when the
   **smoothed occlusion `vis` (`+0x44`) exceeds 0.15** (`vcgt.f32 d0, d4, d0` against `0x3e19999a` at `0x8127ffba`;
   the 0.2 this page gave before is the ring loop's starting `f`, not this gate);
   `w = min((vis - 0.15) * 2.857143, 1) * Max Brightness` (`0x4036db6e` = 1/0.35 at `0x8127ffd4`, `d8 = 1.0` from
   `0x8127f08a`, `Max Brightness` `+0x490`); a quad of half-height `Height` and half-width
   `Min Width + (sqrt(1 + k) - |S|) * (Max Width - Min Width)` centred on the sun, texture `Rays`, colour `w` times the
   sun-tinted `A` terms. **Without** the H ray (`+0x481` clear, branch at `0x8127f28a`) 2048 draws six rays fanned at
   `i * 60 deg + 0.1 rad` instead, when **`vis > 0.6`** (`0x3f19999a`, `0x8127f2a4`), of length
   `(vis - 0.6) * 2.5 * s * 4.5` (confidence 80). Both gates read the occlusion alone, not the intensity.
5. **Ten rings** (both, confidence 85 on the structure, 75 on the per-entry fields): ring `i` (0..9) uses table entry
   `e = (i + 1) mod 6`; its centre is `lerp(S, 0, f)` with `f` starting at 0.2 and `* 1.5` per ring; its size starts at
   `0.2 * |S|/k' * cycle[i mod 4]` (Omega times `Lens Flare Scale` and the flicker factor; 2048 has no scale factor,
   `0x8127f6a4` and `0x8127f908`) and grows `* 1.45` per ring (`0x01804ee8`; `f` grows `* 1.5`, `0x01804ee4`); the loop
   stops early once the ring's distance from the centre passes 2.5 (`0x01804eb4`).
   **Each ring is one sprite turned to the sun's direction, drawn as a strip of three quads** (confidence 80, Omega's
   vertex writes `pfVar31[0..0x6e]` after `0x01804ed0`..`0x01804ee0` were dumped): with `along = size * S/|S|` and
   `across` square to it, the strip's edges sit at `1 - cut`, `0.9 - 0.7 cut`, `-0.9` and `-1` times `along` from the
   ring's centre, spanning `+-across`, over the cell's `v` at `0.25 cut`, `+ 0.15 cut + 0.025`, `0.475` and `0.5`
   (`cut` is fade A's ramp, 0 for entries 1 and 3, whose `(entry | 2) != 3` test skips it; `0.9`/`-0.9` at
   `0x01804ed8`/`0x01804edc`, `-0.6`/`-0.1` at `0x01804ed0`/`0x01804ed4`, `0.15`/`0.025` at `0x01804ec8`/`0x01804ecc`,
   `0.475` at `0x01804ee0`). So fade A cuts the sprite back from its sun side; the size is not three offsets along a
   streak, as this page read before. Atlas cell `table.cell` (`u0 = cell * 0.5` style, 2x2), colour `0.7 * min(1, (0.5 * clampB + 1) * nearFade) * (A / 255) * tableRGB * Sun color * Brightness` with
   `clampB = clamp((dist - fadeB0) / (fadeB1 - fadeB0), 0, 1)`, `nearFade = (|S|/k' - 0.3) * 3.33 + 1` when `|S|/k' < 0.3`
   else 1, 0.7 with flicker off; Omega reads `Sun color` at `0x0161f202` and `Brightness` at `0x0161f437` in the loop
   (2048 has no `Brightness`);
   `splitOffset.y = clamp((d - fadeB0)/(fadeB1 - fadeB0)) * table.split`, a chromatic split in the programs (below).

The ring table (both executables):

| entry | cell | fade A on | fade A range | fade B range | split | colour RGB |
| ---: | ---: | ---: | --- | --- | ---: | --- |
| 0 | 0 | 1 | 0.5 .. 1.2 | 0.6 .. 0.95 | 0.075 | 128, 255, 255 |
| 1 | 1 | 0 | 0 .. 0 | 0 .. 0.5 | 0.04 | 255, 176, 255 |
| 2 | 2 | 1 | 0.5 .. 1.5 | 0.75 .. 1.0 | 0.009 | 255, 255, 176 |
| 3 | 3 | 0 | 0 .. 0 | 0 .. 0.1 | 0.03 | 255, 255, 255 |
| 4 | 3 | 1 | 0.5 .. 1.5 | 0 .. 0.6 | 0.02 | 224, 224, 255 |
| 5 | 1 | 1 | 0.7 .. 1.1 | 0.75 .. 1.0 | 0.08 | 224, 176, 255 |

Size cycle: `0.2660, 0.5985, 0.1332, 0.4655`. Entry 3's fade B is `0 .. 0.1` (bytes `00000000 cdcccc3d`); an earlier
read of this table gave `0.1 .. 0.03`, its split misplaced into the range.

**Blend** (2048, confidence 70): the flare's `SceGxmBlendInfo` at `0x8127df26` is colour function ADD with destination
factor ONE; the source factor comes from a stack value not resolved. Every flare texture's alpha is 255, so the draw is
additive either way. Omega's is not read; ours draws both additively.

## The flare programs and `IN.splitOffset`

Read 2026-12-04 (lane `flare-read`), static, both binaries.

**Omega.** Both programs are GCN blobs inside `eboot.bin`, registered by `FUN_01703d10` as `{name, blob, size}`: `LensFlare_vp`
at `0x0195f290` (0x260 bytes, file offset `0x95d380`), `LensFlare_fp` at `0x0195efb0` (0x2e0 bytes, file `0x95d0a0`).
Decoded with `cargo run -p oag-rcs --example gcn_dump -- <omega eboot.bin> --at 0x95d3a4` (and `--at 0x95d0c4`;
[`gcn.md`](../../../formats/gcn.md)):

```text
LensFlare_vp (14 instructions)                LensFlare_fp (47 instructions)
exp pos0  IN.position.xyz, 1.0                 occ   = sample(OcclusionTexture, (0.5, 0.5)).r
param0 = IN.colour                             R     = sample(Texture, texCoord1).r
param1 = IN.texCoord             (texCoord0)   G, A  = sample(Texture, texCoord0).ga
param2 = IN.texCoord - splitOffset (texCoord1) B     = sample(Texture, texCoord2).b
param3 = IN.texCoord + splitOffset (texCoord2) out   = (R*occ*col.r, G*occ*col.g, B*occ*col.b, A*col.a)
```

So **`IN.splitOffset` is a chromatic split** (confidence 84: exact instruction read, every operand decoded, and 2048's
program below agrees): positions arrive already in clip space (`w = 1`), and each ring samples red at `uv - split`, green
and alpha at `uv`, blue at `uv + split`, where `split = (0, splitOffset.y)` from the ring table. Since `splitOffset.x` is
0, the fringe runs along the atlas `v` axis of the quad. Occlusion is **one scalar per frame** (a single texel at the
constant `(0.5, 0.5)`), multiplies RGB only and never alpha (confidence 84).

**2048.** The two programs are embedded GXP blobs, registered by `FUN_8128022a`: `LensFlare_vp` at `0x81527770`
(program `#18` of `patch-v104/eboot.elf`, `python3 scripts/vita-gxp.py list`), `LensFlare_fp` at `0x8152a540` (program
`#48`, file `0x52b540`; Ghidra's 32 bytes at that address equal the file's). `#48` declares **one** sampler, `tex`, and
no occlusion sampler (confidence 88, its parameter table). `scripts/vita-usse.py disasm <eboot.elf> 18` gives
`o10 = pa8 - pa12` and `o12 = pa8 + pa12` (`texCoord -/+ splitOffset`), the same split (confidence 80); `#48` fetches
`tex` at three interpolants and assembles green and alpha from the first, blue from the third, red from the second
(`pck` at instructions 1 and 2), then `mul.f16 pa4.xyz, pa4.xyz, pa4.xyz` and multiplies by the vertex colour.
**That `mul` squares the texel's RGB on 2048; Omega's program has no such step** (confidence 84, packing included:
[`vita-2048-eu-v104/lens-flare.md`](../vita-2048-eu-v104/lens-flare.md), "The fragment program squares the texel RGB").
Omega's three flare textures are BC7 sRGB, so its sampler does that decode.

## Occlusion on Omega (`occlusion` sampler)

**What is bound** (confidence 85, two consistent bind sites): the constructor stores each program's `texture` and
`occlusion` sampler slots (`FUN_01796600` lookups, `0x0138f02d`..`0x0138f13c`); the sun-quad block and the ring block
both bind slot `+0x16c` (program `[7]`'s `occlusion`) to `0x02033bb8`, the view of a **1x1 `R32 float` target**
(format word `0x204704`: Gnm surface 4 `k32`, channel type 7 `Float`) made in `FUN_016134d0` (`0x016177d7`). It belongs
to the object `g_SunOcclusion` (`0x02033a40`, vtable `0x01926cb8`, built in `FUN_01634fb0`, torn down by `FUN_01634320`):

| `g_SunOcclusion +` | What |
| --- | --- |
| `+0x08`, `+0x18` | the `Threshold` program (`FUN_0178d340`) |
| `+0x28` | `10000.0`, the sun view's far distance (`0x0161752a`) |
| `+0x30` | 64x64 depth target (`FUN_017a4ac0(.., 6, 0x40, 0x40, 1)`), its texture view `+0x70` |
| `+0xa8` | `Data/tex/SunMask.gnf` (`FUN_015fb4c0`, `0x01601d2c`) |
| `+0xb0`, `+0xf0`/`+0xf8` | 32x32 `R8 unorm` target with a full mip chain, its view |
| `+0x130`, `+0x170`/`+0x178` | the 1x1 `R32 float` target, its view (the flare's `occlusion`) |
| `+0x1b0`..`+0x1c0` | the `Scale` program (`FUN_017807a0`) |

**What fills it, per frame** (confidence 75 for the chain, each step read once):

1. `FUN_015c63a0` builds a perspective view from the camera towards `Physical Sun direction` (`0x01e3c260`): the angle
   constant is `1.5577063` (`0x017f7f80`) = `pi/2 - 0.01309`, so a **half-angle of 0.75 degrees** (a 1.5 degree cone round
   the sun, confidence 60: the projection was skimmed, not traced term by term), far `+0x28 = 10000`. It opens the pass
   with `FUN_016304d0(2, &g_SunOcclusion, 0, 0)`; the pass executor `FUN_01629ce0` calls vtable `+0x10`
   (`SunOcclusion_BeginPass` `0x016345d0`: no colour target, depth target `+0x30`, 64x64 viewport). The scene's drawables
   are then submitted into it (`FUN_016220d0(2, ..)` and `FUN_01633a20`): **scene geometry, depth only**.
2. Vtable `+0x18`, `SunOcclusion_Reduce` `0x01634710`, after the pass:
   - a full-screen quad (`FUN_01784020`) into the 32x32 target with the `Threshold` program
     (eboot GCN program at file `0x965d74`): `out = sample_c_lz(DepthTexture, uv, Threshold) * sample(MaskTexture, uv).r`,
     `Threshold = 1.0` (`0x3f800000` written to its constant), so a texel is the mask where the depth is still the clear
     value and 0 where scenery covers it;
   - `FUN_01793c50` builds the 32x32's mip chain (a box average down to 1x1);
   - a full-screen quad into the 1x1 target with the `Scale` program (file `0x966004`):
     `out = sample(Texture1, uv) + Scale * sample(Texture0, uv)`, `Texture0` = the 32x32's last mip,
     `Scale.x = 1.3077443` (`0x3fa7642a`).

**`Scale` is the mask's normaliser** (confidence 80: an arithmetic match, not a run). `SunMask.gnf` is 32x32, BC7 with
number format 9 (sRGB, its `T#` word 1 `0x26900008`), white at the centre and black in the corners. Its red channel
averages 0.7841 as stored and **0.7665 after the sRGB decode the hardware applies, whose inverse is 1.3046**, within
0.24 % of the shipped 1.3077; the 8-bit 32x32 target's rounding is enough to account for the rest. So
`Scale * mean(visible * mask)` is 1.0 with the sun in the clear and falls to 0 as scenery covers the cone.

**`Texture1` is not bound by this pass.** The `Scale` draw sets texture slot 0 only (`+0x6ec`); slot 1 (`+0x70c`) was
last set to `SunMask` by the `Threshold` draw. The state commit `FUN_01792dc0` uploads only dirty slots, and
`FUN_01215720` (set pixel shader) swaps the program pointer and clears nothing, so statically slot 1 still holds
`SunMask`, sampled at the 1x1 target's centre, where the mask is 1.0. **Read that way, Omega's occlusion term is
`1 + Scale * mean(visible * mask)`: about 2.0 with the sun clear and 1.0 fully covered, never 0**, and the float target
does not clamp it (confidence 55). The alternative, a null slot that samples 0, gives the normalised `0..1` fraction
(confidence 40). The two differ by a factor of 2 on every flare fragment with the sun clear, Empire Climb included.
**Falsifier:** an Omega reference frame with the sun fully behind scenery but inside the view. None of the 24 Omega
race originals on the compare page qualifies (2026-12-04: all are start-grid poses; only Empire Climb has the sun in
frame, and it is clear). With the stale binding
the flare stays at half its clear-sky brightness; with a null slot it vanishes. Read instead of seen: the 1x1 texel on
`wipeout_pc` (the native port) at the Empire Climb pose, or a GPU capture of the 1x1 target in shadPS4.

## Omega's scale on the pairs

Measured 2026-12-04 (lane `flare-wire`) with our wired flare, the ring yardstick
`scripts/compare-decompose.py --rings CX,CY` (grey bias ours minus theirs, 12 px blur at 1920, per radius round the
sun). **Neither reading closes every pair, so the scale stays unsettled.**

`empire-climb-2048` as first measured (sun clear, `--rings 931,168`; **the pair was 36 px off at the sun, so use "The
aligned Omega pair" below**):

| Radius (px) | No flare | Term `1..2` (stale `SunMask`) | Term `0..1` (empty slot) |
| --- | ---: | ---: | ---: |
| 0-50 | -127.4 | -17.0 | -59.5 |
| 50-100 | -117.9 | -11.3 | -56.8 |
| 100-200 | -89.6 | -22.8 | -52.9 |
| 200-300 | -36.4 | +1.6 | -16.1 |
| 300-450 | -11.3 | +10.5 | -0.3 |
| 450-600 | -3.0 | +9.1 | +2.8 |

`subway-2048` is a matched pose with the sun just above the frame (NDC `(0.04, 1.50)`, intensity 0.74) and **the
original draws no flare at all**; no off-screen gate exists in `FUN_0161d3f0`'s draw before the ring loop, so the
occlusion term alone takes it out. With the stale reading ours draws a half flare there (frame bias -6.3 to +15.2;
`omega-pickup-turbo`, Vineta K, -6.8 to +35.4), with the empty slot nothing. So the falsifier this page asked for
points to `0..1`, while Empire Climb's sun-clear brightness points to `1..2`. Something else is missing on Empire
Climb (the sun quad is zero there; the bloom and tonemap of the original's chain are the next suspects). Caveat: our
cone probes the frame's own depth, not the original's sun-view pass, so the subway sun counts as covered because it
is off-screen, not because scenery covers it.

**Assumed, not checked: subway's sun ray is blocked at that pose.** The falsifier only holds if scenery covers the
sun there; no ray or depth test toward the sun was run. The frame's top edge at that pose is billboards and the
canyon's building faces, so a blocked ray is plausible, not shown. If the ray is clear, subway says nothing about the
scale (an open sun would draw on either reading) and only the missing off-screen gate remains.

### The aligned Omega pair (2026-12-04)

The pair sat **(-36, -2) px** (original minus ours, 1920x1080, NCC peak over four boxes round the sun; (-35, -3) on a
fifth below it): the same 18 px at 960 as 2048's pair. Ours' Omega grid slot is 2048's to 0.003 units with an identical
basis, so ours was posed on the **2048 original's** grid pose (its Vita3K memory read, applied to ours' slot). That
brings the offset to **(0, -2) px**. The Omega port has no pose readout, so this pose is checked against the picture,
not read from Omega (confidence 70 that Omega's original grid heading is 2048's). The original frame is
`data/reference/compare-page/omega/empire-climb-2048/theirs.png`.

| Radius (px) | Term `1..2` (stale `SunMask`) | Term `0..1` (empty slot, shipped) |
| --- | ---: | ---: |
| 0-50 | -2.2 | -29.9 |
| 50-100 | -13.6 | -66.0 |
| 100-200 | -13.0 | -40.8 |
| 200-300 | -2.2 | -20.3 |
| 300-450 | +12.9 | +2.4 |
| 450-600 | +12.9 | +7.1 |

The stale rows are a temporary edit of `SUN_FLARE`'s `stale` to 1.0 in `crates/omega/src/race.rs`; on the unaligned
pair the same binary gave the first table's figures exactly. One original frame, so **seen once**.

- **The verdict does not flip.** The stale reading is closer in every ring inside 300 px (-2 / -14 / -13 / -2 against
  -30 / -66 / -41 / -20). It overshoots outside 300 px (+13 against +2 to +7). The empty slot still reads -30 to -66
  inside 200 px, so alignment did not close Empire Climb for it.
- Subway's argument for the empty slot (above) is unchanged and still rests on an assumed blocked sun ray.
- Masking the rivals' boxes (the posed render draws none) moves no ring by more than 1.4 grey; masking the original's
  lit sign board below the sun moves 100-200 px by 3.9 grey (empty slot).
- The reference pair carries the pose as `trace.csv`. Reproduce: `scripts/compare-decompose.py --pair
  data/reference/compare-page/omega/empire-climb-2048 --work <dir> --binary target/debug/oag-game --rings 931,168`.

**Ours ships the empty slot, chosen on the subway evidence (confidence 50 that the empty slot is the original's)**: it
makes no Omega race pair worse and moves Empire Climb part of the gap. **The Empire Climb residual is open, cause
unread**: -29.9 / -66.0 / -40.8 / -20.3 grey at 0-50 / 50-100 / 100-200 / 200-300 px on the aligned pair.

## Occlusion on 2048 (GPU visibility queries)

2048 has no occlusion texture. Its flare registers a slot with a small **visibility-query manager**, `g_VisQuery`
(`0x815249a8`, twelve 0x38-byte slots, shared with `EngineFlare_Importer` `FUN_812700d4`; [`2048 page`](../vita-2048-eu-v104/lens-flare.md)):

- `LensFlare_Construct` registers slot `+0x4c` with `VisQuery_Register` (`0x8129e394`).
- `LensFlare_Draw` stores the query centre `+0x50 = camera + 2000 * d` (`0x44fa0000`, the multiply-accumulate before
  `*(+0x50) = ..`); `LensFlare_UpdateVisibility` re-arms the slot every frame with `VisQuery_Set(120.0, slot, +0x50)`
  (`0x8129e3f0`, `0x42f00000` at `0x8127e620`).
- In the pass runner's case 6, after the flare is drawn, `VisQuery_DrawAll` (`0x8129e1e4`) draws each live slot's
  primitive (a debug-draw shape scaled by the slot's `120.0`, `FUN_81297558`) twice into the GXM visibility buffer:
  query `2i` with depth function `0x1c00000`, query `2i + 1` with `0xc00000`. Those are GXM's
  `ALWAYS` and `LESS_EQUAL` values by vitasdk's enum (not checked against a header in this read).
- `VisQuery_Resolve` (`0x8129e104`, from `FUN_811466a6` each frame) rotates the triple-buffered counters and writes
  `ratio = passed / total` per slot; `VisQuery_GetRatio` (`0x8129e460`) returns it.
- `LensFlare_UpdateVisibility` (`0x8127e30a`, vtable slot `+0xc`) then sets
  `+0x44 = ratio < old ? ratio : 0.3 * ratio + 0.7 * old` (`0x8127e5f6`..`0x8127e648`): **the visible fraction drops at
  once and recovers 30 % of the way each frame**.

Confidence 85 for the ratio and the smoothing (instruction read, two consistent readers), 70 that the two counts are
total and unoccluded samples (the depth-function mapping above), 60 for the query's position and size (one writer each,
the primitive's mesh not read: `FUN_81297020` draws kind `*(DAT_81524974 + ..)+0x30`, a sphere, box or quad changes the
edge fraction). The query is drawn after the flare and its counters are triple-buffered, so the flare reads a result up to two
frames old; the smoothing and the lag are per rendered frame, not per tick (the original's frame rate is not measured
here; at 30 fps the recovery's time constant would be about 0.1 s).

## The H Ray flag per circuit

Every `*.EnvSettings` in Omega's `data00`..`data04.psarc` and 2048's `data.psarc`, `dlc1.psarc`, `dlc2.psarc` (the
patch's `data1`/`data2` carry none). Reproduce with, per archive `A`:

```sh
python3 scripts/psarc.py list "$A" | awk '{print $3}' | grep -i 'envsettings$' | while read -r e; do
  printf '%s\t' "$e"
  python3 scripts/psarc.py cat "$A" "$e" | grep -E '"Lighting\.(Use Lens Flare|Lens Flare)' | tr '\n' ';'
  echo
done
```

| Set | `Use Lens Flare` | `H Ray` | `H Ray Min / Max Width, Height, Max Brightness` |
| --- | :---: | :---: | --- |
| 2048 base: altima, arena, cathedral, mall, park, sol, subway, tower | 1 | 1 | 0.2 / 1.2, 0.06, 2 |
| 2048 base: bridge | 1 | 1 | 0.2 / 1.0, 0.08, 2 |
| 2048 base: square | 1 | 1 | 0.2 / 1.0, 0.07, 2 |
| 2048 DLC1 (HD circuits) and DLC2, both directions; Vineta K | 1 | 0 | 0.5 / 1.6, 0.14, 0.275; Vineta K 0.2 / 1.0, 0.08, 2 |
| 2048 `data.psarc` copies of DLC1 `track_reversed` (Anulpha, Moa Therma, Vineta K) | 1 | absent | |
| Omega `environments2048/*` (the same ten) and `zone2048.envsettings` | 1 | 1 | as 2048 |
| Omega `environments/*` (HD circuits, both directions) and `zone.envsettings` | 1 | 0 | as 2048's DLC |
| Omega `zone_1`..`zone_4`, every front end (`fe*`) | 0 | 0 | |

So on 2048 the H ray is the base circuits' look and the six-ray fan the HD circuits'; Omega authors the same flags but
never reads them (above).

## What our code has

`Title::sun_flare` (`oag_title::sun_flare::SunFlare`) on 2048 and Omega, `None` on Pulse, Pure and HD; the law in
`oag_fx::sun_flare` (quads, the ring table, the size cycle) with its occlusion pass `sun_occlusion.wesl` and draw
`sun_flare.wesl`; the load in `oag_raceplay`'s `load/sun_flare.rs`, which writes one `sun flare:` loader line per race
(the circuit's keys, the textures, the occlusion law) or the reason none draws.

- **Ours, not the original's:** the occlusion is probed in the frame's own depth, a 32x32 grid over the cone's
  projected square (Omega) or the primitive's projected disc (2048), into a 1x1 float per view, not a depth-only
  render toward the sun. A sample off the frame counts as covered (Omega) or as counted and not passed (2048). The
  `Flicker` key is not wired: its jitter (`(rand * DAT_02051e7c + 0x01804e98) * Flicker + 1` on the ring size, behind
  the flag `DAT_01f998e8`) has two constants not dumped. Every Omega race `.EnvSettings` authors 0 except Modesto
  Heights (1, both directions), Amphiseum (0.04, both) and `environments2048/bridge` (0.04); those draw unflickered.
  The draw is additive (2048's blend, above).
- **Tests:** `crates/fx/src/sun_flare/tests.rs` (the law and the table bytes), `crates/fx-render/tests/sun_flare_draw.rs` (both
  occlusion paths on a GPU), `crates/game/tests/title_behaviour_data.rs` (the title data) and
  `crates/raceplay/tests/vita_2048_lighting_ground_truth.rs` (Altima's own keys reach the loader line).
- **No pair worse** (whole-frame low-frequency error, before and after): every Omega and 2048 race pair re-renders
  byte-identical except the two Empire Climb pairs, 27.6 to 21.1 (Omega) and 20.2 to 19.4 (2048).

## What is still open

- **Omega's `Texture1`** in the `Scale` pass: "Omega's scale on the pairs" above. A shadPS4 GPU capture of the 1x1
  target, or a `wipeout_pc` read of it at the Empire Climb pose, settles it; a sun-view depth pass of ours would
  separate "covered" from "off-screen" on subway.
- **2048's query primitive** (mesh kind) and the GXM depth-function values: decompile `FUN_81297020`'s kind branch;
  check `0x1c00000`/`0xc00000` against vitasdk's `SceGxmDepthFunc`.
- The sun view's half-angle (0.75 degrees, confidence 60): trace the projection terms in `FUN_015c63a0` before
  `0x015cd863`.

## Lineage

- **2048 against Omega: ported, differs in part.** Both wired from one law (`oag_fx::sun_flare`), each with its own
  occlusion path and constants. Same file (`LensFlare.cpp`), same textures, byte-identical ring
  tables and size cycle, same ring loop and glow quad, the same `acos^4` visibility and the same chromatic split in the
  vertex program. **Occlusion differs in mechanism and in law:** Omega renders the scene's depth in a 1.5 degree cone
  round the sun and multiplies every flare fragment's RGB by one reduced texel; 2048 counts a GPU visibility query's
  samples, smooths the fraction on the CPU and folds it into `A` (squared in the glow) and into the H ray and fan gates.
  2048's fragment program also squares the texel colour (confidence 84); Omega's does not, and samples sRGB textures instead. Omega adds five
  authored keys (scale, sun scale, brightness, sun brightness, flicker) and has no H ray (confidence 80) and no six-ray fan
  in the code read (confidence 70: only `FUN_0161d3f0`'s three blocks were read); 2048 has both and hardcodes the rest.
  Wiring must take 2048's constants from its own code, never Omega's file values.
- **HD: not checked here.** HD ships `LensFlare.cpp` too (`0x002aee58`, [`renderer.md`](../ps3-hdfury-eu/renderer.md));
  its law is not assumed from this page.
- **Pure: differs.** Pure's flare is `FxLensflare` with a linear angle fade and a 16-sample depth probe
  ([`lens-flare.md`](../../../rendering/lens-flare.md)).
