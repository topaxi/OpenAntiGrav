---
status: blocked-maintainer
titles: [pulse]
difficulty: easy (75)
updated: 2026-12-01
summary: "Shared Ship Select hold buttons are wired by the Back button; confirm PSP original (circle) taking HD's rule"
size: XS (75)
---

# The shared Ship Select's buttons on a confirmed half

Wired 2026-12-01 by the button Back is on (`docs/ui/selection-screens.md`, "A confirmed half" and "HD's and
Omega's split Ship Select, measured"; `seat::HeldHalf`).

## Open

- Pulse PSP's own back button is the circle, so under `controls.menu_back = original` the PSP's borrowed shared
  page takes the circle rule (derived from HD), while the PS2 takes the measured triangle rule. The rule as
  first worded read "Pulse behaves like triangle", which would give the PSP the PS2 rule instead.
- The circle column is derived from HD's two screens, not measured on a shared page (none exists).

## Next Steps

1. Maintainer's call on the PSP under `original`. To give it the PS2 rule: `HeldHalf::of` takes the pressing too,
   and `split_ship.rs`'s PSP case takes `TRIANGLE_BACK` with the triangle swapped for the circle as Back.
