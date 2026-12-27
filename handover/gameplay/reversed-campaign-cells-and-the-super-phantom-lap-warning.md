---
status: ready-to-wire
titles: [pulse, omega]
updated: 2026-12-27
summary: "Reversed campaign cells read the forward circuit's stats.xml, and an A+ race on Omega's 2048 circuits logs a lap warning that does not apply"
size: S (70)
difficulty: easy (65)
---

# Two small things left by the lap and record work

## Open

- **A reversed circuit's campaign cell reads the forward times.**
  `read_stats` in `crates/game/src/app/session/campaign_read.rs` reads
  `{location}\stats.xml` for every cell and never `stats_reversed.xml`.
  Whether any shipped cell shows a different number for it is unchecked. The
  race's own reading picks the right file
  (`crates/raceplay/src/load/track_stats.rs`).
- **A misleading warning at A+.** Omega's 2048 circuits take their lap count
  from the circuit's table (`docs/formats/omega-status.md`, "Laps."), which
  includes Super Phantom. `crates/raceplay/src/start.rs` still warns that the
  class "falls back to VENOM's" lap count before the table's count replaces it.
  Log line only.

## Next Steps

1. Read the reversed cell's file in `read_stats` and add a test over one.
2. Warn in `start.rs` only when no lap override was given.
