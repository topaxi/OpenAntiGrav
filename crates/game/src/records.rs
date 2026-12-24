//! What a race leaves behind after the window closes: the best lap, the best
//! total time and the last result, per circuit, mode and speed class. A Zone run keeps its zone,
//! perfect zones and score instead of any time (`zone.rs`).
//!
//! Read from and written to `<config dir>/oag/records.toml` - a sibling of
//! [`crate::settings`]'s `settings.toml` and [`oag_raceplay::pilots`]'s
//! `pilots/*.toml`, in the same directory, and following the shape those two
//! already established: `#[serde(default)]` on every field, so an older file
//! keeps loading as this grows, and no version key - the file migrates by
//! what shape it is, not by a number it carries.
//!
//! # Where this is captured, and where it is not
//!
//! **Never from inside [`oag_raceplay::Race::tick`].** The simulation does not
//! know persistence exists - see `CLAUDE.md`'s core principle - so nothing
//! here is called from the gameplay crates at all. The composition root reads
//! [`oag_raceplay::Race`]'s already-public state (`world`, `finished`,
//! `places`) from outside the tick, at two moments: the tick a race's own
//! finish condition is first true, and whenever a player leaves a race that
//! has not - `escape`, or an unfinished `--race` run quitting outright. That
//! second path is why this cannot be built as "capture the finish and nothing
//! else": [`oag_race::Mode::laps_target`] is `None` for `SpeedLap` and
//! `Zone`, so [`oag_raceplay::RaceSim::finished`] never turns `true` for either
//! of them on its own - and Speed Lap is the one mode whose entire point is a fast lap
//! time. Leaving a race is the only exit every mode has in common, so what was set
//! there is captured on the way out rather than never.
//!
//! **What a hard quit (window close, a killed process) still loses**: what was
//! set in Speed Lap or Zone between the last `escape`/finish and the crash.
//! Nothing here runs on a timer or a background thread - see the module doc's
//! opening rule again - so there is no cheaper fix than writing on every
//! personal-best lap, which was deliberately not built: it would turn a
//! several-times-a-race lap crossing into a filesystem write, for a case
//! (`kill -9` mid-lap) this project has no other autosave story for either.
//! Recorded as a known gap rather than silently accepted.
//!
//! # The schema is chosen, not measured, and carries no confidence score
//!
//! The original stores race results in its own PSP save-data format, on its
//! own trigger (`"Race End Save"` - see `crate::scoreboard`'s module doc for
//! where that state name was found and why its own screen is not built). This
//! project has no obligation to match that layout: nothing here loads an
//! original save, so there is no original shape to be unfaithful to. Every
//! field below, and the file format itself, is this project's own choice.
//!
//! # Deliberately not [`crate::settings::Settings`]'s own rule on a bad file
//!
//! `settings.rs` treats a malformed value as an error that reaches the
//! player rather than a silently discarded default - "a typo should be
//! visible, not swallowed". A settings file with one bad key is small enough
//! to read and fix, and the game does not start until it is.
//!
//! A records file is a different kind of loss: it is the only copy of
//! however many races' worth of times a player has driven, nobody edits it by
//! hand, and refusing to boot over one bad row would hold an unrelated race
//! hostage to a write this module made itself. So the rule here is the
//! opposite one, on purpose - the same kind of deliberate divergence
//! [`oag_raceplay::pilots`]'s own module doc records for why *that* format does not
//! rewrite a hand-authored file:
//!
//! - **One malformed row does not lose the rest.** [`parse`] decodes the
//!   `records` array one entry at a time and keeps every row that decodes,
//!   dropping only the ones that do not - see its own doc.
//! - **A file that will not parse as TOML at all is moved aside, never
//!   overwritten in place.** [`load`] renames it to `records.toml.invalid`
//!   next to itself and starts empty, so whatever was in it is still on disk
//!   for a player or a future version to recover, and the next [`save`]
//!   cannot collide with the backup's name.
//! - **Nothing here ever panics.** [`load`] has no `Result` for exactly this
//!   reason: every failure it can hit - no config directory, a permissions
//!   error, a corrupt file - degrades to an empty [`Store`] plus a logged
//!   line, not a boot failure and not an `unwrap`.
//!
//! # Where a career system attaches
//!
//! [`Record`] carries a best-ever campaign [`Medal`] and its points, and the
//! most recent race's own medal - the law behind them
//! (`Cell_EvaluateMedal`/`Cell_MedalPoints`) was a sibling member's own
//! finding, recovered and reimplemented as
//! `oag_tables::race_campaign::Cell::evaluate_medal`, not guessed at here;
//! see `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`.
//! [`Observation::campaign_medal`] is what feeds both: [`RaceStage::observation`]
//! (`crates/game/src/app/race_stage.rs`) evaluates it once a race carries a
//! campaign cell on its run (`RunContext::campaign_cell`), and [`Store::record`] folds it into the
//! ordinary `[[records]]` row the way every other field is.
//!
//! **A second, cell-keyed table carries the same medal for a different
//! question.** `[[records]]` answers "what is the best result on this
//! track/mode/class", which a campaign race also contributes to; `Cell
//! Selection`/`Grid Selection` ask "what did *this cell* earn", which is not
//! the same key - two different campaign cells can share a track, a mode
//! and a class, and a `Zone` cell's own `class="Zone"` does not even round-
//! trip through [`Key`] (see [`CampaignRecord`]'s own doc for why). So
//! [`Store::campaign_medal`]/[`Store::record_campaign`] keep a sibling
//! `[[campaign]]` table, keyed on `(title, cell name)` alone - the same key
//! the original's own record store uses, per
//! `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "how a campaign
//! event launches" section - and neither [`Key`], [`parse`]'s `records`
//! handling nor [`Store::record`] had to change to add it.
//!
//! What is **still** not here: no unlock and no tournament standing - see
//! `docs/architecture/persistence.md`'s "where a career system attaches" for
//! the two ways left to grow this file further, both still additive.
//!
//! # No circuit list is hardcoded here, and none should ever be added
//!
//! [`Key::track`] is whatever entry name the race that just ran actually
//! loaded - the disc's own `.vex` path, not a name this module invented or
//! enumerated. A title with no circuits played yet simply has no rows; the
//! store is populated by racing, the same way [`oag_raceplay::pilots::Roster`] is
//! populated by a player's own files rather than by a list this project
//! ships.

use std::path::PathBuf;

use anyhow::{Context, Result};
use log::{error, warn};
use serde::{Deserialize, Serialize};

mod cursor;
mod difficulty;
mod found;
mod seen;

pub use seen::SeenCraftRecord;
mod lifetime;
mod loyalty;
mod score;
mod times;
use times::files_total;
mod zone;

mod medal;
/// The profile's XP total - see `xp.rs`.
mod xp;
pub use cursor::CampaignCursor;
pub use lifetime::{Counted, Lifetime, LifetimeRecord};
pub use medal::{Difficulty, Medal};
pub use zone::{FREE_PLAY_MODE, ZoneRun, is_zone_row, keeps_times};

