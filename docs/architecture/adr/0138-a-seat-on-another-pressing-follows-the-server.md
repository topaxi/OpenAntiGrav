# ADR-0138: A seat whose circuit data differs follows the server

## Status

Accepted (2026-12-28). Extends ADR-0130 from a room of two titles to one seat of any room.

## Context

A lobby and a LAN host compare title, platform and build, not the pressing of a disc. Wipeout
Pure's USA 1.04 disc differs from the 2.00 one in what the simulation reads of four circuits, so
two people with those discs ran two different races
([`online-lobby.md`](../../networking/online-lobby.md), "Two pressings of a disc race together").

## Decision

- The server's welcome carries a hash of what the simulation reads of its loaded circuit
  (`RaceSim::circuit_hash`: collision, spline, course, speed pads, weapon pads) and its rules
  hash. Both are computed once at load.
- A seat whose own circuit hash differs follows: it is checked against the rules hash at tick 0,
  is sent the server's state each tick and adopts it (ADR-0130's mechanism, per seat). Every
  other seat keeps the inputs-only path.
- A player host of an online race is followed only to a value the title's table holds for that
  circuit (`Title::pressing_circuits`); the referee leaves a report unjudged only for such a
  value. A LAN host and the project's server are followed whatever the value.
- A follower is refused in a room with race mods: the sent state carries no module state.
- A fair-play report carries the circuit hash.

## Alternatives

Refusing the join: turns a player away from a room on eight circuits where their copy is equal
when compared per disc, and needs the joiner's circuit loaded before the room launches when
compared per circuit. Sending every seat the state: costs every room the traffic of a mixed one.

## Consequences

- A follower costs about 1,300 to 1,540 bytes a tick.
- A follower's correction glide covers the AI's craft as well as people's, in drawing only;
  without it they jump far more often than between equal copies.
- A follower never counts a mismatch. On the four circuits of the table a player host can claim
  the other release's value and dictate the state unreported
  ([`online-lobby.md`](../../networking/online-lobby.md), "What the referee cannot police").
- A release or a loader change that moves a value needs its table row updated.
- The state reader accepts an infinite fuse, which a Pure Bomb has.
