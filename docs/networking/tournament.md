# A Tournament over the network

Wipeout HD/Fury (`oag_title::Title::network_tournament`), and a room HD/Fury shares with a 2048
that has both packs: a LAN host or an online room runs 2 to 8 races, everyone watches the same
standings after each and at the end. The points law and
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

A Tournament room is open to the title's family as a Single Race room is (`cross_play::MODES`
lists `tournament`), and then every circuit of it must be one the family shares. 2048 has no
Tournament of its own here, so its page lists Tournament only while the race described is a family
one (an HD craft, on a shared circuit and class, with both packs), and the room refuses it any of
2048's own craft. Decided 2026-12-22.

The circuits after the chosen one are the title's own list order, round again past the end
(`oag_game::online_screen::tournament_legs`), and only the family's shared ones when the room is
open to it. The host's or owner's list decides the order. Chosen: the original's `Tournament C`
picker, one circuit per leg, is not modelled.

## A mixed room

Every leg is the family's: the server keeps each later circuit under the family's name, and keeps
the family and the title it loaded the first leg on, so that the other title's last player leaving
between races does not turn the room back into one title's. Between legs the room screen names the
next circuit as the reading install does.

## Between legs

- The results show the leg's table and `TOURNAMENT STANDINGS` (the disc's `ER_TOUR_STAN`, `TEAM`
  / `POINTS`) three seconds each. HD's original draws its standings on this grid
  ([endrace-results-grid.md](../ghidra/functions/ps3-hdfury-eu/endrace-results-grid.md), mode 4);
  how it pages them is unread, so the three seconds are Pulse's.
- 2048 ends a network race on the built-in results table, which alternates the leg's rows with
  `TOURNAMENT STANDINGS` (`POS` / `CRAFT` / `POINTS`) on the same three seconds, and reads
  `X NEXT RACE` while another race follows. Until the server's result of the leg is in (a game
  can finish a moment ahead of it) that table shows no hint and no standings page, and ignores
  Cross; Escape still leaves. A person there with no name reads `P1`, `P2`, by their
  seat, as that table's own rows do; equal points share a position, as HD's standings number them.
- `NEXT RACE` takes a person on; 40 s of results does it for them. Chosen. Neither acts before
  the leg is over for everybody.
- Online, a later leg starts when every member has asked, or 45 s after the leg
  (`BETWEEN_LEGS_MS`); one called off while it waits or counts down waits those 45 s again. No START and no new ship pick: the field, teams and seats are the first
  leg's. The grid is the standings, people included (`GridRule::Standings`). Nobody may join or
  edit the room until the last leg: the room screen drops `ROOM SETTINGS`, greys `START RACE`
  and names the next leg's circuit (`Snapshot::leg`).
- LAN: the host thread waits for every person still in to dial again, naming their seat
  (`lan::series::seat_token`), or 60 s for all but the host player.

## A server gone between races

A link that ends with no result of a leg that has another to come leaves no result to wait for:
the hint is the table's own, and Cross, Start, a click or HD's `NEXT RACE` leave the Tournament
for the menus (the room, online) with the line of a race that ended early. While the seat is
still being dialled for, the wait is that of any reconnect. Held by
`drive_ground_truth::tournament_dead_server`, whose server ends the race with no board
(`OAG_TEST_NO_BOARD`, test builds only); a real process killed at that instant was not run.

## The final standings

After the last race the standings page is not left until it has been on screen for three seconds
(180 ticks, `scoreboard::FINAL_HOLD_TICKS`), so a player mashing the button at the finish does not
lose the only look at who won. Decided 2026-12-23; chosen, not measured. Between two races the
skip is unchanged, and Escape leaves at any time.

- A Cross, Start, click or tap on the race's own page turns to the standings at once, and the
  three seconds count from there. One during those three seconds does nothing; after them it
  leaves. The pages keep alternating, so the race's page comes back.
- The server's result comes first: until it is in, no standings page shows and no confirm
  leaves. A link that ended with no result holds nothing.
- A player who finishes first waits for the others while the driver flies their craft. No
  results are up and a network race does not pause, so Back (Circle) leaves then, as Escape
  and the Android system Back do; the touch overlay's Absorb button presses Circle. Back counts only
  once the craft has been finished for three seconds, and a press before that is dropped:
  Back is also absorb. Leaving
  there files the race as left unfinished. After everyone has finished the overlay is gone and,
  until the result lands, only Circle, Escape and the system Back leave. Only the last race
  has this exit: the same wait in any other network race has no pad exit.
- The hint shows while a press does something: 2048's table says nothing while it waits or holds,
  and HD's screen drops its `CONFIRM` prompt then.
- HD's results are left by one press, to `EndRace Menu`, and have the race page before the
  standings, so the same rule applies there. Pulse, Pure, Omega and 2048's own end screens run no
  network Tournament.
- A click or a tap is held as Cross is: HD's screen reads the click itself, and the 2048 table
  reads it as a Cross press.
- Held by `drive_ground_truth::tournament_final` (HD and 2048, two one-lap races hosted from the
  menus with `--net-laps 1 --net-port 0`). Back in the wait is held by a unit test of its three
  seconds only: no run has a second player who never finishes.

## Leaving

- A person who leaves keeps their slot and points; our AI flies it and it scores nothing more.
  On a LAN a person absent when the next leg starts is out for the rest.
- In an online room, dropping during a later leg and rejoining it is the single race's rejoin:
  same seat, same totals. A LAN host's race has no rejoin (its seats take no token mid-race), so
  a drop there lasts until the next leg.
- A server-run room passes to its next member when the owner leaves and goes on. A LAN host's or
  player host's leaving ends it for everybody, with the existing host-left line.

## Other titles

- 2048 alone, Pulse and Pure: `network_tournament` is false. 2048's offline Tournament is not
  wired (`2048-campaign.md`); Pulse's and Pure's standings screens differ and nothing was checked
  for them. 2048's own `RULES` for a mixed room take HD's flag.
- Omega: **checked, applies, not wired**. Its front end is HD's and its `network_tournament` is off;
  it carries no family, so it is in no mixed room ([cross-play](../gameplay/cross-play.md#omega)).

## Evidence

`crates/net/tests/crossplay_tournament_ground_truth.rs` (HD and 2048 discs): two legs of a mixed
Tournament through a lobby, each title owning the room, on a server holding either image, and
through a LAN host of each title; the server's and both clients' points equal after each, and with
the other title's player gone between legs the second stays the family's. Two real games (a 2048
hosting a LAN, an HD owning a server room, each joined by the other) ran two legs from the menus
and showed the same standings after each (2026-12-23).

`crates/net/tests/tournament_ground_truth.rs` (HD disc): two legs through a real lobby and
through a LAN host, the server's and both clients' points equal after each; a rejoin in the
lobby's second leg, and a LAN person who leaves between legs. Menus: two real
games, LAN and online, both ran two legs with matching standings (2026-12-22).
