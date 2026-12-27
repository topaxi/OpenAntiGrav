//! [`Header`]: what a replay was recorded against, in text.
//!
//! **TOML rather than packed binary**, because the header is the part a person
//! reads when a replay will not play - "which build recorded this, on which
//! track, at which class" - and the part most likely to grow a field. A
//! `#[serde(default)]` field is how it grows without a format bump, the same
//! rule `records.toml` follows. The bulk of a file is the input stream and the
//! pose track, which are binary; the header is a few hundred bytes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ActiveMod, RaceMod};

/// Everything needed to know what a replay is of, and to rebuild its race.
///
/// The first five fields are the **key** a composition root files a replay
/// under, spelled the way that composition root spells its records key - this
/// crate compares them as strings and never interprets them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    /// The title the run was raced on, as the composition root names it.
    pub title: String,
    /// The circuit, as the composition root names it (Pulse's is the `.vex`
    /// entry path).
    pub track: String,
    /// The race mode.
    pub mode: String,
    /// The speed class.
    pub class: String,
    /// The team whose craft was flown, which is also the hull a ghost of the
    /// run is drawn as.
    pub team: String,
    /// The world generator's seed. A TOML integer is signed 64 bits and a seed is drawn over all
    /// of `u64`, so the file holds its bit pattern as an `i64` ([`seed_bits`]): a seed above
    /// `i64::MAX` written as it stands is a header no reader can parse.
    #[serde(with = "seed_bits")]
    pub seed: u64,
    /// Simulation ticks per second. Every tick index in the file is at this
    /// rate.
    pub tick_rate: u32,
    /// The build that recorded the run, informational only.
    ///
    /// **Never compared to decide whether a replay is still valid.** A commit
    /// hash changes on a docs-only commit and a hand-bumped version number is
    /// forgotten; the stored state hashes answer the actual question - "does
    /// this build still reproduce this run" - and [`crate::Verifier`] asks it.
    /// See ADR-0055, "when the simulation changes".
    #[serde(default)]
    pub build: String,
    /// Ticks between two stored state hashes.
    pub hash_interval: u32,
    /// The grid slot the person who recorded the race flew, which the viewer follows. `0` is
    /// unwritten.
    #[serde(default, skip_serializing_if = "is_zero_seat")]
    pub seat: u8,
    /// The name of the person in each grid slot, empty where the slot has none, in a race
    /// several people flew. Unwritten otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    /// The grid slots whose inputs are recorded: the human ones.
    ///
    /// Every other slot is flown by the AI, which reproduces itself from the
    /// seed and needs nothing stored.
    pub slots: Vec<u8>,
    /// Whatever else the composition root needs to rebuild the same race: the
    /// control scheme, the AI difficulty, a lap-count override, the operator's
    /// autopilot. Opaque to this crate, ordered so the text is stable.
    #[serde(default)]
    pub options: BTreeMap<String, String>,
    /// The lap this file's ghost is, if it carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghost: Option<GhostInfo>,
    /// The launch request the race was built from, resolved: what a build needs to rebuild the
    /// race without the menu. `None` in a file written before the table existed, and in a file
    /// whose writer had no request to record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<Setup>,
    /// Set when this file is a fork of another replay (ADR-0087, decision 9). Read, never yet
    /// written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork: Option<Fork>,
    /// How many ticks the file records, filled when it is written. The REPLAYS list reads the
    /// header alone, so a length has to be in it; `0` in a file written before the key.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ticks: u64,
    /// When the recording's first tick ran, in milliseconds since the Unix epoch, UTC. `None` in
    /// a file written before the key, and in a ghost cut from a run ([`Self::check_times`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_unix_ms: Option<u64>,
    /// When its last tick ran, as [`Self::started_unix_ms`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_unix_ms: Option<u64>,
    /// The time between the two in which the race was not running: paused, away, or held back.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stopped_ms: u64,
    /// How the player's craft finished, when the race ended with a result. Written with
    /// [`Self::ticks`], for the same reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<Finish>,
    /// The simulation modules the race ran, in the order they ran. Empty for a vanilla race,
    /// and for a file written before the table existed; a rebuild runs exactly these and
    /// refuses a machine that has others (`docs/architecture/wasm-extensions/determinism-and-state.md`,
    /// "Replays").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<ModUse>,
    /// Every mod that was on for the race, in load order; empty for a race with none. What a
    /// machine with other mods on is told by name ([`ActiveMod::differences`]); it refuses
    /// nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active_mods: Vec<ActiveMod>,
    /// The race-changing mods the race ran, by content (ADR-0103): a rebuild mounts exactly
    /// these from the installed mods, on or off, and refuses by name one it does not have.
    /// Empty for a race with none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub race_mods: Vec<RaceMod>,
}

