---
status: ready-to-wire
titles: [pulse, pure, hd, omega, 2048]
updated: 2026-12-16
summary: "Pulse, Pure and HD banks limit how many copies of a cue sound; 2048 obeys it, they do not. Same for a one-shot ending out of range"
size: M (60)
difficulty: medium (65)
---

# A cue's instance limit on the older titles

2048 is wired; the law and every address are on
[cue-instance-limit.md](../../docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md).

## Open

- **Pulse (PSP, PS2), Pure and HD carry limits and do not obey them.** Their rule differs: the quietest copy is
  cut only for a louder newcomer, otherwise the start is refused. `CopyLimit` needs that comparison, and
  `crates/sound/src/sfx/copies.rs` is gated on `Bank::is_hashed`.
- **Engine and circuit cues first need a look**: several allow 1 or 2 copies for a grid of 8, and the engine and
  crossfade paths start a voice at zero gain and raise it, which under this rule would be refused and stay silent.
- **A one-shot that follows its source and ends out of range is wired on 2048 only.** Pulse (PSP, PS2), Pure and HD run
  the same routine; addresses on
  [emitter-range.md](../../docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md). HD authors its own ranges
  (stereo and surround pairs, gamma 1.5), Omega ships 2048's file, Pulse and Pure pass theirs per call site (unread).
- **Left open on 2048:** what becomes of the craft's main emitter (`ship+0x5580`) when a craft is gone; the player's own
  contact cues carry a one-sided angle of up to 31 degrees that ours does not play (which side is unread,
  [emitter-range.md](../../docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md), "The player's own
  contacts"), and the player's hit volume reads as truncated to 0 or 1 there, which needs one live read before
  it is wired (same section); the missile's explosion cues are silent in ours;
  doppler and low-pass over the distance.

## Next Steps

1. Add the louder-than comparison to `CopyLimit`, open the gate for the weapon banks, and confirm a refusal in
   PPSSPP (`0x0898f7d0` returning 0 on a third Rocket).
2. Walk the engine paths per title before opening the gate for the ship banks.
3. Omega and HD: give their `Title` an `EmitterRanges`; HD first needs its pairs and gamma in `emitter_radii`.
4. Pulse and Pure: read the range each call site writes, then the same.