/// Which circuit/mode/class a [`Record`] is about.
///
/// Every part is lower-cased on construction - see [`Key::new`] - so a class
/// spelled `"Venom"` in one place and `"venom"` in another lands on the same
/// row rather than opening a second one silently. This is a lookup key, never
/// shown to a player, so the case that survives here is not the case a menu
/// would want to display.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    /// [`oag_title::Title::name`], lower-cased.
    pub title: String,
    /// The archive entry name of the circuit's `.vex`, exactly as
    /// [`oag_raceplay::catalogue::Track::entry_name`] spells it, lower-cased.
    ///
    /// **The disc's own path, not [`oag_raceplay::catalogue::Track::id`] alone.**
    /// The entry name already carries the reversed-direction distinction
    /// (`track.vex` against `track_reversed.vex`), so a forward and a
    /// reversed run of the same circuit are two rows rather than one
    /// overwriting the other - which is correct, they are different lines to
    /// drive.
    ///
    /// **Never left as the caller's own "nothing was named" value.**
    /// A run with no `--track` files under the circuit `race::load` resolved
    /// ([`oag_raceplay::Loaded::circuit`]), through [`Key::raced`], so
    /// `"(no circuit)"` is reached only when a source offers no circuit at all.
    /// See [`Key::new`].
    pub track: String,
    /// [`oag_race::Mode::name`] - already lower-cased with underscores, so
    /// this is carried through unchanged.
    pub mode: String,
    /// The speed class, spelled the way [`oag_raceplay::Options::class`]
    /// carries it, lower-cased.
    pub class: String,
}

/// Named for [`Key::track`]'s last-resort fallback: a race whose source
/// offered no circuit at all still has to record *something* rather than
/// fail the capture. See `Session::handle_menu`'s own "this source offers no
/// circuit at all" warning.
const NO_CIRCUIT: &str = "(no circuit)";

impl Key {
    /// Builds a key, lower-casing every part - see the struct's own doc for
    /// why. `track` is `None` only on the path [`NO_CIRCUIT`] documents.
    #[must_use]
    pub fn new(title: &str, track: Option<&str>, mode: &str, class: &str) -> Self {
        Self {
            title: title.trim().to_ascii_lowercase(),
            track: track.unwrap_or(NO_CIRCUIT).trim().to_ascii_lowercase(),
            mode: mode.trim().to_ascii_lowercase(),
            class: class.trim().to_ascii_lowercase(),
        }
    }

    /// The key of a race that was asked for `requested` (`None` when the run named no circuit)
    /// and built on `circuit` ([`oag_raceplay::Loaded::circuit`]). A run that named none files
    /// under the circuit it raced, which is the title's default only when the source ships it.
    #[must_use]
    pub fn raced(
        title: &str,
        requested: Option<&str>,
        circuit: &str,
        mode: &str,
        class: &str,
    ) -> Self {
        Self::new(title, requested.or(Some(circuit)), mode, class)
    }
}

/// One race's outcome, read off [`oag_raceplay::Race`]'s already-public state
/// from *outside* the tick - see the module doc's "where this is captured"
/// section for why there are exactly two call sites and no others.
///
/// Deliberately primitives rather than a `&Race` or a `&Board`: this keeps
/// `records.rs` free of any dependency on `oag-race`, `oag-gameplay` or this
/// crate's own `race` module beyond what a caller already read off public
/// fields, which is what makes [`Store::record`] and [`laps_completed`]
/// testable with no disc, no GPU and no simulation step at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observation {
    /// Whether the race had reached its own finish condition:
    /// [`oag_raceplay::RaceSim::finished`]'s answer, except `false` for a race the player's
    /// craft was destroyed out of ([`oag_raceplay::SimRace::result_forfeited`]).
    pub finished: bool,
    /// The player's own race position at the moment of capture, from
    /// [`oag_raceplay::SimRace::places`]. Always `Some` for a race that had a
    /// [`oag_raceplay::Race`] to read at all.
    pub place: Option<u8>,
    /// Laps completed - see [`laps_completed`], which is what every caller
    /// builds this field with.
    pub laps_completed: u32,
    /// The player's own finishing tick if they had one, or however far the
    /// clock had got when the race was left. Ticks, never a formatted
    /// string - `oag_hud::format_lap_time` takes ticks too, so nothing
    /// here forces a caller to format before it can persist.
    pub tick: u64,
    /// The player's own quickest completed lap, in ticks - `None` if they
    /// never finished one.
    pub best_lap_ticks: Option<u32>,
    /// This race's own campaign medal, already evaluated by
    /// `oag_tables::race_campaign::Cell::evaluate_medal` and converted to
    /// this module's own [`Medal`] by the caller - this module knows
    /// nothing about a campaign cell's targets or mode, and never computes
    /// this itself. `None` both when the race was not run against a
    /// campaign cell at all, and when the cell's own law says the value
    /// scored met no medal.
    ///
    /// **Fed by a real race.** `RaceStage::observation`
    /// (`crates/game/src/app/race_stage.rs`) calls `RaceStage::campaign_medal`,
    /// which evaluates a real `oag_tables::race_campaign::Cell` once one is
    /// selected - see that method's own doc for the per-mode law. Still
    /// `None` for a race launched any other way (the ordinary RACE page,
    /// a two-title race page, `--race`), since none of those set a campaign cell on the race's run
    /// at all. See the module doc's "where a career system attaches" section.
    pub campaign_medal: Option<Medal>,
    /// **Wipeout HD/Fury only.** The rung [`Self::campaign_medal`] was
    /// evaluated against - `RunContext::campaign_difficulty`'s own doc names
    /// when this is `None` even with a campaign cell in play. Independent
    /// of whether [`Self::campaign_medal`] itself is `Some`: a run that
    /// scored no tier still ran at a real difficulty, and
    /// [`CampaignRecord::last_difficulty`] wants that regardless.
    pub campaign_difficulty: Option<Difficulty>,
    /// A Zone run's numbers, `None` in every other mode. A `Some` also means the run has no lap
    /// or race time to keep or compare ([`keeps_times`]).
    pub zone: Option<ZoneRun>,
}

/// Laps completed, for the `laps_completed` field of an [`Observation`].
///
/// [`oag_raceplay::scoreboard::build`]'s own rule, replicated here rather than
/// shared: that function takes a whole `Board` this module has no business
/// depending on - see [`Observation`]'s own doc - and the arithmetic is three
/// lines. A finished craft's own lap counter reads one past the target by the
/// time its finish tick is written, which is what the cap is for.
#[must_use]
pub fn laps_completed(lap: u32, finished: bool, laps_target: Option<u32>) -> u32 {
    match (finished, laps_target) {
        (true, Some(target)) => target,
        _ => lap.saturating_sub(1),
    }
}

