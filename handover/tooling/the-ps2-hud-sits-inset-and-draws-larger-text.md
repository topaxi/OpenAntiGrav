---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "The original's PS2 race HUD sits inset and draws larger, heavier-outlined text than ours; neither law read"
---

# The original's PS2 HUD sits inset and draws larger text than ours

Evidence and numbers: [compare-page.md](../../docs/tools/compare-page.md#pulse-ps2-the-race-pictures-are-widened-by-1514-2026-12-25).

## Open

- Side columns about 16 virtual units further in than the PS2 disc's `Arcade_HUD.xml` says.
- Text about 1.1x ours (scale 0.6 texts 1.25x to 1.4x), with a much heavier dark outline. A player sees it.

## Next Steps

1. Read the PS2 HUD's text scale, outline and widescreen anchoring in `SCES_547.48` before changing any HUD number.
