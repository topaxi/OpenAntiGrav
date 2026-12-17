---
status: re-first
titles: [2048]
updated: 2026-12-17
summary: "2048: whether NGS ramps between commits, and the Quake's cost to the mix"
size: S (50)
difficulty: medium (50)
---

# 2048 weapon cue lists: what is left

[2048-audio.md](../../docs/formats/2048-audio.md) ("Weapon cues' voices") covers what landed: every list plays every voice it
keys, with the `0x1b` bends and `0x04` modulators
([handler-modulators.md](../../docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md)).

## Open

- **NGS between two commits** (every 512 frames): whether a level, pan or pitch step is ramped is unread. The
  port steps a modulator 120 times a second with no ramp, which a 27-semitone pitch sweep (`NGP_LEACH`) could show.
- **The Quake still costs the mix**: the group limiter (ceiling 0.85, chosen) holds each walked cue to one voice's level, but a Quake launch still keeps the master limiter under 0.7 gain for about 416 ms in a race (77 ms before the lane). A lower ceiling costs the cue's RMS. `ROCKEXPLWALL` adds to it under constant Rocket fire (frames under 0.5 gain 49,071 to 92,462 in 10 s).

## Next Steps

1. Read whether NGS ramps a level, pan or pitch step between two commits (512 frames).
2. Hear a Quake launch against the original and settle the group ceiling.