/// One circuit/mode/class's whole history: the two records worth keeping
/// forever, and the last race run under this key.
///
/// `#[serde(default)]` on every field but the four key ones, which
/// [`parse`] would already refuse a row missing - so a field this build adds
/// later is absent rather than refused on a file an older version wrote, the
/// same promise `settings.rs`'s own `Settings` makes. See the module doc's
/// "chosen, not measured" and "where a career system attaches" sections.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// See [`Key::title`].
    pub title: String,
    /// See [`Key::track`].
    pub track: String,
    /// See [`Key::mode`].
    pub mode: String,
    /// See [`Key::class`].
    pub class: String,
    /// The quickest completed lap ever recorded on this row, in ticks.
    /// `None` until one race here completes one.
    #[serde(default)]
    pub best_lap_ticks: Option<u32>,
    /// The quickest *finished* race on this row, in ticks. `None` until a
    /// race here actually finishes - an abandoned Speed Lap contributes to
    /// [`Self::best_lap_ticks`] alone, never to this.
    #[serde(default)]
    pub best_total_ticks: Option<u64>,
    /// Whether the most recent race on this row finished.
    #[serde(default)]
    pub last_finished: bool,
    /// The most recent race's position, from [`Observation::place`].
    #[serde(default)]
    pub last_place: Option<u8>,
    /// The most recent race's completed laps.
    #[serde(default)]
    pub last_laps_completed: u32,
    /// The most recent race's own tick - the finish tick if it had one, the
    /// tick it was left on otherwise.
    #[serde(default)]
    pub last_tick: u64,
    /// The most recent race's own best lap, which may differ from
    /// [`Self::best_lap_ticks`] whenever this race was not the fastest one
    /// ever driven on this row.
    #[serde(default)]
    pub last_best_lap_ticks: Option<u32>,
    /// The highest score ever kept on this row: a Detonator run's, `None` before one has scored
    /// (see [`Store::judge_score`]).
    #[serde(default)]
    pub best_score: Option<u32>,
    /// The highest zone a Zone run on this row reached, and the most perfect zones: see
    /// [`Store::zone_best`]. [`Self::best_score`] holds its score.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_zone: Option<u32>,
    /// As [`Self::best_zone`], for perfect zones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_perfect_zones: Option<u32>,
    /// The best campaign medal ever earned on this row - never downgraded,
    /// the same "best-of" rule [`Self::best_lap_ticks`] follows, using
    /// [`Medal::better`]. `None` until a race on this row carries an
    /// [`Observation::campaign_medal`] - which, today, is every race: see
    /// that field's own doc for why nothing feeds it yet.
    #[serde(default)]
    pub best_medal: Option<Medal>,
    /// The points [`Self::best_medal`] is worth - always
    /// `Self::best_medal.map(Medal::points)`, kept as its own field so a
    /// reader of the file sees the number a career total would sum without
    /// also having to know the medal-to-points law. [`Store::record`] is
    /// the only writer, and keeps the two in sync.
    #[serde(default)]
    pub best_points: Option<u32>,
    /// The most recent race's own campaign medal - may differ from
    /// [`Self::best_medal`] whenever this race was not the best one ever
    /// driven on this row. `None` for a race with no campaign cell in
    /// play, the same "last" semantics every other `last_*` field already
    /// carries.
    #[serde(default)]
    pub last_medal: Option<Medal>,
}

impl Record {
    fn key(&self) -> Key {
        Key {
            title: self.title.clone(),
            track: self.track.clone(),
            mode: self.mode.clone(),
            class: self.class.clone(),
        }
    }
}

/// What a finish transition's own results-table comparison looks like: the
/// row's standing bests, and whether the race that just ran is the one that
/// set them - read once, at the same capture site that persists an
/// [`Observation`] into a [`Store`], and drawn by `crate::scoreboard`.
///
/// **A pure function of a `Record` and an `Observation`, on purpose.** It
/// mirrors [`Store::record`]'s own best-of rule rather than calling it, so a
/// caller can compare *before* merging without a second, mutated `Store` to
/// read back - `Session::frame`'s finish arm needs exactly that: the row as
/// it stood before this race, to say whether this race is the one that moved
/// it. Testable with no disc, no GPU and no `Store` at all, the same
/// guarantee [`laps_completed`] and [`Observation`] itself already keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PersonalBest {
    /// The best lap on this row once this race is folded in - this race's own
    /// lap when it improved on what stood before, the standing one otherwise.
    /// `None` only when neither this race nor any before it ever completed
    /// one.
    pub best_lap_ticks: Option<u32>,
    /// Whether *this* race is the one that set [`Self::best_lap_ticks`] -
    /// `true` for the first race ever run on a row, the same "seeded from
    /// itself" rule [`Store::record`]'s own tests carry.
    pub lap_improved: bool,
    /// The best finished time on this row once this race is folded in. `None`
    /// when no race on this row, including this one, has ever finished.
    pub best_total_ticks: Option<u64>,
    /// Whether this race is the one that set [`Self::best_total_ticks`].
    /// Always `false` when `obs.finished` was `false`: an abandoned race has
    /// no total to compare, so it cannot be the one that set it.
    pub total_improved: bool,
    /// The best campaign medal ever earned on this row once this race is
    /// folded in. `None` until a race here - this one or an earlier one -
    /// carries a medal at all, which today is never: see
    /// [`Observation::campaign_medal`]'s own doc.
    pub best_medal: Option<Medal>,
    /// Whether this race is the one that set [`Self::best_medal`].
    pub medal_improved: bool,
}

impl PersonalBest {
    /// Compares `obs` against `previous` - the row [`Store::get`] returned
    /// for this key *before* `obs` was folded into the store, or `None` for a
    /// key with no row yet.
    ///
    /// **Every "improved" flag means "this race", not "ever".** A previous
    /// [`Medal::Gold`] and this race's own [`Medal::Silver`] leaves
    /// `best_medal` at gold and `medal_improved` at `false` - the standing
    /// medal did not move, whatever this particular race scored.
    #[must_use]
    pub fn compare(mode: &str, previous: Option<&Record>, obs: &Observation) -> Self {
        let timed = obs.zone.is_none() && keeps_times(mode);
        let previous_lap = previous.and_then(|record| record.best_lap_ticks);
        let new_lap = obs.best_lap_ticks.filter(|_| timed);
        let (best_lap_ticks, lap_improved) = match (previous_lap, new_lap) {
            (None, new) => (new, new.is_some()),
            (Some(prev), None) => (Some(prev), false),
            (Some(prev), Some(new)) => (Some(prev.min(new)), new < prev),
        };

        let previous_total = previous.and_then(|record| record.best_total_ticks);
        let total_counts = obs.finished && timed && files_total(mode);
        let (best_total_ticks, total_improved) = if total_counts {
            match previous_total {
                None => (Some(obs.tick), true),
                Some(prev) => (Some(prev.min(obs.tick)), obs.tick < prev),
            }
        } else {
            (previous_total, false)
        };

        let previous_medal = previous.and_then(|record| record.best_medal);
        let (best_medal, medal_improved) = match (previous_medal, obs.campaign_medal) {
            (None, new) => (new, new.is_some()),
            (Some(prev), None) => (Some(prev), false),
            (Some(prev), Some(new)) => (Some(prev.better(new)), new < prev),
        };

        Self {
            best_lap_ticks,
            lap_improved,
            best_total_ticks,
            total_improved,
            best_medal,
            medal_improved,
        }
    }
}

/// The tier names of a campaign that has no list of its own, best first.
const STANDARD_ORDER: [&str; 3] = ["gold", "silver", "bronze"];

