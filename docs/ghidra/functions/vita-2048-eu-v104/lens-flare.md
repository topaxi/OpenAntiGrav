# The sun lens flare's visibility and its query manager (2048)

Read 2026-12-04 (lane `flare-read`), statically, from `/2048/eboot-vita-2048-eu-v104.elf` (EU v1.04). The rest of the
law is shared with Omega's compile. The ring table, glow, H ray, fan and both programs are on
[`ps4-omega-eu/lens-flare.md`](../ps4-omega-eu/lens-flare.md); this page carries 2048's own functions. Confidence per
the [rubric](../../../reverse-engineering/confidence-rubric.md); no live capture.

## Functions

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x8127e30a` | `LensFlare_UpdateVisibility` | 85 | Vtable `0x815150c4` slot `+0xc` (the constructor stores the vtable at `*this`); the only writer of `g_LensFlare + 0x40`, `+0x44`, `+0x48`. Decompiled and disassembled `0x8127e5a0`..`0x8127e656`. |
| `0x815249a8` | `g_VisQuery` | 80 | The manager object: twelve 0x38-byte slots, triple-buffered counter blocks at `+0x2a0`, a live count at `+0x2cc`. Read by the flare and by `EngineFlare_Importer` (`FUN_812700d4`). |
| `0x8129e394` | `VisQuery_Register` | 80 | Finds a free slot, stores a 16-byte centre and a float size, marks it live, returns the index or -1. Called from `LensFlare_Construct` and `FUN_812700d4` with size 1.0. |
| `0x8129e3f0` | `VisQuery_Set` | 85 | Rewrites a live slot's centre and size (float in `s0`) in the buffer `g_VisQuery_WriteIndex` (`0x8194c244`) names. |
| `0x8129e460` | `VisQuery_GetRatio` | 85 | Returns slot `+0x30` (a float, in `s0`; Ghidra's prototype drops it) for a live slot, else 0. |
| `0x8129e104` | `VisQuery_Resolve` | 80 | Each frame (`FUN_811466a6`): rotates the counter buffer `% 3`, sums two counter pairs per slot and writes `+0x30 = passed / total` (0 when `total` is 0), then clears the buffer. |
| `0x8129e1e4` | `VisQuery_DrawAll` | 88 | Pass runner `FUN_8103f11e`, layer id 7 (the decompiler's `case 6`: the switch is on `id - 1`), right after `LensFlare_Draw`: per live slot, query index `2i` with depth function `0x1c00000` (red), `2i + 1` with `0xc00000` (green), each drawing a sphere of the slot's size as radius (`RenderPrimitives_DrawSphere`) at the centre in the buffer `VisQuery_Set` is **not** writing. Culls clockwise, no depth write. State, shape and the test against captures: [engine-flare.md](engine-flare.md), "The query's primitive". `FUN_8129e1b8` binds the visibility buffer (`stride 0x60`) before the scene. |

## `LensFlare_UpdateVisibility` (`0x8127e30a`)

```text
d = normalize(Physical Sun direction, +0x470), or the fallback when |d|^2 < 0.0001
+0x48 = 0
c = dot(d, -camera forward)
if c <= 0:            +0x44 = 0; +0x48 = 1                    (sun behind: draw nothing)
t = pow(acos(clamp(c, -0.999, 0.999)), 4.0)                    (0x8127e5ac, 0x8127e5b0)
if t > 1:             +0x44 = 0
else:
  +0x40 = 1 - t                                                 (intensity)
  r = VisQuery_GetRatio(g_VisQuery, +0x4c)
  +0x44 = r < old ? r : 0.3 r + 0.7 old                         (0x8127e5fa..0x8127e648)
  VisQuery_Set(g_VisQuery, +0x4c, centre +0x50, size 120.0)     (0x42f00000)
