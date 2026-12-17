# 2048's unlock presentation: the cards, the movie, the locked craft, the NEW badge

2026-12-10. Ghidra `/2048/eboot-vita-2048-eu-v104.elf` (headless decompile and disassembly),
`SP.xml`, `Unlocks_Definition.xml` and `Team_Definition.xml` off the v1.04 package. **Static
reading unless a section says it was seen**: Select Team, the locked panel, the movie, the map's ship
button, its callout and its clearing were seen on Vita3K (2026-12-10 and 2026-12-11); the post-race
cards were not reached, and nothing read only statically scores above the rubric's 84.
The unlock *laws* are [campaign-unlocks.md](campaign-unlocks.md); this page is what a player sees
of them. Addresses not in [names.tsv](names.tsv) are left as `FUN_`.

## The cards

**The queue (78).** `GameModeBase_OnRaceEnd` (`0x812b4872`) banks the race's XP first
(`FUN_8101340a`, into profile `+0x3257c`), then pushes cards (`FUN_812d8ab4`, list `DAT_81965ba4`)
in this order:

| Order | Card (title id) | Details | Picture (`data/fe/newimages/unlocks/`) | When |
| --- | --- | --- | --- | --- |
| 1 | the event's `m_pUnlockData` (`+0x310`) | its own | its own | pass or elite, `+0x2dc == 2` |
| 2 | `Unlock_Chrome_Skins` | none | `chrome_livery.gtf` | `2050 - Event 9`, progress 3 or 4, `+0x2dc == 2` |
| 3 | `Post_Race_Speed_Laps_Unlocked` | none | `Speed_Lap_Unlocks.gtf` | `Campaign_AnyKindUnlockable(5)` or `(6)` |
| 4 | `Post_Race_Prototype_Challenge_Unlocked` | `Post_Race_Hidden_Event_Message` | `Prototype_Challenge_Unlock.gtf` | kind 4 |
| 5 | `Post_Race_A_Plus_Challenge_Unlocked` | `Post_Race_Hidden_Event_Message` | `A_Challenge_Unlock.gtf` | kind 8 |
| 6 | one per newly unlocked, unseen craft | the craft's description | its movie | `ShipModelData_AnnounceUnlocks` (`0x812d244e`), after `Campaign_UnlockEvents` |

`Campaign_AnyKindUnlockable` (`0x812b5c98`) tests the event field `+0x19c` (`m_buttonShape`) with
progress 0 and `IsUnlockable`.

**Card 1 never fires on EU v1.04 (84, census)**: all 141 events of `SP.xml` author an empty
`m_pUnlockData`. It is not wired.

**The two card classes (72).** Text card: constructor `0x812d7b3a`, vtable `0x81516b60`, apply
`0x812d7cd6`: picture widget `theImg` at 892 by 334, `unlock_title` and `unlock_details` as raw text
or by string id. Ship card: constructor `0x812d8010`, vtable `0x81516b7c`.

