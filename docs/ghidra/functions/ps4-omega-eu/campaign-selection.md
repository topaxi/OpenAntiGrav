# `Campaign Selection`'s cards and counters (Wipeout Omega Collection, PS4)

`/omega/eboot-ps4-omega-eu-v107.bin`, 2026-12-30. Static reading only (decompile through the Ghidra
bridge). HD's functions, below, were read the same day in `/hdfury/EBOOT-ps3-hdfury-eu.elf`.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x0153fd10` | `CampaignSelection_SetCardTargets` | 82 | looks up `2048CampaignFlyerModel`, `HDCampaignFlyerModel` and `FuryCampaignFlyerModel`; fills a six-float target per card for each of the three selections |
| `0x0153f180` | `CampaignSelection_Update` | 85 | per frame: reads `campaignList`, sets the rates, moves the cards, colours them, shows and hides the counters |
| `0x01540850` | `CampaignSelection_ApproachCard` | 85 | six floats toward their targets; returns whether all are there |
| `0x01540ae0` | `CampaignSelection_SetMedalText` | 80 | writes `"%i / %i"` into the counter |

## Where the cards stand

The setup writes `x y z RotX RotY RotZ` per card and per selection, over what the widgets author.
`RotX` and `RotZ` are `0`, `y` is `-0.675` throughout. Each cell is `x`, `z`, `RotY`:

| selected | 2048 card | HD card | Fury card |
| --- | --- | --- | --- |
| 2048 | `-0.6`, `-2.0`, `0` | `0.55`, `-3.15`, `-1.3` | `0.95`, `-2.5`, `-1.3` |
| HD | `-1.0`, `-2.5`, `1.3` | `0`, `-2.0`, `0` | `0.95`, `-2.5`, `-1.3` |
| Fury | `-1.0`, `-2.5`, `1.3` | `-0.55`, `-3.15`, `1.3` | `0.65`, `-2.0`, `0` |

Confidence 88: the numbers are immediates in one function, and the pictures they give put the cards
where the one original frame of the screen has them.

## How they get there

On a change of `campaignList` each float's rate becomes `|current - target| * 5.0` a second, so all of
them arrive after 0.2 s. A card whose six floats are all within `0.05` of their targets snaps to them.
The screen takes no input while a card is moving. The chosen card's colour is `0xffffffff` and the
others' `0xff505050`, written in one step. Confidence 85.

## The counters

- The three counter widgets (`RankItem`, `MedalImageHD`, `MedalImageFury`, each with its children) are
  hidden while a card moves. Once all have settled, the chosen campaign's alone is shown. Confidence 85.
- The medal is a `61` by `61` crop of the atlas the widget names. `u = frame * 61` over sixteen frames
  of a cycle of 49 and `0` for the other 33, over and over: it turns, rests, and turns again every
  0.82 s at 60 Hz. The count starts at `0` with each new selection. `v = block * 183 + 122`: three
  difficulty blocks of three rows, the last row of a block being gold here. Confidence 80.
- The block starts at `2` and steps at frame `12` of the cycle, while the medal is edge on, through the
  three difficulties. Where the player holds medals it skips the ones with none (total at `+0x340`,
  counts at `+0x334 + block * 4`). Confidence 65: the loop was read, what fills the counts was not.

## HD/Fury

`0x00213d88` (`CampaignSelection_SetCardTargets`, 82) and `0x00214238` (`CampaignSelection_Update`, 85)
are the same screen with two cards and two selections. The targets are the widgets' own numbers: `y`
`-33.3`, `z` `-70`, `RotY` `+-0.6` for the turned card and `0` for the chosen one. The medal's `v` is
`block * 183`, gold being the first row there, with the same starting block. So the turn this engine
had taken from two RPCS3 frames is what the code writes.

## Ours

`oag_omega::selection_cards::SELECTION_CARDS` holds the table; HD keeps its widgets' numbers.
`oag_game::flyer` moves all four floats that differ, and `oag_ui_screens::campaign::selection::Cards`
hides the counters on the way. Input is taken while the cards move, and a new pick turns them from
where they are (ours).

- The medal turns and takes the next block by the cycle above, always through all three difficulties.
- The counter fades in over 0.15 s once the cards stand (ours: the original shows it in one step).
- The cards are 3.27 % wider than the camera alone gives. Measured on the original frame of the
  screen: every upright edge stands 1.0327 times as far from the middle as ours did, every level one
  where ours did. Where the factor comes from is unread.
- The counters stand inside the corner marks printed on the card art. The layout authors HD's 7 units
  left of them and Fury's 57, both 12 too low; `SelectionCards::counters` moves them (ours). The
  original very likely shows the authored places: no frame of it with either card chosen exists here.
