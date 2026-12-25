---
status: blocked-maintainer
titles: [all]
updated: 2026-12-25
summary: "Pilot editor: a whole-pilot summary line (needs a cross-axis scale of our own) waits for a yes or no"
---

# The pilot editor could summarise a whole pilot

The AI PILOTS page lists, edits, saves (comments kept), creates, renames and deletes pilots, and
previews the selected axis in one line (`docs/architecture/menus.md`, "AI PILOTS: the axis
preview"; `oag_raceplay::pilots`).

## Open

- **A whole-pilot summary** ("this pilot brakes late and defends hard") is not built. It needs a
  low, middle and high scale across the axes, which the per-axis preview deliberately does not
  invent. Do we want it?
- **The delete `Confirm` panel does not measure its own wrapped message**
  (`crates/ui-screens/src/prompt.rs`). Nothing overlaps today; a translation long enough to fill the
  panel would.

## Next Steps

1. Ask whether the summary is wanted. If not, delete this thread.
