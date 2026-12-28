# Persistence: what survives a restart, and where it lives

This is a map of the files this project writes to a player's own
machine, not inside the repository or the disc image. All of them live under
`<config dir>/oag/` - `dirs::config_dir()`'s answer, which is
`$XDG_CONFIG_HOME/oag` (or `~/.config/oag`) on Linux, `~/Library/Application
Support/oag` on macOS, and `%APPDATA%\oag` on Windows - except the replays row,
which is under `<data dir>/oag/` (`dirs::data_dir()`, where `photos/` already is).

| File | Owner module | What it holds |
| --- | --- | --- |
| `settings.toml` | `crates/game/src/settings.rs` | Display, graphics, audio, controls, and the last-picked race options - one row per key, rewritten canonically every run. Declares [`settings.tosd`](../../schemas/v1/settings.tosd) on its first line (`toml-schema = { ... }`, [TOML Schema](../formats/toml-schema.md)); a file without it loads and gets it on the next rewrite. |
| `pilots/*.toml` | `crates/raceplay/src/pilots.rs` | Player-authored AI opponents - one file per pilot, hand-editable, never rewritten wholesale. |
| `records.toml` | `crates/records` (schema, parse, text); `crates/game/src/records.rs` (the desktop's file) | Best lap, best total time and the last result, per circuit/mode/class. This page. |
| `device-lost.txt` | `crates/game/src/app/device_loss.rs` | Left when the GPU device was lost, read and removed by the next run, which says so over its main menu. Plain text: the reason, then wgpu's message. [Device loss](device-loss.md). |
| `ghosts/<title>/<mode>/<class>/<track>.oagr` | `crates/game/src/ghosts.rs` | The best lap raced as a ghost in Time Trial and Speed Lap, one replay file per `records.toml` key, written only when a lap beats it, off the frame thread (`ghosts::save_in_background`; the process joins it through `records::finish_background_saves`). See [ADR-0055](adr/0055-replays-are-inputs-and-a-ghost-is-poses.md). |
| `<data dir>/oag/replays/{auto,saved}/oag-<title>-<unix seconds>-<n>.oagr` | not built | A whole race: its inputs, hashes and pose track, one `.oagr` per race. `auto/` is a ring (the last 20 races, 32 MiB), `saved/` is the player's own and never pruned. The `<data dir>` is `dirs::data_dir()`'s, where `photos/` already is. Designed, not written yet: [ADR-0087](adr/0087-a-replay-and-photo-mode-share-one-timeline.md), "Whole-race recording and saving". |

Read `settings.rs`'s and `pilots.rs`'s own module docs first if you have not -
`records.rs` follows the first's file shape and diverges from both on error
handling, and this page assumes both are already familiar rather than
re-explaining them.

Every file in this table that the game rewrites is written atomically
([ADR-0095](adr/0095-every-file-under-the-profile-folder-is-written-atomically.md)): the new
content goes to `<file>.tmp` beside it, is flushed, and is renamed over the old file, through
`oag_game::profile` (`write`, `write_bytes`, `write_private`). A crash mid-save leaves the previous
file; a `<file>.tmp` left behind is ignored on load and replaced by the next save. The rejoin
record (`<state dir>/oag/`) and `identity.toml` (owner-only) go the same way. The web build keeps
`settings.toml`, `records.toml` and `music.toml` as one `localStorage` item each, which is already
all or nothing.

## What is in `records.toml`

One `[[records]]` row per `(title, track, mode, class)` combination a player
has actually raced. A title with no circuits played yet simply has no rows -
see the `oag-records` crate doc, "no circuit list is hardcoded here".

```toml
[[records]]
title = "wipeout pulse"
track = "data\\environments\\16_track\\track.vex"
mode = "single_race"
class = "venom"
best_lap_ticks = 1987
best_total_ticks = 6042
last_finished = true
last_place = 2
last_laps_completed = 3
last_tick = 6042
last_best_lap_ticks = 1987
best_medal = "gold"
best_points = 3
last_medal = "gold"
```

`title`, `track`, `mode` and `class` together are the key - see
[`oag_records::Key`](../../crates/records/src/lib.rs) for exactly how
each part is spelled and lower-cased. `best_lap_ticks` and
`best_total_ticks` are the two numbers worth keeping forever: the quickest
completed lap and the quickest *finished* race ever recorded on that row,
each only ever improving. The five `last_*` fields are the most recent race
on that row, whatever it says - better or worse than the standing best,
because "last" is a different question than "best".

A `zone` row keeps no lap or race time and holds `best_zone`, `best_perfect_zones` and
`best_score` instead ([race-modes.md](../gameplay/race-modes.md#what-a-zone-run-records-2026-12-11)).

`best_medal`, `best_points` and `last_medal` are the campaign medal fields,
added 2026-09-09 once `oag_tables::race_campaign::Cell::evaluate_medal`
reimplemented `Cell_EvaluateMedal`'s law - see
[`docs/formats/race-campaign.md`](../formats/race-campaign.md). `Medal` is
serialized as a lowercase word, never the bare ordinal the original's own
`0 = gold` convention would suggest: the in-race HUD carries a *different*
medal-tier ordinal running the opposite direction, so a stored integer would
misread. **`best_medal`/`best_points` are `None` on every row today**, not
because the law is unimplemented but because nothing yet selects *which*
campaign cell a real race was run against, or converts that race's result
into the value `evaluate_medal` wants - see
[`oag_records::Observation::campaign_medal`](../../crates/records/src/lib.rs)'s
own doc, and the join proven with an invented cell in
`crates/game/tests/campaign_medal.rs`.

Every value is ticks (`u32`/`u64`), the same unit `oag_hud::format_lap_time`
already takes, never a formatted string - formatting is a presentation
concern, and this file is not one.

## Loyalty: one total per team, across titles

`[[loyalty]]` rows are keyed by the team's **shared identity** (`oag_title::team`), not by title:
Feisar's total counts in Pulse, Pure, HD, 2048 and Omega. Each title lists its team ids and the
identity each stands for in `Title::teams`; an id not listed is its own case-folded spelling, so
`AG_Systems` and `ag_systems` meet with no table. How a race earns points stays each title's law
(Pulse's `award`, HD's `oag_hd::loyalty`); each title's unlock thresholds stay its own, and an
`<Unlock Team="any">` row ranges over **that title's roster only** (`Store::loyalty_best`), so
Omega's `Tigron` opens nothing in Pulse. **Keyed by the team, never by the directory the race
was flown out of**: a variant is a directory under a team, not a team - the twelve HD-era teams
declare one `PI_Team` each with their reskins as `PI_TeamModel` rows
(`docs/formats/race-setup.md`, "HD-era model unlocks") - and a race reaches the records with the
combined id (`Assegai_c1`), which `Title::team_identity` resolves to `assegai` through the title's
own variant table (`RaceDefaults::base_team`). Keyed by the directory instead, a concept-skin race
would never move the total its own `SKIN1` gate asks for, and `Results`' name column
(`oag_game::results_tables::team_key`) would print a team the award did not bank into - the two
now resolve through the one rule, and both drop a livery half first (`split_livery`): `apply_grid_teams`
(`crates/raceplay/src/load/roster.rs`) copies an event's authored `grid_teams` row verbatim into a
slot, so a `Feisar_c1@livery4` can reach `Results` with the livery still on it. Pinned by
`crates/records/src/tests.rs::a_variant_race_credits_its_team_not_its_directory`.
**Earning (2026-10-16, `Title::loyalty`)**: every title pays its finished races
into the shared total, under the law its data names:

| Title | Law | Origin | Banked by |
| --- | --- | --- | --- |
| Pulse | Pulse's `Race_ComputeLoyaltyAward` (95, live) | measured | the EndRace Rewards flow |
| HD / Fury | HD's `0x00023f98` (82, static) | measured | the EndRace Results flow |
| Omega | HD's law, repeated in Omega's own `0x016544a0` (80, static) | measured | the session, when the result is saved |
| Pure | Pulse's | inherited: Pure's executable and data carry no loyalty (85) | the session |
| 2048 | HD's, via Omega's `Race_ComputeLoyaltyAward` (2026-10-16) | inherited from Omega: 2048 earns XP (a separate per-profile rank system, not loyalty, 84: `vita-2048-eu-v104/xp-award.md`), carries no loyalty (75). XP is not kept by this project | the session |

Evidence: `docs/ghidra/functions/ps4-omega-eu/endrace-loyalty.md`,
`psp-pure-usa/loyalty-absent.md`, `vita-2048-eu-v104/loyalty-absent.md`. Omega has two
rules this project does not model (an unnamed rules object doubling the kill rate and a
forced x3 flag, confidence 65). Neither Pure's nor 2048's screens show the award; it only
feeds the shared total the Pulse/HD-gated unlocks and HUD skins read.

Ids that differ but are one team (ruling 2026-10-16), merged in each title's
`TEAM_IDENTITIES`:

| Ids | Shared identity |
| --- | --- |
| Pulse `Mantis` = HD, 2048, Omega `Mirage` | `mirage` |
| `Feisar2048`, `Qirex2048`, `Piranha2048`, `AG_Systems2048`, `Auricom2048` = `Feisar`.. | the base team's |
| Omega `Tigron_x` = `Tigron` | `tigron` |
| Pure `Medievil` | its own (no counterpart elsewhere) |

The store reads only this shared per-team format; nothing is released, so there is no
migration path for rows an earlier build kept per title.

**One row per team.** `Store::add_loyalty` finds a row by key, so the table has no room for a
second row for one team: a file that holds one is malformed, and the first row would win every read
while the rest would be read by nothing and rewritten on every save. `parse` folds such a row into
the team's row - summed, capped at `100000` after the fold, since a row is what has been banked -
and names each fold in `notes`.

**What the fold can do is normalise spelling, nothing more.** `parse` knows no title, so it cannot
apply the identity table above: a key is trimmed and lower-cased, and a key whose identity is
spelled differently from the key itself stays under its own spelling - a row keyed `Mantis` is kept
as `mantis`, not `mirage`, and still reads `0`. A file this build writes needs no note, because
every row it writes is already keyed on the identity through `Title::team_identity`.

## `[dev]` in `settings.toml`

`[dev] unlock_everything` (bool) opens every gate like `--unlock-all`. **Absent means on in a
debug build** (`cfg!(debug_assertions)`), ignored in release. The table is kept intact when a
release build rewrites the file. A test or capture that checks locked state writes
`unlock_everything = false` into its own settings. The key is in
[`settings.tosd`](../../schemas/v1/settings.tosd) with the rest of the file.

## Where a race's result is captured, and why there are two sites

**Never from inside `Race::tick`.** This project's core architectural rule -
the simulation must not know a renderer, or by extension a save system,
exists - applies here exactly as it does to the scoreboard the results table
is already built from. Nothing in `oag-race`, `oag-gameplay`, `oag-ai` or
`crates/raceplay/src/` calls into `records.rs`, imports it, or knows it
exists.

Two places in the composition root do, both reading `Race`'s already-public
state after the fact:

1. **`Session::frame`**, in the match arm that already exists for "the race
   has finished" (`crates/game/src/app/session/frame.rs`). Guarded by a
   `result_saved` flag on `RaceStage` so the once-per-tick arm saves exactly
   once, on the tick the transition happens, not on every frame the results
   table is on screen afterwards.
2. **`Session::escape`** (`crates/game/src/app/session/escape.rs`), on
   leaving a `Stage::Race` - whether that is a player backing out to the
   menus, or an unfinished `--race` run quitting outright. Guarded by the
   same flag, so a race already saved on finishing does not get saved again
   for nothing new to say.

**`result_saved` means "since this stage last became live", not "ever".** An
*unfinished* race `escape` leaves is paused under the menus on the activity
stack rather than discarded (`Session::stack`, ADR-0099), keeping the same
`RaceStage` - flag included - across the trip through the menus, and
`Session::resume_race` pops back to it. A finished race popped back to (under a
replay watch) keeps the flag set: its result was saved when it finished. Left set, a Speed Lap lap improved after
resuming would never be recorded, and a Time Trial escaped mid-race and then
resumed to a real finish would have that finish silently swallowed by the
finish arm's own guard. `resume_race` clears the flag back to `false` on the
way out of a park for exactly this reason - found by reasoning through the
resume path during review, not by a test, since neither capture site's own
unit tests touch `Session` at all.

The second site exists because `oag_race::Mode::laps_target` is `None` for
Speed Lap and Zone: a Speed Lap finishes only through END SESSION and a Zone run
only on its craft's destruction, and Speed Lap's entire purpose is a fast lap time. Leaving a race is the one
exit every mode has in common; finishing is not. See ADR-0049 for the full
reasoning, including what this still cannot catch (a hard quit or a crash
between the last `escape`/finish and the moment it happens - `records.rs`'s
own module doc names this as a known, accepted gap rather than a silent one).

**What the finish announces is judged against the store as it stood before the
run's first filing**, not as the finish finds it: every pause files the run
(through the second site), so by then the row already holds its best lap and an
Omega event its medal. `RunContext::filed` keeps the run's own records row and that
medal from before the first filing, and the finish compares the personal best
against the row and takes the unlock cards' "before" profile with the medal set
back (`speed_lap_hd_ground_truth`, `speed_lap_2048_ground_truth`). An Omega event
paused after its pass and then restarted or quit keeps the medal and shows no card.

**A 2048 campaign event files nothing until its race ends**
(`oag_title::Campaign::events_file_at_race_end`), as the original does
([pause-quit.md](../ghidra/functions/vita-2048-eu-v104/pause-quit.md)): no medal,
XP, records row or ghost at a pause, so QUIT and RESTART keep none of them.
Lifetime play statistics still count, and a speed lap's RESTART keeps its best lap
(`unlock_cards_pause_2048_ground_truth`, `speed_lap_2048_ground_truth`).

Both sites build the same `oag_records::Observation` off the same
helper, `RaceStage::observation` (`crates/game/src/app/race_stage.rs`), so
the field list only has to agree with `oag_game::records` in one place.

**Only `Session::frame`'s finish arm also builds a
`oag_records::PersonalBest`** - see "the results table" below - because
that is the one site whose race actually has a `scoreboard::Board` for it to
be drawn on; `Session::escape` leaves before a results table exists on the
two modes it alone captures.

### Network races

A LAN or online race moves the lifetime statistics a race moves offline (laps, and race time per
mode; there is no race counter) and the team's loyalty, and nothing in the records: no best lap,
total, medal, ghost, campaign result or XP.
`Session::count_network_race` files it, for this machine's own craft, at two points: the finish
(`build_endrace`, every person in) and leaving for the menus (`open_menus_from`, the one way
out: ESC, a lost link, a server that ended the race, BACK from the results). A lost graphics
device files nothing: that run can REJOIN RACE, and would count the race twice. A game killed
or closed mid-race files nothing either, as single player does; the run that rejoins it then
counts the whole race, including the laps the away driver flew. A client that runs headless
with `--screenshot` writes no records file at all. A split screen's race is counted by neither
path, as offline (`net_rejoin_ground_truth`).

**Loyalty (decided 2026-12-22): every person is paid for their own race, under the law a race of
the same title pays offline.** Pulse and HD/Fury bank it as their results screen is built. Pure,
2048 and Omega bank none there and are paid by `count_network_race` on the call that files a
finish (`app/session/loyalty_award.rs`): once, to the team this seat flew (the run keeps the
server's pick, `join_raced`), by this seat's own laps, kills and zones, and not for a craft
destroyed out of the race. Leaving early pays nothing, and a run that ends on a lost device or a
killed game has finished nothing, so the REJOINed run is the only one paid
(`net_loyalty_ground_truth`). The award's title is the title that owns the player's copy, so a
2048 and an HD player in one room are each paid for their own team.

**Which craft is "yours".** Every read on the end path takes the seat the server gave
(`SimRace::player_slot`, `endrace::own::OwnRun`), never slot 0 or the board's first person row: a
joiner's loyalty, scored (HD Eliminator) place, Zone table and statistics, and the highlight on
Pulse's Eliminator and Tournament tables were another person's before (`net_own_results_ground_truth`).

## The results table

`crate::scoreboard::draw_list` draws up to two extra lines under the `RACE
TIME` footer, in the same all-caps convention every other label on the panel
already uses:

- `PERSONAL BEST LAP <time>`, shown whenever the row's own comparison has a
  best lap to report at all - which, after the very first race on a key, is
  always, since `Store::record`'s "seeded from itself" rule means a first
  race sets its own best lap.
- `BEST MEDAL <GOLD|SILVER|BRONZE>`, shown only when the row carries one -
  which, per "where a career system attaches" above, is never yet, since
  nothing selects a campaign cell for a real race.

Either line highlights in the same colour the player's own standings row
already uses (`scoreboard::PLAYER`) and appends `- NEW!` when *this* race is
the one that set the figure - `oag_records::PersonalBest::compare`'s
`lap_improved`/`medal_improved` flags, not re-derived by the drawing code.
`PersonalBest::compare` is a pure function of a `Record` (or none) and an
`Observation`, mirroring `Store::record`'s own best-of rule without calling
it - `Session::frame`'s finish arm reads the row `Store::get` returns
*before* folding this race's `Observation` in, because `Store::record`
mutates the row in place and the comparison needs "before" and "after" both.

A `--race --screenshot` capture (`crates/game/src/race_capture.rs`,
`crate::capture::run`) draws the same line, reading (never writing)
whatever `records.toml` already holds for the key it resolves the same way
`Stage::build_race_stage` does - see
`race::CaptureOptions::previous_best`'s own doc for why that path stays
read-only.

## The key: resolved once, at load, never re-derived

`RaceStage::result_key` is built once, in `Stage::build_race_stage`
(`crates/game/src/app/stage.rs`), from `race::Loaded::title` and the
`race::Options` the load was actually started from - not re-read later,
because neither is reachable from a finished or an escaped race stage any
other way. This is also why `Stage::build_race_stage` and `Stage::race` each
gained one more parameter, `track_entry: Option<&str>`: `race::Loaded` itself
carries no `.vex` entry name, only the geometry it resolved to, and the key
wants the disc's own path a menu-launched or `--race`-launched race was
actually requested with.

## What a bad file does, and does not, do

Unlike `settings.toml`, which fails the boot loudly on one bad value on
purpose - see that module's own doc for why a settings file is small enough
to want that - `records.toml` never fails a boot and never panics. A file
this build cannot fully make sense of degrades, in order:

1. **One malformed row** is dropped and logged; every other row is kept.
2. **The whole document not parsing as TOML at all** (a hand edit gone wrong: a crash during a
   save no longer produces one, ADR-0095) moves the file aside to
   `records.toml.invalid` next to itself, rather than overwriting it in
   place, and starts empty.
3. **No config directory on this platform** is silent - the same case
   `settings.rs` and `pilots.rs` both already treat as "nothing to persist
   to".

See `oag_game::records`'s own module doc, "deliberately not `Settings`'s own
rule on a bad file", for the reasoning, and its test module
(`crates/records/src/tests.rs`) for what each of the three cases above
actually asserts.

## Where a career system attaches

`Record` carries a best-ever campaign medal and its points, and the most
recent race's own medal - `oag_tables::race_campaign::Cell::evaluate_medal`
reimplements the law that produces one (`Cell_EvaluateMedal`). Still absent
is an unlock or a tournament standing. Two ways to grow this file further,
still additive, neither needing `Key`, `parse` or `Store::record` to change:

- A new `#[serde(default)]` **field** on `Record`, for something that is
  still one number per circuit/mode/class - the difficulty a medal was
  earned at, say.
- A new **sibling table** in the same file, alongside `[[records]]`, for
  something that spans more than one circuit - a tournament standing.

**2026-09-14: a campaign cell is now such a sibling table, `[[campaign]]`,
keyed on `(title, cell name)`.** This is the wiring the paragraph below used
to say was missing. The reasoning, in short: keying
a campaign medal by `(title, track, mode, class)` - `Key`'s own four parts -
would have meant two different cells that share a track/mode/class
overwriting one row, and a `Zone` cell's own `class="Zone"` cannot even
build a matching `Key` at all (a Zone launch races
[`Mode::fixed_class`](../formats/race-setup.md#the-speed-class-in-zone)'s Venom, not
the cell's own string). Keying on the cell's own `name` string instead is also what the
original measurably does - see
[race-campaign.md](../ghidra/functions/psp-pulse-usa/race-campaign.md)'s
"how a campaign event launches" - and needs no change to the four-part `Key`
at all. `Store::campaign_medal`/`Store::record_campaign` are the two new
methods; `oag_ui_screens::campaign::GridSummary::from_grid_with_medals`/
`CellSelection::with_medals` are what `Grid Selection`'s `Medals`/`Points`
rows and `Cell Selection`'s `Line6`/`Line7` read them through, fed by
`crates/game/src/app/campaign_stage.rs`.

The ordinary `[[records]]` row for a campaign race is still written too, at
its usual `(title, track, mode, class)` key - the two tables answer
different questions ("the best result on this track/mode/class" against
"what did this cell earn") and a campaign race contributes to both.

**2026-09-21: Wipeout 2048's own `SP.xml` campaign is the same
`[[campaign]]` table's second tenant**, keyed on `(title, event name)` the
same way a `PI_Grid` cell is keyed on `(title, cell name)` - no schema
change, same reasoning: 2048's own event names are unique the way a cell's
`name` is, and a track/mode/class key would collide across the many events
that share a circuit. `oag_2048::campaign::{event_objectives, EventOutcome,
Tier, evaluate_tier}` (`docs/formats/2048-campaign.md`'s "The objective law"
section) is this title's own medal law, read off `M_PASSOBJECTIVE`/
`M_ELITEOBJECTIVE` rather than reused from `Cell_EvaluateMedal` - 2048's
own law is genuinely two-tier (pass/elite, never a third authored rung),
where Pulse/HD's is three-tier (bronze/silver/gold). `RaceStage::observation`
(`crates/game/src/app/race_stage.rs`) maps `Tier::Elite` to `Medal::Gold`
and `Tier::Pass` to `Medal::Bronze` - **chosen, not measured, no confidence
score**: floor to floor and top to top, `Medal::Silver` never produced by
this title. `race::load_event` resolves the event's own objectives once, at
load (`race::Loaded::campaign_2048_event`), the same "resolved once, at
load" shape [`RaceStage::result_key`](#the-key-resolved-once-at-load-never-re-derived)
already follows, rather than re-parsing `SP.xml` at grading time.

The map itself never re-reads `records.toml` live: `oag_ui::frontend::
Frontend::refresh_campaign_progress` folds a `Store` snapshot in once, at
`Session::finish_loading`, because a race on this title never returns to the
touch front end within one process - see
`docs/formats/2048-frontend.md`'s "Wired" section. `MapEvent::requires`
(the unlock graph, `oag_2048::campaign::unlock_gates`) is disc-only and
carries no dependency on this file's own schema at all; only the tier
*earned* against a gate's own name comes from `[[campaign]]`.

**A mod campaign's own medal tiers (`[[medal-tier]]`, `docs/formats/custom-campaign.md`)
are kept by name** in the same `[[campaign]]` row: `best_tier`/`last_tier`, written only when the
tier is not the word of `best_medal`/`last_medal` (`best_medal` keeps the gold, silver or bronze
that stands in for it, `MedalTiers::class`, so the trophy and jingle code and every older reader
keep working). A row written before the keys existed has none and reads as the tier its
`best_medal` names; a disc campaign's row is the file it always was. The better of two results
is decided by the campaign's own tier order (`Store::record_campaign_tier`).

**A 2048 event also keeps its fastest finish**, `best_time_ticks` in its `[[campaign]]` row,
written at a finish (`Store::record_campaign_time`) and read for the HUD's `TARGET` once the
elite bar is beaten ([`2048-hud.md`](../formats/2048-hud.md), "The TARGET row").

## What is not built yet

There is still no records **browser** - a circuit list plus every stored best
time, reachable from the menus rather than only shown after a race just run
on that circuit. That is a bigger, separate piece, probably its own
`menu.toml` page (which, unlike the results table's own free text, *would*
need `string_id`s - see `scripts/check-strings.py`). Not started.

**A campaign cell now reaches `Observation::campaign_medal` for real**,
closing what this section used to describe as the gap:
`Session::launch_campaign_cell` (`crates/game/src/app/session/campaign.rs`)
resolves the cell's own track against the open source
(`crate::catalogue::Track::entry_name`, matched by the cell's own `track=`
id, which turned out to share `catalogue::Track::id`'s own spelling - no
mismatch to bridge there after all), maps `oag_tables::race_campaign::Mode`
onto the five `oag_race::Mode` this engine implements
(`oag_raceplay::campaign::race_mode_for_cell`, `None` for `Tournament`/
`Head2Head`/`Custom Grid`/`AI Race`, which refuse to launch and log why),
and carries the cell itself on the launch's `RunContext` (`Session::run`) through to
the race stage's (`RaceStage::run`). `RaceStage::observation` (`crates/game/src/app/race_stage.rs`)
evaluates the per-mode value and calls `Cell::evaluate_medal`:

- `Race` and `Time Trial` gate on `finished` - a running position or an
  in-progress clock is not a result, only a completed one.
- `Time Trial`'s value is the finish tick, converted to centiseconds.
  Confirmed against `Data\Plugins\grids\grid_00.xml`'s own authored
  targets, not merely inferred from the field list: a cell's gold sits at
  `10000`-`11500` (100-115 s), which is a **3-lap total**, not a lap -
  `race-modes.md` measures a 3-lap Venom race ending "around tick 7,500",
  ~125 s. This is new since the "Next Steps" line below was written, which
  had named `Observation::tick` without checking which quantity a real
  target actually measures.
- `Speed Lap`'s value is the best single lap, not the tick - checked the
  same way: `03_Track`'s own Speed Lap cell golds `4000` (40 s) against
  `laps="7"`, a fifth of a 7-lap total at the same pace and squarely one
  lap's own length. Gated on nothing, since the mode never finishes and the
  best lap so far only ever improves - unlike the tick, which would read as
  "however long the player happened to stay" on an escaped run.
- `Zone`'s value is `RaceState::zone`, the count of *completed* 10-second
  steps (`advance_zone` increments it only once a step finishes), gated on
  nothing for the same "only ever grows" reason as Speed Lap's lap.
- `Elimination`'s value is the player's own kill count, gated on nothing,
  same reason.

See `RaceStage::campaign_medal`'s own doc comment for the full per-mode
table and the worked evidence.

**Two things this pass chose rather than measured, both logged when they
happen:** a `Zone` cell's own `class="Zone"` is not a speed class this
engine's handling reads, so a Zone launch races at whatever class the RACE
page last had selected (no longer: Zone now races Venom,
[race-setup.md](../formats/race-setup.md#the-speed-class-in-zone)); and the campaign's own `skill`/`skillEasy`/
`skillHard` AI-difficulty curve (`AI_ResolveSkillScale`) is not
implemented, so every campaign launch uses the ordinary `[ai] difficulty`
setting rather than the cell's own figure. Neither invents a number the
disc does not author - both are documented gaps this engine already had
before the campaign could reach them, now visibly reached.

**Still not implemented: `Head2Head` at all** - no `oag_race::Mode` variant
exists for it, see `oag_raceplay::campaign::race_mode_for_cell`'s own doc.
`Tournament`'s own per-leg state is wired (`docs/gameplay/race-modes.md#tournament`).

**2026-09-23: grid-tier locking (`Unlock_GridPointsMet`) is wired too.**
`oag_tables::race_campaign::grid_points_met` reimplements the named-grid
comparison directly - `Unlock_GridName`'s target, matched case-insensitively,
against that grid's own `points_earned` and `required_points` - and
`CampaignStage::grid_slot_is_unlocked` (`crates/game/src/app/campaign_stage.rs`)
is what `Session::handle_campaign` gates `Grid Selection`'s own Confirm on,
in place of the display-only lock-glyph shortcut it used to reuse for the
purpose. See [race-campaign.md](../formats/race-campaign.md) and
`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "Grid0..Grid14:
what the gate actually evaluates".

## Where the campaign screens last stood (2026-10-29)

A `[[campaign_cursor]]` table in `records.toml`: one row per campaign (the
same `campaign_title` key, or a mod campaign's own records title) with the
grid `Grid Selection` was last on (by name) and `Cell Selection`'s `(x, y)`
slot. Written when the campaign closes, launches a race or the process ends
with it open, on a background thread (`records::save_in_background`). Absent
rows, or a grid a mod removed, open on the defaults. Page:
[`docs/ui/campaign-screens.md`](../ui/campaign-screens.md), "Where the
campaign reopens".

## The hidden events a player found (2026-11-12)

A `[[campaign_found]]` table in `records.toml`: one row per hidden 2048
campaign event the player has tapped (`title` is `campaign_title`, lower-cased;
`event` the map's event name). Written the moment the tap lands, on a
background thread (`records::save_in_background`); a file without the table is
an empty set. Page:
[`canvas-music-wave.md`](../ghidra/functions/vita-2048-eu-v104/canvas-music-wave.md),
"Wired: the reveal".

## The browsed campaign difficulty (2026-10-26)

The rung a player last stepped to on the campaign's cell screen (the `AI
difficulty` / `DifficultyButton` row, Square on the pad, a click on HD) is a
`[[campaign_difficulty]]` table in `records.toml`: one row per campaign title
(`title` is `oag_records::campaign_title`, lower-cased, so `wipeout
pulse` and `wipeout hd` never share a rung; HD and Fury share one). It is written
the moment the rung changes (`Session::handle_campaign`), not on Confirm, and
read when a cell screen opens (`oag_raceplay::campaign::screens::with_opening_difficulty`),
beating the title's fresh-profile default (Pulse Medium, HD/Fury Easy). A file
with no such table opens on the default. Checked on Pulse (PSP EU) and HD in
a real session: change the rung, quit, relaunch, the screen opens on it.
Pulse's footer item takes a click or tap too (`oag_ui_screens::campaign::pointer::difficulty_button_rect`,
a chosen rect around the authored `DifficultyButton` at x=210 y=252, PSP pixels), cycling and persisting the rung as the pad's Square does; the
`--menu-page cell-select` still opens on the saved rung on Pulse as on HD.
Omega draws HD's screen through the same stage and takes the same path (not
walked); Pure and 2048 have no cell screen with a rung.

## A port's records file

The ports' `settings.toml` is written the same way (two sealed copies, `copies::text` to read,
`copies::save` to write); only the check that a file is whole differs, being TOML alone. The
OPTIONS rows' `[audio]` and `[controls]` sections are `oag_raceplay::front::options`. A save takes long
enough to stall the menu, so a changed OPTIONS row stays in memory until its page is left, a
race starts or the program is closed (`front::options::Unwritten`), and the race reads it from
memory.

Every build keeps the same file through `oag-records` (`crates/records`): it takes text and
gives text, and reads no file, thread or clock. In order, a port:

1. reads the whole file; no file is an empty `Store::default()`;
2. calls `oag_records::parse(text)` and logs the returned notes. On `Err` it keeps the file as
   it is (moves or copies it aside) and **never writes over it**;
3. builds the race's `Key::raced(title.name, requested_circuit, loaded_circuit, mode.name(),
   class)`, as `oag-game`'s `app/stage.rs` does;
4. hands `store.get(&key)`'s `best_total_ticks` and `best_lap_ticks` to
   `oag_hud::RecordTarget::new`, which the HUD chases;
5. races, holding one `Counted::default()` for the run;
6. on leaving a race and at its finish, takes `race.core.observation()`
   (`SimRace::observation`, in `oag-raceplay`), or for a campaign cell
   `race.core.cell_observation(&CellRun)`, which adds the medal and the rung;
7. for a Detonator or Zone run, first calls `store.judge_score(&key, score, true)`: the
   only way a Detonator score reaches the row (a Zone's also travels in the observation);
8. writes the cell's campaign row and the record run with
   `oag_raceplay::campaign::filing::file_run`, which the desktop's finish and leave call too;
9. at a finish, banks the team's loyalty where the title banks it on its end screens
   (`campaign::loyalty::bank_endrace`, Pulse);
10. writes `store.to_text()` back.

The 3DS and the PSP do this: `records.toml` beside the program, `ports/psp/race/src/records.rs`
and `ports/n3ds/app/src/records.rs`, with `SimRace::file_record` for steps 6 to 8 and step 9 in
`ports/n3ds/drive/src/records.rs`. They write
off the tick, on a second thread, and only for a race a person drove: a test race, a scripted
drive, the autopilot's own lap and the figures pass file nothing. The finish files once, and so
does a leave before it; RESTART RACE files nothing, as on the desktop.

### Two copies, and which one stands

A port cannot replace a file in one step: the PSP's `std` cannot rename or sync, and the 3DS's
rename onto an existing file is unverified. So a port keeps two copies, and
`oag_records::copies` owns the order and what the pair means; a port supplies only read, write
and move-aside (`copies::Card`). Each copy opens with `# written by a console` and ends with
`# complete`, both TOML comments `parse` ignores without a note, so a desktop takes a port's
file as it is (`crates/records/src/copies/tests.rs::the_desktop_reads_a_ports_file_without_a_note`).

A save writes `records.toml.new`, reads it back, then writes `records.toml` and reads it back.
`.new` is only written while the main file is whole, so one of the two is whole at every moment,
across two cuts in a row too.

On load, and again before each save:

| Main file | `.new` sealed | Taken |
| --- | --- | --- |
| sealed and parses | any | main |
| missing | yes | `.new`, written back to main |
| unsealed and a start of `.new` (empty included) | yes | `.new`, written back to main: our write was cut |
| a start of the head line | no | nothing kept: the very first write was cut |
| unsealed, parses, not a start of `.new` | any | main: a file copied in from a desktop, sealed at the next save |
| does not parse and is none of the above (a hand edit of a sealed file included) | any | main moved to `records.toml.invalid`; `.new` if it is sealed and parses, else nothing |

**A copy that cannot be written or opened.** Where the restore fails (a full card), the other copy cannot be opened, or the move to `.invalid` fails beside a
whole `.new`, the whole copy is still what is loaded, and nothing is written until the pair can be
left as a save needs it: the save says why. `copies/tests.rs` fills the card and cuts the power at
every byte of the two writes, then loads and saves again.

If the move to `.invalid` fails and there is no whole `.new`, nothing is written that run. To reset a port's records, delete
**both** files: with only the main one deleted, `.new` brings them back.

A cut file can still parse, with fewer rows, so `parse` alone cannot tell a whole copy from a
half one; the two marker lines do.

**Leaving the program.** The PSP's HOME runs an exit callback that only raises a flag: the race
loop files as for a leave, waits for the writer, then the program exits, with the clock put back;
after about 2 s it exits regardless. The 3DS files after its main loop ends (HOME, power) and
joins the writer before exit.

**Checked on emulators only** (PPSSPP and Azahar): two saves in a row, and a main file cut at
100 bytes restored on the next start. On PPSSPP the program was also ended inside a settings save
(`savecut`, `docs/ui/save-notice.md`) with the second copy cut at 100 bytes, the main file cut
at 100 bytes and the main file cut to nothing: each next start loaded a whole file (the old value
in the first case, the new one in the other two). Records go through the same `copies::save`; a
cut in a records save was not run on an emulator. On PPSSPP the exit path was run by the program calling its
own callback, so the real HOME button and the callback's registration are untried. The real
consoles, the 3DS's HOME and power button, and a full card are unverified.

Ghosts are not kept on a port. A port's ghost would need the file side of `oag-game`'s
`ghosts.rs` over `oag-replay`.

Campaign, loyalty, found, seen, XP and cursor rows that a port does not read survive its write,
pinned by `crates/records/src/tests.rs::a_race_only_write_leaves_every_other_table_as_it_was`.
A port banks no loyalty and no XP. A desktop build also drops what it does not know: an unknown
table or key in a newer file does not survive an older build's write.
