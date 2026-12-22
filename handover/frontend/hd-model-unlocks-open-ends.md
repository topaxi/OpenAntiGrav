---
status: ready-to-wire
titles: [hd, omega]
updated: 2026-12-22
summary: "HD/Omega skin unlocks: the <Unlock> evaluator is unread; a network race carries no livery and a joiner's own can land on the host's craft; wrecks draw the default paint"
size: S (60)
difficulty: easy (60)
---

# HD-era model unlocks: the evaluator and network skins

Ship Select on HD and Omega offers each HD-era team's `PI_TeamModel`s by their own `<Unlock>` rows,
and a picked skin races its own livery folder, for the player and for split-screen seats.
Docs: `docs/formats/race-setup.md` ("HD-era model unlocks"), evidence
`docs/ghidra/functions/ps3-hdfury-eu/model-unlock.md`.

## Open

1. **The evaluator is unread** on both titles: medal counts are wired as golds over the matching
   campaign's grids (87/80 = those cell counts), loyalty as the named team's total, `grid` as Pulse's
   `Unlock_GridPointsMet`. Next step on Omega v1.07: the function that walks the parser's list at
   owner `+0x120` and reads `+0x78` (`MedalCountHD`).
2. **Network races carry no livery** (read from the code, not run):
   - `oag_net::race::options` builds every `SeatPick` with `livery: None`, and `RaceParams::teams`
     holds team ids only. Another player's craft races its directory's own livery.
   - `oag_game::net_play::NetPlay::race_options` clears `hull_variant` and `skin` but keeps this
     machine's `Options::livery` through `..options`. That paints slot 0, the host's craft, so on a
     joiner's screen the joiner's livery lands on the host's ship and the joiner's own flies the
     default.

3. **A wreck wears the default paint** (read from the code, not run): `oag_livery`'s `one` hands
   `wreck::load` the Zone swap only, not the craft's `LiveryFolder`, for the player and every seat.
   Whether the original's wreck wears the skin is unread.

## Next Steps

1. Item 2: clear `livery` in `NetPlay::race_options` for a joiner (small, no wire change), then decide
   whether the wire should carry a livery per seat (a message change).
2. Item 1 is a `re-first` read; record the result on `model-unlock.md` and drop the "chosen" labels
   it settles.
