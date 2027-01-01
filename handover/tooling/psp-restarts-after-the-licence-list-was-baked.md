---
status: measure
titles: [pulse, pure]
updated: 2026-12-30
summary: "The PSP's licence list is baked now; whether Sinucit, Modesto Heights and Citta Nuova V still restart with the picture reload is unmeasured"
size: S (15)
difficulty: easy (60)
kind: debt
---

# PSP restarts after the licence list was baked

## Open

With the LICENCES list in the program as TOML, a restart on Sinucit, Modesto Heights and
Citta Nuova V took the picture reload (largest free block under `RESTART_ROOM`, test word
`console`). The list is now baked and the program 157 KB smaller
(`docs/tools/licences.md`, "Cost"); the three circuits have not been restarted since.

## Next Steps

1. In PPSSPP with the test word `console`, load and restart each of the three twice and
   read whether the pictures are kept.
