---
status: ready-to-wire
titles: [2048, hd]
updated: 2026-12-22
summary: "2048 with both packs races HD/Fury on a LAN in a Single Race; online rooms and the other cross-play modes still refuse"
categories: [gameplay, frontend]
---

# 2048 with the HD/Fury DLC races HD/Fury over the network

**Requirement (decided 2026-12-21):** in network play, a 2048 player who has the HD and Fury DLC packs can
race players on Wipeout HD/Fury, as the originals could.

A LAN Single Race works from both sides. How, what was measured and what is refused:
[cross-play.md](../../docs/gameplay/cross-play.md), "Racing by HD's rules", and
[ADR-0130](../../docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md).

## Open

- **Online rooms take one title.** A lobby `Edition`, a room and the browser row each name one
  (`crates/net/src/wire/online.rs`), and `online/rooms.rs` leaves `RaceParams.family` empty, so another title is
  refused as before. The race itself needs nothing new. A server with the image of one title would host both.
  Check the upload first: about 150 KB/s for each person.
- **`--connect` and `oag-server`** race one title for the same reason.
- **Modes.** 2048's cross-play also offers Tournament, Eliminator and Zone Battle. Zone Battle's fields are not in
  `oag_raceplay::server_state`, and 2048 reads no Zone Battle table from `hdships`. A mode is offered by adding its
  name to `oag_hd::cross_play::MODES`, with a ground truth.
- **Race mods** are refused in a mixed room.
- **A mixed race leaves no replay**, because the inputs re-run on one copy are another race.
- **2048 in single-player** still reads `WeaponStats_Race_2048.xml` and `_Elimination_2048.xml` for HD-lineage
  races, where the original indexes the unsuffixed pair.
- **2048 ends a LAN race on our built-in results table, not on its own pages**, in a room of 2048 alone
  too. That is a choice, not a fault: `build_endrace_touch` keeps the table when several people raced,
  because 2048's pages sum up one person. `endrace` in the drive state stays empty for it.
- **A network race pays loyalty on HD and Pulse alone.** Their end pages bank it (`build_endrace`), by the
  race's own mode and the joiner's own team. The block that pays 2048, Pure and Omega
  (`app/session/frame.rs`) runs only without a network race, so a joiner and a host there get nothing.
  Undecided whether they should.
- **A joiner's end pages read slot 0**: `build_endrace` takes `kills` and the lap splits from
  `ships[0].standing`, the host's. An HD joiner's Eliminator loyalty, and a Pulse joiner's lap table, are
  then the host's (read in the code, not seen). `SimRace::player_standing` is the joiner's own.
- **Unread:** the cross-play track grid's circuit list, the grid size, `CrossPlayVITA`'s reader in HD 2.51.

## Next Steps

1. **Online:** a room that names the family, the browser row, then the loopback ground truth through a lobby.
2. **Read the joiner's own standing on the end pages** (`player_standing` for `ships[0].standing`), with a
   joiner whose kills differ from the host's.
3. **Tournament and Eliminator** in a mixed room.
4. **Separately:** the 2048 title's table choice for HD-lineage races (small, ready once its single-player
   selector is confirmed live in Vita3K).
