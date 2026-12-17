---
status: ready-to-wire
titles: [hd, pulse]
updated: 2026-12-17
summary: "Rooms: add-on teams, a LAN start that aborts on a lacked ship, the 8 s drop and two small gaps"
categories: [frontend]
size: S (50)
---

# Online rooms: what is left after the lacked circuit and ship

What landed is in [online-lobby.md](../../docs/networking/online-lobby.md) part 17.

## Open

1. **A whole add-on team** flown by another person, in a player-hosted or LAN room, is not checked.
2. **A LAN start still aborts** when one joiner lacks another joiner's ship (a Fury variant picked on
   purpose, a plain HD joiner beside it): that joiner leaves at START and the host's start ends.
3. **The 8 s drop.** The server drops a player it has heard no input from for 8 s. Measured: a loss of
   6.5 s is survived, 10 s ends the race for that player, while a loss past the QUIC idle timeout
   redials and finishes. A shorter loss is punished harder than a longer one.
4. **A room everyone has left while its race runs** stays listed, dimmed, nameless, `(0/8)`.
5. **A Join screen opens with no highlighted row** until a direction is pressed (`Join::new`).
6. **A Ship Select confirm alone is not written to `settings.toml`** (the model flag and
   `team_chosen` included) until the next setting is saved. Seen under `--drive ... quit`; whether
   closing the window saves is not checked.
7. **A 2048 or Omega confirm can still mark a Fury-written `_c1`** as a pick: both have `_c1` rows on
   the shared `[race]` section and no fresh model, so their confirm sets `variant_chosen`.
8. **A plain HD joiner cannot choose a ship.** `oag_hd::psn`'s `FRONT_END` has `team_select: None` and
   `track_select: None` (PSN lacks the two Fury files), so JOIN GAME goes to the list on the stored
   team; offline the RACE page's TEAM and VARIANT rows do the choosing. Its VARIANT row also offers the
   Fury variants the package does not ship.

## Next Steps

- 1: extend `catalogue::Team::absent_variants` to whole teams.
- 2: the joiner's hello carries the ships it lacks (bounded list) and the host turns away whoever
  would not load with those already in; a hello field and a check in `oag_net::lobby`.
- 3: decide the seat's silence limit against the redial's. 4 and 5: wire.
- 6: check the window close. 7: keep the flag per title. 8: a reader for the package's older `Selection_Definition.xml` (half a day or more, unread dialect), or
  a TEAM row of our own on the join screen (a few hours).
