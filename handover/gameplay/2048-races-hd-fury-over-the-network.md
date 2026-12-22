---
status: blocked-maintainer
titles: [2048, hd]
updated: 2026-12-22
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

## Settled (2026-12-22)

[cross-play.md](../../docs/gameplay/cross-play.md) holds the census and the reading of the originals:

- Each side **cannot** race from its own copy: collision, spline, pads and muzzles differ bit for bit. Under
  agreed rules the two start equal at tick 0 (the join check passes) and part at tick 1; natively, with each
  title's rules, the tick-0 hashes differ and the join is refused.
- Handling is identical; 2048's unsuffixed weapon tables equal HD's for the four HD classes.
- 2048's cross-play offers Single Race, Tournament, Eliminator and Zone Battle (the last two only with the
  Fury pack), classes D to A, and appears to select the HD content set.

## Open

- **Nothing here allows it.** `discovery::differs` (`crates/net/src/discovery.rs`) answers `OtherTitle` when
  the title or the platform differs, and a lobby `Edition` and a room each name one title
  (`crates/net/src/wire/online.rs`). LAN and online are both affected.
- **Decision needed: which title's rules a mixed room races.** Recommendation: HD's (what 2048's cross-play
  appears to select).
- **Decision needed: how a client whose circuit data differs stays in step.** The client re-runs the server's
  inputs on its own copy and receives no craft state (`crates/net/src/client.rs`), so it needs either a state
  message and a client path that adopts it, or the server's data.
- **Engine differences found, not fixed:** the 2048 title reads `WeaponStats_Race_2048.xml` and
  `_Elimination_2048.xml` for HD-lineage races where the original indexes the unsuffixed pair, and it reads no
  Zone or Zone Battle table from `hdships`.
- **Unread:** the cross-play track grid's circuit list, the grid size, `CrossPlayVITA`'s reader in HD 2.51.

## Next Steps

1. **Decide** the two points above in an ADR.
2. **Wire:** a compatibility rule beside `differs` for this pair (2048 needs the packs mounted), the room and
   browser rows, the state path, and a loopback test with one HD and one 2048 client.
3. **Separately:** the 2048 title's table choice for HD-lineage races (small, ready once its single-player
   selector is confirmed live in Vita3K).
