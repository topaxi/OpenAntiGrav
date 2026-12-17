---
status: re-first
titles: [pulse]
updated: 2026-12-17
summary: Pulse's Rewards screen shows the loyalty total and bar at once; the original counts and reveals them after the ticker
---

# Pulse's rewards show the loyalty at once

Seen in play on 2026-12-17: the loyalty on `EndRace Rewards` does not count up.

`docs/ui/endrace-screens.md` ("Also unchased") has the known half: the original sets the bar, its
background and `loyaltynum` visible only once the ticker (`RewardLoyaltyActive`) has finished,
while this build draws all three from the first frame.

## Open

- Whether and how the number and the bar count is unread. `EndRaceRewards_Update` (`0x088dd2b8`)
  writes both texts every tick (`docs/formats/endrace-screens.md`, "The loyalty award").
- The PS2 port's and Pure's own rewards screens are unchecked.

## Next Steps

1. Read the ticker's phases and the count in `EndRaceRewards_Update`.
2. Confirm on PPSSPP with frames a few ticks apart on a race that earns loyalty.
3. Wire it in `oag_ui_screens::endrace::draw` with a test on the tick the total appears.
