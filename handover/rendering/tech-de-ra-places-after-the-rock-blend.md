---
status: measure
titles: [hd]
updated: 2026-12-26
summary: "Tech De Ra on HD still differs in places: a white block, the sky, the far rock wall"
categories: [rendering]
difficulty: medium (50)
---

# Tech De Ra on HD: what still differs after the rock blend

The rock materials are wired (`docs/formats/rcsmaterial.md`, "Tech De Ra's rock is a
vertex-weighted blend"). Each row is a place of the HD comparison tour.

## Open

| Place | Ours against the original | Slot and material |
|---|---|---|
| Lap 67 % | a white block under the glass floor, left of the craft | not identified |
| Reverse lap 83 %, top right | a white sky patch where the original has hazy sand cliffs; the black sides of the white-edged tower | not identified |
| Reverse lap 33 % | the far rock wall behind the barrier is olive and flat, the original's is brown-red with layers | most likely slot 343, `tech_de_ra_rocks`, the vertex-lit variant (no lightmap): skipping it removes the wall's picture |
| Reverse lap 33 % | the small tower on the barrier is too white | not identified |
| Lap 33 % | small white triangles at the pipes on the left | not identified |

## Next Steps

1. Name each surface with a tint render (`OAG_TINT_MATERIALS=1`) at its place.
2. For slot 343, check the fog and the constant ambient its fragment block #3 takes against what
   ours draws (`mesh::rcs::rock_blend`).
