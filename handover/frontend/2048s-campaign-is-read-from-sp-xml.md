---
status: re-first
titles: [2048]
updated: 2026-10-05
summary: "2048 campaign: M_RankRequired gate on side events unmodelled (needs a progressed save); GameModeObjective leftovers"
---

# 2048's campaign is read from `SP.xml`, not a `PI_Grid` grid

2026-09-21, branch `lane/2048-campaign-data`. Full write-up in
[2048-campaign.md](../../docs/formats/2048-campaign.md); the format and every
number below is measured there, not re-derived here.

**The one to know**: 2048 has no `CellMode_Definition.xml` and its sixteen
`data/plugins/grids/grid_NN.xml` are the two **DLC** campaign tiers
(`Campaign="HD"`/`"Fury"`), already reachable through
`oag_tables::race_campaign`. 2048's own, native campaign is a completely
different, previously-unread format: `Data\xml\SP.xml`, a "mjolnir"
typed-instance database (`<mjolnir><instance typedefid=".." name="..">`),
288 instances across eight typedefs. `oag_tables::mjolnir` reads it generically
and `oag_tables::mjolnir::campaign` gives it a typed view (event kinds,
`TrackDefinition`, `WeaponSetDefinition`); `oag_2048::campaign` names what
2048 ships (`SP_XML`/`MP_XML`, the five-class `EClass` ladder, `engine_mode`);
`race::load_event` (`crates/raceplay/src/load/campaign.rs`, new) resolves an
event by name onto `race::Options` and calls the existing loader.
`oag-game --event "<name>"` drives the whole chain end to end, verified
against the real EU v1.04 package.

**The evidence method worth reusing elsewhere**: every field that references
another instance carries the referenced typedef's own name right on the field
(`M_TRACKDEF type="TrackDefinition" typedefid="205052969"`), so the type table
for five of the eight typedefs came straight out of the file's own text, not
a structural guess - confidence 95 each. This directly overturned a prior
hypothesis: `typedefid -966434245` (20 instances) was guessed to be
`TrackDefinition` ("2048 ships 20 track profiles"); the file's own text says
it is `WeaponSetDefinition`, and the real `TrackDefinition` (`205052969`, 10
instances, matching 2048's real ten circuits) was sitting right there in the
same census, unlabelled until this pass read the field-type pairs instead of
counting instances.

**A second finding worth flagging loudly**: `oag_race::Mode::Eliminator` is a
real, implemented mode - not a stub - and 2048's own
`TITLE.weapons.elimination` already names `weaponstats_Elimination_2048.xml`.
This lane's own brief anticipated Elimination might need refusing as
unsupported; checking directly instead of trusting that anticipation, all
four of `SP.xml`'s event kinds resolve to a working mode. Nothing on this
title needs the "refuse by name" path SP.xml's campaign would otherwise have
needed.

**2026-09-28: the user's own play observation ("2048 may restrict which craft
you can pick, or force one") is confirmed, and the field this project expected
to carry it was the wrong one.** `WOShipCreatorParams` is authored on zero of
`SP.xml`'s 141 events; the real mechanism, `GameModeBase_RegisterFields`
(`0x812b0e2a`, `docs/ghidra/functions/vita-2048-eu-v104/game-mode-base-fields.md`)
names two fields no prior pass had read: `M_PPLAYERSHIPMODELDATA` forces a
specific craft (14 events - all five `"* P Ship Challenge"`, four `E3_Demo*`,
five ordinary numbered events) and `M_bPrevent{Combat,Agility,Speed,Proto}Ships`
restricts choice to a subset (6 events, all "2050" bar one). `oag_2048::
campaign::craft` resolves the first onto `race::Options::team` and
`race::load_event` applies it, verified live (`--race --event "2048 - Event
4-2"` -> `Qirex2048\1`). The restriction mask is read and reported but **not
enforced, because the original has no craft-selection step on the campaign
launch path at all** to enforce it against - see "Open" below, closed
negative. Full write-up: `docs/formats/2048-campaign.md`'s "Craft choice"
section. Also surfaced, not chased: `M_PGRIDSHIPMODELDATA` authors the AI
grid explicitly on most events (a `teams_for_slots` replacement, unwired) and
the five/ten Ship/Phantom Challenge side events - "open on a fresh save" by
the unlock graph - also carry `M_RankRequired`, unread and unenforced.

## Open

- **The rank gate (`M_RankRequired`) on the Ship/Phantom Challenge side
  events.** This engine has no player rank at all; live verification needs a
  progressed save, which `data/extracted/vita/PCSF00007/base/savedata` does
  not ship (empty).
- **`GameModeObjective`'s own semantics: closed 2026-09-21, mostly.** See
  `docs/formats/2048-campaign.md`'s "The objective law" section -
  `M_OBJECTIVETYPE`'s four real ordinals (`FINISH`/`POSITION`/`KILLS`/
  `BEAT_VALUE`) are measured against every `(pass, elite)` pair the file's
  80 fully-authored events carry, and 2048's own medal law is genuinely
  two-tier (no third rung `M_PSECONDARYOBJECTIVE`/`M_PTERTIARYOBJECTIVE`
  ever authors). Still open within that: Elimination's own `BEAT_VALUE`
  metric (confidence under 50 for any guess - `oag_race::Standing::kills`
  does not fit the observed `25`-`100` targets), and three orphaned
  objective instances no event ever references.
