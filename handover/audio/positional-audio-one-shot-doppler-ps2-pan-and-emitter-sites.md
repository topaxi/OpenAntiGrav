---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "Open: one-shots do not doppler, how the PS2 pans, and nine of fourteen emitter construction sites"
---

# Positional audio: one-shot doppler, the PS2 pan and unowned emitter sites

The law, emitter layout, pan table, doppler and confidences are on
[positional-audio.md](../../docs/ghidra/functions/psp-pulse-usa/positional-audio.md);
the circuit's own emitters on
[track-sound-emitters.md](../../docs/ghidra/functions/psp-pulse-usa/track-sound-emitters.md).

## Open

- **One-shots do not doppler.** The original keeps writing pitch to a live instance until it
  ends; ours fires one-shots and forgets, so a passing rocket does not bend. Engine notes and
  held ambience voices do (`crates/sound/src/sfx/engine.rs`, `track.rs`).
- **How `SCES_547.48` (PS2) pans** is unknown: the table is absent in both byte orders and 48
  scale/step/order variants found nothing (positional-audio.md, "Cross-title").
- **Nine of fourteen emitter construction sites** have no owner (positional-audio.md, "Not
  determined"; one has a `CANNONEXPLWALL` weapon-impact lead).
- EU cross-verification of the code (the table is confirmed there, no function is).

## Next Steps

1. Give one-shots that hold an emitter the doppler ratio `oag_audio::Doppler` already computes.
2. The PS2 pan and the construction sites need a new search angle, not a rerun.
