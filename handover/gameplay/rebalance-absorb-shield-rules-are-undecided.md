---
status: blocked-maintainer
titles: [pulse]
updated: 2026-11-29
summary: "oag.rebalance: whether the absorb Shield favours leech beams, and whether a started Cannon or drop can be absorbed"
categories: [gameplay]
---

# Rebalance: absorb Shield rules are undecided

2026-11-28/29, the maintainer, playing Pulse Eliminator with `oag.rebalance` (leech beam
`damage` 0.2, `active_time` 5, `slowShipFactor` 0.6; Shield `time` 2.5).

## What exists

- In Eliminator the Shield pickup has zero pad odds on Pulse and on HD/Fury; the only shield is
  the one an absorb raises: `Ship_AbsorbHeldPickup` fires `Shield_Fire` for any held weapon
  (`docs/gameplay/race-modes.md`, "No energy from an absorb", confidence 80; HD inherits it, its
  own code unread). Its length is the table's Shield `time`: Pulse 1 s, HD/Fury 2.5 s. Rebalance's
  2.5 s matches HD.
- `Race::eliminator_absorb` (`crates/raceplay/src/eliminator.rs`) takes whatever is held and sets
  the full `time`. A Cannon stays held while `cannon_rounds > 0` and a Mine or Bomb while
  `is_dropping()`, so a player can fire 29 of 30 rounds and absorb the last into a full Shield.
  Whether the original allows absorbing a started Cannon or drop is unread.
- Opponents never absorb in Eliminator; the Shield only helps the player.

## Open (maintainer to choose)

1. **Leech-specific Shield**, two readings:
   - (a) absorbing a held leech beam gives 2.5 s, anything else the disc's 1 s;
   - (b) any absorb gives a Shield that holds 2.5 s against leech beams, 1 s against the rest.
   The lead recommended (b). Both are our own rules, not HD's.
2. **Absorbing a started Cannon or drop:** (a) refused until used up, or (b) Shield scaled by what
   is left (rounds over 30). Read the original's absorb on a started Cannon first, so the rule is
   labelled correctly.
3. Either needs `[weapon-stats]` (ADR-0102) extended with named rules of ours beyond the disc's
   attributes, e.g. `leach_time`. One sonnet lane, about half a day (confidence 45).

## Next Steps

1. The maintainer picks a reading for 1 and 2 (or keeps Rebalance as HD does it).
2. Then queue the lane above.
