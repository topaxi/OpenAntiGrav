---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Recapture zone-talons-white-z5 (its frame is 4:3 projected); PS2 HUD sits inset and draws larger text than ours, law unread"
---

# The PS2 Zone pair is drawn 4:3, and the original's PS2 HUD sits inset with larger text

Evidence and numbers: [compare-page.md](../../docs/tools/compare-page.md#pulse-ps2-the-race-pictures-are-widened-by-1514-2026-12-25).

## Open

- `zone-talons-white-z5`'s `theirs.png` is in the 4:3 projection although its state reads 16:9.
- The original's PS2 race HUD: side columns about 16 virtual units further in than `Arcade_HUD.xml` says, text about 1.1x
  (scale 0.6 texts 1.25x to 1.4x). Neither law is read; ours draws the disc's numbers.

## Next Steps

1. Recapture the Zone pair from a state that already has `Aspect Ratio` on 16:9 (PCSX2 needed); `ps2_race_picture` refuses a
   grab that is not `1820x1024`, so a repeat of the 4:3 frame is refused.
2. Read the PS2 HUD's text scale and widescreen anchoring in `SCES_547.48` before changing any HUD number.
