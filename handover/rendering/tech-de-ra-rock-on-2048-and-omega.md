---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-27
summary: "HD's rock, cloud, heat haze and lambert_spec laws are not wired on the Vita and PS4 copies of Tech De Ra"
categories: [rendering]
difficulty: medium (50)
---

# Tech De Ra's materials on 2048 and Omega

## Open

HD's laws are wired (`docs/formats/rcsmaterial.md`, "Tech De Ra's rock is a vertex-weighted
blend" and the three sections after it). Both titles load through `mesh::rcs::psp2`, which reads
none of them. How the surfaces look today was not checked.

| Law | 2048 (Fury pack) | Omega |
|---|---|---|
| Rock blend | `tech_de_ra_rock_floor` | `Tech_De_Ra_Rocks`, `_Rock_Floor` |
| Cloud overlay | `tech_de_ra_cloud_effect` | the same, with `_1` and `_2` |
| Heat haze | `emissive_alpha_heathaze_test` | `_test` and `_noalpha`, with `_1` and `_2` |
| `lambert_spec` | `lambert_spec_mult` | that, `_reflect_mult`, `_reflect_mult_emissive` |

## Next Steps

1. Render Tech De Ra on 2048 (Fury pack) and Omega and look at each surface.
2. Read each title's own program (GXP, PS4 GCN) before wiring; do not assume HD's constants.
