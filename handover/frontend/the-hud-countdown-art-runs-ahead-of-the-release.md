---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-11
summary: "Wire the measured start countdown: Pulse art clock, show rule, size, ReadyGo rings; Pure READY, rings, GO! instead of ours' 3 2 1"
size: M (60)
difficulty: medium (60)
---

# The HUD countdown does not match the original

Evidence, tick tables, sizes and frames:
[start-gantry.md](../../docs/rendering/start-gantry.md#the-start-countdown-on-the-original-2026-12-11-start-countdown-capture);
the show rule and `ReadyGo` envelope:
[countdown-widgets.md](../../docs/ghidra/functions/psp-pulse-usa/countdown-widgets.md#measured-live-2026-12-11).
Reference frames: `data/reference/start-countdown/`.

## Open

Pulse (code: `oag_game::start_countdown`, `art_seconds`):

- Clock: `(tick - 91) / 60`, not `tick / 60`. Time Trial sets it to 3.2 s on the release tick (272);
  Zone runs on. Only these two modes were captured.
- Show rule: Zone in any view; every other mode only in the cockpit view, gantry or not. Ours keys
  on "no gantry". Keep drawing past the release, until tick 331.
- Size and place: draw the two models in their own pass: identity view, vertical fov 1.0 rad, aspect
  480:272, near 20, far 100, model at `z=-70`, screen centre (240, 101) of 480 x 272. The measured
  `3` box (x 196..283, y 79..122) is the acceptance check; ours is 3.6 times smaller.
- `ReadyGo` (`Pulse_Ready_Go.vex`) draws with it: tint `0x050517` (ABGR low bytes), alpha 255 from
  tick 92, `(1 - (2t)^3)` fade from 271.

Pure (code: `HudArt::start_countdown_text`):

- Replace `3 2 1 GO`: `ReadyText` `HUD_Ready...`, `GoText` `HUD_GO!` (both authored at 240,100,
  scale 1.5) over `Data\HUD\Ready_GO.vex`, all three nodes together, blue until 272, green after,
  gone at 314. Pass: identity view, vertical fov 65 degrees, near 20, far 100, same screen centre,
  `z=-93.69`, moving toward the camera about 1.7 units a tick from the release (radius table on the page).
- Unread on Pure: the ring's animation zero, the colour words, the code that moves the rings, Zone.

Needs a decision, no original exists: what a Pulse craft shows on a Pure circuit or a track file in
chase view. The original's rule would draw nothing in a Time Trial there, with no gantry either.

## Next Steps

1. Wire Pulse: clock, show rule, `ReadyGo`, size (half a day).
2. Wire Pure's `READY...`, rings and `GO!` (half a day).
