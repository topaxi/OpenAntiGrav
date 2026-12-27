---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-27
summary: "Console race cameras: the flight's track panel and voice-over and the race-end d-pad are not on the PSP or 3DS"
size: S (50)
difficulty: easy (45)
kind: debt
---

# What the consoles' cameras still lack

## Open

The PSP and 3DS take the race cameras from `oag_raceplay::race_camera`
(`docs/architecture/console-targets.md`, "The race camera and the air brake flaps"). Three things
the desktop shows are missing:

- The track panel over the flight: `load/intro.rs`'s `read_panel` is `view` only, and
  `oag_ui_screens::track_panel::draw_lists` needs the panel's own sheet and two faces, which the
  consoles' menu sheet does not hold.
- The flight's voice-over: neither port decodes a named disc song outside the music path.
- The d-pad on the race-end photo screen (`Race::spectator_press`): the spectator cuts on its own.

The cockpit hit's static, the wreck camera and the spectator have not been seen on real hardware.

## Next Steps

1. Give the panel its own pages in each converter and drop them when the flight ends.
2. Route the d-pad to `Race::spectator_press` while the results page is up, if the maintainer
   wants it.
