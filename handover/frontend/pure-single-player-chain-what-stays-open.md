---
status: measure
titles: [pure]
updated: 2026-12-08
summary: "What opens Flash, Rapier, Phantom; DLC packs lack chain leagues, team names and blurbs; capture a medal profile"
---

# Pure's SINGLE PLAYER is the disc's chain; what stays open

## Open

- **2026-10-12 `pure-campaign-authored`: landed.** The main menu's top row on Pure is SINGLE PLAYER (the existing `open_campaign` row, reworded per title by `Campaign::main_row`) and opens the disc's own chain: `Single Player` (Arcade, Tournament, Time Trial, Zone, Free Play), `Class Selection`, `League Selection` or `Tournament Selection`, `Track Selection` or `Zone Track Selection`, then `Team Selection`. The order is read off the screens' redirects (`oag_tables::pure_flow`, ground truth on both pressings); the last pre-race screen names one of the 32 events a class, which launches as a campaign cell and records into `[[campaign]]`. The earlier chosen list panel is deleted. Permanent write-up: `docs/formats/pure-campaign.md` (the chain, the class gate) and `docs/architecture/menus.md` (the row's wording, for `menu-mods`); the recovered law: `docs/ghidra/functions/psp-pure-usa/campaign.md`.
- **The class gate's later classes.** A fresh profile offers Vector and Venom (data: `Campaign::classes_at_start`, PPSSPP capture 2026-09-10). Flash, Rapier and Phantom are rewards in the original (`Unlock Flash Class` etc., a reward-name table at `0x08ab4a0c` read by the reward reveal `0x08951538`); **what raises them was not traced**, so this build opens a class on any tournament medal in the one before (chosen, not measured, `Chain::classes_offered`). To close it: a PPSSPP memory watch on the profile word the reveal reads, after a first tournament medal in Venom, or a decompile of the code that fills the class menu's `DisableEntriesBitField` (parsed at `0x088c76a0`).
- **2026-10-12 `pure-menu-art`: the right-hand art landed.** Class Selection's stat graphs (`<Watch>` per class), the league and tournament emblems and the circuit maps with their record panels are read off the disc and drawn beside the rows, following the cursor by pad and pointer (`oag_game::campaign::pure_art`, census and measurements in `docs/formats/pure-campaign.md`, "The art on the right-hand side"). The main menu and `Single Player` author nothing there. Still open from that lane: **Pure's `Scroll`/`Stats` face** (both `LTe50325.fnt`) is drawn in the menu face, so the panel's labels, the help line and the legend's `Back` (`BACK BUTTON`) are wrong; the renderer's third glyph slot is free on Pure. **The help line** (amber, typed out per focused row, e.g. `COMPETE IN A SINGLE RACE ON A TRACK OF YOUR CHOICE.`) is not drawn; its string ids were not located. **`Show Teasers`** authors three stills in a rule box but the main menu has no Teasers row. **`Best Zone`/`Best Score`** are blank once a Zone result is stored (the original's wording was not captured).
- **What the original's screens show beyond the rows.** Captured 2026-10-12 (fresh profile, PPSSPP): each screen draws an amber help line, a `Confirm`/`Back` bar and per-screen art. The chain draws the rows on the skin, hides what the profile has not opened (as the original does), and the art above; the help line is drawn settled since 2026-10-29 (the disc's `Text->SCREEN->ITEM->VALUE` string in the footer `TextInfo` viewport; scale chosen, menu face where the original has `Scroll`; 2026-10-29 `pure-description-typein`: the type-in is measured and wired, a loop of 58 characters a second, a 3.12 s hold and a blinking cursor, see `docs/ui/menus-original.md`; still open there: Pure's record format `0'00"00` against ours `0.00.00` (a different mechanism from Pulse's `-.--.--`, not attempted), whether a row move restarts the line (ours restarts it, chosen), the `Scroll` face's 10 px line pitch and 7.6 px advance, the code itself). The medal word, its inks and the context line are chosen. Zone Track Selection is captured (one circuit, Pro Tozo, `25/20/15` medal counts). Not captured: a profile with medals (does the original draw them?), (`Team Selection`'s 8 teams on a fresh profile now match: the 16 here were DLC packs, `Zone` and `Medievil` are the disc's gated two).
- **Free Play** is a single race that awards and records no medal (chosen): the disc names the mode and "Free play session results" and no medal law reaches it; its cell's targets are 0/0/0.
- **`MedalCount`'s counter.** `Medal_Evaluate` raises gold/silver/bronze counters (`+0x7c`/`+0x78`/`+0x74`) on every award, repeat or not; whether the `MedalCount` check sums them and whether a replay counts again was not traced. The chain counts each event's best medal once (chosen). A live PPSSPP check: earn one medal twice and read `MedalCount`'s operand.
- **Pure's own opponent in the campaign** is wired by the `pure-orig-driver` lane (`Title::race.original_opponent`); a campaign race is already marked as a campaign cell, so nothing here changes for it.
- **The race box does not gate.** Pure's Track Selection and Team Selection filter by the same unlock rows in the original in every mode. Only the chain and `Team Selection` (via `pure_locked_teams`) read them here; the race box's circuit list does not drop a Classic or Zone circuit until its medal count is met. `oag_game::unlock::Gate` is the place if the maintainer wants it.
- **2026-12-08 `pure-endrace`: Pure's own end-of-race screens landed.** Pure ships no `EndRace_Definition.xml`: its screens are the `Race End *` chain in `InGame_Definition.xml` (`oag_title::EndRaceDialect::Pure`, `oag_ui_screens::endrace::pure`, `oag_game::endrace::pure`), drawn from the disc's own widgets and strings with pad, keys and pointer; `docs/formats/pure-campaign.md`, "After a race" has the page order, what each choice does and what is chosen. **Still open there**: (a) which cell the code puts in each row of the lap, field and standings tables and the exact per-mode `SkipTarget` choice (the code was not read; a PPSSPP walk of a Single Race and a Tournament leg to the proceed menu, or a decompile of the end-race state, settles both); (b) what the original's `Next Race` launches after a Single Race (this build: the next circuit of the CIRCUIT list, no medal judged); (c) `Enter Tag` (the hi-score tag entry), `Race End Save Ghost` and the save failure lines are not drawn; (d) Pure's `Stats`/`InGame` face (see the font item above); (e) the screens are built when the race finishes, not on a worker (Pulse's are prefetched).
- **The tournament medal is judged on the last leg only**, as `Medal_Evaluate` does; Esc after any leg abandons the series. The last leg's medal through the window is unwalked (the headless `pure_chain_walk_ground_truth` covers all four legs and the rank).
- **Time trial laps.** `RaceTimes` is a whole-race figure; the chain races the mode's default (three). A Pure capture of a time trial's lap counter would settle it.
- **No sound on the chain's own events beyond the menu cues**; Pure's `FE` name voices are not wired.
- **DLC packs (2026-12-01): the chain offers no pack content.** With the packs the original's League Selection lists
  Alpha, Delta, Gamma, Omega (a fresh profile); ours lists the disc's leagues only, so pack circuits are reachable from
  the race box alone. The packs' `Definition` rows and their tournaments were not read for the chain. (The lists
  themselves scroll: `docs/ui/selection-screens.md`, "Pure's lists scroll".)
