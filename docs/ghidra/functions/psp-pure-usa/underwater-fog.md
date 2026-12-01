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
| `0x08865c64` | `Display_ApplySecondFogBlack` | 88 | the same range with the literal colour `0xff000000`, then enables fog; called by `Mesh_SetCausticNodeState` (`0x0886e5d0`) and `0x0886e954` when `byte[mesh+0x0c] & 8` |

`Gfx_BuildBatchStateList` (`0x08866ecc`, [hull-shine.md](hull-shine.md)) takes the fog from its
third argument, the batch's header byte 3 (`Mesh_InitBatch` passes it untransformed on Pulse,
[mesh-draw.md](../psp-pulse-usa/mesh-draw.md)):

```c
if ((param_3 & 8) == 0) {
    if ((param_3 & 1) == 0) Display_ApplyWorldFog(display);  /* 0x08865acc, unnamed */
    else                    Display_FogOff(display);    /* 0x08865ab0, unnamed */
} else                      Display_ApplySecondFog(display);
```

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

## 2048 and Omega

Not applicable: a PSP engine batch bit, and 2048 and Omega read `.rcsmodel`, which has no such
field. Checked, differs.
