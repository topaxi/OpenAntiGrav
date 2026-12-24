---
status: re-first
titles: [hd, omega]
updated: 2026-12-24
summary: "HD/Omega skins: <Unlock> evaluator unread"
size: S (60)
difficulty: easy (60)
---

# HD-era model unlocks: the evaluator

Ship Select on HD and Omega offers each HD-era team's `PI_TeamModel`s by their own `<Unlock>` rows,
and a picked skin races its own livery folder, for the player and for split-screen seats.
Docs: `docs/formats/race-setup.md` ("HD-era model unlocks"), evidence
`docs/ghidra/functions/ps3-hdfury-eu/model-unlock.md`.

## Open

1. **The evaluator is unread** on both titles: medal counts are wired as golds over the matching
   campaign's grids (87/80 = those cell counts), loyalty as the named team's total, `grid` as Pulse's
   `Unlock_GridPointsMet`. Next step on Omega v1.07: the function that walks the parser's list at
   owner `+0x120` and reads `+0x78` (`MedalCountHD`).

## Next Steps

1. Item 1 is a `re-first` read; record the result on `model-unlock.md` and drop the "chosen" labels
   it settles.
