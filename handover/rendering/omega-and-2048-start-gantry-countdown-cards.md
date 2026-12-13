---
status: re-first
titles: [omega, 2048]
updated: 2026-12-13
summary: "Gantry cards play on 2048 and Omega; left: digit phase, FINAL LAP on the native board, Omega Tower's black quad"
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
- **The digits' phase is chosen.** shadPS4 draws this card's face blank white through the whole countdown, so only the board's
  place is measured. Vita3K originals of 2048 (the `chenghou-project` pair) show a teal `3` where ours at the same tick
  shows a red `2`; nothing known for Omega.
- **FINAL LAP and the chequered flag** are never played on the node-driven `321Go_2048.vex`: the clock has no `laps`, so it
  holds the logo state at `CLOCK_LIMIT`. HD's `HD_LAP_WINDOWS` land on the file's own 9.333 and 12.333 s beats.
- The wipe bars between digits rest on the positional node-to-submesh mapping (confidence 75), unverified against a drawn
  original.

## Next Steps

1. A Vita3K countdown capture of 2048 to pin the clock phase and the wipe bars.
2. Read Omega's `fc06_lambert_emissive` GCN program and see why Tower's quad is black.
