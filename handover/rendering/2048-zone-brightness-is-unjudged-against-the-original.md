---
status: measure
titles: [2048]
updated: 2026-12-22
summary: "2048 Zone fins and cubes follow read laws; no native Zone event loads in Vita3K, so no original frame judges their brightness"
size: S (30)
difficulty: hard (50)
---

# 2048 Zone brightness is unjudged against the original

2048's Zone fins rise by the read law (`zoneFinDisplaceParams`), and the cubes draw the `ZoneMode2048`
program, sun included (`docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`). In our frames the fins
flare into tall white streaks across the buildings on Tower. The cubes are bright saturated blocks, near
white in places. No original 2048 Zone frame has been compared with either.

## Open

- **No original frame.** A native Zone event has not been seen racing in Vita3K
  (`docs/rendering/2048-zone-composite.md`, "Reaching a native Zone event in Vita3K"). An HD Campaign cell
  renamed to a 2048 circuit draws the race model, which has no cubes or fins.
- Omega: the fin and cube programs are unread there beyond their inputs.

## Next Steps

1. Get a native Zone event to load: find why the load stops at 56 % on the `_Profile.xml` read (the Metro
   Park stall too), or reach a Zone event by playing the base campaign far enough to open one.
2. Then grab a wave and a still moment and compare by box means. If ours is brighter, audit the bloom and
   the fin material's blend before touching a law (a fitted gain is not a fix).
