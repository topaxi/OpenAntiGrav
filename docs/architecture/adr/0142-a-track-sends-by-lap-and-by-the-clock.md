# ADR-0142: A track sends by lap and by the clock

## Status

Accepted (2026-12-29)

## Context

A gate follows a channel ([ADR-0141](0141-a-moving-part-may-be-sent-back.md)). Two things could send
one: a craft in a trigger, and a mod's module. "Shut this road on lap three" and "open it after a
minute" are what most circuits want, and each needed a module: a program in another language beside
the track, that an online room does not run.

## Decision

1. **The manifest says what the race sends by itself**: `[[channels.send]]`, a channel of the track
   and when. Three conditions: the leader's lap, each craft's lap, the seconds after GO; once, or
   again every so many.
2. **It counts completed laps**, not the lap a craft is on. "After two laps" is one moment, the
   crossing of the line.
3. **No new state in the race.** A lap is the edge the lap counter has just found, GO is the same tick
   in every race, and a pick is computed from the race's seed, the row and the count. Nothing has to
   travel to another machine or into a snapshot but what the gate does with it.
4. **`values` picks one**, so that a lap may choose among several ways. The race's own random numbers
   are not touched: a row changes no weapon a craft is given.
5. **The event is the one a trigger raises**: the same channel, from the track, heard by collision,
   by art and by modules, with the same rule for two orders in one tick.
6. **Everything else is a module's.** Places on the road are triggers, and "lap three, and only if
   nobody has fired" is a program.

## Alternatives

- *Conditions on the animation* (`oag_on_lap`). A second way to start one beside channels, that no
  module and no second animation could hear.
- *Conditions that join others with and, or, not.* A small language in TOML, when there is a real one.
- *A value that differs from the last one.* It would need to know the last one, which is state.
- *The lap a craft is on.* "On lap 1" is GO, and "on lap 3" is the end of lap 2. Everybody would have
  to be told which it is.

## Consequences

- A track without a row has the state, the hashes and the fingerprint it had. One with rows has them
  in its fingerprint, so a room notices a copy with other rows.
- An engine from before this reads the track and sends nothing, without a word; the closed schema of
  that engine refuses the file. What waits for such a channel stays where it starts.
- The same value may come several times in a row, which a player may take for a fault.
- A craft that falls behind the clock is not waited for: a road may shut in front of the last one.
  The gate's own rules (`oag_gives_way`, a craft that is caught is put back) are what protects it.
