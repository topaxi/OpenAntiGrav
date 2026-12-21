---
status: re-first
titles: [hd, omega]
updated: 2026-12-21
summary: "HD/Fury Grid Selection's Confirm gate applies Pulse PSP's grid-points law unread on HD; the refusal sound is wired but untested"
size: S (30)
difficulty: medium (45)
---

# HD Grid Selection's Confirm gate is inherited from Pulse

A Fury grid now waits for its own points: `Grid Selection`'s cursor index is relative to the campaign's
eight grids, and the gate reads Fury's own tile (`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`,
the passage after the Fury `<Unlock>` rows; pinned by
`crates/game/tests/campaign_cursor_ground_truth/fury_grid.rs`). Omega carries the same fix.

## Open

- **HD's own Confirm gate is unread.** The predicate (`grid_points_met`) was recovered from Pulse PSP
  (`Unlock_GridPointsMet`, `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`) and is applied to HD
  and Omega with no HD confidence. Whether confirming a locked tile does nothing on HD, as measured on
  Pulse, is unmeasured too.
- **The refusal sound** a locked tile plays on Confirm reads the corrected index, but no test hears it.

## Next Steps

1. Find HD's `Grid Selection` Confirm handler in `/ps3-hdfury-eu` (from the screen's widget update, or
   the menu-sound post for a refused confirm) and compare its predicate with `Unlock_GridPointsMet`.
   Record the confidence on `race-campaign.md`.
2. On RPCS3, confirm a locked Fury tile on a fresh profile: does it do nothing, play a sound, or show the
   points box? One labelled frame and the sound.
3. A test that a locked tile's Confirm posts the refusal cue and a passed one does not.
