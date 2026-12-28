# ADR-0137: A picture-only track module does not mark a race MODDED

## Status

**Accepted** (2026-12-28). Narrows
[ADR-0091](0091-a-modded-race-records-its-inputs-and-its-header-names-the-modules.md): what it says
of a modded race holds for every race with a simulation module, and a picture-only module is not
one.

## Context

Every `[extension]` module made its race MODDED: no ghost, the module named in the replay header
and required by a rebuild. Hillside's module only asks for rain, a sun and a sky, and a circuit
that rained on its final lap lost its ghosts for it. The decision of 2026-12-28 is that code which
can only change the picture does not mark a race, if the engine guarantees it cannot change the
race.

## Decision

1. `[extension] simulation = false` is accepted with `[extension.track]` alone. A rules module
   still says `true`.
2. The host holds such a module to picture commands. Any other command faults it and none of that
   reply is applied. The manifest's word only removes powers.
3. Such a module is no part of the state hash, the replay header or the MODDED flag, and a rebuild
   runs it whether or not the recording had it.
4. A sound is not a picture: `play-cue` and `play-mod-sound` are refused.

The table of closed paths is in
[determinism-and-state.md](../wasm-extensions/determinism-and-state.md#picture-only-modules).

## Alternatives considered

- **Watch what a `simulation = true` module sends and mark on the first write.** A ghost, a record
  and a replay header are decided when the race starts, so a late mark would have to take them
  back.
- **Trust the manifest.** A promise is not a guarantee.
- **Allow rules modules too.** The claim asked for is a circuit's; a rules module runs on disc
  circuits, where the question is whether an add-on HUD leaves a title's records alone, which is a
  separate choice.

## Consequences

- A race with such a module can set a ghost and keeps its records, and its replay plays on a
  machine without the mod's module, without its effects.
- Its HUD may show what the title's does not, unmarked.
- A new `Command` must be classed in `is_picture` before it compiles; a wrong `true` there breaks
  the guarantee.
