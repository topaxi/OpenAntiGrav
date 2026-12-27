---
status: ready-to-wire
titles: [all]
updated: 2026-12-27
summary: "Deck measured; HD recording misses Talon's pipelines, water/depth uncovered, phone unmeasured"
size: S (70)
difficulty: easy (70)
---

# The menus compile a race's shaders; a Deck and a phone are unmeasured

What landed: `docs/architecture/load-time.md`, "A race's shaders compile while the player is in the
menus".

## Open

The Deck is measured: `docs/architecture/load-time.md`, "A first race on a Steam Deck, with the menus
compiling ahead".

- **HD's `race_pipelines.tsv` misses 32 to 35 pipelines on Talon's Junction** (33 reversed; Vineta K,
  Metropia and `03_Track` miss 0). Cause not established; the file was last written before the lamp
  commits. Re-record with `scripts/record-race-pipelines.py`, check Talon's builds 0, and have
  `ahead_pipelines_ground_truth` race it too.
- **`water = "enhanced"` (40 pipelines) and `scenery_sort = "depth"` (8) are not covered** for Pulse;
  the player's Pure load also builds 56, cause not bisected.
- **`scene attachments` compiles outside the pass** (4.2 s of a cold Pure race, 1.6 s of Pulse).
- **HD's main menu has one second of p99 33 ms while the pass runs** (9 to 10 ms without).
- **2048's warm load is 3 to 7 % slower than 2026-12-02** on the Deck; not investigated.
- **Omega cold start on the Deck** is unmeasured.
- **Galaxy S21 with an empty driver cache.** Unmeasured. Ask the lead for the device first.

## Next Steps

1. Re-record HD and add Talon's Junction to the ground truth.
2. Cover the water and scenery-sort settings in the recording or in `recorded::Settings::apply`.
3. The phone, once the lead hands it over.
