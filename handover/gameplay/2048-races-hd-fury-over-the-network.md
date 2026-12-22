---
status: ready-to-wire
titles: [2048, hd]
updated: 2026-12-22
summary: "2048 with both packs races HD/Fury on a LAN and online in a Single Race; the other cross-play modes still refuse"
categories: [gameplay, frontend]
---

# 2048 with the HD/Fury DLC races HD/Fury over the network

**Requirement (decided 2026-12-21):** in network play, a 2048 player who has the HD and Fury DLC packs can
race players on Wipeout HD/Fury, as the originals could.

A Single Race works from both sides, on a LAN and through a lobby. How, what was measured and what is refused:
[cross-play.md](../../docs/gameplay/cross-play.md), "Racing by HD's rules", and
[ADR-0130](../../docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md).

## Open

- **`--connect` and a single-race `oag-server`** race one title; the lobby takes both.
- **Modes.** 2048's cross-play also offers Tournament, Eliminator and Zone Battle. Zone Battle's fields are not in
  `oag_raceplay::server_state`, and 2048 reads no Zone Battle table from `hdships`. A mode is offered by adding its
  name to `oag_hd::cross_play::MODES`, with a ground truth.
- **Race mods** are refused in a mixed room.
- **Replays** of a mixed race play on the recorder's own title
  ([ADR-0131](../../docs/architecture/adr/0131-a-mixed-races-replay-carries-the-servers-states.md)).
  Not carried: name tags, and the sound or effect of an event this copy's one tick did not raise.
- **2048 in single-player** still reads `WeaponStats_Race_2048.xml` and `_Elimination_2048.xml` for HD-lineage
  races, where the original indexes the unsuffixed pair.
- **2048's race list names a reverse circuit without REVERSE** (`Anulpha Pass`), and its room form shows the
  entry names (`ANULPHA_PASS_R`), for its own rooms too.
- **2048 in a debug build overflows the load thread's stack in the first campaign event** (`race-load`,
  `oag_livery`); `RUST_MIN_STACK=67108864` avoids it. Seen on main too.
- **2048 ends a LAN race on our built-in results table, not on its own pages**, in a room of 2048 alone
  too. That is a choice, not a fault: `build_endrace_touch` keeps the table when several people raced,
  because 2048's pages sum up one person. `endrace` in the drive state stays empty for it.
- **Unread:** the cross-play track grid's circuit list, the grid size, `CrossPlayVITA`'s reader in HD 2.51.

## Next Steps

1. **Tournament and Eliminator** in a mixed room.
2. **Separately:** the 2048 title's table choice for HD-lineage races (small, ready once its single-player
   selector is confirmed live in Vita3K).
