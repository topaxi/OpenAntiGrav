---
status: ready-to-wire
titles: [pulse, pure, hd, 2048]
updated: 2026-12-16
summary: "Pulse, Pure and HD banks limit how many copies of a cue sound; 2048 obeys it, they do not. 2048 also ends a one-shot out of range"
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
- **2048 ends a one-shot when its emitter leaves hearing range** (outer 300, default 200). The port rings it
  out at its starting gain and pan and hears rockets and missiles to 600.

## Next Steps

1. Add the louder-than comparison to `CopyLimit`, open the gate for the weapon banks, and confirm a refusal in
   PPSSPP (`0x0898f7d0` returning 0 on a third Rocket).
2. Walk the engine paths per title before opening the gate for the ship banks.
3. Read who passes each radius of `0x81521af8`, then follow 2048's one-shots with their emitter.
