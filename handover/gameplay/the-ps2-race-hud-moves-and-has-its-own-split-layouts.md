---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "The PS2 race HUD shifts as a whole while racing (writer unread), and its own split-screen layouts are unused"
---

# The PS2's race HUD moves, and has split-screen layouts of its own

Place, size and outline of the PS2's race text are wired. Evidence:
[hud-text.md](../../docs/ghidra/functions/ps2-pulse-eu/hud-text.md), "Not read, not wired".

## Open

- The HUD screen's own position (`+0x3c`/`+0x40`) is (2.90, -6.58) in the Zone state and the picture
  has the HUD about 17 units right and 5 up. Ours holds it still.
- The split screen's layouts are on the disc and unused; ours draws `SplitHud_Pulse.toml`. By their
  offsets (which seat gets which number is not read, `FUN_00147040` writes it):

  | File | Half | Offset |
  | --- | --- | --- |
  | `Arcade_HUD1.xml` | top | `OffsetY` 12 |
  | `Arcade_HUD2.xml` | bottom | `OffsetY` 239 |
  | `Arcade_HUD3.xml` | left | `OffsetX` 23 |
  | `Arcade_HUD4.xml` | right | `OffsetX` 340 |
- The track panel at a race's start and the demo's text take none of the text laws on the PS2.

## Next Steps

1. PCSX2, state `zone-talons-white-assegai-z5`: a write watchpoint on the HUD screen's `+0x3c`
   (`0x0069c9fc` in that state), then read the writer. Check the PSP for the same law.
2. Split layouts: `oag_title::hud::SplitLayouts` already carries both cuts for HD. The PS2 ships
   Arcade's only, so its Eliminator pair needs a decision.
