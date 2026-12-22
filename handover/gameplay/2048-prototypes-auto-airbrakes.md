---
status: measure
titles: [2048, omega]
updated: 2026-12-22
summary: "All five 2048 prototypes are drawn; some runs still end unfinished, and two original-behaviour reads are open"
size: S (50)
difficulty: medium (40)
categories: [gameplay]
---

# Our AI on 2048's prototypes

## Open

- **Unfinished runs.** Piranha's: `Modesto_Heights` and `arena` seed 2 at VENOM, `sol` seed 0 at FLASH and
  `subway` seed 0 at RAPIER ([AI](../../docs/gameplay/ai.md), "A craft that turns on its airbrakes").
  AG Systems' sticks in four of 52 VENOM runs (`square`, `tower`, `cathedral`, `altima`), cause unknown.
- The speed plan's own simulation shifts but never lifts this craft (`Course::tick` sets the throttle
  itself), so its adapted plan is learned for a slightly different craft. The boards measure the race.
- Why `cathedral` samples 1033 to 1100 stop the Piranha prototype dead, and whether the FLASH `sol` and
  RAPIER `subway` runs above are new with the lift, are not checked.
- One lone Chenghou variant froze at one position at speed, not explained.
- The Feisar and Auricom prototypes finish but usually place last (6.4 and 6.7 of 7 at VENOM); not tuned.
- On `sol` the Feisar, Qirex and Auricom craft `1` do not finish either (about 160 respawns): the driver's
  problem there, not the prototypes'.
- **Unread:** the update rate of 2048's race, which sets how far its airbrake hunts around `10`, and
  whether `auto_thrust` really stalls every start there (65, inferred; it does here). The
  [page's](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md) "Unread" has the live
  recipe for the first; for the second, read `craft+0x58e0` (the launch grade, `1` is a stall) a second
  after the start with Piranha's prototype.

## Next Steps

1. Trace AG Systems' four stuck runs (`ai_2048_prototype_board`, `OAG_PROTO=AG_Systems2048`).
2. Read the two unread values above on the original.
