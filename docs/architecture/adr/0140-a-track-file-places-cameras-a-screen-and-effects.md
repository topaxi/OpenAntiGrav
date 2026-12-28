# ADR-0140: A track file places cameras, a screen, effects and what is seen from where

## Status

**Accepted** (2026-12-28). Extends
[ADR-0076](0076-a-track-file-carries-its-art-as-an-optional-section.md), whose art section gains
these keys. The number 0139 belongs to a decision that lands on its own.

## Context

A track file carried a circuit's meshes, textures, sky and sun. What makes a disc circuit look
finished beside that was missing: surfaces that glow, reflect or slide, water, trackside cameras for
the finish, sparks in the scenery, and the visibility table that keeps a circuit of rooms from
drawing every room at once. ADR-0076 counted most of it among what the format does not carry.

## Decision

1. **All of it is art.** The keys are node extras on an art mesh (`oag_glow`, `oag_shine`,
   `oag_water`, `oag_scroll`, `oag_section`) or tables under `[art]` (`[[art.camera]]`,
   `[art.screen]`, `[[art.effect]]`, `[[art.section]]`). The simulation reads none of it, so none of
   it can change a hash or part two seats in a network race.
2. **Major version 1 stays.** Every key is optional, a file without them is byte for byte what it
   was, and a reader without a key reports it as unread and draws the rest. An author checks that the
   track reads without them: the screen's own picture, the water's own texture.
3. **An effect is borrowed by name**, as a texture is (ADR-0076 decision 2). The file never holds a
   particle effect of a disc.
4. **At most one burst begins in a second.** The reader refuses more, so no track file can flash at a
   rate that hurts a player sensitive to it.
5. **Sections are Pulse's partition**, not a new one: 64 numbers and a mask each, read by the
   visibility code a disc circuit goes through.
6. **A screen costs the frame's one secondary view.** A mod's portal has it first, and nothing is
   filmed while no view can see the screen.

## Rejected

- **A new kind of file, or major version 2.** Nothing about an existing key changes, and an older
  engine draws such a track correctly, only plainer.
- **Working the visibility table out at load.** It takes a build step minutes to be sure of, and a
  wrong row is a hole in the scenery that only the author can see and judge.
- **A particle effect authored in the track file.** A mod's own effect file does that, with a trigger
  or a module.

## Consequences

- An author can leave a hole in the picture with a table that misses a sight line, and the reader
  cannot tell. A table is worth writing only for a circuit too heavy to draw whole.
- The Blender add-on writes the node extras and tables only through its format module, not from a
  scene, so a round trip through Blender drops them until it learns to.
- A track with an effect, like one with a borrowed texture, looks complete on its host title alone.
- The screen draws the circuit a second time while it is in view.
