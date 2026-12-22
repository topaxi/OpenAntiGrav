# ADR-0131: A mixed race's replay carries the server's states beside the inputs

## Status

**Accepted** (2026-12-22). It narrows the consequence of
[ADR-0130](0130-a-mixed-room-sends-the-servers-state.md) that says a mixed race leaves no replay.
Every other recording is unchanged: inputs, hashes and poses
([ADR-0055](0055-replays-are-inputs-and-a-ghost-is-poses.md)).

## Context

A replay stores inputs and re-runs the race. A mixed room's client runs another title's copy of the
circuit, which differs in rounding, so those inputs re-run are another race. The client takes the
server's state every tick (ADR-0130), and playback has to do the same.

## Decision

1. **The file holds what the client took.** A chunk `STAT` holds, for each tick the client took a
   state, that state XORed with the client's own `server_state` after running the same tick. The
   inputs stay in the file.
2. **Playback runs the tick, then adopts, through `RaceSim::adopt_server_state`**, the function the
   live client uses. The viewer, its seeking, the opening pass and a screenshot's re-run all do.
3. **A copy that arrives at the server's hash by itself adopts nothing**, live as well as recorded.
   The host's own screen is a client of its own server (`Hosted::spawn`) on the server's copy, so
   its recording has no `STAT` chunk and is an ordinary one. No title is compared: the hash says so.
4. **A recording ends where its copy ran apart too long.** More than 60 ticks in a row with no state
   on a copy that is not the server's (`MOST_UNHEARD_TICKS`, chosen, not measured) and the file is cut
   at the last tick that stood with the server, with no finishing place. A rejoin is that case: the
   server resends inputs and not states. On the server's own copy the re-run is the race, and the
   recording goes on. Observed on 2026-12-22 by leaving each client of the disc walk unstepped
   for ticks 600 to 900 of a 4854-tick race, which takes the reconnect path's catch-up: the other
   title's file ended at tick 599, the host title's ran to 4854.
5. **A file is watched on the title of the person who recorded it.** `HEAD` names that title, so the
   other title refuses it as any other title's replay. `setup` names the family and what each person
   flew (`mixed_room`, `mixed_seats`), and `seat` the recorder's grid slot, which the viewer follows.
6. **No claim about the host.** `Verifier` checks that this copy, given the inputs and states, comes
   to the hashes the client stored. It cannot tell an honest host from a lying one. A mixed race has no
   fingerprint to compare with the server's (`NetPlay::replay_fingerprint` is `None`): its hashes are
   of this copy.

## Size

One race of about 79 s (eight craft, weapons on, `crossplay_ground_truth`), measured on the client of
the title that does not host:

| Encoding of the states | Bytes |
| --- | --- |
| Raw | 6,000,041 |
| Deflate | 2,971,337 |
| XOR with the previous state, then deflate | 3,358,998 |
| XOR with this copy's own re-run of the tick, then deflate (chosen) | 369,608 |

Recorded files, with a hash stored every tick instead of every 60th: host-title client 315 KB (no
states), other-title client 691 KB and 763 KB, of which 375 KB and 445 KB are states. A two-minute race
is about 0.7 MB of states. Deltas against the previous state did not help: the floats move every
tick, and the stored state is already tag-packed. The own re-run is the best predictor because the two
copies differ only by one tick of rounding.

The price is that the states cannot be read without running the race. A build whose simulation has
moved decodes nonsense, which `adopt_server_state` refuses or the next hash catches, and the recorded
poses play instead, as for any replay a build no longer reproduces.

## Seeking

A keyframe is the whole `RaceSim` after the tick's adoption, so seeking needs nothing more: restore the
keyframe at or before the target and run the ticks, each with its state. Measured: slowest of three
seeks 1.9 to 4.6 ms for either client, so no different from an ordinary replay; the opening pass takes
0.49 to 0.57 s for a 79 s race.

## What the state does not carry

The sim state is the server's after each tick. What is raised while a tick runs comes from this copy's
own re-run of it, from the server's previous state: **cues, particle effects and the camera**. A hit or
a pickup that the server's copy saw and this copy's one tick did not is silent in playback, and the
other way round sounds once. The live client has the same gap inside one tick. The results board is
taken again from the adopted state when the finish differs. Tags and names are not in any replay.

The drawn race while live is the client's prediction ahead of the server; the replay shows the
server's run, so a hit the client saw miss is in it.

## Untrusted input

`StateTrack::decode` bounds the inflated size (320 MiB), each record (64 KiB), the count against the
bytes and the lengths against the payload; `Replay::check` refuses a track longer than the inputs.
A record is only ever read by `adopt_server_state`, which refuses a state whole and leaves the race as
it was. A file cut short or altered fails the trailing checksum.

## Cost while recording

Release build, one confirmed tick: one extra state hash (15 µs) on the host's title, plus one state
serialization (2.5 µs) on the other. The file is written on the `replay-keep` thread
(`to_bytes` about 17 ms there).

## Not covered

Zone Battle's and Detonator's fields are not in `server_state`, so a mixed room refuses those modes
(ADR-0130); nothing here assumes Single Race.
