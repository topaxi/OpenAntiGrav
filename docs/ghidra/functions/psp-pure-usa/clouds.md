# Pure's cloud puffs: the same `cloudGroup` draw as Pulse, under other class ids

| | |
| --- | --- |
| **Binary** | `PSP_GAME/SYSDIR/BOOT.BIN` (Pure, PSP, UCUS-98612) |
| **Subsystem** | scene-graph environment nodes |
| **Related** | [`psp-pulse-usa/clouds.md`](../psp-pulse-usa/clouds.md) (the field law and the draw), `crates/vex/src/cloud.rs`, `crates/fx/src/cloud/field.rs` |

Pure's circuits author `cloudCube` and `cloudGroup` nodes and the original draws them. Nothing
of Pure's own executable was decompiled for this: the class names and attribute strings are in
`BOOT.BIN`, and the behaviour is measured against one frame of the original's GE list.

## Class ids, and the transform

| Claim | Evidence | Confidence |
| --- | --- | ---: |
| `cloudCube` is `0x38a`, `cloudGroup` `0x38b` | Sol 2's node list: 29 nodes named `cloudCube*Shape` (16-byte payloads) under `cloudGroup*`, 15 groups. Both are Pulse's ids less `0x4e`, the offset `lensflare`, `texture` and `weatherPos` carry | 95 |
| A cube's size is in its parent `Transform` (Pure `0x6d`, not Pulse's `0x6e`) | The cube matrices have rows of length 10 to 13 through `0x6d`; read as identity, every cube held no record | 95 |
| Which circuits | Sol 2 (11 groups with a cube, 29 cubes) and Citta Nuova V (14 groups, 29 cubes); none of the other ten circuits, the four Classics included | 95 |

The strings `cloudCube`, `cloudGroup`, `CloudCube_ImportNode`, `CloudGroup_ImportNode`, the
attribute names (`Overlap`, `HiColourR`, `SpriteRadius`, ...) and
`Data\Tex\Cloud\Wipeout_Clouds_D_128x64x4.mip` are all in Pure's `BOOT.BIN`.

## The draw, in one GE frame

Sol 2 Time Trial, start grid, PPSSPP v1.20.4 (clutalpha build), software renderer,
`scripts/psp-ge-dump.py`. Two prims draw the cloud atlas (9 and 30 sprites, 54 and 180
vertices): texture 128x64, clamp, blend `0x32` (source alpha, one minus source alpha), depth
test on, depth write off, lighting, cull and alpha test off, alpha channel masked. That is
Pulse's `CloudGroup_ApplyDrawState` state word for word. The vertices are in view space (the
view matrix is the identity for these prims), quads of the atlas's top row (cells 0 to 3).

**All 39 drawn sprites are in our field**: built from each group's authored `Seed` with the
Pulse law and `oag_pulse::CLOUDS`'s cells, then taken through the frame's view matrix, each
matches the original's centre within 0.2, its half-size within 0.05, its atlas cell and its
colour exactly (`crates/fx/tests/cloud_field_ground_truth.rs`,
`pure_sol_2_s_drawn_sprites_are_in_our_built_fields`). So the build law, the kind-to-cell
table, the colour ramp and the atlas carry to Pure. Confidence 92.

The groups that drew here had authored seeds. A group with no `Seed` is re-rolled by the
original at construction (Pulse's law), so ours uses a chosen seed and its sprites differ
from any one boot's.

## What is not measured on Pure

- The vertex colour's scale and the draw's texture function were not decoded; the picture
  matches with Pulse's (a gamma-authored multiply).
- No depth fade: both drawn prims carry full alpha. A sprite near the eye was not watched.
- The groups that build no sprite here (their cubes hold under one record) match the
  original's law; not checked against a live group list.
