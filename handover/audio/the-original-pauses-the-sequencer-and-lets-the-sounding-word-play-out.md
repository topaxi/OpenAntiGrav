---
status: measure
titles: [pulse, hd, pure, omega, 2048]
updated: 2026-12-02
summary: "Our pause freezes a voice mid-sample; the original holds the cue sequencer and lets the sounding word finish. HD live, engine, control run open."
---

# A pause holds the voices in flight; what the original does differs by one word

Built: `Audio::park_race_sfx` and `Mixer::hold_all_but` (`docs/ui/pause-menu.md`, "Sound"). The original,
measured on Pulse (PPSSPP, confidence 80), holds the cue sequencer and never pauses or keys off the SAS
voice already sounding, so one word (about 0.6 s of `ready`) plays out through the pause. Ours freezes it.

## Open

- **The choice.** Original-exact is holding only a voice that has not begun (`delay > 0`), one condition in
  `Mixer::hold_all_but`. Waiting on the maintainer's pick; ours is the freeze they asked for.
- **HD live.** Not run (RPCS3 was held by another lane). Statically `Scream_TickHandlers` (`0x0062e098`) skips a
  handler with `+0x22 & 2`, the PSP's law. Recipe: `rpcs3-drive.py` on a grid state, break on the key-on, pause
  1.5 s into the countdown, count key-ons for the pause. Our HD run holds a voice
  (`pause_menu_ground_truth::hd_pauses_its_countdown_voice_too`).
- **The engine through the pause.** No key-off or `SetPause` of voices 0 to 4 at the pause on Pulse, so the
  original's engine loop may sound at its last pitch (`photo-mode.md` says "Audio stops", read off hit counts).
  Unheard: an audio dump of a pause on PPSSPP settles it.
- **No unpaused control run** of the key-on timeline: `scripts/psp-pause-voices.py --bp 0x08a76c4c --pause-at 9999`.

## Next Steps

1. Control run and an audio-dump pause on PPSSPP (about 20 minutes with the grid state).
2. If the maintainer wants original-exact, switch the hold to `delay > 0` voices and move the test's
   position assertion to the pending word.