```

`+0x50` is written by `LensFlare_Draw` as `camera + 2000 d` (`0x44fa0000`). So the flare's occlusion is the fraction of
a 120-unit primitive, 2000 units out along the sun direction, that passes the depth test against the scene, lagged by
the query's triple buffer and smoothed: an instant drop, then 30 % of the way back per rendered frame.

`LensFlare_Draw` then uses `A = +0x44 * +0x40 * 0.85`, gates the H ray on `+0x44 > 0.15` and the six-ray fan on
`+0x44 > 0.6` (addresses on the Omega page, "The law"). `LensFlare_DrawSunQuad` does not read `+0x44`: it is skipped
when `+0x48` is set and otherwise depth-tested at 0.9.

**Not settled:**

- **The primitive's shape: settled 2026-12-16**, a sphere whose radius is the slot's size, 120 for the sun
  ([engine-flare.md](engine-flare.md), "The query's primitive"; confidence 88).
- **The two depth functions: settled 2026-12-16**, `ALWAYS` (`0x01c00000`) and `LESS_EQUAL` (`0x00c00000`) in vitasdk's
  `psp2/gxm.h`, so `ratio = passed / total` (88). The NIDs of the GXM calls (`SceGxm_12625C34` the query index, `SceGxm_14BD831F`/`B042A4D2` the
  front and back depth functions, `SceGxm_7767EC49` the visibility buffer) were inferred from their arguments, not
  looked up.

## The fragment program squares the texel RGB (second reading, 2026-12-04)

`LensFlare_fp` (`0x8152a540`, program `#48` of `patch-v104/eboot.elf`, 284 bytes, SHA-256
`ab9449599d9a29fc52a8a1afe2b8162fcfebad210c6e85192e1cec3a5bfb6fa5`) outputs
`(R^2 c.r, G^2 c.g, B^2 c.b, A c.a)`: `c` the vertex colour, `G` and `A` from the first texel interpolant, `R` from
the second (`uv - split`), `B` from the third (`uv + split`). **Confidence 84** (was 50 for the squaring, 70 for the
channel packing). In our listing (`python3 scripts/vita-usse.py disasm <eboot.elf> 48`):

```text
1  pck.f16.f16 pa4.-y-w, pa2.-y-w                G and A from interpolant 0
2  pck.f16.f16 pa4.--z, pa6.--z                  B from interpolant 2; R stays from interpolant 1
3  mul.f16 pa4.xyz, pa4.xyz, pa4.xyz             the square; alpha is not in the mask
4  mul.f16 pa0.xyzw, pa4.xyzw, pa0.xyzw          times the vertex colour
```

The evidence:

- **Vita3K's own translation of the same bytes** multiplies the three assembled RGB values by themselves and then all
  four by the vertex colour. Reproduce from the 284 bytes: `vita3k -s <program.gxp>` (v0.2.1 4285-885f9168, prints
  GLSL and exits). The shader cache of an EU 2048 session holds the same program under that SHA-256, as compiled for
  the run.
- **All three operands of instruction 3 are the one register**, read from the word's own register fields.
- **Not independent of the first reading in full:** `vita-usse.py`'s operand rules came from reading Vita3K's
  translator ([`gxp.md`](../../../formats/gxp.md)). What the second reading adds is the emulator's own translator
  producing the program it runs. No hardware run, so below 85.
- **Omega: checked, differs.** The same effect there reaches the decode by another route: its three flare textures are BC7 sRGB
  (descriptor word 1 `0x26900008`, number format 9, read from the `.gnf` files), so the sampler decodes them, and its
  program has no square. On 2048, whose programs work in gamma-2 space ([`exposure.md`](exposure.md)), the program
  squares.

**The sun disc runs the same program (confidence 82).** `FUN_8128022a` registers `0x8152a540` into the program object
`0x819474e8`; `LensFlare_Construct` patches all four fragment programs from that object (calls at `0x8127dfd6`,
`0x8127dfee`, `0x8127e008`, `0x8127e020`; handles at `+0x78`, `+0x80`, `+0x88`, `+0x90`). `LensFlare_Draw` binds
`+0x78` or `+0x80` and `LensFlare_DrawSunQuad` binds `+0x80`, both with the vertex program at `+0x70`.

`oag_fx`'s `sun_flare.wesl` does exactly this on 2048: three fetches, then the square (the `Squared` store's decode,
after filtering), then the vertex colour, on every quad. **No code changed.**

### What is left of the Empire Climb gap

The original of `2048-vita/empire-climb` is a Vita3K frame, so an emulator's translation of this program drew it, not
a Vita. Its record names build 4095-84184a36 (its environment line says 4285-885f9168) and the translation read above
is 4285; a plain `f16` self-multiply differing between them is very unlikely and was not checked. So the pair cannot
overrule the reading. Measured 2026-12-04, `--rings 466,57`, radii at 1920 scale:

| Ours | 0-50 | 50-100 | 100-200 | 200-300 |
| --- | ---: | ---: | ---: | ---: |
| as shipped | -42.0 | -23.2 | -38.3 | -2.8 |
| occlusion forced to 1.0 | -38.6 | -21.5 | -37.6 | -2.6 |
| as shipped, frame shifted onto the original | -15.1 | -21.4 | -29.4 | -6.8 |
| forced and shifted | -12.9 | -19.5 | -28.6 | -6.5 |
| squaring off (temporary edit of `sun_flare.wesl`) | -1.8 | +5.2 | -25.1 | +5.7 |
| squaring off, shifted | +18.1 | +7.7 | -17.0 | +2.6 |

