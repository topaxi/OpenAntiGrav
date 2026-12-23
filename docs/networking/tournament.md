# A Tournament over the network

Wipeout HD/Fury only (`oag_title::Title::network_tournament`): a LAN host or an online room runs
2 to 8 races, everyone watches the same standings after each and at the end. The points law and
the field rules are the offline Tournament's ([race-modes.md](../gameplay/race-modes.md#tournament)).

## Who owns what

- The server (`oag-server`, a player-hosted race or the LAN host thread) holds the circuits, the
  totals and the next grid (`oag_net::series`), and scores each leg's board with
  `oag_raceplay::tournament::Progress`. Each leg is an ordinary launch whose `RaceParams` carry
  `series`; the dedicated server's `Limits::max_ticks` therefore counts per leg.
- Every `Board` row carries the leg's points and the total, so both ends read one number.

## The room form

`MODE` on the RACE page lists Tournament after Single Race, under the disc's own mode name
(`MSC_EVENT_TOURN`), on a LAN host's or online room's page of a title that runs one. Racebox
never lists it. While it is picked, `RACES` (2 to 8) stands below `MODE`, opening on 4, the
length the disc's own campaign Tournament cells author. Every Single Race row, `WEAPONS`
included, stays. A stored Tournament reads as Single Race on a page that does not list it
(`oag_game::settings::Race::page_mode`). Decided 2026-12-22.

A Tournament room is never open to the title's family: no other title races that mode
(`cross_play::MODES`).

The circuits after the chosen one are the title's own list order, round again past the end
(`oag_game::online_screen::tournament_legs`). Chosen: the original's `Tournament C` picker, one
circuit per leg, is not modelled.

## Between legs

- The results show the leg's table and `TOURNAMENT STANDINGS` (the disc's `ER_TOUR_STAN`, `TEAM`
  / `POINTS`) three seconds each. HD's original draws its standings on this grid
  ([endrace-results-grid.md](../ghidra/functions/ps3-hdfury-eu/endrace-results-grid.md), mode 4);
  how it pages them is unread, so the three seconds are Pulse's.
- `NEXT RACE` takes a person on; 40 s of results does it for them. Chosen. Neither acts before
  the leg is over for everybody.
- Online, a later leg starts when every member has asked, or 45 s after the leg
  (`BETWEEN_LEGS_MS`). No START and no new ship pick: the field, teams and seats are the first
  leg's. The grid is the standings, people included (`GridRule::Standings`). Nobody may join or
  edit the room until the last leg: the room screen drops `ROOM SETTINGS`, greys `START RACE`
  and names the next leg's circuit (`Snapshot::leg`).
- LAN: the host thread waits for every person still in to dial again, naming their seat
  (`lan::series::seat_token`), or 60 s for all but the host player.

## Leaving

- A person who leaves keeps their slot and points; our AI flies it and it scores nothing more.
  On a LAN a person absent when the next leg starts is out for the rest.
- In an online room, dropping during a later leg and rejoining it is the single race's rejoin:
  same seat, same totals. A LAN host's race has no rejoin (its seats take no token mid-race), so
  a drop there lasts until the next leg.
- A server-run room passes to its next member when the owner leaves and goes on. A LAN host's or
  player host's leaving ends it for everybody, with the existing host-left line.

## Other titles

- 2048, Pulse and Pure: `network_tournament` is false. 2048's offline Tournament is not wired
  (`2048-campaign.md`); Pulse's and Pure's standings screens differ and nothing was checked for
  them.
- Omega: **checked, applies, not wired**. Its front end is HD's; the flag is off.
- A mixed 2048 and HD/Fury room refuses Tournament (`cross_play::MODES` does not list it).

## Evidence

`crates/net/tests/tournament_ground_truth.rs` (HD disc): two legs through a real lobby and
through a LAN host, the server's and both clients' points equal after each; a rejoin in the
lobby's second leg, and a LAN person who leaves between legs. Menus: two real
games, LAN and online, both ran two legs with matching standings (2026-12-22).
