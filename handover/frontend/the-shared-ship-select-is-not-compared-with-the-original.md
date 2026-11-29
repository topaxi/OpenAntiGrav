---
status: measure
titles: [pulse]
difficulty: medium (40)
updated: 2026-11-30
summary: "The PS2 shared Ship Select's hull placement has no capture of the original to compare with"
size: S (30)
---

# The shared Ship Select has not been compared with the original

Both halves draw their own hull at the `Info0`/`Info1` pose the team's `screen.xml` authors
(`docs/ui/selection-screens.md`, "The split screen's Team Selection"). The pose and the state
choice are read off the disc and the executable; no frame of the original's split screen has
been taken.

## Open

- Where the original's hulls land on the two-player page, at what size.
- Auricom's nose crosses the top of the second half's `12 / 12` counter here at some sway
  phases. Whether the original does the same, or draws the counter over the craft, is not known.

## Next Steps

1. PCSX2 with two pads: reach `Team SelectionSplit`, screenshot both halves on Assegai and on
   Auricom, and compare with `--drive` frames of ours
   (`crates/game/tests/drive_ground_truth/screens.rs` has the route).
