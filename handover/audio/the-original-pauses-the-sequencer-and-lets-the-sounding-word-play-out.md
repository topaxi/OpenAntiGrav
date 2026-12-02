---
status: measure
titles: [pulse, hd, pure, omega, 2048]
updated: 2026-12-02
summary: "A pause holds the words not yet started, the sounding word plays out (Pulse measured). HD live, engine through pause, control run open."
---

# A pause holds the cue sequence, as the original's does

Built: `Audio::park_race_sfx` and `Mixer::hold_unstarted` (`docs/ui/pause-menu.md`, "Sound"), the
maintainer's pick after the Pulse measurement (PPSSPP, confidence 80).

## Open

- **HD live.** Not run on the original (RPCS3 was held by another lane). Statically `Scream_TickHandlers`
  (`0x0062e098`) skips a handler with `+0x22 & 2`, the PSP's law. Recipe: `rpcs3-drive.py` on a grid state,
  break on the key-on, pause 1.5 s into the countdown, count key-ons for the pause. Ours holds pending words
  on HD (`pause_menu_ground_truth::hd_pauses_its_countdown_voice_too`).
- **The engine through the pause.** No key-off or `SetPause` of voices 0 to 4 at the pause on Pulse, so the
  original's engine loop may sound at its last pitch (`photo-mode.md` says "Audio stops", read off hit counts).
  Unheard: an audio dump of a pause on PPSSPP settles it. Ours stops the engine.
- **No unpaused control run** of the key-on timeline: `scripts/psp-pause-voices.py --bp 0x08a76c4c --pause-at 9999`.

## Next Steps

1. Control run and an audio-dump pause on PPSSPP (about 20 minutes with the grid state).
