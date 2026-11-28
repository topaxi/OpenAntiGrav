# ADR-0102: A mod sets weapon-table attributes by name

## Status

Accepted. Adds to [ADR-0100](0100-a-mod-carries-fallback-entries.md), whose fallback entries
still answer only a name no disc holds, and to
[ADR-0083](0083-official-mods-are-a-public-folder-and-the-fingerprint-counts-race-changers.md)
(the fingerprint counts race changers).

## Context

A player complaint about Pulse's Eliminator (the leech beam empties a full shield in a few
seconds) wants four numbers of `WeaponStats_Elimination.xml` changed. No mod could do it: a
fallback entry cannot replace disc data (ADR-0100), and a replacement file would have to ship the
disc's whole table with four numbers edited, which no repository may carry
([ADR-0006](0006-no-copyrighted-content.md)). A player's `overrides/<title>/` file can, but it is
their own file, not a mod anyone can distribute.

## Decision

1. A manifest may carry `[weapon-stats.<table>.<weapon>]`, each key an attribute of that weapon's
   `<Stats>` and each value a number. The table is `race` or `elimination`. Names are validated at
   load against the attributes the engine decodes; an unknown one refuses the mod.
2. The value is set on the disc's parsed document before the table decoder reads it, so the
   engine's own reading rules apply and nothing else changes. It replaces an attribute the file
   authors and never adds one.
3. The patches travel with the mods the loads already know about
   (`oag_source::layers::EnabledMod`), filtered by the mod's `titles`.
4. A patch applies to every race of that table, the original campaign included. `network-races`
   governs it as it does fallback entries, and the LAN and online fingerprint carries each value.

## Consequences

- A mod can distribute a rules change without distributing the disc's numbers.
- Medals and records earned with such a mod on are not marked: a campaign Eliminator is won
  under the changed weapons and counts as the disc's. This differs from a rules module, which
  marks a race MODDED and sets no ghost.
- A replay names the mods that were on by id and release, so one recorded under an edited copy of
  a mod with the same release plays back diverged without saying why.
- Only the weapon tables are patchable. Another table needs its own validation and its own load
  point; a general "patch any XML" would let a mod break any reader.
- A dedicated `oag-server` mounts no mods, so a player with such a mod on is offered only rooms
  a player hosts with the same set.
