---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Our Pulse SFX bus is still 3 to 6 dB over the original; a one-voice live calibration would settle the per-voice scale"
---

# Pulse's SFX bus is 3 to 6 dB louder than the original's, unexplained

Music matches since the `0.44` trim and the `Scream_PanVolumePair` port narrowed the SFX gap to
3.38 dB (8 craft) and 5.83 dB (1 craft). The original does not meaningfully clip; this port now
ends in its own master limiter and per-title trim (ours), so clipping no longer shows the gap.
Evidence, numbers, the refuted candidates and the calibration recipe:
[audio-levels.md](../../docs/ghidra/functions/psp-pulse-usa/audio-levels.md) ("The residual gap").

## Open

- The per-voice `sceSasSetVolume` scale is unrecovered, so our per-voice gains are unchecked
  against the original's.
- Whether the original attenuates a movie's own audio like its music is unread; ours applies
  `MUSIC_MASTER_TRIM` to it (`crates/audio/src/mixer.rs`).
- Optional naming: the function that ramps a fading-in voice (trace
  `SoundInstance_UpdateSpatial`'s SCREAM write forward, or the voice record's `+0x40` back),
  and `func_0x00226f64` (`0x08a2af64`), which would let `FUN_089961e4` be named
  ([sound.md](../../docs/ghidra/functions/psp-pulse-usa/sound.md)).

## Next Steps

1. Run the one-voice live calibration on PPSSPP.