/// A simulation module a recorded race ran: what a reader needs to find the same module again
/// and to refuse a different one by name.
///
/// **The module's SHA-256 is the identity**; it subsumes the blob layout, which lives in the
/// module's code. `abi`, `revision` and `state_bytes` say which layout the file was recorded
/// against, so a refusal can name what moved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModUse {
    /// The mod's id.
    pub id: String,
    /// The mod's `[mod] version`, which also covers the manifest tables the module's race reads
    /// (pickup odds, memory pages).
    pub version: String,
    /// The module's path inside the mod. With [`Self::id`] this is the entry's key: a mod can
    /// ship a rules module and a track module.
    pub module: String,
    /// SHA-256 of the module's bytes, as sixty-four lower-case hex digits.
    pub sha256: String,
    /// The ABI major the module was run under.
    pub abi: u32,
    /// The ABI layout revision the module was run under.
    pub revision: u32,
    /// The module's state blob length in bytes.
    pub state_bytes: u32,
    /// The player's `sim` picks on the mod's choice rows, by row; they are hashed, so a rebuild
    /// is handed these and not the local settings.
    pub picks: Vec<u8>,
}

impl ModUse {
    /// `id (module)`: how a refusal names this entry.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{} ({})", self.id, self.module)
    }
}

/// A seed as the `i64` TOML can hold: the same 64 bits. A file with a small seed reads as it
/// always did.
mod seed_bits {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[allow(clippy::cast_possible_wrap)]
    pub(super) fn serialize<S: Serializer>(seed: &u64, out: S) -> Result<S::Ok, S::Error> {
        (*seed as i64).serialize(out)
    }

    #[allow(clippy::cast_sign_loss)]
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<u64, D::Error> {
        i64::deserialize(from).map(|bits| bits as u64)
    }
}

/// [`seed_bits`] for a seed that may not be there. An absent key reads as none through the
/// struct's own `default`.
mod optional_seed_bits {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[allow(clippy::cast_possible_wrap)]
    pub(super) fn serialize<S: Serializer>(seed: &Option<u64>, out: S) -> Result<S::Ok, S::Error> {
        seed.map(|seed| seed as i64).serialize(out)
    }

    #[allow(clippy::cast_sign_loss)]
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<u64>, D::Error> {
        Option::<i64>::deserialize(from).map(|bits| bits.map(|bits| bits as u64))
    }
}

fn is_zero_seat(seat: &u8) -> bool {
    *seat == 0
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// How the recorded player's craft finished, for the list of replays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finish {
    /// The final position, 1-based.
    pub place: u8,
    /// The finishing time, in ticks.
    pub ticks: u32,
}

/// The schema kind of a replay header's `toml-schema` line.
pub const SCHEMA_KIND: &str = "replay-header";
/// The one major of the schema this build reads and writes.
pub const SCHEMA_MAJOR: u32 = 1;