/// What a campaign race earned: the tier's name, the gold, silver or bronze it stands in for
/// (`MedalTiers::class`), its points, and every tier name of its campaign, best first.
#[derive(Debug, Clone, Copy)]
pub struct TierEarned<'a> {
    /// The tier's name.
    pub name: &'a str,
    /// The class kept in [`CampaignRecord::best_medal`].
    pub class: Medal,
    /// The tier's points, kept in [`CampaignRecord::best_points`].
    pub points: u32,
    /// The campaign's tier names, best first.
    pub order: &'a [&'a str],
}

/// One campaign cell's whole history, keyed on the cell's own `name` rather
/// than on [`Key`].
///
/// **Why a sibling table rather than a fourth field on [`Key`].** The
/// original hashes the cell's own `name` string for its record-store key
/// (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "how a campaign
/// event launches" section), not a track/mode/class tuple, and a cell's own
/// `class` is not always a usable lookup key even if it were: a `Zone` cell
/// authors the literal `class="Zone"`, `Cell::speed_class` answers `None`
/// for it, and `Race::start` falls back to whatever class was last selected.
/// A `Key` built from `cell.class` at read time would therefore not match
/// the `Key` `setup.class` built at load time, and a medal earned there
/// would write once and never read back. Keying on the cell's own name
/// alone has no such mismatch, matches the measured mechanism, and needs no
/// change to [`Key`], [`parse`] or [`Store::record`] - see
/// `docs/architecture/persistence.md`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignRecord {
    /// [`oag_title::Title::name`], lower-cased - see [`Key::title`].
    pub title: String,
    /// The cell's own authored `name`, e.g. `"grid0_2_1"`, lower-cased.
    /// Never a grid/cell index pair - see this struct's own doc.
    pub cell: String,
    /// The best medal ever earned on this cell - never downgraded, the same
    /// best-of rule [`Record::best_lap_ticks`] follows, via [`Medal::better`].
    #[serde(default)]
    pub best_medal: Option<Medal>,
    /// [`Self::best_medal`]'s points, kept alongside it for the same reason
    /// [`Record::best_points`] is: a reader of the file sees the number a
    /// career total would sum without also knowing the medal-to-points law.
    #[serde(default)]
    pub best_points: Option<u32>,
    /// **Wipeout HD/Fury only.** The rung [`Self::best_medal`] was earned
    /// at - `#[serde(default)]`, so a file [`Self::best_medal`] already
    /// existed in before this field did (every row written before the field, and
    /// every Pulse row forever) loads as `None` rather than refusing to
    /// parse. `oag_ui_screens::campaign::hd::hd_medal_frame`'s own doc names the
    /// default it falls back to when a saved medal carries no difficulty at
    /// all. See [`Store::record_campaign`] for how the two are kept
    /// together.
    #[serde(default)]
    pub best_difficulty: Option<Difficulty>,
    /// The most recent race run against this cell's own medal - `None` both
    /// for a cell never raced and for a run that scored no tier at all,
    /// which is what "the most recent race scored nothing" means here.
    #[serde(default)]
    pub last_medal: Option<Medal>,
    /// [`Self::last_medal`]'s own difficulty - `None` under the identical
    /// two conditions [`Self::best_difficulty`]'s own doc gives, plus
    /// whenever [`Self::last_medal`] itself is `None`.
    #[serde(default)]
    pub last_difficulty: Option<Difficulty>,
    /// The tier a mod campaign's own list awarded, by name, when it is not the word of
    /// [`Self::best_medal`] (a `platinum`, whose `best_medal` is the class gold stands in for it:
    /// `MedalTiers::class`). Absent on every disc campaign's row, and on a row written before
    /// tiers had names: such a row reads as the tier [`Self::best_medal`] names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_tier: Option<String>,
    /// [`Self::last_medal`]'s tier, as [`Self::best_tier`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_tier: Option<String>,
    /// The fastest finish of this event, in ticks: kept for 2048's timed events, whose HUD shows
    /// it once the elite bar is beaten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_time_ticks: Option<u64>,
}

impl CampaignRecord {
    /// The name of the tier [`Self::best_medal`] stands for: [`Self::best_tier`], else the word of
    /// [`Self::best_medal`].
    #[must_use]
    pub fn best_tier_name(&self) -> Option<&str> {
        self.best_tier
            .as_deref()
            .or_else(|| self.best_medal.map(Medal::word))
    }

    fn matches(&self, title: &str, cell: &str) -> bool {
        self.title == title && self.cell == cell
    }
}

/// One team's persistent loyalty total - `EndRace Rewards`' own `Total
/// loyalty: <n>` line and fill bar, and the original's `DAT_08b31774` store
/// mirrored the same way [`CampaignRecord`] mirrors the campaign's own
/// per-cell record: a sibling table, not a fourth part of [`Key`], because
/// the key ([`oag_title::Title::name`] + team) has nothing to do with a
/// circuit/mode/class row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoyaltyRecord {
    /// The team's shared identity ([`oag_title::team`]), lower-cased: `"feisar"` is the one
    /// total Pulse, Pure, HD, 2048 and Omega all read.
    pub team: String,
    /// The running total - `Loyalty_AccumulateTotal`'s own `+= award`,
    /// capped the same place the original caps it: `100000`. See
    /// [`Store::record_loyalty`].
    #[serde(default)]
    pub total: u32,
}

impl LoyaltyRecord {
    fn matches(&self, team: &str) -> bool {
        self.team == team
    }
}

/// The campaign difficulty rung a title's campaign screen last browsed to -
/// see `difficulty.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignDifficultyRecord {
    /// [`campaign_title`]'s string, lower-cased.
    pub title: String,
    /// The rung the screen opens on next time.
    pub difficulty: Difficulty,
}

/// A hidden campaign event the player found - see `found.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignFoundRecord {
    /// [`campaign_title`]'s string, lower-cased.
    pub title: String,
    /// The event's name on the campaign map.
    pub event: String,
}

/// Where a campaign's screens last stood - see `cursor.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignCursorRecord {
    /// [`campaign_title`]'s string (or a mod campaign's), lower-cased.
    pub title: String,
    /// The grid `Grid Selection` was last on, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<String>,
    /// `Cell Selection`'s `(x, y)` slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<[u32; 2]>,
}

