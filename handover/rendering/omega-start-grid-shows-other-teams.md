---
status: parked
titles: [omega]
updated: 2026-12-26
summary: "Our Omega opponents stand in other start slots than the original's, by team, in every race pair; the order law is unread"
categories: [rendering, gameplay]
difficulty: medium (40)
---

# Omega's opponents stand in other start slots than the original's

Seen in the comparison pairs under `omega/` once the poses matched
([grid-layout.md](../../docs/ghidra/functions/ps4-omega-eu/grid-layout.md)). At the Amphiseum and
Modesto Heights the craft on the player's left is yellow and orange in the original and dark green
in ours; the craft straight ahead differs too. The slots themselves agree.

## Open

- Which team goes into which slot in the original is not read. Either the order comes from the
  roster file or it is shuffled per race, and then no pair can match without the original's order.
- The Racebox race the pairs use may order craft differently from a campaign event.

## Next Steps

1. Start the same race three times in the original and note the teams per slot: same or shuffled.
2. Same each time: read the order's source. Shuffled: give the pair script the original's order,
   read from its live racer rows (`scripts/wipeout-pc-omega-pair.py` reads one row already).
