---
status: re-first
titles: [hd]
updated: 2026-10-05
summary: "Open: cue groups beyond engine and emitters, the second voice per layer, the distance writer; engine and ambience half level"
---

# HD/Fury's engine sound: cue groups, the second voice per layer and the distance writer are open

An HD race plays each craft's own `xfship_<team>.xfx` layers
(`crates/sound/src/sfx/xfade.rs`). Evidence:
[`hd-xfx.md`](../../docs/formats/hd-xfx.md) ("Level, measured live" and "The authored mix"),
[`xfade.md`](../../docs/ghidra/functions/ps3-hdfury-eu/xfade.md) (2026-10-05 sections).

## Open

- **Every other cue's group.** The buses exist (`crates/sound/src/hd_mix.rs`, `Bus::Group(n)`);
  only the engine (group 7) and the circuit's emitters (group 8) are on theirs. The rest play on
  the effects bus at group `1.0` (chosen, not measured). Read the group each cue's voice carries
  (a SCREAM voice's bus field, or the bank's cue record) and move collisions (6,
  `Cue::Collision`), pads and turbo (4), HUD (2), weapons (3), explosions (5) and announcer (1).
  The XML's `USER1..12` comment is the only list.
- **The mix beyond the group rows**: `MasterCompressor`, ducking templates, `Auto Volume`
  (default on), the `PreRace`, critical-energy and player-dead rows, transition speeds
  (`SMOOTHING` is one reading). See hd-xfx.md "Not modelled".
- **Front-end music stereo width**: same mono level, ours has a side signal (stereo RMS `0.13`
  against the original's `0.072`). Not investigated.
- **Engine and ambience read half the original** (measured ratio 1.8 to 2.3). Candidates, none
  confirmed: the second voice of each pair, the ambience distance law, the engine's held `X`.
  The mixer's pan law is not the cause.
- **The per-craft distance factor is a fit** (`slot[+4] / 1024`, confidence 55). Find the store: a
  short at `+4` of every layer slot, slots `0x80` apart from word 2 of each `0x10`-byte instance
  at `*(*0x008b5064 + 0x18)`. `Ship_UpdateEngineCrossfade` does not write it.
- **Each layer is two voices**: one waveform from two start offsets 164 bytes apart at azimuth
  `+-30` (`+-70..90` on the noise layers). The port plays one. Which of the cue's five or six
  waveforms the original picks is unread.
- **`X` is held at 2.164**; reading the mean probe clearance needs a physics change.
- **Channels 1 and 2 are held at zero**: nothing that drives `ctrl[+8]`/`[+0xc]` was found.
- **Channel 3 runs in every mode.** The original skips it where the mode id is a set bit of
  `0x206040` (bits 6, 13, 14, 21; Zone is 6); the port has no map from those ids to its modes.
- **Layers with `+0x16 == 0`** keep a zero-volume voice in the original; the port releases it.
- The hardware float-gain writer (`+0x28`/`+0x2c` of a slot) behind `0x0062b738` is not located;
  `K` is measured, not derived.

## Next Steps

Capture rig: `scripts/rpcs3-hd-engine-audio-capture.py` (`--park`, `--probe`).

1. Play the pair: a second voice of the same waveform at the other azimuth, 164 bytes into the
   data, then re-measure the engine bus.
2. Data watchpoint on a layer slot's `+4` to name the distance writer and replace the fit.
3. Read the group each cue carries and move the other cues onto their buses.
