---
status: re-first
titles: [pulse]
updated: 2026-12-01
summary: "Pulse PSP's held pickup carries a faint 3 px glow on a bright sky that ours does not draw; mechanism unread"
---

# Pulse's held pickup has a faint glow ours does not draw

## Open

- With a Rocket held on Platinum Rush White's grid, the original's frame less the empty-slot control has up to 19 levels of
  pink just outside the hexagon (two boots); a held Turbo on Talon's Junction shows at most 5. Ours draws none. It does
  not move the box at threshold 24 or the glyph
  ([pickups.md](../../docs/gameplay/pickups.md#pulse-hd-2048-and-omega-against-the-original-2026-12-01-hud-pickup-pairs)).
  Whether it is the original's bloom reading the HUD, or the HUD drawn before a glow pass, is unread.

## Next Steps

1. A GE dump of a held-pickup frame (`scripts/psp-ge-dump.py`): where the hexagon draws relative to the glow passes, and
   what its alpha writes.
