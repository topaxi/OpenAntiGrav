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
| `0x8129e3f0` | `VisQuery_Set` | 75 | Rewrites a live slot's centre and size (float in `s0`) for the current buffer `DAT_8194c244`. |
| `0x8129e460` | `VisQuery_GetRatio` | 85 | Returns slot `+0x30` (a float, in `s0`; Ghidra's prototype drops it) for a live slot, else 0. |
| `0x8129e104` | `VisQuery_Resolve` | 80 | Each frame (`FUN_811466a6`): rotates the counter buffer `% 3`, sums two counter pairs per slot and writes `+0x30 = passed / total` (0 when `total` is 0), then clears the buffer. |
| `0x8129e1e4` | `VisQuery_DrawAll` | 75 | Pass runner `FUN_8103f11e` case 6, right after `LensFlare_Draw`: per live slot, query index `2i` with depth function `0x1c00000` (red), `2i + 1` with `0xc00000` (green), each drawing `FUN_81297558` (a debug-draw primitive scaled by the slot's size) at the slot's centre. `FUN_8129e1b8` binds the visibility buffer (`stride 0x60`) before the scene. |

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

- **The primitive's shape.** `FUN_81297020` draws the mesh kind found at `*(DAT_81524974 ..) + 0x30`; not read. A
  sphere, a box and a quad give different edge fractions.
- **The two depth functions** read as GXM's `ALWAYS` (`0x01c00000`) and `LESS_EQUAL` (`0x00c00000`), so
  `ratio = passed / total`. This rests on the enum values, which were not checked against a header in this read
  (confidence 70). The NIDs of the GXM calls (`SceGxm_12625C34` the query index, `SceGxm_14BD831F`/`B042A4D2` the
  front and back depth functions, `SceGxm_7767EC49` the visibility buffer) were inferred from their arguments, not
  looked up.

## What our code has

`Title::sun_flare` for 2048 (`crates/2048/src/race.rs`) is the `Query` occlusion with this page's 2000 and 120, the H
ray read from `.EnvSettings`, and none of Omega's scale keys. Ours probes the visible fraction in the frame's own depth
over a disc of the primitive's projected size (a disc stands in for the unread mesh kind; an off-screen sample counts
in the total and never passes, as a frustum-clipped query would), and smooths it per drawn frame with the law above.
The fragment texel is decoded through our `Squared` store path, which is the program's squaring (confidence 50 above).
On the `2048-vita/empire-climb` pair the bias inside r < 200 px went from -116 / -48 / -44 to -42 / -23 / -38 grey
(0-50 / 50-100 / 100-200 px, `scripts/compare-decompose.py --rings 466,57`), and the H ray now shows where the
original's does. Without the squaring the same radii read -2 / +5 / -25: the squaring read is the next suspect for
what is left.

## Lineage

- **Omega: ported, differs in occlusion.** Both are wired from the one law (`oag_fx::sun_flare`). Omega has no `VisQuery` manager on the flare's path. Its `occlusion` is a depth-only
  render of the scene in a cone round the sun, reduced to one texel and multiplied per fragment
  ([`ps4-omega-eu/lens-flare.md`](../ps4-omega-eu/lens-flare.md), "Occlusion on Omega"). Its visibility law (`acos^4`)
  is the same.
- **Engine flares share the manager.** `EngineFlare_Importer` (`FUN_812700d4`) registers its own slots (size 1.0);
  how it reads them is not part of this read.
