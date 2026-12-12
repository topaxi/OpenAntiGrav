---
status: needs-re
titles: [2048]
updated: 2026-12-12
summary: "2048 menu walk: FE_ADHOC and the end-page strip landed; left: the map mode tap's fade-in gate (needs the +0x170 rate read)"
size: S (20)
difficulty: easy (30)
---

# 2048 menu walk: what is left

Walk and fixes: `docs/formats/2048-frontend.md`, "Menu walk". Test:
`crates/game/tests/vita_2048_menu_walk_ground_truth.rs`.

## Open

- The map's mode tap fade-in gate: live once `item+0x170` of `TouchHomeButton` reaches 3.0
  (`0x810fb68c`). Read the per-frame increment in that function with Ghidra (needs the GUI bridge or
  `analyzeHeadless`; neither was up), then gate `MODE_RECT` and the home square on
  `on_screen_for * rate >= 3.0` in `campaign_map.rs`. Not wired: the multiplayer redirect and the
  badge strip's `ProfileRedirect`.
- A screen entered by Back starts on its first tile: unmeasurable (the original has no pad focus).