- **The unlock graph: closed 2026-09-21.** `oag_2048::campaign::
  unlock_gates` folds every event's own incoming `M_PNEXTEVENT`/
  `M_PBRANCHEVENT` edge and its `M_PEVENTREQUIRED` into one prerequisite
  name; `oag_game::records::Store::record_campaign` persists a finished
  event under its own name; `oag_ui::frontend::Frontend::
  refresh_campaign_progress` folds a save into the map, once at boot. See
  `docs/formats/2048-campaign.md`'s "The unlock graph" section and
  `crates/game/tests/vita_2048_campaign_progress_ground_truth.rs`. Still
  chosen, not measured: whether *any* result or only a pass-or-better one
  opens the next event - `SP.xml` does not say, and this build reads
  `Store::campaign_medal`'s own `best_medal` (any earned tier) as the
  gating signal.
- **The `M_X`/`M_Y` -> screen-pixel projection for a native event is not in
  the data anywhere this pass checked.** The DLC tiers' own scale/bias
  table (`docs/ghidra/functions/vita-2048-eu-v104/frontend-campaign-map.md`)
  is a different, explicitly separate node set (`FE3DCanvas`'s
  `TouchCampaignHD_Item`/`TouchCampaignFury_Item`) and does not apply here -
  see `2048-campaign.md`'s own section on this. If the projection exists at
  all, it is compiled into the executable, not authored in any XML this
  pass opened. **2026-09-25: still true, but the map's own *scale* (not this
  per-event formula) is now measured off the reference captures rather than
  chosen** - see
  [2048s-front-end-is-read-and-not-wired.md](2048s-front-end-is-read-and-not-wired.md)'s
  own 2026-09-25 note and `docs/formats/2048-frontend.md`'s campaign-map
  row. That pass also ruled out one plausible shortcut: fitting the 47
  `linkedevent`-carrying `<CanvasLabel>`s' own `x`/`y` against this file's
  `M_X`/`M_Y` looks like it could be the projection, but the same label set's
  twenty `MPSeason01`-`20` entries carry no `linkedevent` and no relation to
  `SP.xml` at all, yet sit in the identical small coordinate range - so the
  fit is spurious, not a real one, and is not worth re-attempting without a
  decompile. **2026-09-25: the per-event detail screen (real game's tap
  target, not this build's now-removed bottom bar) was also searched for as
  an authored `NEWGUI` screen and is not one** - see
  [2048s-front-end-is-read-and-not-wired.md](2048s-front-end-is-read-and-not-wired.md)'s
  own 2026-09-25 note. `MapEvent::detail` (built from this file's own
  `M_TRACKDEF`/engine-mode/laps/weapon-set fields, `crates/game/src/boot/
  campaign2048.rs`) is still correct, real data - only where the front end
  draws it changed, not how it is derived here.
- **`Data\xml\MP.xml`'s own 230-instance season/level schema
  (`1114956821`/`425681076`) is unread beyond its field census.** Not
  `SP.xml`'s shape at all - see `2048-campaign.md`'s own section.
- **The `CanvasLabel linkedevent` count measured here (68 labels, 47 with a
  non-empty `linkedevent`, all 47 resolving) does not quite match
  [`2048s-front-end-is-read-and-not-wired.md`](2048s-front-end-is-read-and-not-wired.md)'s
  own earlier count of "all 69 of `Definition.xml`'s own `FE3DCanvas`
  labels."** Both numbers came off `data/plugins/frontend/NEWGUI/Definition.xml`
  in the base package; the one-label gap was not chased down (a different
  archive precedence, a different XML tool's tag-matching, or a genuine
  off-by-one in one of the two counts are all still possible) and this
  pass's own 68/47/45 is the one `2048-campaign.md` cites, measured with
  `oag_tables::fexml`/`oag_tables::mjolnir` directly rather than a text
  search.
- **The other three lanes' own boundaries were crossed once, narrowly, and
  flagged to the coordinator rather than merged silently.**
  `crates/game/src/app/headless.rs::run_race` needed one match arm to
  dispatch `--event` to `race::load_event` instead of `race::load` - the
  only call site in the workspace that actually invokes `race::load` for
  `--race`, and every other option for wiring the flag through would have
  required editing `race::Options`'s field list, which is built
  exhaustively (no `..Default::default()`) at ~60 call sites this lane does
  not own. See commit `cba5b94f` and the message sent to `team-lead`
  2026-09-21.

## Next Steps

1. Decompile `GameModeFactory::OnNewInst` (and whatever calls it per
   concrete event) to settle the `Race`-typedef-to-`GameMode_*`-class
   question above, if a caller ever needs to tell 2048's own Arcade/
   CheckPoint/SpeedLap/Zombie races apart rather than treating them all as
   `EventKind::Race` the way this pass does.
3. Read `Data\xml\MP.xml`'s season/level schema, if multiplayer's own
   progression ever needs the same treatment this pass gave `SP.xml`.
4. Chase the 68-vs-69 `CanvasLabel` discrepancy against
   `2048s-front-end-is-read-and-not-wired.md`'s own count, if the exact
   number ever matters for something (e.g. asserting a full front-end/data
   parity in a ground-truth test).
5. If a native `M_X`/`M_Y` -> pixel formula is ever wanted (e.g. drawing 2048's
   own campaign map the way the DLC tiers' `FE3DCanvas` hotspots are already
   understood to place), a Ghidra pass over the base-campaign refresh path is
   the way in - out of this lane's own scope entirely this time.
6. **Superseded 2026-09-28, in the other direction from the 2026-09-28 entry
   above**: `M_bPrevent*Ships` *is* enforced by the original, at
   `GameModeBase_IsShipTypeAllowed` (`0x812b41da`), called from a
   previously-unlocated native screen - the campaign map's own per-event card
   (`docs/ghidra/functions/vita-2048-eu-v104/campaign-event-card.md`), not
   `TeamSelection_Screen.cpp`. This project now enforces the same gate at
   `oag_ui::frontend::campaign_map::Frontend::launch_selected_event`. See
   `docs/formats/2048-campaign.md`'s "Craft choice" section for the full
   finding. Still open: the card's own *layout* (photo backdrop, per-event
   art, pagination dots) was not decompiled past its three buttons' own hit
   rects, so building that screen for real is still its own, separate piece
   of work - see `campaign-event-card.md`'s own "not chased" note on the
   `M_X`/`M_Y` projection its draw call also computes.
   **Card pages finished 2026-09-29** (branch `2048-card-pages`): the
   `BEAT_VALUE` wording is read (per-mode `vtable+0x6c` slot: SpeedLapRace
   `BEAT M:SS`, Zone `ZONE TARGET : n`, the rest `SCORE n POINTS`, which is
   in the string table after all), page kinds `1` (leaderboard tabs) and `4`
   (rules) draw, `BuildPageList` is mapped field by field, the kind line
   and mode icon follow the class (`GameMode_GetKindLabel`: the 13 timed races
   are `TIME TRIAL`), and Zone cards do have title, `Zone<Name>` photo and
   emblem (`M_TRACKDEF` is authored on them). **Still open**: page kind `2`
   (trophy and cup art, `FUN_81052fb4`: find where `DAT_816c76fc..` are loaded
   and the ten named events' images), the weapon callout of the rules page
   (`FUN_810626ce`), the elite-pass row of the objective page, the record row
   of the leaderboard (needs a per-event result store), and the placement of
   the forced craft's two quads (`FUN_81061808`). Capture a card with
   `--until card:N:EVENT NAME` (unlocked events only). The map draws the
   whole timed class (53 events, 13 of them laps races) with `speed_mode`.
   **Card built 2026-09-29** (branch `2048-event-card`): layout recovered from
   `CampaignEventCard_DrawPanel` and friends, the photo/emblem/glyph art found
   in `NewImages` (no XML names it), and `oag_ui::frontend::event_card` draws
   it with pointer support - see `docs/formats/2048-campaign.md`'s "The event
   card". **2026-10-05** (branch `v2048-campaign-card`): ~~page kind `2`~~
   (trophy and cup art: the nine named elite trophies and three cup finals, found
   in `FrontEnd_LoadTrophyTextures` `0x8104d1d0`), ~~the weapon callout~~
   (`FUN_810626ce`: the law, the constructors' defaults and the icon order are
   read; drawn on the rules page and the objective page's glyph row), ~~the elite
   row~~ and the trophy glyph of the objective page, ~~the restriction glyphs~~
   and forced craft on the glyph row, and ~~the forced craft's two quads~~
   (`FUN_81061808`, disassembled) are drawn - evidence in
   `docs/ghidra/functions/vita-2048-eu-v104/weapon-callout.md`. **Still open, in
   order of player impact:** (a) page kind `3` (`FUN_81052810`, probably
   unreachable) and the leaderboard's personal record row (a per-event result
   store - `oag_game::records::Store` keeps only the medal today); (b) the
   slide-in/fade animation; (c) the objective page's forced-craft scale (chosen
   0.7) and the trophy heading's `320.0` fit; (d) verify the page order and the
   callout placement against a live Vita3K frame of an event with weapons, a
   trophy event and a passed event - no reference frame exists for any of them;
   (e) the thin vertical line at the left edge of the callout icons in captures,
   unchecked: texture content or sampling.
