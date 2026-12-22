# Collision raycast: the PSP's ranking, with exact ties the other way

`SCES_547.48` (PS2 Pulse EU, image base `0x00100000`). Read 2026-12-22 (`pulse-triangle-tie` lane) with
`llvm-objdump --triple=mips64el --mcpu=mips3`, the VU0 macro instructions decoded by hand. Static only,
no PCSX2 run. The PSP is the reference; this page corroborates
[its reading](../psp-pulse-usa/collision.md#equal-distances).

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x00131810` | `Collision_RaycastMesh` | 84 |
| `0x00134040` | `Collision_SegmentTriangle` | 84 |
| `0x0013cbc0` | `Sap_QueryAabb` | 80 |

- **`Collision_RaycastMesh`** is called for shape kind `1` with the PSP's arguments (`0x00131764`),
  reads the collider at the PSP's offsets (`+0x80` broadphase, `+0x84` vertices, `+0x8c` indices), and
  walks the candidate list backwards (`addiu $18,$18,-0x2` at `0x001319c0` and `0x00131b44`). A hit is
  kept when it is strictly nearer (`0x00131ae4`) and not negative (`0x00131afc`).
- **`Collision_SegmentTriangle`** divides the start's plane offset by the normal's length
  (`sqrt.s` `0x00134134`, `div.s` `0x00134140`, `mul.s` `0x00134150`), rejects it beyond the maximum in
  `f12` (`0x00134154`) and stores it (`swc1 f3` at `0x00134234`). So the ranking is by **plane
  distance** and back faces are never reported, as on PSP.
- **`Sap_QueryAabb`** differs: it walks the bitset from its last byte down and each byte from its high
  bit (`0x0013ce60` to `0x0013ceb8`), so ids come out **descending**, as on HD. On distances equal to
  the bit the **lowest** triangle of a mesh and the **last added** collider win here, where the PSP
  keeps the highest and the first. No PS2 circuit lays a floor on a magstrip's own corners
  ([collision.md](../../../formats/collision.md#a-floor-under-a-magstrip)).
