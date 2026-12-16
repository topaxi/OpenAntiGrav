# Which sounds Wipeout 2048's front end plays, and when

2026-12-16, lane `2048-menu-sounds`. WipEout 2048 EU v1.04 `eboot.elf` (`/2048/eboot-vita-2048-eu-v104.elf`,
image base `0x81000000`), static reading through the Ghidra bridge; no frame or sound of the original was heard.
Counterparts: [HD](../ps3-hdfury-eu/menu-sounds.md), [Pulse](../psp-pulse-usa/menu-sounds.md).

| Address | Name | Conf. | What it is |
| --- | --- | ---: | --- |
| `0x81263db8` | `Sound_PlayByName` | 80 | `(volume, emitter, bank, name, handle, ..)`: fills a `0xb8`-byte request and calls `0x8134bca8`, the hashed-name start. The name is hashed raw and a miss plays nothing ([weapon-cue-sites.md](weapon-cue-sites.md)) |

## The bank

`SoundManager_Construct` (`0x81262c5a`) stores `data/audio/sound/frontend.bnk`'s handle in `DAT_818c4de4`
(store at `0x81263080`); every post below passes that word. Confidence 90. The bank ships in the base package
only: `patch-v104` replaces `speech.bnk` and `speech_fe_NGP.bnk`, not it.

It **does** carry names, hashed (`SBlk` version 5) and spelled: 27 cues, `NGP_Camerashot`, `NGP_Click`,
`NGPFE_ActiveBlock`, `NGPFE_Ticker`, `NGPFE_Confirm`, `NGP_Move`, `NGP_Pause`, `NGP_Unpause`, `NGP_Select`,
`NGP_Change`, `Pad_General`, `NGP_GameStart`, `Pad_AGsystem`, `Pad_Qirex`, `Pad_Auricom`, `Pad_Feisar`,
`Pad_Piranha`, `newGUI_confirm`, `newGUI_deny`, `newGUI_move`, `newGUI_select`, `newGUI_trans01` to `trans05`,
`newGUI_Unlock`. The command lists of the menu cues carry no alternate group and read with nothing unread: they are
layered key-ons (`newGUI_select`: three stereo pairs at master ticks 0, 5 and 15; `newGUI_confirm`: four pairs out
to tick 62). The tick is the Vita's 240 Hz.

## The posts that sound

The item is the `Frontend/Items/*.cpp` whose string pool holds the literal. Address is the function.

| Event | Cue (hash) | Where | Conf. |
| --- | --- | --- | ---: |
| A `TouchButton` tapped (every tile, the back tick, pause tiles) | `newGUI_select` (`0xf86dd50e`) | `0x810ee2f8`, `0x810ee63c` | 85 |
| A campaign node picked, `TouchCampaign`, `..HD`, `..Fury` | `newGUI_select` then `newGUI_trans03` (`0x1ecb12f7`) | `TouchCampaign_SelectEvent` `0x810eecb4`, `HDCampaignNode_Select` `0x810f7060`, `FuryCampaignNode_Select` `0x810f3fa4` | 85 |
| The event card's close button | `newGUI_deny` (`0x497b6428`) | `CampaignEventCard_HandleInput` `0x810f2164`; `0x810f5a1a`, `0x810f8b90` | 85 |
| The card's Launch, the craft allowed | `newGUI_confirm` (`0xb879373e`) | the same functions; a refused craft posts nothing | 85 |
| The card's page arrows | `NGP_Change` (`0x0a2d871e`) | `CampaignEventCard_DrawPanel` `0x81055a16`, `..DrawCellPanel` `0x8105021c` | 80 |
| A `Touchlist` steps | `NGP_Change` | `0x810fe970` (and two sites in code Ghidra leaves outside a function, `0x810fe906`, `0x810fe966`) | 80 |
| A `TouchSlider` steps to a new value | `newGUI_move` (`0x22d24095`) | `0x81104f9a` | 80 |
| A Profile Stats tile held | `newGUI_move` | `0x810ca918` | 70 |
| A `<Redirect>` press that goes through (`RedirectController`), not `Silent` | `newGUI_move` | `0x810d568c` | 80 |
| The Home square tapped | `newGUI_select` then `newGUI_trans05` (`0x1ecb12f1`) | `TouchHomeButton_Update` `0x810fb68c`, first rect | 75 |
| The mode region, the third rect | `newGUI_select` | `TouchHomeButton_Update` | 75 |
| A Team or Track grid cell, a News tile | `newGUI_select` | `0x8110772e`, `0x811097b8`, `0x810ffea0` | 75 |
| A generic rectangle button (end-of-race, dialogs) | `newGUI_confirm` | `0x8110d0d0`, `0x812472d4` | 70 |
| The title screen comes up (`BootFlowCanvas` with `BootFlowStart="false"`) | `newGUI_trans03` | `0x8107f136`; the flag `+0xb0` is `BootFlowStart == "true"` (`0x8107efc0`), so the Studio Logo posts nothing | 80 |
| The profile screens come up | `newGUI_trans01` (`0x1ecb12f5`) | `0x810c80d4` (`ProfileTouchMain`), `0x810ca08c` (`ProfileTouchStats`), `0x810c697e` | 75 |
| `ObjectiveSummary` comes up (its `RaceEndToggle`) | `newGUI_trans04` (`0x1ecb12f0`) | `0x810cdf7c` | 70 |
| `RaceSummary` comes up | `newGUI_trans05` | `0x810cf5fe` | 75 |
| Online campaign, a livery screen | `newGUI_trans03` | `0x81101d54`, `0x81139ff0` | 60 |
| Photo taken | `NGP_Camerashot` | `VitaPhoto_Update` `0x81146898` | 80 |