/// Every row [`load`] found or [`Store::record`] has added since, in one
/// file.
///
/// `records` is private so every write goes through [`Store::record`], which
/// is what keeps the array sorted - `save` writes it back in a stable order
/// on every run, the same reason [`crate::settings::Settings::render_profiles`]
/// is a `BTreeMap` rather than a `HashMap`: an unordered rewrite is a diff
/// with nothing changed in it every single launch. [`Self::campaign`] follows
/// the identical rule through [`Store::record_campaign`].
#[derive(Debug, Clone, Default, Serialize)]
pub struct Store {
    /// The profile's experience total, one for the player across Wipeout 2048 and Omega's 2048
    /// mode (`docs/ghidra/functions/vita-2048-eu-v104/xp-award.md`). A scalar, so it is written
    /// before the tables; a file without it reads `0`. See [`Store::xp`].
    xp: u32,
    records: Vec<Record>,
    /// One row per campaign cell ever raced - see [`CampaignRecord`]'s own
    /// doc for why this is a sibling table rather than a fourth part of
    /// [`Key`]. A file with no `[[campaign]]` table at all - every row
    /// written before this existed - parses to an empty one; see [`parse`].
    campaign: Vec<CampaignRecord>,
    /// One row per team ever raced - see [`LoyaltyRecord`]'s own doc. A file
    /// with no `[[loyalty]]` table at all parses to an empty one, the same
    /// way `campaign`'s own absence does.
    loyalty: Vec<LoyaltyRecord>,
    /// One row per campaign title whose difficulty rung the player changed.
    /// Absent in every file written before it existed.
    campaign_difficulty: Vec<CampaignDifficultyRecord>,
    /// One row per campaign whose screens the player has left. Absent in every
    /// file written before it existed.
    campaign_cursor: Vec<CampaignCursorRecord>,
    /// One row per hidden campaign event found. Absent in every file written
    /// before it existed.
    campaign_found: Vec<CampaignFoundRecord>,
    /// One row per craft looked at since it opened. Absent in every file written before it
    /// existed.
    craft_seen: Vec<SeenCraftRecord>,
    /// One row per title with counted lifetime statistics, the footer ticker's source. Absent in
    /// every file written before it existed.
    lifetime: Vec<LifetimeRecord>,
    /// Whether menu time or a song was counted since the last [`Store::take_lifetime_unsaved`]:
    /// the counters nothing else saves (a race's end saves the whole file).
    #[serde(skip)]
    lifetime_unsaved: bool,
}

impl Store {
    /// Every row, in the file's own stable order.
    #[must_use]
    pub fn rows(&self) -> &[Record] {
        &self.records
    }

    /// The row `key` names, if one exists yet.
    #[must_use]
    pub fn get(&self, key: &Key) -> Option<&Record> {
        self.records.iter().find(|record| record.key() == *key)
    }

    /// Merges one race's [`Observation`] into the row `key` names, creating
    /// it if this is the first result ever recorded there.
    ///
    /// **Best-of, never overwritten downward.** [`Record::best_lap_ticks`]
    /// and [`Record::best_total_ticks`] only ever shrink, and the second
    /// stays untouched entirely when `obs.finished` is `false` - an
    /// abandoned race has no total time to compare. [`Record::best_medal`]
    /// only ever improves too, via [`Medal::better`], and stays untouched
    /// when `obs.campaign_medal` is `None` - no campaign cell in play is not
    /// evidence the row's standing medal should be forgotten. The `last_*`
    /// fields always take `obs`'s own values, whatever they say: that is
    /// what "the last race" means, better or worse than the one before it.
    pub fn record(&mut self, key: Key, obs: Observation) {
        self.record_run(key, obs, &mut Counted::default());
    }

    /// The lifetime statistics of a run alone: no records row, no medal.
    pub fn count_run(&mut self, key: &Key, obs: &Observation, counted: &mut Counted) {
        self.count_race(&key.title, &key.mode, Counted::of(obs), counted);
    }

    /// [`Self::record`] for a run that may be filed more than once (at each pause, then at its
    /// end): `counted` is what the lifetime statistics already hold of it, and is brought up
    /// to date.
    pub fn record_run(&mut self, key: Key, obs: Observation, counted: &mut Counted) {
        let run = Counted::of(&obs);
        self.count_race(&key.title, &key.mode, run, counted);
        let timed = keeps_times(&key.mode);
        let row = match self.records.iter_mut().find(|record| record.key() == key) {
            Some(row) => row,
            None => {
                self.records.push(Record {
                    title: key.title,
                    track: key.track,
                    mode: key.mode,
                    class: key.class,
                    ..Record::default()
                });
                self.records
                    .last_mut()
                    .expect("just pushed onto this exact vec")
            }
        };
        if let Some(run) = obs.zone {
            row.keep_zone_run(run);
        }
        if let Some(lap) = obs.best_lap_ticks.filter(|_| timed) {
            row.best_lap_ticks = Some(row.best_lap_ticks.map_or(lap, |best| best.min(lap)));
        }
        if obs.finished && timed && files_total(&row.mode) {
            row.best_total_ticks = Some(
                row.best_total_ticks
                    .map_or(obs.tick, |best| best.min(obs.tick)),
            );
        }
        row.last_finished = obs.finished;
        row.last_place = obs.place;
        row.last_laps_completed = obs.laps_completed;
        row.last_tick = obs.tick;
        row.last_best_lap_ticks = obs.best_lap_ticks.filter(|_| timed);
        if let Some(medal) = obs.campaign_medal {
            row.best_medal = Some(row.best_medal.map_or(medal, |best| best.better(medal)));
            row.best_points = row.best_medal.map(Medal::points);
        }
        row.last_medal = obs.campaign_medal;

        // Stable, so the file `save` writes is the same shape every run bar
        // the numbers that actually changed - see the struct's own doc.
        self.records.sort_by_key(Record::key);
    }

    /// Every campaign row, in the file's own stable order.
    #[must_use]
    pub fn campaign_rows(&self) -> &[CampaignRecord] {
        &self.campaign
    }

    /// The row `(title, cell)` names, if this cell has ever been raced.
    /// Lower-cased the same way [`Key::new`] lower-cases every part, so a
    /// caller passing a cell's own mixed-case `name` still finds its row.
    #[must_use]
    pub fn campaign_medal(&self, title: &str, cell: &str) -> Option<&CampaignRecord> {
        let title = title.trim().to_ascii_lowercase();
        let cell = cell.trim().to_ascii_lowercase();
        self.campaign.iter().find(|row| row.matches(&title, &cell))
    }

    /// This profile with `(title, cell)`'s best medal set to `medal`, downwards too: an
    /// earlier state to compare against, never one to save.
    #[must_use]
    pub fn with_campaign_medal(&self, title: &str, cell: &str, medal: Option<Medal>) -> Self {
        let mut earlier = self.clone();
        let title = title.trim().to_ascii_lowercase();
        let cell = cell.trim().to_ascii_lowercase();
        if let Some(row) = earlier
            .campaign
            .iter_mut()
            .find(|row| row.matches(&title, &cell))
        {
            row.best_medal = medal;
            row.best_points = medal.map(Medal::points);
        }
        earlier
    }

