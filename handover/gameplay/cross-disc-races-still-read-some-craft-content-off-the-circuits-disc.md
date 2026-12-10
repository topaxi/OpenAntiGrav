---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-10
summary: "ADR-0112 moved the weapons; the countdown and medal models, and mod modules, still follow the circuit's disc on a cross-disc race"
size: S (60)
difficulty: easy (60)
---

# Cross-disc races: what still follows the circuit's disc

[ADR-0112](../../docs/architecture/adr/0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md)
moved the weapons, their effects and the cue banks to the craft's title.

## Open

- `load::countdown::{model, medal_models}` read the craft's HUD layout's models out of the
  circuit's archives. A Pulse craft on a Pure circuit reports `Data\HUD\Cockpit_321GO.vex:
  absent - the countdown draws nothing this race`.
- A mod's simulation module (`extensions::sources_for_race`), `[effects]` and `[sounds]` match
  `titles` against the circuit's title, so a module that adds a pickup for `wipeout-pulse` is
  off on a Pure circuit flown in Pulse craft. Whether it should follow the craft is a ruling.
- RACE REMIX's MODE row lists the booted title's modes (`shell.modes`), so DETONATOR can be
  picked with a craft or circuit title that has none, and the launch then refuses. Offering it
  only where both picks carry the data needs the row to follow TRACK TITLE and CRAFT TITLE.
- Separate and not cross-disc: Pulse's HUD pickup box draws no weapon icon in a `--give`
  capture, on a single-disc Pulse race too (Pure's HUD draws it). Not investigated.

## Next Steps

1. Hand `countdown::{model, medal_models}` `craft_of(&mut craft, &mut archives)` in
   `load/view.rs`, with a check in `cross_disc_weapons_ground_truth.rs` or its own test.
2. Ask the maintainer about mod modules.
3. Capture a Pulse pickup by driving over a pad, to tell a `--give` artefact from a HUD gap.
