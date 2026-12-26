# Pure's second fog: Vineta K's underwater meshes

**Binary:** `psp-pure-usa` `BOOT.BIN`, image base `0x08804000`, Ghidra `/pure/BOOT-psp-pure-usa.BIN`.
Read 2026-12-01 (lane `water-from-below`): headless decompile and disassembly of the read-only
project, a census of every `.vex` on four discs, and nine PPSSPP software-renderer GE lists of
Vineta K (USA disc). The picture and what this engine draws are on
[water.md](../../../rendering/water.md), "Pure: the underwater fog".

## Answer

The display keeps two fog set-ups. A batch whose header byte 3 has bit `0x08` is drawn with the
second: colour `(0, 0, 0.125)`, a linear ramp from 60 to 370. Every other batch takes the
circuit's `fogCube` fog (170 to 1400 on Vineta K), or none with bit `0x01`. The caustic pass of a
mesh whose `+0x0c & 8` takes the second fog's range with a black colour.

## Functions

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x08865bb8` | `Display_ApplySecondFog` | 88 | `sceGuFog(near, far, colour)` over `display+0x5de4`, `+0x5de8` and the floats at `+0x5dd4..+0x5de0`, then enables fog; called only by `Gfx_BuildBatchStateList` |
| `0x08865ab0` | `Display_FogOff` | 95 | the whole body is `sceGuDisable(GU_FOG)` (`FUN_088ede58(7)`); the `header_flags & 0x01` arm of `Gfx_BuildBatchStateList` |
| `0x08865acc` | `Display_ApplyWorldFog` | 85 | where `display+0x5dec` is set, `sceGuFog` over `+0x5dcc`, `+0x5dd0` and the colour floats at `+0x5dbc..+0x5dc8`, then enables fog; else enables or disables it from the world's own setting |
| `0x08865c64` | `Display_ApplySecondFogBlack` | 88 | the same range with the literal colour `0xff000000`, then enables fog; called by `Mesh_SetCausticNodeState` (`0x0886e5d0`) and `0x0886e954` when `byte[mesh+0x0c] & 8` |

`Gfx_BuildBatchStateList` (`0x08866ecc`, [hull-shine.md](hull-shine.md)) takes the fog from its
third argument, the batch's header byte 3 (`Mesh_InitBatch` passes it untransformed on Pulse,
[mesh-draw.md](../psp-pulse-usa/mesh-draw.md)):

```c
if ((param_3 & 8) == 0) {
    if ((param_3 & 1) == 0) Display_ApplyWorldFog(display);  /* 0x08865acc */
    else                    Display_FogOff(display);    /* 0x08865ab0 */
} else                      Display_ApplySecondFog(display);
```

## A batch with no fog

The `0x01` arm, the second fog's alternative, applies to every batch class (opaque, alpha-over,
additive and the rest). Sebenco Climb's two searchlights (`SrchlightShape1/2`, additive, batch
header byte 3 `0x01`, a white-to-black vertex-colour ramp over a grey `spotlite_ADD.tga`) are the
visible case: a GE list of the frame (2026-12-26, PPSSPP software renderer, USA disc) has their
two PRIMs with `FOGEN` 0, blend `SRC_ALPHA` to `FIX` white, alpha test `GREATER 0`, depth test
`GEQUAL` with writes off, and no texture-function command (modulate assumed, the initial state). Fogged, the ramp turns the circuit's
near-white fog colour and the beam is a solid white bar. This engine draws these batches without
fog (`oag_vex::vex::Batch::takes_no_fog`, `oag_mesh::mesh::NO_FOG_MARK`).

On mist-free frames of the original and ours at the same pose and clock (the original's mist
zeroed in RAM), 8 x 8 boxes at row 66 read 181/222/255 against 186/227/255 on the beam and within
3 grey across each edge. Higher up, near the upper left edge beside the antenna tower, single
4 x 4 samples differ by up to 26 grey; the cause is not established. The beam sweeps with the scenery clock and ours matches
its angle at four moments over 2.5 s. Confidence **95**.

Batches with bit `0x01` and not `0x08`, per pass class (opaque / `0x100` / `0x200` / `0x800`):

| Disc | Files | Opaque | `0x100` | `0x200` | `0x800` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pure EU and USA (identical) | 22 | 245 | 54 | 99 | 135 |
| Pulse PSP EU | 88 | 359 | 48 | 368 | 123 |
| Pulse PS2 EU | 93 | 530 | 56 | 405 | 160 |

Pulse PSP's `Gfx_BuildBatchStateList` disables fog on the same test
([mesh-draw.md](../psp-pulse-usa/mesh-draw.md)).

**PS2 differs** and is left fogged. Its header read is not traced; the evidence is frames
(confidence **60**). Applying the PSP law to the PS2 disc darkens the panels under Metropia's
track at 50 % of the lap that the PCSX2 frame draws in the haze colour (pair mean grey 4.50 to
5.06), and every other PS2 pair it moves gets no better. The same poses on PSP get better
(4.58 to 3.79).

## The constants

The display's set-up function (`0x088666c4`) writes them at `0x08866aec..0x08866b44`, as
immediates:

| Field | Instruction | Value |
| --- | --- | ---: |
| `+0x5de4` near | `lui a0,0x4270` | 60.0 |
| `+0x5de8` far | `lui a0,0x43b9` | 370.0 |
| `+0x5dd4`, `+0x5dd8` red, green | `swc1 f22` | 0.0 |
| `+0x5ddc` blue | `lui a0,0x3e00` | 0.125 |
| `+0x5de0` alpha | `swc1 f22` | 0.0 |

No other instruction in the program writes these offsets (a scalar-operand scan). `0.125 x 255`
is `31`, the `0x1f` of the dumps' colour register. Nothing in a `.vex` authors the range or the
colour (a byte search of Vineta K's file for `370.0`, and its one `fogCube` holds 170 to 1400
at both ends).

## In the frames

Nine GE lists of Vineta K (tunnel sections 7, 9, 12, 14, 16, 18 and 22, camera tipped up, and
the open city). The draws matched to a mesh with the bit carry fog end 370, slope `1/310`
and colour `0x1f0000` (770 PRIMs) with their caustic passes at colour 0 (707); 16 carry the
pale range. All other draws carry `0xcca38e` over 170 to 1400, or the sea's own fog. Matching
is by world bounding box, so the stragglers are not separated from mismatches.

## The data

On the USA and EU Pure discs only `01_Vineta_K\track.vex` has the bit: 383 of its 1,335 batches,
exactly the batches of the 106 meshes whose `+0x0c & 8` (0 disagreements). No `.vex` of Pulse
PSP EU or PS2 EU has either bit set. `0x08` is also what files a mesh in the early render layer
(`oag_vex::vex::mesh_layer`).

## Not measured

- The original's mist on the searchlight frame is random per re-roll; ours draws its own pattern,
  and it reads heavier at this pose (about +43 grey over the sky against the original's +17).

## HD, 2048 and Omega

Checked, differs: both bits are PSP engine batch bits, and HD, 2048 and Omega draw their
geometry from `.rcsmodel`, which has no such field (fog there is part of the material programs).