    /// Merges one campaign race's own medal into the row `(title, cell)`
    /// names, creating it if this is the first result ever recorded there.
    ///
    /// **The same best-of/last shape as [`Self::record`], on the one field
    /// this table carries a medal for.** `medal` is `None` both for a race
    /// with no campaign cell in play - which is never this function's
    /// caller's business to call it for at all - and for a race that *was*
    /// run against `cell` but scored no tier: [`CampaignRecord::last_medal`]
    /// still takes that `None`, the same "last means last, better or worse"
    /// rule [`Record::last_medal`] follows, while
    /// [`CampaignRecord::best_medal`] is left untouched, the same
    /// never-downgraded rule [`Self::record`] applies to
    /// [`Record::best_medal`].
    ///
    /// **`difficulty`'s own write rule is measured, not chosen** -
    /// `Race_RecordResult`'s own `record+8`/`record+9` tail, decompiled in full
    /// (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "The
    /// `record+8`/`record+9` write" section, confidence 88): a **strict**
    /// medal improvement overwrites the stored difficulty unconditionally,
    /// even to an *easier* rung than what was stored (a bronze just earned
    /// at `Easy` replaces a stored `Gold`'s own difficulty if the run
    /// improves the medal - silver would, bronze would not, since neither
    /// beats a stored `Gold`); an **exact tie** in medal tier only ever
    /// *raises* the stored rung, never lowers it. `None` on the Pulse call sites, and on 2048's own campaign progress, which has no
    /// difficulty concept to record - falls straight through to comparing
    /// `medal` alone, the same as before this field existed. Previously
    /// implemented as "the harder rung always wins outright, whatever either
    /// medal is", reasoned from Wipeout HD's own
    /// `SaveData_MigrateCellMedalsToHardElite` one-time grandfather clause
    /// with no comparison function found to check it against
    /// (`docs/ghidra/functions/ps3-hdfury-eu/race-campaign.md`'s medal-law
    /// section) - that reading is wrong on the strict-improvement branch
    /// (confirmed unconditional, not difficulty-gated) and right only on the
    /// tie branch. **This one function has no title branch, so the
    /// correction applies to HD's own recorded medals too** - there was
    /// never a separate HD rule here to leave alone. HD's own equivalent
    /// function was not decompiled this pass, so whether this is *literally*
    /// right for HD remains unconfirmed, but it rests on stronger evidence
    /// than the rule it replaces: a real decompile from a title sharing HD's
    /// own profile-record primitives (and even the literal `"DifficultyRC"`
    /// string - present in HD's own EBOOT too), not an inference from a
    /// one-time migration routine with no comparison function found.
    pub fn record_campaign(
        &mut self,
        title: &str,
        cell: &str,
        medal: Option<Medal>,
        difficulty: Option<Difficulty>,
    ) {
        let earned = medal.map(|medal| TierEarned {
            name: medal.word(),
            class: medal,
            points: medal.points(),
            order: &STANDARD_ORDER,
        });
        self.record_campaign_tier(title, cell, earned, difficulty);
    }

    /// Keeps `ticks` as `(title, cell)`'s fastest finish when it beats the stored one. The row
    /// exists already where [`Self::record_campaign`] filed the same race.
    pub fn record_campaign_time(&mut self, title: &str, cell: &str, ticks: u64) {
        let title = title.trim().to_ascii_lowercase();
        let cell = cell.trim().to_ascii_lowercase();
        if let Some(row) = self
            .campaign
            .iter_mut()
            .find(|row| row.matches(&title, &cell))
        {
            row.best_time_ticks = Some(row.best_time_ticks.map_or(ticks, |old| old.min(ticks)));
        }
    }

    /// [`Self::record_campaign`] for a campaign with its own tiers: what the race earned,
    /// compared with the stored best by [`TierEarned::order`].
    pub fn record_campaign_tier(
        &mut self,
        title: &str,
        cell: &str,
        earned: Option<TierEarned<'_>>,
        difficulty: Option<Difficulty>,
    ) {
        let title = title.trim().to_ascii_lowercase();
        let cell = cell.trim().to_ascii_lowercase();
        let row = match self
            .campaign
            .iter_mut()
            .find(|row| row.matches(&title, &cell))
        {
            Some(row) => row,
            None => {
                self.campaign.push(CampaignRecord {
                    title,
                    cell,
                    ..CampaignRecord::default()
                });
                self.campaign
                    .last_mut()
                    .expect("just pushed onto this exact vec")
            }
        };
        let medal = earned.as_ref().map(|e| e.class);
        if let Some(earned) = &earned {
            // `Race_RecordResult`'s own gate: no stored medal yet, or the new
            // one is same-or-better - never downgrade `best_medal`. A stored tier the list
            // no longer names ranks below every tier it does.
            let rank = |name: &str| {
                earned
                    .order
                    .iter()
                    .position(|n| n.eq_ignore_ascii_case(name))
                    .unwrap_or(usize::MAX)
            };
            let new_rank = rank(earned.name);
            let stored_rank = row.best_tier_name().map(rank);
            let applies = stored_rank.is_none_or(|stored| new_rank <= stored);
            if applies {
                if let Some(new_difficulty) = difficulty {
                    let overwrite_difficulty = match (stored_rank, row.best_difficulty) {
                        // No stored medal, or a stored medal with no rung
                        // recorded yet (a row from before the field): unconditional.
                        (None, _) | (_, None) => true,
                        (Some(stored), Some(stored_difficulty)) => {
                            new_rank < stored || new_difficulty > stored_difficulty
                        }
                    };
                    if overwrite_difficulty {
                        row.best_difficulty = Some(new_difficulty);
                    }
                }
                row.best_medal = Some(earned.class);
                row.best_tier =
                    (earned.name != earned.class.word()).then(|| earned.name.to_string());
                row.best_points = Some(earned.points);
            }
        }
        row.last_medal = medal;
        row.last_tier = earned
            .as_ref()
            .filter(|e| e.name != e.class.word())
            .map(|e| e.name.to_string());
        row.last_difficulty = difficulty;

        // Stable, for the same reason `Self::record` sorts `self.records`.
        self.campaign
            .sort_by(|a, b| (&a.title, &a.cell).cmp(&(&b.title, &b.cell)));
    }
}

/// The footer ticker's messages: the layout's `PI_News` items drawn by the original's
/// law over the profile's lifetime statistics ([`Lifetime`]), `seed` choosing the draw.
///
/// **One function, every caller.** The Race Campaign's own screens
/// (`CampaignStage::ticker_tips` in the `oag-game` binary), the ordinary menu pages
/// (`Session::draw`'s call into `MenuStage::render`, same binary) and `--menu-page`'s still
/// (`capture::menu_page`, this crate) all play the same list off the same save file and seed - a
/// live session and a screenshot of it must not show two different messages for one
/// `<config dir>/oag/records.toml`. Living here rather than beside either `CampaignStage` or
/// `capture::menu_page` is what lets both reach it: neither binary module is visible to this
/// crate's own `capture`, and this crate cannot depend on the binary the other way
/// (`workspace-layout.md`'s rule 2).
///
/// Empty for a layout with no items or a profile and a table with nothing to say.
#[must_use]
pub fn ticker_tips(
    ticker: Option<&oag_ui_screens::campaign::footer::TickerLayout>,
    strings: &oag_ui::language::StringTable,
    store: &Store,
    seed: u64,
) -> Vec<String> {
    ticker.map_or_else(Vec::new, |ticker| {
        ticker.tips(strings, &store.lifetime(&ticker.news.title), seed)
    })
}

/// The seed of a live session's ticker draw, taken once per process so the menu pages and the
/// campaign screens play one rotation.
#[must_use]
pub fn session_ticker_seed() -> u64 {
    static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SEED.get_or_init(|| {
        web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64)
    })
}

/// The seed of a capture's ticker draw: a still must not change between runs.
pub const TICKER_CAPTURE_SEED: u64 = 1;

