# 2048's Profile screen: the statistics panel

2026-12-24, lane `profile-2048`. Ghidra `/2048/eboot-vita-2048-eu-v104.elf`. Static reading,
checked against the original's own frame (the compare page's `2048/gap-profile`, Vita3K,
960x544, a new profile). `<ProfileTouchMain x="68" y="94">` and `<ProfileTouchStats x="68" y="95">`
in `Profile_Definition.xml` (v1.04 copy) are native items
(`Frontend/Items/ProfileTouchMain_Item.cpp`).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x810c8286` | `ProfileTouchMain_Draw` | 84 |
| `0x810c80d4` | `ProfileTouchMain_Enter` | 80 |
| `0x810c9366` | `ProfileTouchMain_Update` | 80 |
| `0x810ca2da` | `ProfileTouchStats_Draw` | 75 |
| `0x810ca0ca` | `ProfileTouchStats_DrawTile` | 70 |

Evidence: `Update`, `Draw` and `Enter` are slots `0x8150db4c`, `0x8150db5c` and `0x8150db6c` of
one vtable (base `0x8150db40`) whose slot `0x8150db78` (`0x813cd3b0`) references
`ProfileTouchMain_Item.cpp`. `ProfileTouchStats_Draw` is slot `0x8150dbc0` of the sibling vtable
(base `0x8150dba4`); `ProfileTouchStats_DrawTile` is not a slot, it is called by that draw.

## What the draw puts where

Offsets are from the XML's `(68, 94)`; every box below was also found on the frame at the same
place (confidence 84, decompile plus one frame).

| Element | At | Size | Content |
| --- | --- | --- | --- |
| Avatar square | (0, 0) | 130 x 130 | the PSN account picture (`Profile +0x32608`), an empty `Transparent2048` box offline |
| Name box | (134, 0) | 222 x 46 | the online ID copied to `Profile +0x325e0` (`0x810095ac`), else the string `ONL_CRJ_PLAYER`; `NEOSANS_BOLD` 1.0 at (150, 10) |
| Rank box | (134, 50) | 222 x 80 | `"%s %d"` of `CO_RANK` and `Profile_GetXPRank(xp)`; `default` 0.82 at (150, 60) |
| XP bar | (134, 104) | 222 x 26 | `White2048` track, `Orange2048` filled to `(xp - threshold(rank)) / (threshold(rank+1) - threshold(rank))` |
| Next rank box | (0, 134) | 356 x 62 | `"%s = +%d %s"` of `CO_NEXT_RANK`, `threshold(rank+1) - xp`, `FE_XP`; `NEOSANS_BOLD` 1.0, centred at (178, 152) |
| Total box | (0, 200) | 356 x 130 | `Orange2048`; `CO_TOTAL_XP` centred at (178, 230), the XP total (`Profile +0x3257c`) in `default` at (178, 258), both `White2048` |
| Craft card | (396, -22) | 64 x 64 icons | team emblem, class emblem 40 left of it (`0x81061808`, the call with `Team` and `PlayerLivery`) |
| Name plate | (460, -12) | 362 x 44 | team name (`default` 0.82) then the craft word (`NEOSANS_LARGE`, `WOShipModelData_LiveryLabelId`) at (480, -9), shrunk past 330 wide |

Every box is `Transparent2048` unless said. At the last rank `Profile_GetRankThresholdXP(rank+1)`
returns the XP itself, so the next-rank line reads `+0`.

**The boxes grow and fade in** over about half a second (each element's own delay of 0, 0.1,
0.2 or 0.3 s, a `1 - (1 - t)^2` ease at 4 per second off the widget's `+100`). Not wired: ours
draws the settled panel.

## The craft preview

`ProfileTouchMain_Enter` loads `<ship dir>/ship_lod.vex` with `livery1` into the screen's
`<Model name="ShipModel">` (`OriginX=1385 OriginY=540 z=-23`), sets `+0xd8 = 40.0` and starts the
rotation at (1.571, -1.571). `ProfileTouchMain_Update` eases it at 1/6 a tick to (0.546, -0.932),
plus a touch-drag turntable and a `HullShake_Update` wobble: the Select Team hull's own numbers, so
it is drawn by `oag_game::team_hull` with this widget's origin and depth. Not wired: the turntable
drag, the shake, and the livery colour, which is the open question recorded on
[team-grid.md](team-grid.md), "The hull preview" (ours yellow, the frame teal).

## The statistics page (`profile_stats`), not wired

`ProfileTouchStats_Draw` draws a large panel for one of seven counters and seven tiles
(`ProfileTouchStats_DrawTile`, `NEOSANS_BOLD` 0.6). The labels are the string ids at
`0x8151d810`, in order: `MSC_SPEED_PADS`, `MSC_WEAPON_PADS`, `RC_LAPS`, `IG_HUD_ZONES`,
`STATS_BARREL_ROLLS`, `STAT_SIDESHIFTS`, `STATS_PHOTOS_TAKEN`. The panel prints two strings the
item holds at `+0xb0` and `+0x1af`; what fills them is unread. Our profile records none of the
seven, so wiring the page starts with reading the counters' writers.

## Ours

`oag_ui::frontend::profile_panel`. The values are the profile's own: the shared XP total
(`Store::xp`), ranked by this title's `XPRanks.xml`; the shared player name; the craft Select
Team stands on. The header and tick are the enclosing `profileshell` screen's widgets, and the
two arrows author `Colour="0"` (no box), a `DetailColour` tint and, on the right one, a negative
`TxtrWidth` (mirrored).

Differences from the frame: the right arrow is grey because it leads to `profile_hdCampaign`
(`ProfileHDCampaign`, not wired); the name is ours, not a PSN ID; the frame's faint background
pattern is not drawn; the craft word is in the team name's face, one string. The frame has a dark
rule under the header (y about 84, x 16 to 424) that ours lacks: `profileshell` authors no widget
for it and `ProfileTouchMain_Draw` draws no box there, so its source is not found.

## Omega: checked, differs

`eboot.bin` (v1.07) carries `ProfileTouchMain`, `ProfileTouchStats`, both item source paths,
`CO_NEXT_RANK`, `CO_TOTAL_XP` and `profile_stats`, but none of its archives ships a
`Profile_Definition.xml` (manifest names searched), so no screen instantiates them. Its front end
is HD's.
