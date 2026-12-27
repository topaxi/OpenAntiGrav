# The order of the blended draws

`eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`. Read 2026-12-27
(`tdr-2048`), after Tech De Ra's cloud sheets drew over (and so vanished behind) the glass floor they lie under.

## The law

**Confidence: 92** (static at instruction level, and one captured frame agrees on every draw it can be checked on).

Every draw of a pass carries a record of a class byte and a float. Before the pass is submitted its draws are sorted by:

1. the class byte, ascending: `0` opaque, `1` alpha tested, `2` blended;
2. inside class 2 the float **descending**, so far to near; inside classes 0 and 1 ascending, near to far.

The class comes from the material's state word (`u16` at `+0x12`): bit 1 set gives `1`, else bit 0 set gives `2`, else `0`.
The float is the **squared distance from the eye to the centre of the mesh object's bounding sphere** (the model header's
array at `+0x30`), one value for every submesh of the object. An object of vertex class 2 has the centre taken through its
node's matrix of the frame first; a skinned one (class 3) gets no distance at all.

Nothing else takes part: not depth write, not the material's name, not file order. The sort is an introsort and not
stable, so two draws of equal distance may come out either way; ours keeps file order there, chosen, not measured.

| address | name | conf | what it is |
| --- | --- | ---: | --- |
| `0x813b7fc4` | `TrackPass_QueueRaceDraws` | 80 | writes one record per submesh of the circuit in a race: class from `material + 0x12`, float from the instance's `+0x6c` |
| `0x813c2634` | `DrawQueue_SortByDepth` | 88 | sorts a pass's 8-byte entries by the record: class, then the float held in the record |
| `0x813c1528` | `DrawQueue_SortByDepthPointer` | 85 | the same comparison with the float read through a pointer |

The per-frame renderer (`FUN_8101bc7a`) writes instance `+0x6c` in its cull loop: centre minus eye, squared and summed.
The pass player (`FUN_8103f11e`) calls the sort for each pass and then submits the entries in order. The other
three circuit queuers (`0x813b6b74`, `0x813b53f8`, `0x813b3fb0`: Zone and the other content) were not read.

## The captured frame

Queens Mall's grid ("The draw, captured", [2048-material-params.md](../../../formats/2048-material-params.md)) recorded
twelve blended circuit draws. Eleven match a submesh of `mall/track.rcsmodel` by index count and picture size; the first
(54 indices) matches none. In captured order, with the distance from an eye at the grid (670, 262, 1290):

| draw | submesh | distance | draw | submesh | distance |
| --- | --- | ---: | --- | --- | ---: |
| 2 | 1597 | 2382 | 8 | 1159 | 390 |
| 3 | 1392 | 2189 | 9 | 1162 | 367 |
| 4, 5 | 1388, 1389 | 1506 | 10, 11 | 1401, 1402 | 347 |
| 6, 7 | 1160, 1161 | 394 | 12 | 5336, the start laser | 45 |

The order is far to near from first to last, and it is not file order. An earlier reading of the same capture ("after the
draws that write depth and before the ones that do not") described this frame and not the rule.

## In this engine

`mesh::rcs::psp2::draw_order` gives every blended draw of a Vita model its point and `Model::blended_order` sorts per view.
A moving node's centre is its pose at time zero, chosen, not measured.

**Omega: checked, applies in part, not wired.** Its `Scene_BuildMaterialSortKeys` (`0x015fa610`) builds the same three classes from
the same bits ([material-state.md](../ps4-omega-eu/material-state.md)) and takes a priority from bits 9 to 11 that 2048 has no
read of. What its sort compares inside a class is not read, so a PS4 model keeps file order.