/// Parses `text` as a records file, keeping every row that decodes and
/// noting - never discarding the whole file over - one that does not.
///
/// **A malformed row is not the same failure as a malformed document.** This
/// walks the `records` array one entry at a time; a row missing one of the
/// four key fields, or carrying a value of the wrong shape, is dropped and
/// named in the returned notes, and every other row is kept. See the module
/// doc's "deliberately not `Settings`'s own rule" section for why that is the
/// opposite of what `settings.rs` does on purpose.
///
/// # Errors
///
/// Only when `text` is not valid TOML *at all* - there is no `records` array
/// to salvage rows from at that point. [`load`] is what decides what happens
/// to the file when that happens; this function only reports it.
pub fn parse(text: &str) -> Result<(Store, Vec<String>)> {
    let table: toml::Table = text.parse().context("parsing records")?;
    let mut notes = Vec::new();
    let mut records = Vec::new();
    match table.get("records") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<Record>() {
                    Ok(mut record) => {
                        record.drop_unkept_times();
                        records.push(record);
                    }
                    Err(e) => notes.push(format!("records[{index}] dropped: {e}")),
                }
            }
        }
        // Absent is the ordinary case of a fresh file; present-but-wrong-shape
        // is a hand edit or a future format this build cannot read, and
        // starts empty the same way rather than refusing to boot over it.
        Some(_) => notes.push("`records` is not an array of tables; ignoring it".to_string()),
        None => {}
    }
    records.sort_by_key(Record::key);

    // `campaign` is read the same tolerant way, and its own absence - every
    // file this project wrote before this table existed - is exactly the
    // ordinary "fresh file" case above, not a degraded read.
    let mut campaign = Vec::new();
    match table.get("campaign") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<CampaignRecord>() {
                    Ok(record) => campaign.push(record),
                    Err(e) => notes.push(format!("campaign[{index}] dropped: {e}")),
                }
            }
        }
        Some(_) => notes.push("`campaign` is not an array of tables; ignoring it".to_string()),
        None => {}
    }
    campaign.sort_by(|a, b| (&a.title, &a.cell).cmp(&(&b.title, &b.cell)));

    // `loyalty` is read the same tolerant way, for the same "every file
    // written before this table existed" reason `campaign` is.
    let mut loyalty = Vec::new();
    match table.get("loyalty") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<LoyaltyRecord>() {
                    Ok(record) => loyalty.push(record),
                    Err(e) => notes.push(format!("loyalty[{index}] dropped: {e}")),
                }
            }
        }
        Some(_) => notes.push("`loyalty` is not an array of tables; ignoring it".to_string()),
        None => {}
    }
    let loyalty = loyalty::fold_keys(loyalty, &mut notes);

    let mut campaign_difficulty = Vec::new();
    match table.get("campaign_difficulty") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<CampaignDifficultyRecord>() {
                    Ok(record) => campaign_difficulty.push(record),
                    Err(e) => notes.push(format!("campaign_difficulty[{index}] dropped: {e}")),
                }
            }
        }
        Some(_) => {
            notes.push("`campaign_difficulty` is not an array of tables; ignoring it".to_string())
        }
        None => {}
    }
    campaign_difficulty.sort_by(|a, b| a.title.cmp(&b.title));

    let mut campaign_cursor = Vec::new();
    match table.get("campaign_cursor") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<CampaignCursorRecord>() {
                    Ok(record) => campaign_cursor.push(record),
                    Err(e) => notes.push(format!("campaign_cursor[{index}] dropped: {e}")),
                }
            }
        }
        Some(_) => {
            notes.push("`campaign_cursor` is not an array of tables; ignoring it".to_string())
        }
        None => {}
    }
    campaign_cursor.sort_by(|a, b| a.title.cmp(&b.title));

    let mut campaign_found = Vec::new();
    match table.get("campaign_found") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<CampaignFoundRecord>() {
                    Ok(record) => campaign_found.push(record),
                    Err(e) => notes.push(format!("campaign_found[{index}] dropped: {e}")),
                }
            }
        }
        Some(_) => {
            notes.push("`campaign_found` is not an array of tables; ignoring it".to_string())
        }
        None => {}
    }
    campaign_found.sort_by(|a, b| (&a.title, &a.event).cmp(&(&b.title, &b.event)));

    let mut craft_seen = Vec::new();
    match table.get("craft_seen") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<SeenCraftRecord>() {
                    Ok(record) => craft_seen.push(record),
                    Err(e) => notes.push(format!("craft_seen[{index}] dropped: {e}")),
                }
            }
        }
        Some(_) => notes.push("`craft_seen` is not an array of tables; ignoring it".to_string()),
        None => {}
    }
    craft_seen.sort_by(|a, b| (&a.title, &a.team, &a.livery).cmp(&(&b.title, &b.team, &b.livery)));

    let mut lifetime = Vec::new();
    match table.get("lifetime") {
        Some(toml::Value::Array(rows)) => {
            for (index, row) in rows.iter().enumerate() {
                match row.clone().try_into::<LifetimeRecord>() {
                    Ok(record) => lifetime.push(record),
                    Err(e) => notes.push(format!("lifetime[{index}] dropped: {e}")),
                }
            }
        }
        Some(_) => notes.push("`lifetime` is not an array of tables; ignoring it".to_string()),
        None => {}
    }
    lifetime.sort_by(|a, b| a.title.cmp(&b.title));

    let xp = table
        .get("xp")
        .and_then(toml::Value::as_integer)
        .map_or(0, |v| u32::try_from(v.max(0)).unwrap_or(u32::MAX));

    Ok((
        Store {
            xp,
            records,
            campaign,
            loyalty,
            campaign_difficulty,
            campaign_cursor,
            campaign_found,
            craft_seen,
            lifetime,
            lifetime_unsaved: false,
        },
        notes,
    ))
}

/// The title string campaign rows are filed under for `title` on `platform`.
///
/// A title that ships on two consoles can author a different campaign on each
/// (Pulse's PSP and PS2 grids differ), so progress is kept per pressing. The
/// first platform in the title's archive candidates is filed under the bare
/// `title.name`, so a single-platform title is unaffected; any other gets
/// `"<name> (<platform>)"`, the shape [`crate::settings::profile_key`] uses. Only campaign rows are keyed this way: lap records and ghosts stay on
/// `title.name`, as a circuit is the same circuit on both.
#[must_use]
pub fn campaign_title(title: &oag_title::Title, platform: oag_disc::Platform) -> String {
    let first = title.archives.data.first().map(|&(_, first)| first);
    if first.is_none_or(|first| first == platform) {
        title.name.to_string()
    } else {
        format!("{} ({platform})", title.name)
    }
}

/// Where the records file lives: `<config dir>/oag/records.toml`, beside
/// `settings.toml` and the `pilots/` directory.
#[must_use]
pub fn path() -> Option<PathBuf> {
    crate::profile::config_dir().map(|dir| dir.join("oag").join("records.toml"))
}

const HEADER: &str = "\
# OpenAntiGrav race records - best lap, best total time and the last result,
# per circuit, mode and speed class.
#
# This project's own schema, not the original's save format - see
# `crates/game/src/records.rs`'s module doc. Rewritten on every change with
# every row present; a row missing a key this build does not recognise is
# dropped rather than failing the file, and hand edits are not preserved
# across a rewrite the way a pilot file's comments are.

