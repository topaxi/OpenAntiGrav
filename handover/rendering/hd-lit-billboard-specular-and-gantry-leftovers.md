---
status: ready-to-wire
titles: [hd, pulse]
updated: 2026-12-25
summary: "HD advert cards are unlit and wired; whether Pulse's advert cards are unlit is unread"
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

- Pulse's `Adverts::adverts_unlit` (`false`, unread).

## Next Steps

1. Read the advert card passes of a Pulse GE dump for a light term, then set the field.
