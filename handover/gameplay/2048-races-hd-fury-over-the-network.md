---
status: re-first
titles: [2048, hd]
updated: 2026-12-21
summary: "Requirement: 2048 with the HD/Fury DLC joins network races with HD/Fury players, as the originals did; today rooms match one title only"
categories: [gameplay, frontend]
---

# 2048 with the HD/Fury DLC races HD/Fury over the network

**Requirement (decided 2026-12-21):** in network play, a 2048 player who has the HD and Fury DLC packs can
race players on Wipeout HD/Fury, as the originals could.

**The originals have it.** 2048's front end authors a `FE_CROSSPLAY` tile on `GameModeChoice`
([menus.md](../../docs/architecture/menus.md), the main menu table), its track and class picker is the
cross-play lobby vote ([race-setup.md](../../docs/formats/race-setup.md)), and HD Fury's patch 2.51 is
listed as adding cross-play with 2048 ([patches.md](../../docs/formats/patches.md)).

## Open

- **Nothing here allows it.** `discovery::differs` (`crates/net/src/discovery.rs`) answers `OtherTitle` when
  the title or the platform differs, and a lobby `Edition` and a room each name one title
  (`crates/net/src/wire/online.rs`). LAN and online are both affected.
- **Whose rules the shared race runs is undecided.** Every machine must simulate the same race. Across discs,
  ours takes weapons and flight from the craft's title
  ([ADR-0112](../../docs/architecture/adr/0112-a-cross-disc-race-takes-its-weapons-from-the-crafts-title.md),
  [ADR-0113](../../docs/architecture/adr/0113-a-cross-disc-race-flies-its-craft-by-the-crafts-title.md)).
  What the originals did in cross-play (handling, weapon tables, grid size, modes) is unread.
- **What both sides must hold is unmeasured.** The DLC re-ships HD/Fury circuits in 2048's container. Whether
  its collision, spline, pads, handling and weapon tables give the same simulation as HD's own files decides
  whether each side can race from its own copy.
- **Which circuits, craft, classes and modes** the original offered in cross-play is unread.

## Next Steps

1. **Read:** 2048's cross-play lobby (what `FE_CROSSPLAY` opens, its circuit, class and mode lists, and which
   rule set it loads), and HD 2.51's side of it.
2. **Census:** compare each simulation input of the DLC circuits and craft with HD/Fury's own: collision,
   spline, pads, handling, weapon tables. List what differs.
3. **Decide** in an ADR which title's rules a mixed room races, and how a room says which titles may join.
4. **Wire:** a compatibility rule beside `differs` for this pair (2048 needs the packs mounted), the room and
   browser rows, and a loopback test with one HD and one 2048 client whose state hashes agree.