- **A pack team draws no blurb on Team Selection.** The original types the amber description under the list for every
  pack team (Haironaut: "SO WELL TUNED ..."); ours draws it for disc teams (Auricom and Harimau checked) and not for
  pack teams (Puma 1, Haironaut checked). Older than the scrolling work by the code: the description lookup was not
  changed (no frame of a pack team from before it exists, the row was off screen). The pack's string table is the
  suspect; not traced.
- **Pack team names read their ids.** Ours shows `123KlanShip`, `CardboyShip`, `TurboWeevil` where the original has
  `Klor`, `CardRacer`, `TurboWeevel`. Older than the scrolling work by the code (`team.label` was not changed). Not
  traced.
- **A stray row of glyph bottoms under the header rule** on Team Selection, top right above the preview, ours only,
  around grid (300-380, 40). Older than the scrolling work: it is in a still drawn by the unchanged build. Not traced.
- **The different ship model in the compare pair is not a gap** (checked 2026-12-01, nothing to do): both are
  Haironaut, caught at another turntable phase; our later frames show the original's three-quarter, top and side views.
  Not a matter of older or newer: the preview was not changed by the scrolling work.
- **`allocate="16"` past 16.** Ours lists all 18 teams when everything is unlocked; whether the original drops rows is
  not measured (needs a profile with Zone and Medievil unlocked and the packs, one PPSSPP walk).

## Next Steps

1. Capture Pure's screens on a profile with a medal (PPSSPP): does `Tournament Selection` or `Track Selection` draw it? Then drop the "chosen" label on the medal word. Capture `Zone Track Selection`.
2. Find what opens Flash, Rapier and Phantom (see the class gate above) and replace `Chain::classes_offered`'s chosen rule with it as data.
3. Give Pure its `Scroll`/`Stats` face (`LTe50325.fnt`, third glyph slot, `Draw::FacedText`): it fixes the panel labels, the legend's `Back`, `Team Selection`'s stat labels and is what the help line needs; the help strings are found and drawn (2026-10-29), so the face is what is left.
4. Decide whether Pure's race box should gate circuits and classes like the original (`oag_game::unlock::Gate`); the unlock evaluation is `oag_tables::pure_campaign::Unlock::met`, reusable.
5. Read the Pure packs' team strings and leagues (names, Team Selection blurbs, the chain's pack leagues and tournaments), then wire them.