## The posts that are silent in the original

The HD-lineage widgets post HD's names into this bank. None of them is a cue of it (`cue_by_hash` misses), so the
original plays **nothing**. Confidence 85 for each miss. The chain: `0x81263db8` calls `Scream_StartCueByName`
(`0x8134bca8`), which looks the name up with `Scream_FindCueByName` (`0x81352b9c`, hash then `strcmp` in
`0x813529f2`). Only a **null** bank searches the other loaded banks; the handle passed here is `frontend.bnk`'s, so
there is no fallback.

| Name (hash) | Sites |
| --- | --- |
| `navUp` (`0x9e95cb20`), `navDown` (`0x1ad55077`), `navLeft` (`0x805d2a90`), `navRight` (`0x7aa8b267`) | the GridController, List, VertMenu, HorizMenu and Slider handlers (`0x810818ec`, `0x8109afe0`, `0x810a798e`, `0x810ddb4c`, `0x8110aa5c`, `0x81112806`, `0x81118cfc`, sites at `0x8107a3e8`, `0x81097460` onward) |
| `accept` (`0xe1af3d08`), `accept_fury` (`0xa4eadcbb`) | `0x81118cfc`, `0x811410e6`, `0x81143efc` |
| `reject` (`0x7accb061`), `reject_fury` (`0xf67cf518`) | `RedirectController` `0x810d568c` (its backward button, and a forward press on a locked target), `0x810a83cc`, `0x810a84a0` |
| `unlockcell` (`0xe4ca8b30`), `unlockscreen` (`0x1e772128`) | `0x81116a52`, `0x81136d36` |
| `~podiumticker` (`0xe2c0d50c`), `podiumtickend` (`0x38077b62`), `wipe_med` (`0x410ac3f6`), `TELETYPE` (`0x7c7a3d28`) | `0x8111d0b6`, `0x81121f96`, `0x810afb64` |

The `newGUI_Unlock`, `NGP_Pause`, `NGP_Unpause`, `NGP_Select`, `NGP_Move`, `NGP_Click`, `NGP_GameStart`,
`NGPFE_*`, `newGUI_trans02` and `Pad_AGsystem` cues are spelled nowhere in the executable or in the front end's
XML, so nothing was found that posts them. `TouchNews`, `TouchScroll` and `TouchList` were not walked for anything beyond the posts above.

## The `<Redirect>` presses

`<Redirect>` is the `RedirectController` item; its parser (`0x810d4e2c`) reads `Silent` into `+0x27d` (`0x810d5138`),
which mutes the forward `newGUI_move` and the locked `reject`. No 2048 screen authors it. The `NEWGUI/*.xml` screens
(base and v1.04 patch) with a forward button, outside the demo build: `Boot Studio Logo` (cross), `Boot Intro Movie`
and `TitleScreen` (every button and `frontScreen`), `InGame2048` (START, the pause), and the `PauseMenuGhost` and
`PauseMenuControls` pages (START, the resume). `PauseMenuRace` authors none. The backward ones (the tutorial movies,
a DLC test screen) post `reject`, which is silent. A delay or an auto redirect posts nothing.

## What this build plays

`oag_2048::race::FRONT_END_SOUNDS` carries the names; the 2048 touch handlers in `oag-ui` raise
`Nav::Touch(TouchCue)`, and Pulse, Pure and HD leave `MenuCues::touch` `None`.

