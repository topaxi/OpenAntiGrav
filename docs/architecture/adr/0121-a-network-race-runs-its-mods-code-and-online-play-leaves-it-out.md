# ADR-0121: A network race runs its mods' code, and online play leaves it out

## Status

**Accepted** (2026-12-17). **Supersedes decision 6 of
[ADR-0103](0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md)** (network
races run no simulation module) and the consequence of
[ADR-0118](0118-a-lan-host-sends-its-race-mods.md) that a received module does nothing. [ADR-0117](0117-a-server-room-races-the-servers-data-mods.md) decision 3 (the server runs
no mod code) and [ADR-0120](0120-a-server-room-races-the-mods-its-creator-has-on.md)'s rule that a
mod with code is left out of a room and named to its creator **stand**, now as what one switch says
rather than as what the engine cannot do. No earlier ADR is edited.

## Context

A LAN race listed a mod with an `[extension]`, required it of every joiner, could send it
(ADR-0118), and then ran none of its code: the player saw the mod named and the race unchanged.
What a module needs to survive a predicted, rolled-back race was already there for replays: a fresh
instance a tick, state in one host-owned blob inside the race snapshot, its random stream and its
fault flag in the state hash.

A module sent by somebody else is code. It has to be taken as hostile, and how far the sandbox can
be trusted with code from strangers is a question with a date on it, not a property of the design.

## Decision

1. **There is one path, whoever runs the race.** `race_mods::mounting::race_mount` turns the listed
   mods into layers and modules for a LAN host's thread, every player's own load, a server's race
   and the referee. Received mods are read from memory by the same path.
2. **One constant decides for online play, and it says no.** `oag_net::venue` maps where a race came
   from to `Modules::Run` (LAN) or `Modules::LeaveOut` (online, server-run and player-hosted).
   It is not a setting, a flag or a server option. Turning it on is a decision of this project with
   an ADR of its own.
3. **Each machine judges the venue by its own side of the connection**, never by what the other end
   says. HOST GAME and JOIN GAME on the LAN page are LAN, a typed address there included. Every
   other connection is online, `--connect` too. Nothing on the wire can make a client that joined
   any other way run code.
4. **The modules run under the host's picks.** A `sim` row the room's list leaves out is the host's
   index 0, never the joiner's own saved pick. `view` rows stay each player's own.
5. **A build that cannot run modules does not join.** A LAN race that lists a mod with a simulation
   module is refused on the web, on iOS and in any build without the `extensions` feature, by name,
   in the list and again before the hello. Such a build does not list one as host either.
6. **A module is hostile until shown otherwise.** At most 1 MiB, refused before anything parses it;
   compiled on the load thread, never on the frame thread; fuel and memory limits as in single
   player; two host functions, neither of which tells the time. What the sandbox does and does not
   stop is in [the sandbox page](../wasm-extensions/sandbox.md).
7. **State belongs in the blob.** Guest memory and globals are new every tick, so a module that
   keeps state there behaves the same on every machine (it has none), and a rollback cannot change
   it. Guest memory is not snapshotted.
8. **`oag-server` is built without the module host**, since no race it runs would use it. The same
   code is compiled for it behind `oag-net`'s `extensions` feature, which its tests turn on; a build
   with the constant turned and the feature off does not compile.

## Alternatives rejected

- **A player or operator option for online.** It would move the judgement of the sandbox to the
  people least able to make it, and a room could then mean two things.
- **The host says on the wire whether modules run.** A hostile end would choose for its victim.
- **A second path for LAN.** The online one would be dead code until the day it is needed.
- **Snapshotting guest memory.** It costs a copy of up to 16 MiB a tick for something the fresh
  instance already makes impossible to get wrong.

## Consequences

- A mod that was listed and did nothing in a LAN race now changes it.
- Every correction replays the modules too. Measured: about 0.35 ms more for a 30-tick replay per
  module ([what a module costs a network race](../wasm-extensions/determinism-and-state.md#network-play)).
- A player who says yes to a LAN host's mods runs that host's code, inside the sandbox. The
  question already says the mod includes code.
- Three failures are still of one machine and not of the race: a guest that recurses to a depth
  where one processor's stack frames fit and another's do not, a full instance pool, and memory the
  system will not give. Any of them desyncs that machine, which the per-tick hash reports and the
  log names with the modules; the race goes on. The first can be provoked by a module on purpose.
- A hostile module can make a load take long (up to about 15 s of processor time for the largest
  one allowed), on the load thread.
- The online switch cannot be judged by players trying it, only by tests.

**Revisit if:** online play is to run mod code, or a call-depth counter makes the stack limit the
same on every processor.
