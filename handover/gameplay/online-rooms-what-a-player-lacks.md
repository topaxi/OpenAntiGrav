---
status: ready-to-wire
titles: [hd, pulse]
updated: 2026-12-17
summary: "Rooms: add-on teams, a LAN start that aborts on a lacked ship, and a few small gaps"
categories: [frontend]
size: S (50)
---

# Online rooms: what is left after the lacked circuit and ship

What landed is in [online-lobby.md](../../docs/networking/online-lobby.md) part 17.

## Open

1. **A whole add-on team** flown by another person, in a player-hosted or LAN room, is not checked.
2. **A LAN start still aborts** when one joiner lacks another joiner's ship (a Fury variant picked on
   purpose, a plain HD joiner beside it): that joiner leaves at START and the host's start ends.
3. **A Ship Select confirm alone is not written to `settings.toml`** (the model flag and
   `team_chosen` included) until the next setting is saved. Seen under `--drive ... quit`; whether
   closing the window saves is not checked.
4. **A 2048 or Omega confirm can still mark a Fury-written `_c1`** as a pick: both have `_c1` rows on
   the shared `[race]` section and no fresh model, so their confirm sets `variant_chosen`.
5. **A plain HD joiner cannot choose a ship.** `oag_hd::psn`'s `FRONT_END` has `team_select: None` and
   `track_select: None` (PSN lacks the two Fury files), so JOIN GAME goes to the list on the stored
   team; offline the RACE page's TEAM and VARIANT rows do the choosing. Its VARIANT row also offers the
   Fury variants the package does not ship.
6. **The `--net-bot` driver after a gap** often crawls into walls once its seat is taken back
   (seen in 2 of 4 runs at 20 s of loss: both bot craft ended with no lap). A real player's input
   is not affected; a test that needs a finish after a long loss should not trust the bot.

## Next Steps

- 1: extend `catalogue::Team::absent_variants` to whole teams.
- 2: the joiner's hello carries the ships it lacks (bounded list) and the host turns away whoever
  would not load with those already in; a hello field and a check in `oag_net::lobby`.
- 3: check the window close. 4: keep the flag per title. 5: a reader for the package's older
  `Selection_Definition.xml` (half a day or more, unread dialect), or a TEAM row of our own on the
  join screen (a few hours).
