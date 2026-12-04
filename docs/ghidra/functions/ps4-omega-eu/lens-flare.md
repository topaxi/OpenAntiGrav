# The 2048-lineage sun lens flare (`LensFlare.cpp`), Omega and 2048

Read 2026-12-04 (lane `empire-climb`) from Omega's `eboot.bin` (EU, base build, `/omega/eboot-ps4-omega-eu.bin`) and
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

1. **Visibility** (Omega `0x0161d404`.., confidence 85): `c = dot(d, -forward)`; nothing when `c <= 0`; else clamp `c` to
   `+-0.999`, `t = acos(c)^4`; `intensity = 1 - t` when `t <= 1`, else off. Stored at `+0x78`, with `+0x7c = 1.0` (on) or 0.
   **Pure's law is `1 - acos(c)`, linear; this lineage raises the angle to the fourth power.** 2048's slots are `+0x40` and
   `+0x44`; its writer was not found in this read (`LensFlare_Draw` reads them, `+0x44 < 0.01` skips the draw).
2. **Alpha base:** `A = on * intensity * 0.85` (Omega, the `+0x7c * 0.85 * +0x78` product before `0x0161ecbc`; 2048 `local_138`, identical, confidence 85).
3. **Glow quad**, the first quad of `LensFlare_Draw` and of Omega's ring block (both, confidence 80): half-height `s = (sqrt(1 + k) - |S|) * 0.18 + 0.02` in NDC y (`k` is a per-run
   constant both compiles cache once; `|S|` the sun's NDC distance from the centre), half-width `s / a`, atlas cell 0
   (`u, v` in `0..0.5`), colour `Sun color * 0.6 * A^2 * Sun Brightness` on Omega (`0x0161ecbc`); on 2048 `0.6` times a power of `A`
   (the decompile shows `A^2 * 0.6 * A`), and whether `Sun color` tints it there is not settled (confidence 60 for 2048). So the glow grows as the sun nears the screen centre.
   **A second, different quad:** `LensFlare_DrawSunQuad` (2048, drawn from the scene pass `FUN_8101bc7a`) and Omega's block
   from `0x0161e213` write one quad at the sun, depth 0.9, atlas `u` 0.5..1, `v` 0..0.5, half-height 0.2 on 2048 and
   `Sun Scale * 0.2` on Omega (0 on Empire Climb, so zero area there), coloured `Sun color` (2048) or `Sun color * Sun
   Brightness` (Omega). Whether this depth-tested quad is what feeds the `occlusion` sampler is open; Omega's zero-area
   quad against the original's visible glow is the falsifier to test that against (confidence 50 either way).
4. **H ray, 2048 only** (`LensFlare_Draw`, `+0x481` set, confidence 70): drawn when the alpha factor exceeds 0.2;
   `w = min((A' - 0.2) * 2.857, 1) * Max Brightness`; a quad of half-height `Height` and half-width
   `Min Width + (sqrt(1 + k) - |S|) * (Max Width - Min Width)` centred on the sun, texture `Rays`, colour `w` times the
   sun-tinted `A` terms. **Without** the H ray (`+0x481` clear) 2048 draws six rays fanned at `i * 60 deg + 0.1 rad`
   instead, when `A' > 0.6`. Which `A'` (the alpha or the intensity alone) is not settled.
5. **Ten rings** (both, confidence 85 on the structure, 75 on the per-entry fields): ring `i` (0..9) uses table entry
   `e = (i + 1) mod 6`; its centre is `lerp(S, 0, f)` with `f` starting at 0.2 and `* 1.5` per ring; its size starts at
   `0.2 * |S|/k' * cycle[i mod 4]` (Omega times `Lens Flare Scale` and the flicker factor) and grows `* 1.45` per ring;
   the loop stops early once the ring's distance from the centre passes 2.5. Each ring is three stacked quads (a streak:
   offsets `0`, `-0.1 - 0.6 (1 - fadeA)` and `-0.9` of its size along the sun's direction), atlas cell `table.cell`
   (`u0 = cell * 0.5` style, 2x2), colour `0.7 * min(1, (0.5 * clampB + 1) * nearFade) * (A / 255) * tableRGB * Sun color * Brightness` with
   `clampB = clamp((dist - fadeB0) / (fadeB1 - fadeB0), 0, 1)`, `nearFade = (|S|/k' - 0.3) * 3.33 + 1` when `|S|/k' < 0.3`
   else 1, 0.7 with flicker off; Omega reads `Sun color` at `0x0161f202` and `Brightness` at `0x0161f437` in the loop
   (2048 has no `Brightness`);
   `splitOffset.y = clamp((d - fadeB0)/(fadeB1 - fadeB0)) * table.split`.