";

/// Loads the records file, or starts empty when there is none yet, it cannot
/// be read, or it will not parse.
///
/// **Never fails, and never panics** - see the module doc's own section on
/// why this diverges from [`crate::settings::load`]. Every failure this can
/// hit degrades to [`Store::default`] plus a logged line:
///
/// - No config directory on this platform: silent, the same case
///   [`crate::settings::load`] and [`oag_raceplay::pilots::load`] both treat as
///   "nothing to persist to" rather than an error.
/// - No file yet: silent, the ordinary case of a player who has not finished
///   a race since installing this.
/// - The file exists and will not read (permissions, mid-write on another
///   process): logged, starts empty.
/// - The file reads but is not valid TOML: logged, moved aside to
///   `records.toml.invalid` next to itself rather than overwritten in place,
///   starts empty. A second bad file in a row simply replaces the first
///   `.invalid` backup - this keeps one, not a growing pile.
/// - The file is valid TOML but one or more rows do not decode: logged per
///   row, every other row is kept. This is the ordinary partial-corruption
///   case the whole design exists for.
#[must_use]
pub fn load() -> Store {
    // A save still on its way to the disk is the truth: read it, never wait for the disk.
    if let Some(path) = path()
        && let Some(queued) = queued_for(&path)
    {
        return queued;
    }
    let Some(path) = path() else {
        return Store::default();
    };
    load_at(&path)
}

/// [`load`] from `path`: what the file holds, with every degradation `load` lists.
fn load_at(path: &std::path::Path) -> Store {
    let text = match crate::profile::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Store::default(),
        Err(e) => {
            error!(
                "could not read {}: {e:#}; starting with no race records",
                path.display()
            );
            return Store::default();
        }
    };
    match parse(&text) {
        Ok((store, notes)) => {
            for note in &notes {
                warn!("{}: {note}", path.display());
            }
            store
        }
        Err(e) => {
            let backup = path.with_file_name(format!(
                "{}.invalid",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
            match crate::profile::rename(path, &backup) {
                Ok(()) => error!(
                    "{} would not parse ({e:#}); moved aside to {} and starting with no race \
                     records",
                    path.display(),
                    backup.display()
                ),
                Err(rename_err) => error!(
                    "{} would not parse ({e:#}) and could not be moved aside ({rename_err:#}); \
                     starting with no race records, but the broken file is untouched",
                    path.display()
                ),
            }
            Store::default()
        }
    }
}

/// Writes `store` back to [`path`], creating the directory if this is the
/// first record saved on this machine.
///
/// # Errors
///
/// Propagates a directory that cannot be created and a file that cannot be
/// written - the same contract [`crate::settings::save`] makes, and the same
/// thing the caller does with the failure: log it and carry on, never panic
/// or abort a race over a write that did not land.
pub fn save(store: &Store) -> Result<()> {
    let Ok(_writing) = WRITING.lock() else {
        return write_file(store);
    };
    // This copy is newer than any background one still waiting.
    if let Ok(mut waiting) = WAITING.lock() {
        *waiting = None;
    }
    if let Ok(mut queued) = QUEUED.lock() {
        *queued = None;
    }
    write_file(store)
}

/// Taken by every write of the records file, so a background write and an inline one never overlap.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// The copy [`save_in_background`] last asked to have written, until a writer takes it or an
/// inline [`save`] supersedes it.
static WAITING: std::sync::Mutex<Option<(PathBuf, Store)>> = std::sync::Mutex::new(None);
/// The copy [`save_in_background`] was last given, for [`load`] to return while it may still be on
/// its way to the disk. Never taken by a writer; an inline [`save`] clears it.
static QUEUED: std::sync::Mutex<Option<(PathBuf, Store)>> = std::sync::Mutex::new(None);

/// The copy last handed to [`save_in_background`] for `path`, if there is one.
fn queued_for(path: &std::path::Path) -> Option<Store> {
    let queued = QUEUED.lock().ok()?;
    queued
        .as_ref()
        .filter(|(queued_path, _)| queued_path == path)
        .map(|(_, store)| store.clone())
}

fn write_file(store: &Store) -> Result<()> {
    let Some(path) = path() else {
        return Ok(());
    };
    write_to(&path, store)
}

fn write_to(path: &std::path::Path, store: &Store) -> Result<()> {
    let text = format!(
        "{HEADER}{}",
        toml::to_string_pretty(store).context("serialising race records")?
    );
    if let Some(parent) = path.parent() {
        crate::profile::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    crate::profile::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// The writer [`save_in_background`] last started, for [`finish_background_saves`].
static WRITER: std::sync::Mutex<Option<oag_thread::Task<()>>> = std::sync::Mutex::new(None);

/// [`save`] on another thread, with a copy of `store`: the frame that asks
/// never waits on the disk.
///
/// Only the newest copy is ever written: each call replaces the one waiting,
/// and a writer that finds nothing waiting has been overtaken and does
/// nothing, so two writes in quick succession cannot land out of order. A
/// write that fails is logged, as [`save`]'s callers do; an inline [`save`] takes the same lock
/// and supersedes a copy still waiting, so no write overlaps another or lands out of order. The process calls
/// [`finish_background_saves`] on its way out so the last one lands.
pub fn save_in_background(store: &Store) {
    if let Some(path) = path() {
        save_in_background_to(path, store);
    }
}

/// [`save_in_background`] to `path`: the seam the order test goes through.
fn save_in_background_to(path: PathBuf, store: &Store) {
    // The browser keeps the file in `localStorage`, which a Web Worker cannot reach.
    #[cfg(target_arch = "wasm32")]
    if let Err(e) = write_to(&path, store) {
        error!("could not save the records: {e:#}");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(mut queued) = QUEUED.lock() {
            *queued = Some((path.clone(), store.clone()));
        }
        match WAITING.lock() {
            Ok(mut waiting) => *waiting = Some((path, store.clone())),
            Err(_) => return,
        }
        let task = oag_thread::Task::spawn("records-save", || {
            let Ok(_writing) = WRITING.lock() else {
                return;
            };
            let newest = WAITING.lock().ok().and_then(|mut waiting| waiting.take());
            if let Some((path, store)) = newest
                && let Err(e) = write_to(&path, &store)
            {
                error!("could not save the records: {e:#}");
            }
        });
        if let Ok(mut writer) = WRITER.lock() {
            *writer = Some(task);
        }
    }
}

/// Waits for the last [`save_in_background`] write, the ghost writer's
/// ([`crate::ghosts::finish_background_saves`]), the replay writers'
/// ([`crate::replays::finish_background_keeps`]), the music place's
/// ([`crate::music_state::finish_background_saves`]) and the settings'
/// ([`crate::settings::background::finish_background_saves`]); the process calls it before it exits.
pub fn finish_background_saves() {
    crate::ghosts::finish_background_saves();
    crate::replays::finish_background_keeps();
    crate::music_state::finish_background_saves();
    crate::settings::background::finish_background_saves();
    let task = WRITER.lock().ok().and_then(|mut writer| writer.take());
    if let Some(mut task) = task {
        let _joined = task.join();
    }
}

#[cfg(test)]
mod tests;