**The screen (72).** `Unlocks2048` (`Unlock_Item.cpp`, vtable `0x8150f3a8`); `FUN_8111001c` shows
the card at the current index, previous, next and continue page the list, and continue redirects to
`UnloadGameVita`. The v1.04 `Unlocks_Definition.xml` drops `theImgBG`'s `src`
(`UnlocksBackground.gtf`, present in the base package's copy), which the executable supplies.

**Ours.** The records are kept from before the race, the queue is the law's difference between
them and the records after (`oag_tables::mjolnir::campaign::announcements`), and `Unlocks2048`
opens over the campaign map the player returns to. **Chosen**: the original shows the cards on
leaving the end pages too, but builds the list at the race's end; ours builds it on return, which a
player cannot tell apart. Left and right page, Cross and Start advance or leave, Circle leaves.
Tests: `a_race_queues_the_cards_for_what_it_opened` and
`an_event_that_opens_a_craft_shows_its_card_before_the_map`.

## The movie

**(72)** A ship card and Select Team's replay play `data/Videos/shipunlocks/<team>_<livery>.mp4`
(H.264, 960 by 544; 20 files, one per craft) and set `ShipDetails` to the craft's `<FE
description>` (`PI_TeamModel` `+0x1b8`). On Select Team the `replay_unlock` and `replay_unlock_2`
tiles redirect to `team_unlock_video`, and only an unlocked cell shows them (`0x8113a3b0`).

**The replay shows the movie and its skip line only (observed, 75).** `team_unlock_video` nests
`ShipDetails` and a tick under `TextBox_JAPAN`; the code writes the text (`0x8113a3b0`), and the EU
original on Vita3K showed neither at about 5 and 8 seconds into Feisar Fighter's movie. What gates
the box is unread; the name suggests the Japanese release.

**Ours**: the tiles by pointer, **chosen** Square on a pad (the original's are touch only). The
same file also holds the three season-end movies (`EndRace2048`/`2049`/`2050`, chained to
`Unlocks2048`), which are **not wired**.

## The locked craft

**Info text (72)**, `FUN_812d1a0a`: a prototype livery reads the required event's rank (`+0x2e0`)
into `Ship_Select_Proto_Unlock_Rank`; a craft with `m_rankUnlock == 0` names its season
(`Ship_Select_Season_Event_Unlock_Rank`: Qirex 2048, AG Systems 2049, Piranha 2050); every other
reads `Ship_Select_Unlock_Rank`.

**Panel (72)**, set `0x810e1eea`, draw `0x810e0bf6`: the picture off the table at `0x8151e8e0`
(`Data\FE\NewImages\lockedships\locked_<team>_<livery>.gtf`, 19 rows, none for Feisar Speed) at x
435..947, y 20..276; the `RB_LOCKED` plate in `Orange2048` centred on (688, 107), 44 high, text at
scale 1.4; a `Transparent2048` panel; the info text at (433, 321), wrapped at 477, in `Blue2048`.
Hull, skins, ratings, ability icons and the replay tiles are hidden. On the grid every locked cell
carries `teamgrid/lock.gtf`, 32 square, at full `White2048` (`0x8110700e`).

**Seen on the original (Vita3K, a rank 1 save, 2026-12-10)**: the `Home` callout, Select Team's NEW
cell and panel circle, the held locked cell (AG Systems Speed: the silhouette, `LOCKED`, "This ship
will become available at Rank 5") and Feisar Fighter's replay. Ours in the same states matches the
text, pictures and placement, except the hull's livery (open before
this, [team-grid.md](team-grid.md)) and the blurred map behind the original's screens. No original
frame of a post-race card or of a lobby without DLC 2 was taken.

**The lock's orange disc (92).** `lock.gtf`'s disc texels are stored `00 68 E0 FF`: blue, green,
red, alpha, the `SWIZZLE4_ARGB` byte order ([gxt.md](../../../formats/gxt.md), "The swizzle names the
word from its top"). Read so, ours draws the disc as the original does (side by side on Select Team,
2026-12-11).

**Preview without choosing (72)**, `0x8110772e`: a locked cell becomes the pressed cell only after
a 0.2 s hold and is never committed; the panel follows the pressed cell, else the selection
(`0x81107be4`, `0x81107c4e`). **Ours** previews on a pad's cursor or a click, with no hold: a
**chosen** stand-in for the hold on a device without one.

**A saved craft that is locked (72).** The grid's init (`0x811067be`) sets the cursor from the
globals `Team2048` and `PlayerLivery2048` with **no lock check** (`FUN_81106580` writes them back),
so the original keeps a saved locked craft selected. Ours races the saved craft too. Whether the
original's race launch checks the lock again is **unread**.

## The NEW badge

**Seen (70).** `ShipModelData_IsSeen` / `ShipModelData_MarkSeen`: Select Team notes each cell it
shows (`0x8113a3b0`) and marks them all seen on leaving (`0x8113a31c`).

**Drawn (72).** The grid (`0x8110700e`): on an unseen, unlocked cell `new_circle.gtf` with
`ONL_CON_NEW` at the cell's (40, 23), scale 0.7; its alpha falls 0.04 a frame while that cell is the
selection, and choosing another cell removes a badge already fading. The panel (`0x810e0bf6`):
`big_circle.gtf` 128 by 128 centred on (510, 97) with `ONL_CON_NEW` at (510, 85). `Home`
(`0x811271b8`, count `0x812d24de`): the team tile carries the number of unlocked, unseen craft as an
orange callout (`0x8105d52a`, shape 4) near its top right.

**Ours** keeps what was seen in `records.toml` (`[[craft_seen]]`). A craft is unseen when the law
alone opens it and it has an unlock term, so `--unlock-all` badges nothing the player did not earn.

## The campaign map's ship button

Read from `TouchHomeButton`'s item (`TouchHomeButton_Item.cpp`, vtable `0x8150eb20`): draw
`0x810fa8e0` (`TouchHomeButton_Draw`), update `0x810fb68c` (`TouchHomeButton_Update`), texture loads at
`0x810fa31a` onwards. Coordinates below are the 960 by 544 frame's.

**Counts (88).** The update calls `ShipModelData_CountOpenAndUnseen` (`0x812d2530`) each frame: the
craft rows that are unlocked (`ShipModelData_IsUnlocked`), and of those the unseen ones
(`ShipModelData_IsSeen`). Feisar Speed counts as unlocked and seen from the start.

**Button (88).** The home square is 44 square at (16, 16); the ship square stands 48 to its right at
(64, 16), only while the unseen count is above zero (it fades at 3 alpha a second). It is a
`White2048` fill with `Icon_Team_Canvas.gxt` in `Blue2048`; the home square is `Blue2048` with
`Icon_Home_Canvas.gxt` in `White2048`; both glyphs at their own size, centred. The count's circle is
`Popup_New_Canvas.gxt`, 32 square at the button's corner plus (22, 28), in `Orange2048`, with the
number centred at +(16, 6) in `NEOSANS_BOLD` at 0.7.

**Callout (88).** `FE_UNLOCKED_SHIP` is drawn when the button is up, **more than one craft is unlocked
and the unseen count is exactly one less than the unlocked count**, i.e. nothing but the starting
craft has been looked at. It is not drawn on the HD and Fury maps (`g_bDlc1Mounted` /
`g_bDlc2Mounted` map state), with a popup open (`FUN_812d4cae`), in a network race state
(`FUN_81247236`) or in campaign mode 2 (`DAT_8153feec`). It clears when a new craft is viewed in
Select Team, since that craft stops being unseen.

**The plate (88)**, `Callout_Draw` (`0x8105d52a`), shape 0: a right triangle with its apex at the anchor,
18 across and 18 tall, then a plate from `(x, y + 18)`, `(half + 10) * 2` wide and the wrapped text's
height plus 14 tall, `half` being half the measured text clamped to 23 and 150; the text left-aligned
at `(x + 10, y + 22)`, wrapped at 300 in 20-unit lines, `White2048` on `Orange2048`. The anchor is the
button's centre, `(88, 60 + 10 sin a)`, `a` stepping 3 degrees a frame and snapping back to 0 past 90.
Shape 4 (the count on `Home`'s Team tile) is the same plate above its anchor.

**Tap (80, static only: not tapped on the original).** There is no separate hit region: the home square's region widens from 44 to 92 while the
ship square stands (padded 10 each side), and both fire the widget's `Redirect` (`+0xa8`, `Home`).

**Seen on the original (Vita3K, a rank 1 save, 2026-12-10).** The button with count 1 and the
callout, the pointer apex at (88, 66, mid-bob) and the plate (88, 84) to (408, 138): the read
coordinates to the pixel. **Ours** (2026-12-11) draws the same header and callout at the same pixels;
the original's frame also carries a profile and rank strip at top right, which ours draws since
2026-12-17 ([2048-frontend.md](../../../formats/2048-frontend.md), "The map's badge strip").

**The clear, seen on the original (Vita3K, 2026-12-11, one session).** From that map: `Home`, Select
Team, tap the new Feisar Fighter, back, back: `Home`'s Team tile has no count and the map has no ship
button and no callout. Frames `15` and `16` of `data/reference/2048-frontend/`. A second boot showed
the callout again: the viewed mark had not reached the save when that session was stopped.

**Ours.** `oag_ui::frontend::map_ships` and `callout`; the open count is handed to
`Frontend::set_team_unlocks` by `boot::reveals2048`. A hosted map and the downloadable maps draw
neither. **Chosen**: 60 frames a second for the bob and fade, and the callout's text width and line
count estimated by characters, which this front end has no glyph advances for. Tests:
`frontend::tests::map_ships`, `team_unlocks`, `vita_2048_campaign_progress_ground_truth` and
`vita_2048_menu_walk_ground_truth::the_map_draws_its_ship_button_from_the_discs_art`.

**Not wired**: the rank callout under the same item (`Tut_Rank_FE_Overlay` at rank 1,
`RESULTS_NEW_RANK` above it, shown for 5 seconds after the rank changes, apex at `x + 860`, shape 2)
hangs off the profile strip and is not drawn. The community and extras badges
(`+0x184`, `+0x188`) are zeroed every frame in this build, so they never appear.

## Omega

Census of `omega-eu-merged/data00..09.psarc` listings and a string search of `eboot.bin` (base and
patch). Both executables hold `Post_Race_Speed_Laps_Unlocked`, `Post_Race_Prototype...`,
`Unlock_Chrome_Skins`, `Ship_Select_Unlock_Rank`, `Ship_Select_Season...`, `shipunlocks`,
`lockedships`, `new_circle` and `replay_unlock`; neither holds `Unlocks2048`. **No Omega function
using these strings was read.**

| Item | Omega |
| --- | --- |
| Campaign map ship button and callout | checked, differs in part: `TouchHomeButton` and the `Icon_Team_Canvas`, `Popup_New_Canvas`, `Icon_Home_Canvas` and `teamgrid/lock` art (as `.gnf`) are in Omega's executable or packages, but `FE_UNLOCKED_SHIP` is in neither executable, so no ship callout. Ours' Omega map is hosted and draws no craft unlocks. No Omega function was read |
| Padlock's channel order | checked, differs: Omega ships `.gnf` textures and no `.gxt` (`data00` to `data09` listings), so the GXT swizzle rule has nothing to apply to there |
| Cards | checked, differs: no `Unlocks_Definition.xml` and none of the four card pictures ship |
| Ship movie | checked, differs: no `shipunlocks` video in any package listing |
| Locked craft pictures and badge art | checked, applies, not wired: 20 `lockedships/*.gnf`, `teamgrid/new_circle.gnf` and `big_circle.gnf` ship |
| Where they draw | not checkable from the files: Omega ships no 2048 `Team_Definition.xml` (its `Team_Selection_Definition.xml` is HD's, with loyalty and medal unlocks), and this build's Omega draws no craft grid |
| Lobby modes | checked, differs: Omega's content is on the disc, with no Fury package to mount |
