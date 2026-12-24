# Omega's 2048 event page: the `RaceSummary` widget

Program `/omega/eboot-ps4-omega-eu-v107.bin` (x86-64), **2026-12-24**, decompile and vtable reads
only: no live run, so nothing here is above 80. What the screen shows from it:
[endrace-screens.md](../../../ui/endrace-screens.md), "Omega's 2048 event page".

| Address | Name | Conf | Evidence |
| --- | --- | --- | --- |
| `0x014c6fe0` | `RaceSummary_Construct` | 80 | installs vtable `0x01987990`, whose type predicate `FUN_014c72f0` is the one `0x01557230` searches its children with; sets `+0x178 = 1` (count animation armed) and `+0x22 = 5.0` |
| `0x014c52e0` | `RaceSummary_Enter` | 75 | vtable `+0x58`; reads the event pointer `DAT_01ea7bc0` and writes `RaceSummaryTitle`, `RaceResultText`, `PostRaceMedalText*`, the medal's `U`, the XP fields and the block visibility, all by the XML's widget names |
| `0x014c49b0` | `RaceSummary_Update` | 75 | vtable `+0x18`; the XP counters, the two-face timer, the rank flip and `TotalXPFill`'s width |
| `0x014c7300` | `RaceSummary_SplitMedalCaption` | 75 | writes `PostRaceMedalText` for a caption of one word, `Text1`/`Text2` for two |
| `0x01557230` | `EndRace_SetupResults` | 70 | shows `2048Items` and the `RaceSummary` child for an event pointer, else `HDFuryItems`; fills `RankingBlock` only online; its three group lookups are by string |

Not renamed: `FUN_014c6f20` (vtable `+0x60`, clears `+0x178` so a re-opened page shows final
values, confidence 65) and the writer of `DAT_01ea7bc0`/event `+0x30c` (unread).

## `RaceSummary_Enter`

- Mode at event `+0x21c`: `0` zone, `1` combat, `3` time trial (speed lap when `+0x214 == 0`), `4`
  Detonator-like (no medal, a race time in the message). Title:
  `FE_END_{ZONE,COMBAT,TIMETRIAL,SPEED_LAP}_SUMMARY`, else `FE_ENDRACE_SUMMARY`.
- Elite met: `FE_ELITE_PASS`, voice `RACE_Elite_pass` unless `flags & 0x20`; passed: `FE_PASS`,
  `RACE_Pass`; else `FE_FAIL`. The medal cell's `U` (`+0x13c`) is `256.0` for a pass, `512.0` for
  elite, `0` for a fail, `V` 0.
- A speed lap that did not pass hides the medal, the bonus box and the result box; a speed lap
  writes no `RaceResultText`.
- `PassBonusXPBox` shows only when the new medal differs from the stored one (an improvement);
  `PassBonusXPText`, the label, is never toggled.
- XP: `+0x164` race XP total (event `+0x298`), `+0x158` pass bonus, `+0x15c` total less bonus,
  `+0x168` profile total (`DAT_020ea398+0x4dc`), `+0x16c` profile total less race XP.
- The multiplayer path (`flags & 4`) writes `Multiplayer_Message_*` and was not read further.

## `RaceSummary_Update`

The XP counter climbs at 200 a second to the total less the bonus, `RaceTotalXPNum` at 200 a second
from the bonus to the total, `TotalXPNum` at 8000 a second from the pre-race total. Once counted,
`eventxp_block` shows for 3 s, then `totalxp_block` for 3 s, repeating; a tap on the block snaps
the counts. A rank-up flips `RankItem` for 1.25 s: `f = (cos(3.2 pi t) + 1) / 2`, width
`int(96 f)`, `x` offset `int(48 (1 - f))`, `RankText` scale `0.65 f` (it stays 0.65 afterwards) and
empty from 0.3125 s to 0.9375 s. `TotalXPFill` is `int(73 fraction)` wide, 72 when that rounds to
73 short of full, at least 1.
