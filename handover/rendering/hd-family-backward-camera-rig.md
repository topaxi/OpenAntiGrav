---
status: ready-to-wire
titles: [hd, omega, 2048]
updated: 2026-12-17
summary: "HD family look-back: own engine flame fills 2048's view, ReverseHUD markers do not draw on HD, neither compared to the original"
categories: [rendering]
---

# The HD family's look-back view

The rig is wired: `docs/ghidra/functions/psp-pulse-usa/look-back.md`, "The rig's per-title terms".

## Open

- **The own engine flame is in the look-back view on 2048** (same page, "Open"). Read what 2048's look-back
  branch hides (`0x811b2674`), then gate exactly that on `RaceView::hides_hull_of`.
- **HD draws no `ReverseHUD` markers**: `rear_markers` is filled, but the race's HUD layout has no
  `ReverseShipPos*` sprite (headless HD race, tick 500, two craft behind). Omega and 2048 not probed.
- The reverse-track flag the look-back HUD's "behind" test reads (Omega `*(hud+0x78)+0x54`):
  ours takes the forward case on every circuit.
- A frame of the running HD with TRIANGLE held, to compare the rig and the `ReverseHUD`
  markers' placement against ours (`--look-back` screenshots).

## Next Steps

1. Read the two nodes 2048's look-back branch clears.
2. Find why HD's layout lacks `HUD_reverse_view.xml`'s widgets (`oag_hud::reverse_view`).
