---
status: blocked-maintainer
titles: [all]
updated: 2026-12-26
summary: "Does craft contact still feel magnetic under weapon fire? Judge in play; re-measure the pathology run first"
---

# Craft-to-craft contact: does it still feel magnetic?

Reported from play 2026-09-07. Two causes are fixed: `oag_ai::Driver::social` now yields to an
alongside rival, and the pair resolver applies no yaw, as the original does not
([contact-response.md](../../docs/ghidra/functions/psp-pulse-usa/contact-response.md), "Live,
2026-09-10"). That is Pulse's and Pure's:
HD, 2048 and Omega turn a craft and throw it twice as hard, each by its own resolver (the three `craft-pair-contact.md` pages). Guard: `crates/raceplay/tests/craft_sticking_ground_truth.rs`.

## Open

- **The feel under weapon fire is unjudged**, and a play session is the discriminating check.
  Weapons-live numbers on 2026-09-10: overlapped pair-ticks 1,052, sustained (streak over 10)
  625, longest streak 107; the pathology was 1,756 total and 1,062 sustained.
- **The test's bound is weak.** `MAX_OVERLAPPED_PAIR_TICKS` was raised 1,300 to 2,000 when the
  Cannon's measured base speed made the field bunch, and both reference figures predate that.
- **Near-neutral pilot pairs can stay in light contact**: `defence - courtesy` gates the lean, so
  a neutral personality never yields. Closing it needs a personality-independent avoidance floor.

## Next Steps

1. Re-measure the pathology by reverting `Driver::social`'s `alongside`/`CONTACT_FLOOR` fix for
   one run, then reset the bound.
2. A play session with weapons live.
