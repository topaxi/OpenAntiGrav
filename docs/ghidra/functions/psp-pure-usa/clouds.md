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

## Which kinds were seen

| Claim | Evidence | Confidence |
| --- | --- | ---: |
| The 39 drawn sprites are kind 0 (cells 0 to 3) | Both cloud prims in the dump use the atlas's top row only | 92 |
| Sol 2 also builds kind 2 (cells 6 and 7); Citta Nuova V builds kind 0 alone | Record counts per cube: Sol 2 27 cubes of kind 0 and 2 of kind 2; Citta Nuova V's cubes of kinds 1 and 2 hold no record | 90 |
| Pure's cell table is Pulse's | `BOOT.BIN` file offset `0x2a7bbc` (EU `0x2a13bc`) holds the words `0,1,2,3,4,5,6,7,0`, the layout of Pulse's four tables; the function reading it was not traced | 80 |

Kind 2's draws (cells, phase, rate) were not watched on Pure, and kinds 1 and 3 build nothing
there: their rates and phase bounds are Pulse's.

## The roll rate: 30 draws a second

The draw adds each sprite's rotation rate to its phase with no time step (Pulse's law,
[`psp-pulse-usa/clouds.md`](../psp-pulse-usa/clouds.md)), so the turn per second is the rate
times the number of draws a second.

| Claim | Evidence | Confidence |
| --- | --- | ---: |
| All 39 sprites roll by their own authored rate | Two GE dumps of Sol 2 a few seconds apart: each sprite's change of corner angle over the rate we build for it is one and the same draw count for all 39 (458 in one pair, 607 in another; negated by the view's handedness) | 92 |
| The draw runs 30 times a second | The 607-draw pair spans 4.496e9 emulated CPU ticks, 20.25 s at 222 MHz: 30.0 draws a second. At 333 MHz it would be 45, which is no frame rate | 85 |

Ours advances a layer once per drawn frame whose tick changed, so the rate holds at 60 drawn
frames a second or more and falls with a lower frame cap. Ours ticks at 60 Hz, so Pure's `CloudLook::draws_per_tick` is 0.5
(`pure_s_puffs_roll_thirty_draws_a_second`). Pulse's draw rate on the original was not
measured; its `draws_per_tick` stays 1.0, which would turn its puffs twice too fast if Pulse
also draws 30 times a second.

## What is not measured on Pure

- The vertex colour's scale and the draw's texture function were not decoded; the picture
  matches with Pulse's (a gamma-authored multiply).
- The atlas path is the string in `BOOT.BIN`; the function that loads it was not traced. The
  Zone circuits author no cloud nodes, so `draws_in_zone` has nothing to decide.
- No depth fade: both drawn prims carry full alpha. A sprite near the eye was not watched.
- Sol 2's four groups with no cube build nothing (the original destroys such a group,
  Pulse's law); not checked against a live group list.
- Citta Nuova V's 14 groups all author no `Seed`, so its puffs are placed from chosen seeds
  and cannot match any one boot of the original sprite for sprite.

## The sky cube clamps

A `.vex` sky is six textured faces, and the original samples them with `TEXWRAP` 257 (clamp U
and V); repeating instead blends a face's opposite edge into its seam, which showed as thin
bright lines across Sol 2's sky.

| Claim | Evidence | Confidence |
| --- | --- | ---: |
| Pure's sky faces clamp | Sol 2 grid GE list: the 81-vertex, 100-unit faces (256x256 textures) draw with `texwrap` 257 | 95 |
| Pulse's do too | A recorded Arc Prime race frame: the same 81-vertex faces draw with `texwrap` 257 | 90 |
| A drifting sky keeps repeating | Vertica's sky (`06_Track`) slides its texture across the face edge; its wrap state was not read, so ours leaves it as it was | 50 |

`oag_mesh::mesh::build_sky` sets `Model::clamp_textures` on a sky with no animated track
(`crates/mesh-render/tests/clamp_textures.rs`). PS2 takes the same loader and was not watched.