The ring table (both executables):

| entry | cell | fade A on | fade A range | fade B range | split | colour RGB |
| ---: | ---: | ---: | --- | --- | ---: | --- |
| 0 | 0 | 1 | 0.5 .. 1.2 | 0.6 .. 0.95 | 0.075 | 128, 255, 255 |
| 1 | 1 | 0 | 0 .. 0 | 0 .. 0.5 | 0.04 | 255, 176, 255 |
| 2 | 2 | 1 | 0.5 .. 1.5 | 0.75 .. 1.0 | 0.009 | 255, 255, 176 |
| 3 | 3 | 0 | 0 .. 0 | 0.1 .. 0.03 | 0.03 | 255, 255, 255 |
| 4 | 3 | 1 | 0.5 .. 1.5 | 0 .. 0.6 | 0.02 | 224, 224, 255 |
| 5 | 1 | 1 | 0.7 .. 1.1 | 0.75 .. 1.0 | 0.08 | 224, 176, 255 |

Size cycle: `0.2660, 0.5985, 0.1332, 0.4655`.

## What is not read, and blocks wiring

Wiring the law above as it stands would be a guess in three places, so nothing is wired:

- **Occlusion.** Neither CPU path counts covered samples (Pure's 16-sample depth probe is not here). Omega's constructor
  binds a sampler named `occlusion` on the flare programs, and the `+0x7c` "on" word is only ever 0 or 1 on the CPU: the
  hiding behind scenery is done by the fragment program. Read `LensFlare_fp` (Omega: loaded by name in `FUN_01703d10`,
  `0x01703f38`; 2048: `LensFlare_fp` string `0x814d06f8`, bound in `LensFlare_Construct` via `DAT_819474e8`) and find
  the texture bound to that sampler (Omega's other `g_LensFlare` reader `FUN_015962c0`, `0x01596e03`).
- **`IN.splitOffset`.** Each ring vertex carries `(0, split)`; what the vertex program does with it (an offset along the
  sun line, a UV shift into the `_Rays` atlas) is in `LensFlare_vp`.
- **2048's visibility writer** (`+0x40`, `+0x44`) and the exact `A'` that gates the H ray and the fan.

Read recipe, about half a day: dump both flare programs (Omega's engine shader pack, found by following `FUN_01703d10`'s
name lookup; 2048 by the container's SHA-256 with `scripts/vita-gxp.py` from a Vita3K shader log), read the `occlusion`
sampler's source and `splitOffset`'s use, then decompile `FUN_015962c0` (Omega) and the writers of `g_LensFlare + 0x40`
on 2048 (`get_xrefs_to 0x815247e0` lists `FUN_811466a6` `0x8114679a`, unread). A live check after that: one PPSSPP-style
watch is not available here, so use `scripts/wipeout-pc-*` on the native Omega port to read `g_LensFlare + 0x78/+0x7c` at
the pair's pose.

## Lineage

- **2048 against Omega: checked, differs in part.** Same file (`LensFlare.cpp`), same textures, byte-identical ring
  tables and size cycle, same ring loop and glow quad; the `acos^4` visibility is read on Omega only (2048's writer is unread). Omega adds five
  authored keys (scale, sun scale, brightness, sun brightness, flicker) and has no H ray (confidence 80) and no six-ray fan
  in the code read (confidence 70: only `FUN_0161d3f0`'s three blocks were read); 2048 has both and hardcodes the rest.
  Wiring must take 2048's constants from its own code, never Omega's file values.
- **HD: not checked here.** HD ships `LensFlare.cpp` too (`0x002aee58`, [`renderer.md`](../ps3-hdfury-eu/renderer.md));
  its law is not assumed from this page.
- **Pure: differs.** Pure's flare is `FxLensflare` with a linear angle fade and a 16-sample depth probe
  ([`lens-flare.md`](../../../rendering/lens-flare.md)).
