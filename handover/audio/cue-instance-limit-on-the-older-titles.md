---
status: ready-to-wire
titles: [pulse, pure, hd, omega, 2048]
updated: 2026-12-22
summary: "Pulse, Pure and HD: engine, ship, HUD and speech cues are still unlimited, and one-shots neither follow their emitter nor end out of range"
size: M (60)
difficulty: medium (65)
---

# A cue's instance limit and range on the older titles

The weapons bank is limited on every title with an `SBlk` bank; the law, the port and every address are on
[cue-instance-limit.md](../../docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md).

## Open

- **Engine, ship, HUD, speech and circuit cues are unlimited on Pulse, Pure and HD.** Several allow 1 or 2
  copies for a grid of 8, and the engine and crossfade paths start a voice at zero gain and raise it, which
  under this rule would be refused and stay silent. Walk each start path before opening it.
- **One-shots keep their start level on Pulse, Pure and HD**, where the original refreshes it, so a shot that
  has flown away still refuses a newcomer. Following the emitter (next item) closes it.
- **A one-shot that follows its source and ends out of range is wired on 2048 only.** Pulse (PSP, PS2), Pure and HD run
  the same routine; addresses on
  [emitter-range.md](../../docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md). HD authors its own ranges
  (stereo and surround pairs, gamma 1.5), Omega ships 2048's file, Pulse and Pure pass theirs per call site (unread).
- **Not confirmed live:** a refusal in PPSSPP (`0x0898f7d0` returning 0), recipe on the doc page.
- **Rivals' held loops:** a refused or cut rival `~SHIELD`, `~LEACHATTACH` or travel loop stays silent until
  it ends, even if that craft then comes close, including a rival's beam aimed at the player while another
  rival's holds Pulse's one copy.
- **Unread:** whether the older games re-request a held loop after a refusal; `TURBO` is raised on consecutive
  events in our race (hidden by its 1 copy), whether that re-raise is the original's is not checked.
- **Left open on 2048:** what becomes of the craft's main emitter (`ship+0x5580`) when a craft is gone; the player's own
  contact cues carry a one-sided angle of up to 31 degrees that ours does not play (which side is unread,
  [emitter-range.md](../../docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md), "The player's own
  contacts"), and the player's hit volume reads as truncated to 0 or 1 there, which needs one live read before
  it is wired (same section); the missile's explosion cues are silent in ours;
  doppler and low-pass over the distance.

## Next Steps

1. Walk the engine and ship start paths per title before opening their limits.
2. Omega and HD: give their `Title` an `EmitterRanges`; HD first needs its pairs and gamma in `emitter_radii`.
3. Pulse and Pure: read the range each call site writes, then the same.
