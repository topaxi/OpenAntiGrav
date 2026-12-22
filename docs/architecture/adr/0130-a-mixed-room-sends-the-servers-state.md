# ADR-0130: A room of two titles races one title's rules, and the server sends its state

## Status

**Accepted** (2026-12-22). It adds a path beside
[ADR-0070](0070-the-network-transport-is-webtransport.md)'s for rooms two
titles share. A room of one title keeps ADR-0070's path, race datagrams and hashes.

## Context

A Wipeout 2048 player with the HD and Fury packs must be able to race Wipeout HD/Fury players. The two
copies of a circuit differ bit for bit in collision, spline, pads and muzzles
([cross-play.md](../../gameplay/cross-play.md)). ADR-0070's client confirms a race by re-running the
server's inputs on its own copy, so under equal rules it would start equal and part at tick 1, with
nothing to pull it back.

## Decision

1. **A mixed room races HD's rules**: laws, tables, weapons, classes and craft roster. 2048 loads its
   own files for them. The pair is data on both titles (`oag_title::cross_play::CrossPlay`): a family
   name, the add-ons it needs, the shared circuits and the modes. No code compares title names.
2. **The server sends its race state every tick and the client adopts it.** After the inputs of a tick
   the client's confirmed race takes the state's bits. It never goes further than a state vouches for.
3. **What is sent** (`oag_raceplay::server_state`): each craft's pose, speeds, timers, shield, pickup and
   standing, each person's race state, every shot, beam and wave, the pads cooling down, and the random
   generator. A pad is named by its place, because the two copies list them in different orders.
   What stays the client's own is read off its files or restated each tick: handling, muzzles, wall
   contact, the AI driver's memory.
4. **Between states the client predicts as it always did**, on its own copy, and corrects by the same
   threshold. States travel in datagram parts beside the inputs. A lost one is not asked for: the next
   holds everything. A gap in the inputs is still asked for on the reliable stream.
5. **A state is a stranger's bytes.** Every float must be finite and in range, every index below its
   count, every part within 16, and at most 16 ticks are kept. A state that fails is refused whole and
   logged, the race stays as it was, and the next state sets it right.
6. **The join compares rules, not states**: a hash of what both copies must agree on (`rules_hash`), since
   the tick-0 state hash reads the geometry.

Wire protocol 1 changes in place: nothing is released.

## Bandwidth, for one client at 8 craft

| | Bytes a tick | A second at 60 ticks |
| --- | --- | --- |
| State, average of two races with weapons | 1,290 to 1,320 (largest seen 1,456) | 78 KB |
| Inputs, 2 people (16 ticks repeated) | 784 | 47 KB |
| Inputs, 8 people (7 ticks fit a datagram) | 1,183 | 71 KB |
| **Mixed room, 8 people, computed** | about 2,500 | **about 150 KB (1.2 Mbit/s)** |

Measured at the socket with 2 people, packet headers included: 125 to 155 KB/s. A room of one title
sends the input row alone.

## Consequences

- **It costs about twice the bandwidth** of a one-title room. A host with seven guests uploads about
  1 MB/s, which is fine on a LAN and too much for many home uplinks. Sending differences would shrink it
  and is not built.
- **Three datagrams a tick pass the flood guard only on the end that dialled**, which takes 360 a second. A
  listener's links keep 120.
- **A mixed race leaves no replay.** The inputs re-run on one copy are another race.
- **The client cannot check the server.** A hash mismatch is how a one-title client notices a bug or a
  cheating host; a mixed client believes what it is told.
- **A new field of a craft or a race does not compile until it is named sent or kept**, which is the
  price of never forgetting one.
- Zone Battle's and Detonator's fields are not sent, so a mixed room refuses those modes.
