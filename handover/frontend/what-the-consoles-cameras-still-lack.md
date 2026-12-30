---
status: blocked-hardware
titles: [pulse, pure]
updated: 2026-12-30
summary: "Console race cameras: the d-pad on the results table and the flight's voice are unseen on real hardware"
size: S (50)
difficulty: easy (45)
kind: debt
---

# What the consoles' cameras still lack

## Open

The PSP and 3DS take the race cameras from `oag_raceplay::race_camera`
(`docs/architecture/console-targets.md`, "The race camera and the air brake flaps").

The d-pad cuts the spectator on the consoles' results table, which has not been driven on real hardware.
The track panel, the cockpit hit's static, the wreck camera and the spectator have not been seen on real hardware.
The flight's voice-over (`docs/architecture/console-targets.md`, "The voice over the flight")
has not been heard on a real PSP or 3DS.

## Next Steps

1. See the d-pad and the cameras above on a real console.
