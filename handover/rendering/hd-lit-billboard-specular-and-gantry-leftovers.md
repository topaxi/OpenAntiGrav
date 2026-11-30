---
status: ready-to-wire
titles: [hd, pulse]
updated: 2026-11-30
summary: "HD cards are unlit and wired; open: the finish capture, Pulse's final-lap and unlit checks, the Campaign slot 7 advert"
categories: [rendering]
difficulty: medium (30)
---

# HD and Pulse advert cards: the leftovers

2026-10-18, `gantry-hd-alpha`, `gantry-finish`, `hd-cards-unlit`. Every HD card (slots 2, 3, 5, 7, 8)
is drawn unlit (`Adverts::adverts_unlit`; `docs/rendering/start-gantry.md`, "every card is unlit").
The no-dot-product specular rule is on
[rcsmaterial.md](../../docs/formats/rcsmaterial.md), and the Omega card route is on
`docs/rendering/start-gantry.md`, "Omega and 2048".

## Open

- **The finish.** Static reading says the flag persists; there is no RPCS3 capture (the lap counter
  cannot be forced, the branch `lap == 0` wins). A real three-lap finish on RPCS3 would settle it.
- Pulse's `JonsFinalLap:Final_Lap` against the PPSSPP software renderer, and Pulse's
  `Adverts::adverts_unlit` (`false`, unread).
- The advert slots on the posts: Campaign slot 7 is `Blitzed_board.vex` in the original and `fx350`
  in ours.

## Next Steps

1. Capture a three-lap finish on RPCS3.
