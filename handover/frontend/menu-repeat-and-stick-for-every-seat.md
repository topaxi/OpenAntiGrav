---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-01
summary: "Menu hold-repeat and stick navigation serve the first pad only; other seats' pads on a split screen get neither"
size: S (40)
difficulty: easy (50)
---

# Menu hold-repeat and stick navigation for every seat

2026-12-01, lane `menu-stick-repeat` (`docs/ui/menu-input.md`): a held d-pad repeats after 0.4 s, then every 0.12 s, and
the left stick steps menus past 0.5 deflection (0.35 release). It runs in `oag_input`'s `Controls::merge_players` for
the keyboard slot's pad only.

## Open

- A second, third or fourth seat's pad on a split-screen Ship Select (or any per-seat picker) gets no repeat and no stick
  navigation.
- HD's own repeat timing is unread (`hds-front-end-differs-from-the-original-in-eight-ranked.md`, the key repeat item).

## Next Steps

1. Run `oag_input::repeat` per seat where the session hands a pad to a per-seat picker (`session/picker/seat.rs`), with a
   test that seat 2's held direction repeats (about 1 h).
