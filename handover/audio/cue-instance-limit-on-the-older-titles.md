---
status: ready-to-wire
titles: [pulse, pure, hd, omega, 2048]
updated: 2026-12-22
summary: "Pulse, Pure, HD: engine, ship, HUD, speech cues unlimited; Pulse and Pure one-shots neither follow their emitter nor end out of range"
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
- **One-shots keep their start level on Pulse and Pure**, where the original refreshes it, so a shot that
  has flown away still refuses a newcomer. Following the emitter (next item) closes it.
- **A one-shot that follows its source and ends out of range is wired on 2048 and HD/Fury.** Pulse (PSP, PS2) and
  Pure run the same routine and pass their ranges per call site (unread); Omega ships 2048's file and its cue-to-row
  mapping (Wwise update) is unread. Addresses on
  [emitter-range.md](../../docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md).
- **HD's ranges, open:** a live read of the 33 slot pairs (the loader's name list is short, so slots from 14 on
  read another row than their name). Recipe: boot HD EU in RPCS3 into any race, break or read after
  `AudioConfig_Load` (`0x0030d0b0`), take the table base from TOC `0x8ad4d8 + 0x7afc` (`r14` in the loader),
  read 33 x (`f32` inner, `f32` outer); slot 27 must read 30/450, slot 24 25/150, slot 15 55/400. split screen judges from one
  camera, and a second seat's `SPEEDUPPAD` is not exempt from the limit; rivals' `SPEEDUPPAD` deepens the race mix's limiter (0.725 to 0.504) even with its 3-copy limit applied; the
  original's group volumes and master compressor are not applied to these cues; the unread emitters and the occlusion factor, listed on
  [the HD page](../../docs/ghidra/functions/ps3-hdfury-eu/emitter-range.md).
- **Not confirmed live:** a refusal in PPSSPP (`0x0898f7d0` returning 0), recipe on the doc page.
- **Rivals' held loops:** a refused or cut rival `~SHIELD`, `~LEACHATTACH` or travel loop stays silent until
  it ends, even if that craft then comes close, A beam on the player is left out of the
  count (our choice).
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
2. Omega: give its `Title` an `EmitterRanges` once its cue-to-row mapping is read.
3. Pulse and Pure: read the range each call site writes, then the same.