- **The pair did not line up** (the table above): our scene round the sun sat 18 px right and 1 px down of the
  original's at 960x544, because our grid heading is 2.05 degrees off the original's (the pair's `pose_delta`).
- **Squaring off is not a fit either.** Its near-zero unshifted figure is the shift hiding an excess: shifted, it reads
  +18 at 0-50 px. It does read closer than the square at 50-200 px, as it would if it covered for a missing broad term.
- **Occlusion is not the cause:** forcing the term to 1.0 (a temporary edit of `sun_occlusion.wesl`) moves 0-50 px by
  3.4 grey.

#### The aligned pair (2026-12-04)

The pair's `ours.png` is now posed on the original's grid pose (`original.pose_read`; `--pose-from` its `trace.csv`,
`--pose-hold`). The original frame is unchanged. Sun-region offset, original minus ours, from the NCC peak of the
high-passed gradient over five boxes round the sun: **(-18, -1) px before (one box -17, -2), (0, -1) px after**
(960x544). `--rings 466,57`, build `615bab2`:

| Original frame | 0-50 | 50-100 | 100-200 | 200-300 | 300-450 | 450-600 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| the pair's (2026-10-26 boot, hull shake patched out) | -15.7 | -21.7 | -29.7 | -6.8 | -4.6 | -7.7 |
| an earlier boot (2026-10-22, hull shake on) | -15.7 | -21.4 | -29.7 | -9.0 | -6.1 | -7.6 |

- Frames: `data/reference/compare-page/2048-vita/empire-climb/theirs.png` (the pair's) and
  `data/reference/backup-2026-10-26-curated/2048-vita/empire-climb/theirs.png` (the earlier boot; that directory is
  outside the private repository's allowlist, so it is on the capturing workstation only). Ours is the pair's posed
  `ours.png` against both.
- The two boots agree to 0.3 grey inside 200 px and 2.2 outside, and both read (0, -1) px at the sun. They also
  confirm the earlier hand-shifted row (-15.1 / -21.4 / -29.4 / -6.8).
- **What is left is -16 to -30 grey inside 200 px, open.** Left of the sun the bias is -13 / -18 / -20 and right of it
  -18 / -26 / -40 (0-50 / 50-100 / 100-200 px). The original is softer and hazier round the sun, so its bloom over the
  flare is the next thing to compare (not read here). Ours still draws a dark dome upper left that the original frame
  does not show.
- **The posed render draws no rival craft and no POS widget** (a pose override spawns no grid). Masking the rivals'
  boxes in both frames moves no ring by more than 1.4 grey. The original's lit sign board below the sun is dark in
  ours; masking it moves the 100-200 px ring by 1.9 grey.

## What our code has

`Title::sun_flare` for 2048 (`crates/2048/src/race.rs`) is the `Query` occlusion with this page's 2000 and 120, the H
ray read from `.EnvSettings`, and none of Omega's scale keys. Ours probes the visible fraction in the frame's own depth
over a disc of half the primitive's projected size (radius 60; an off-screen sample counts in the total and never passes),
and smooths it per drawn frame with the law above.
The fragment texel is decoded through our `Squared` store path, which is the program's squaring (above).
On the `2048-vita/empire-climb` pair the bias inside r < 200 px went from -116 / -48 / -44 to -42 / -23 / -38 grey
(0-50 / 50-100 / 100-200 px, `scripts/compare-decompose.py --rings 466,57`), and the H ray now shows where the
original's does (those figures are the unaligned pair's; the aligned pair reads -16 / -22 / -30). What is left is
split up in "What is left of the Empire Climb gap".

**The sun's probe: read, applies, not wired.** The original's is a sphere of radius 120, twice ours across, and what the frame
clips is in neither count, where ours counts an off-screen sample as hidden. The rivals' flares draw the sphere already
([engine-flare.md](engine-flare.md)); changing the sun's moves every 2048 frame with the sun near an edge or a roofline, so it
needs its own before and after.

## Lineage

- **Omega: ported, differs in occlusion.** Both are wired from the one law (`oag_fx::sun_flare`). Omega has no `VisQuery` manager on the flare's path. Its `occlusion` is a depth-only
  render of the scene in a cone round the sun, reduced to one texel and multiplied per fragment
  ([`ps4-omega-eu/lens-flare.md`](../ps4-omega-eu/lens-flare.md), "Occlusion on Omega"). Its visibility law (`acos^4`)
  is the same.
- **Engine flares share the manager.** `EngineFlare_Importer` (`FUN_812700d4`) registers its own slots (size 1.0,
  then set to the authored 1.2): [engine-flare.md](engine-flare.md).
