---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-12
summary: "Cross-disc races: the countdown, medals and mod modules now follow the craft (landed); what is left is catalogue reads on the render thread and a Pulse pickup icon"
size: S (60)
difficulty: easy (60)
---

# Cross-disc races: what still follows the circuit's disc

[ADR-0112](../../docs/architecture/adr/0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md)
moved the weapons, their effects and the cue banks to the craft's title.

## Open

- Disc reads still on the render thread: `tracks_of`, `teams_of` and `variants_of` read a
  title's catalogue (`title_lists::catalogue`) on each re-list (`app/session/queries.rs`). The
  `modes_of` memo (`app/session/mode_data.rs`) is the shape to follow.
- Separate and not cross-disc: Pulse's HUD pickup box draws no weapon icon in a `--give`
  capture, on a single-disc Pulse race too (Pure's HUD draws it). Not investigated.

## Next Steps

1. Capture a Pulse pickup by driving over a pad, to tell a `--give` artefact from a HUD gap.
