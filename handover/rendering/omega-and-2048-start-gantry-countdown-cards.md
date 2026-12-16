---
status: re-first
titles: [omega, 2048]
updated: 2026-12-16
summary: "Gantry cards play on 2048 and Omega; left: check FINAL LAP against 2048 and the Zone ticks, Omega Tower's black quad"
categories: [rendering]
---

# Omega's and 2048's start gantry countdown cards

2026-11-10, `omega-gantry`. Landed: the `.gxt`/`.gnf` spellings, HD's card pass as both titles' `Title::adverts`
(inherited), and `321Go_2048.vex` playing on every native circuit that authors a `billboard8` surface, with
`Clock::assembled_at_release` over the authored `GO` frame (73 ticks, chosen). Evidence and numbers:
[start-gantry.md](../../docs/rendering/start-gantry.md), "Omega and 2048".

## Open

- **The HD-lineage board plays** (`321Go_StartFinish.vex`, UV keys, 2026-11-10); 2048's black boards on Tower, Cathedral and
  Chenghou Project were the quad's material, fixed 2026-12-13 ([start-gantry.md](../../docs/rendering/start-gantry.md)).
- **Omega's Tower board is still black**: its `billboard8` quad is on `fc06_lambert_emissive`, unread on PS4.
- **The native board's phase is measured on 2048** (tick 93, HD's windows; `start-gantry.md`, "2048's original
  countdown"). Its lap windows, `FINAL LAP` and the flag are HD's, not read or captured on 2048. Omega inherits.
- The mode boards' 210 ticks are still chosen.

## Next Steps

1. A Vita3K capture of a 2048 race's last lap and finish, for the board's `FINAL LAP` and flag (the countdown walk
   is `vita-2048-pair.py --walk --burst`; a lap needs Pilot Assist Extreme and held R1).
2. Read Omega's `fc06_lambert_emissive` GCN program and see why Tower's quad is black.
