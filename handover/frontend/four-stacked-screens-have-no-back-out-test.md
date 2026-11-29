---
status: ready-to-wire
titles: [all]
updated: 2026-11-29
summary: "Menu screens on the activity stack (ADR-0104): four flows still have no in-and-out BACK test"
categories: [frontend]
---

# Four stacked screens have no back-out test

2026-11-29, lane `menu-screens-on-stack`. Every menu screen is now a `Stage::Screen` on the
ADR-0099 activity stack and BACK pops it
([ADR-0104](../../docs/architecture/adr/0104-menu-screens-are-entries-on-the-activity-stack.md)). Seven
screens got an in-and-out test in `crates/game/tests/drive_ground_truth/screens.rs` (pad BACK,
then a right click or the footer BACK hint, each red when its pop is removed).

## Open

These flows have none:

1. **PS2 shared Ship Select** (the second seat's half of the picker, Pulse PS2 split screen): needs
   a `--players 2` drive on Pulse PS2. About 1 hour; the cheapest.
2. **The online room screen's BACK**: only partly walked by `net_hosted`.
3. **HD's Campaign Selection BACK.**
4. **Removing the LAN screen while another screen sits over it.**

## Next Steps

1. One sonnet lane adding the four tests to `drive_ground_truth/screens.rs`, each with its
   break-it (remove the pop, the test goes red). About half a day, confidence 55.
