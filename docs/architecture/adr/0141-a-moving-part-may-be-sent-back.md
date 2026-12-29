# ADR-0141: A moving part may be sent back

## Status

Accepted (2026-12-29). Supersedes decision 6 of
[ADR-0139](0139-a-track-file-may-move-its-collision.md), "A place is a function of the race's tick
and the animation's start alone". The rest of that decision record stands.

## Context

A gate could open once, or open and shut by one fixed animation. A circuit that closes a road on one
lap and opens it on another needs both orders, any number of times, and at any moment: also while the
gate still moves.

## Decision

1. **A second channel plays the animation backwards.** `oag_off`, with an optional `oag_off_value`,
   beside `oag_on`. The keys are the same ones, so the way back needs no keys of its own and cannot
   end somewhere else.
2. **An order counts from where the part is.** It turns round in the middle of its movement. An order
   to go where it goes already, or where it stands, does nothing.
3. **Both orders in one tick: `oag_on` wins.** The order of the craft in the field must not decide.
4. **A place is a function of the race's tick and of the last order**: its tick, how far the
   animation was, which way it goes, and which way it went in the tick before. Nothing is counted
   from tick to tick, so a rewind and another machine get the same place.
5. **Refused**: on a loop, without an `oag_on`, on an animation that moves no collision, and where one
   event would give both orders.
6. **A gate gives way.** One that stands shut for good opens by itself for a craft that has waited 15
   seconds. The author has the last word: `oag_gives_way` is another number of seconds, or 0 for
   never, and an order in the same tick comes first.
7. **`trapped = "destroyed"` never takes a whole field of opponents.** Once half the field is wrecked,
   an opponent that is caught is put back. A person always gets what the author wrote. It is decided
   from who flies the craft and never from which machine is asking.

## Alternatives

- *Refuse a track whose gate nothing opens.* A module may open it, and the file cannot know.
- *Put the waiting craft on the other side.* It would drive a road its author has closed.
- *A second animation for the way back.* Two animations may not move one collider, and what happens
  when one is ordered while the other runs would need a rule that no author can see.
- *Wait until the movement has ended.* A gate of three seconds would answer an order up to three
  seconds late, and the order would be state that has to travel.
- *Art too.* Its start is render-only and is not in the race's state. It can come when somebody needs
  it; a picture on a gate already goes back with the gate.

## Consequences

- An animation without `oag_off` keeps its rules, its state and its hashes bit for bit.
- An engine from before this does not know the key: the gate opens and stays open.
- Opponents look a part's way back up in the same table as its way there. They know the orders so far
  and none to come.