/// The resolved launch request of a race: every input to building it that is not the disc, the
/// seed or an [`oag_gameplay::InputSnapshot`].
///
/// Names and tokens, never a path: the source is whatever the reader has of the header's title.
/// **The tick-zero hash is the check that this is enough** (ADR-0087, decision 7): a rebuild that
/// lacks something disagrees at tick 0 and is refused by name. Plain data so the header stays
/// text a person can read; the crate that builds races (`oag-raceplay`) owns the mapping to and
/// from its own options.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    /// The race mode's token (`time_trial`, `single_race`, ...).
    pub mode: String,
    /// The speed class, spelled the way the disc spells it.
    pub class: String,
    /// The circuit's archive entry, or none for the title's own default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track: Option<String>,
    /// The player's team id, or none for the title's own default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// The player's alternate hull file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hull_variant: Option<String>,
    /// The player's `PI_ModelSkin`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    /// The livery folder the player's craft is painted from, none for the team's default paint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub livery: Option<String>,
    /// The team ids the opponents may fly, in the caller's order.
    pub opponent_teams: Vec<String>,
    /// The grid is filled although the mode would not.
    pub opponents: bool,
    /// The class has no controller, so the race fields no opponents.
    pub no_driver_for_class: bool,
    /// How many people fly the race, across every window (0 is one per view).
    pub people: u8,
    /// How many split-screen views the race is drawn in.
    pub views: u8,
    /// Laps the race ends after, over the mode's own table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub laps_override: Option<u32>,
    /// The weapons switch, over the mode's own answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weapons_override: Option<bool>,
    /// The Eliminator kill count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eliminator_kill_target: Option<u32>,
    /// The Eliminator score target.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eliminator_score_target: Option<u32>,
    /// The Eliminator's clock in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eliminator_time_limit: Option<u32>,
    /// The Zone Battle target a campaign cell set, over the title's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_battle_target: Option<u16>,
    /// The Eliminator rule set when it is not the title's own, as the title spells it (`fury`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eliminator_rules: Option<String>,
    /// The `Campaign=` value of a downloadable campaign's event.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub add_on_campaign: Option<String>,
    /// The `SP.xml` event raced (2048, Omega), whose terms a rebuild applies again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_event: Option<String>,
    /// A 2048 Zone race draws its own track model.
    pub zone_model: bool,
    /// One opponent may be drawn as a prototype ship.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ai_prototypes: bool,
    /// What the grid's roster was drawn from, when a writer recorded it; none draws it from
    /// the header's seed. A race started again keeps the field of the one before it under a
    /// fresh seed.
    #[serde(skip_serializing_if = "Option::is_none", with = "optional_seed_bits")]
    pub roster_seed: Option<u64>,
    /// The `OPPONENT PAINT` choice the race drew its field in; unwritten for the default, which
    /// is what a recording without it was drawn in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_paint: Option<String>,
    /// The craft by slot, front of the grid first, where a Tournament's later leg re-gridded
    /// them; empty for slot order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tournament_grid: Vec<u8>,
    /// [`Self::tournament_grid`] places the people's craft too, rather than leaving them the
    /// back rows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tournament_grid_places_people: bool,
    /// The family of a room two titles shared, whose rules the race loaded rather than the
    /// title's own. Unwritten otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mixed_room: Option<String>,
    /// What each person after the first flew, index `0` being grid slot `1`: a split screen's
    /// seats and a network race's. Unwritten with one person.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<SeatSetup>,
    /// A mixed room's earlier spelling of [`Self::livery`] and [`Self::seats`], the host first.
    /// Read, never written.
    #[serde(default, skip_serializing)]
    pub mixed_seats: Vec<SeatSetup>,
}

/// One person's craft after the first ([`Setup::seats`]); an empty string is none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeatSetup {
    /// The team id.
    pub team: String,
    /// The alternate hull file.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hull_variant: String,
    /// The `PI_ModelSkin`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub skin: String,
    /// The livery folder.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub livery: String,
}

/// What marks a replay as a fork of another (ADR-0087, decision 9): the tick the live pad first
/// flew, and which recording it came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fork {
    /// The first tick the live pad flew.
    pub tick: u64,
    /// The tick the player picked TAKE OVER on, which the hold of at most a second follows.
    pub offered_at: u64,
    /// The slots a person took.
    pub seats: Vec<u8>,
    /// The parent's [`Header::build`], informational.
    pub parent_build: String,
    /// The parent's stored hash nearest before the tick, as `0x` and sixteen hex digits.
    pub parent_hash: String,
}

/// Where a file's ghost lap sits in the recorded run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GhostInfo {
    /// Which lap it was, 1-based.
    pub lap: u32,
    /// The world tick its lap clock started on: the tick the craft crossed
    /// the line to begin it.
    pub start_tick: u64,
    /// Its time, in ticks - the same unit and the same edge the lap timer and
    /// the records file use.
    pub lap_ticks: u32,
}

impl Header {
    /// A header with no options, no ghost, and a hash every second.
    #[must_use]
    pub fn new(
        title: impl Into<String>,
        track: impl Into<String>,
        mode: impl Into<String>,
        class: impl Into<String>,
        team: impl Into<String>,
        seed: u64,
    ) -> Self {
        Self {
            title: title.into(),
            track: track.into(),
            mode: mode.into(),
            class: class.into(),
            team: team.into(),
            seed,
            tick_rate: 60,
            build: String::new(),
            hash_interval: DEFAULT_HASH_INTERVAL,
            slots: vec![0],
            options: BTreeMap::new(),
            ghost: None,
            seat: 0,
            names: Vec::new(),
            setup: None,
            fork: None,
            ticks: 0,
            started_unix_ms: None,
            ended_unix_ms: None,
            stopped_ms: 0,
            finish: None,
            mods: Vec::new(),
            active_mods: Vec::new(),
            race_mods: Vec::new(),
        }
    }
}

/// One stored hash a second at 60 Hz.
///
/// **A second is the resolution a desync is reported at**, and that is fine: the
/// report's job is to say *that* a run diverged and roughly where, and a
/// debugging session then bisects inside the second with the per-tick hash the
/// determinism tests already use. Eight bytes a second is 480 bytes a minute,
/// against an input stream that is usually larger.
pub const DEFAULT_HASH_INTERVAL: u32 = 60;
