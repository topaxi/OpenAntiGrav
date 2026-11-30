---
status: re-first
titles: [2048]
updated: 2026-11-30
summary: "2048 Results table (FUN_810cd0b8 populate), result-line wording, XP and parade laps unread"
---

# 2048's end-race pages draw; Results' table, parade laps and the result wording are open

2026-10-06, lane `2048-endrace`. After a 2048 race the player now gets
`RaceSummary` then `ObjectiveSummary` (the disc's own widgets, the verdict's own
colours and words, the medal, a tick or cross), with pad, pointer, restart and
exit - **[docs/ui/endrace-2048.md](../../docs/ui/endrace-2048.md)** is the
account and
[the decompiled chain](../../docs/ghidra/functions/vita-2048-eu-v104/endrace-summary.md)
is the evidence. `oag_title::FrontEnd::endrace_style` is the new per-title axis
(`Pulse`, `Field`, `Touch`); `oag_game::endrace` dispatches on it.

**Not compared against an original frame**: no reference capture of 2048's post-race
exists and no Vita emulator was run; layout, colours and chain are the XML and the
decompile. The live frames were taken in a window larger than the Xvfb screen, so
the tile strip is clipped there; the `--menu-page` stills show it whole.

## Open

- **`Results`' table.** `<RaceResults>` is filled by native code
  (`FUN_810cd0b8` walks to it after `ObjectiveSummary`) that this lane did not
  decompile, so the third page is not drawn and the flow stops at the last page
  it has. Find who builds the rows, then draw them.
- **The result line's wording.** `RaceResultText`/`SpeedResultText` take the
  string at `event+0x250`, written by game-mode code not traced. This build
  words a place, a time (`M:SS.CC`), a zone count or a kill count: **chosen**.
- **XP and rank**: landed (`docs/ui/endrace-2048.md`). Open: what arms the count at the start
  (`+0xe8`), and the pass bonus on first-earn only (`docs/ghidra/functions/vita-2048-eu-v104/xp-award.md`).
- **A launch off the campaign map refused before any load** (`follow_launch`'s
  error, a tier cell this build cannot race) lands on this build's menus, not the
  map (`docs/ui/endrace-2048.md`, "Back to the campaign map").
- **The HD and Fury tier maps draw no focus mark** under the cursor.
- **`ParadeLaps`** (a free camera over the finished race) is not built, so its tile
  is not drawn.
- **The idle timer** `FUN_810cd0b8` runs when a flow has two or more pages (`10.0` s
  then `KillGameVita`) reads like an auto-leave; not watched, not implemented.
- **`EndRaceTipsScreen`/`SkipRaceConfirm`** are authored and unreached from this
  chain.
- **Omega** ships the same `EndRace_Definition.xml` byte-for-byte as
  `vita/vita_EndRace_Definition.xml` and nothing reaches it. If Omega races its
  2048 events, give it `Touch` style and a `.gnf` texture spelling in
  `oag_game::endrace::touch::load`.

## Next Steps

1. Decompile the `Results` populate (xref `EndRace Results`-shaped strings near
   `0x81465e40`, `EndRaceResults_Screen.cpp`'s neighbours) and draw its table
   under `ObjectiveSummary`. About an afternoon.
2. Trace `event+0x250`'s writer and replace the chosen wording.
