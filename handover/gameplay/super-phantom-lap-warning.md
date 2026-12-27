---
status: ready-to-wire
titles: [omega]
updated: 2026-12-27
summary: "An A+ race on Omega's 2048 circuits logs a lap warning that does not apply"
size: XS (70)
difficulty: easy (65)
---

# One small thing left by the lap and record work

## Open

- **A misleading warning at A+.** Omega's 2048 circuits take their lap count
  from the circuit's table (`docs/formats/omega-status.md`, "Laps."), which
  includes Super Phantom. `crates/raceplay/src/start.rs` still warns that the
  class "falls back to VENOM's" lap count before the table's count replaces it.
  Log line only.

## Next Steps

1. Warn in `start.rs` only when no lap override was given.