| Screen of ours, input | Sound |
| --- | --- |
| Studio logo press, intro skip | `newGUI_move` |
| Boot screens that leave by themselves | silent |
| Title screen comes up; the press that leaves it | `trans03`; `newGUI_move` |
| Mode grid, Home, Profile, Options, Extras, community: a tile (pad confirm or tap) | `select` |
| A grid's back (its tick, by pad back or tap) | `select` |
| Any focus move (pad, stick, keys, a pointer hovering) on a grid, the team grid, the map or our menu pages | `NGP_Click` (`TouchCues::focus`; ours, the original is silent: "A focus move") |
| Profile and Profile Stats come up | `trans01` |
| Campaign map: open an event (confirm, or a second click) | `select` + `trans03` |
| Campaign map: first click on an unselected node, a locked node, a reveal callout | silent |
| Card: page | `Change` |
| Card: back (pad, secondary click, the cross) | `deny` |
| Card: Launch | `confirm`; refused craft or locked: silent |
| Card: change craft, difficulty | silent, as the original: `CampaignEventCard_HandleInput` (`0x810f2164`) posts only `deny` and `confirm`, nothing on change craft; the box's handler `CampaignEventCard_DrawCellTargetPage` (`0x8104eb54`) and what it calls to three deep post nothing |
| Home square, or the pad's Home button on the map | `select` + `trans05` |
| The mode region, or pad back on the map | `select` |
| Team: cell tap, replay, confirm/back | `select`; a pick that goes on into its launch is `confirm` alone |
| Options Touchlists (camera, controls, pilot) step | `Change` |
| Options audio and SCREEN SIZE sliders step | `move`; at the end of the range silent |
| Options back, reset-to-default | `select` |
| Unlock cards: next, previous, close; the video's tick | `select`; a tap elsewhere on the video is silent |
| End of race: the summary page up, the objective page up | `trans05`, `trans04` |
| End of race: a tile (Restart, Exit) once it answers | `confirm` |
| Pause screen: a tile (pad confirm or tap), its confirm screen's tiles | `select` |
| Pause screen: the event card's page turned (shoulders or tap) | `Change` |
| Our own menu pages (racebox, settings, ADD GAME, pause lists): confirm, back, value step | `select`, `deny`, `Change` |
| START pausing a race | `newGUI_move` |
| Resuming | silent, as the default `PauseMenuRace` page. Not wired: Speed Lap's `PauseMenuGhost`, which ours opens, authors a START resume that posts `newGUI_move` in the original (as `PauseMenuControls` does, which ours does not open) |

Ours with no counterpart, **chosen**: the pad's way onto these buttons, the reset button, the SCREEN SIZE slider
and our own menu pages, which take the cue of the same kind of action. A range row of our own pages takes `NGP_Change` like any value step, not the slider's `newGUI_move`: the menu's
step does not say which kind of row moved. The 2048 grids, panels and cards act on a
press's edge, so a held direction steps and sounds once; only our own menu pages repeat. Back splits by what it stands in for: on a
disc grid the pad's back presses the screen's tick, a `TouchButton`, so it is `select`; on a page or prompt of
ours (and the pause pages' pad back, which presses no tile) it cancels, and takes the card close's `deny`, the
original's one cancel sound.

Not wired: the Profile Stats tile hold (our stats page has no held tile), `NGP_Camerashot` (our Photo Mode is
in-race, not the original's front-end photo), and the online campaign and livery `trans03` (no such screen here).

## Omega

Checked, applies in part, not wired. Omega's front end is HD's and has no touch widgets. The ids
`name_hash` gives for `newGUI_select__frontend`, `newGUI_trans03__frontend`, `newGUI_trans05__frontend`,
`navUp__frontend` and `accept__frontend` occur in the bytes of its patch `English(US)/frontend.bnk`; those of
`confirm`, `deny`, `move`, `NGP_Change` and `trans01` do not. A byte match, not a parsed event (confidence 70), and
which of them Omega's executable posts is unread.

## A focus move

The original's front end is touch: its `TouchButton` items read no pad (`pad-focus.md`), and the HD-lineage widgets
that take a d-pad post `nav*`, which the bank does not hold. So a d-pad move is silent in the original: confidence 90
that those posts miss (the census of 27 names), 75 that no other code answers a d-pad with a cue (the callers of
`Sound_PlayByName` were walked, the request-building path past it was not; nothing was heard on hardware).

Ours plays `NGP_Click` there (decided 2026-12-16, by ear against `newGUI_move` and `NGP_Move`): ours is played on a
pad, where a silent highlight reads as a fault. The bank ships the cue (0.18 s, peak -16 dBFS) and nothing found posts it.
