---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-26
summary: "HD's vertex-weighted rock blend is not wired on the Vita and PS4 copies of Tech De Ra"
categories: [rendering]
difficulty: medium (40)
---

# Tech De Ra's rock blend on 2048 and Omega

## Open

HD's law is wired (`docs/formats/rcsmaterial.md`, "Tech De Ra's rock is a vertex-weighted
blend"). 2048's `tech_de_ra_rock_floor` and Omega's `Tech_De_Ra_Rocks` and `_Rock_Floor` declare
the same inputs and load through `mesh::rcs::psp2`, which does not read them this way. How they
draw today was not checked.

## Next Steps

1. Render Tech De Ra on 2048 (Fury pack) and Omega and look at the rock.
2. Read each title's own program (GXP, PS4 GCN) before wiring; do not assume HD's constants.
