//! Wipeout 2048's engine gearbox: the named cues `ShipTeam_UpdateEngineCrossfade`
//! (`0x812cd154`) plays beside the crossfade ([`super::xfade`]), read at
//! `docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`.
//!
//! [`Machine`] is the state machine alone: it takes the speed field, the pedal and
//! whether the current plain voice has ended, and says what to start. [`Craft`]
//! plays it on a [`Mixer`].

use std::collections::BTreeMap;
use std::sync::Arc;

use oag_audio::{Bus, Mixer, VoiceId};
use oag_core::rng::Rng;
use oag_formats::sblk;
use oag_title::SequenceTick;

use self::landing::Landing;
use super::banks::load_cue_record;
use super::copies::Limits;
use super::layers::{self, CueVoice, Where, start as start_voices};
use super::ranges::Range;
use super::shots::Ringing;
use super::xfade::{ENGINE_BUS_RATIO, bend_ratio, distance_factor, table_name};

/// The speed field below which the pedal does nothing and, released, the box
/// resets to gear one.
const ENGAGE_FIELD: f32 = 30.0;
/// The speed field above which a pedal press plays `xpress` and not `xpress_low`.
const XPRESS_HIGH_FIELD: f32 = 300.0;
/// The speed along the craft's forward below which the player's pedal reads zero and the Acc
/// voices stop (`0x812cd50c`; `docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`,
/// "The reverse cut").
pub const REVERSE_SPEED: f32 = -5.0;
/// The pedal's full value, which the press sound waits for.
const PEDAL_FULL: f32 = 100.0;
/// What the shifted voice and the plain voice move by, per tick the lean moved. The
/// original steps by 0.05 an update; half of it a 60 Hz tick assumes the 30 updates a
/// second 2048 draws at (chosen, not measured).
const VOICE_STEP: f32 = 0.05 / 2.0;
/// The bend a band voice takes per unit of lean, as a share of its waveform's own bend
/// range (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "Gains and pitch").
const LEAN_BEND: f32 = -0.2;
/// A full bend down, as [`bend_ratio`] reads it.
const FULL_BEND: f32 = 32768.0;
/// The gear the box falls back to after the top one ends.
const AFTER_TOP_GEAR: u8 = 4;
const TOP_GEAR: u8 = 5;
/// The alternates a band cue is authored with (`rand() % 3 + 1`).
const VARIANTS: usize = 3;

/// The band a gear plays: gears three and four share `High`.
const BANDS: [&str; TOP_GEAR as usize] = ["Low", "Mid", "High", "High", "vHigh"];

/// The names the executable compares the team's record name against, in the
/// order of the `~Ship<N>_` it formats for each.
const TEAMS: [(&str, u8); 5] = [
    ("feisar2048", 1),
    ("qirex2048", 2),
    ("piranha2048", 3),
    ("auricom2048", 4),
    ("ag_systems2048", 5),
];

/// The `N` of `~Ship<N>_` for a grid slot's team string, or `None` for a hull
/// the executable names no cues for (an HD craft on a 2048 grid).
#[must_use]
pub fn ship_number(slot_team: &str) -> Option<u8> {
    let name = table_name(slot_team);
    TEAMS.iter().find(|(t, _)| *t == name).map(|&(_, n)| n)
}

/// `~Ship<n>_<band><Acc|Dec>[_G]_<variant>`.
fn cue_name(ship: u8, gear: u8, accel: bool, shifted: bool, variant: u8) -> String {
    let band = BANDS[usize::from(gear.clamp(1, TOP_GEAR)) - 1];
    let way = if accel { "Acc" } else { "Dec" };
    let voice = if shifted { "_G" } else { "" };
    format!("~Ship{ship}_{band}{way}{voice}_{variant}")
}

/// A one-shot the box fires beside the band voices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shot {
    /// `Ship_Gear_up`, on every Acc pair the player's box starts.
    GearUp,
    /// `Ship_Gear`, on every Dec pair. Its seven alternates are child cues named by
    /// hash alone ([`shot_voices`]).
    Gear,
    /// `INT_gearchange`, before either, from the internal view.
    GearChange,
    /// `xpress`, the pedal reaching full above [`XPRESS_HIGH_FIELD`].
    Press,
    /// `xpress_low`, the pedal reaching full at or below it.
    PressLow,
    /// `xrelease`, the pedal let go.
    Release,
    /// `Land_antigrav` outside the internal view ([`landing`]).
    Land,
    /// `Land_antigrav` from the internal view.
    LandCockpit,
}

impl Shot {
    const ALL: [Self; 8] = [
        Self::GearUp,
        Self::Gear,
        Self::GearChange,
        Self::Press,
        Self::PressLow,
        Self::Release,
        Self::Land,
        Self::LandCockpit,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::GearUp => "Ship_Gear_up",
            Self::Gear => "Ship_Gear",
            Self::GearChange => "INT_gearchange",
            Self::Press => "xpress",
            Self::PressLow => "xpress_low",
            Self::Release => "xrelease",
            Self::Land | Self::LandCockpit => "Land_antigrav",
        }
    }

    /// The gain the call passes: `Ship_Gear` at half.
    fn gain(self) -> f32 {
        if self == Self::Gear { 0.5 } else { 1.0 }
    }

    /// The four cue variables the shot's guards are walked with, `None` for a cue with none.
    fn variables(self) -> Option<[i8; 4]> {
        match self {
            Self::Gear | Self::GearUp => Some([0, 0, 2, 0]),
            // `0x812cd224` to `0x812cd248`: the third is the view, chase or cockpit.
            Self::Land => Some([1, 1, 1, 1]),
            Self::LandCockpit => Some([1, 1, 0, 1]),
            _ => None,
        }
    }
}

/// Which pair of band voices a step is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Band {
    /// `true` for the Acc pair, `false` for the Dec pair.
    pub accel: bool,
    /// The gear the pair belongs to, `1..=5`.
    pub gear: u8,
    /// The alternate, `1..=3`, shared by both voices.
    pub variant: u8,
}

/// What one tick asks of the voices, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Stop all four band voices.
    StopAll,
    /// Stop the two Acc voices: the craft is reversing.
    StopAccel,
    /// Start a pair; both voices of the other pair are already stopped.
    Start(Band),
    /// Fire a one-shot (the player's box only).
    Shot(Shot),
}

/// What the craft feeds the box this tick.
#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    /// The speed field the crossfade reads ([`super::xfade::Inputs::speed_field`]).
    pub speed_field: f32,
    /// The pedal, `0..=100`.
    pub pedal: f32,
    /// The craft's steer lean, as [`super::xfade::Inputs::lean`].
    pub lean: f32,
    /// Whether the craft is the local player's, which alone plays the one-shots.
    pub player: bool,
    /// Whether the countdown is over and the race still running.
    pub racing: bool,
    /// Whether the race is over.
    pub finished: bool,
    /// The zone a Zone race's craft is in.
    pub zone: u16,
    /// Whether the player's view is the internal one.
    pub internal: bool,
    /// Whether the player's craft moves backwards faster than [`REVERSE_SPEED`].
    pub reversing: bool,
    /// The craft's centre over the ground ([`landing`]).
    pub height: f32,
    /// Whether the race's mode posts the landing cue (Detonator's does not).
    pub lands: bool,
    /// Whether the Acc pair's plain voice has ended since it started.
    pub accel_over: bool,
    /// Whether the Dec pair's plain voice has ended since it started.
    pub decel_over: bool,
}

/// The state of one craft's box. Initial values are the ship constructor's
/// (`FUN_812c7e2c`).
#[derive(Debug, Clone)]
pub struct Machine {
    gear: u8,
    /// `+0x1da7`, a `u8` flag: pedal held above [`ENGAGE_FIELD`].
    accelerating: bool,
    /// `+0x769d`: the box is not engaged.
    idle: bool,
    /// `+0x1dab` and `+0x76ad`: an Acc pair or a Dec pair is due.
    accel_due: bool,
    decel_due: bool,
    /// `+0x76a9`/`+0x76aa`: the press and release sounds are armed.
    press_armed: bool,
    release_armed: bool,
    /// The plain voice's gain (`+0x1d92`) and the `_G_` voice's (`+0x1d93`).
    plain: f32,
    shifted: f32,
    /// The size of the lean at the last tick it moved (`+0x7688`).
    last_lean: f32,
    /// The next pair starts without the gear-change one-shots ([`Self::resume`]).
    resumed: bool,
    /// The pair sounding now: the last one started, none after a stop.
    playing: Option<Band>,
    /// The pair a pause ended, to start again as it was ([`Self::resume`]).
    restart: Option<Band>,
    /// The height flags, updated on every other tick: the original's craft updates 30 times a
    /// second.
    landing: Landing,
    half: bool,
    /// Which `Ship_Gear` alternates have played, kept across a pause with the rest.
    gear_bag: Bag,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            gear: 0,
            accelerating: false,
            idle: true,
            accel_due: true,
            decel_due: true,
            press_armed: true,
            release_armed: false,
            plain: 1.0,
            shifted: 0.0,
            last_lean: 0.0,
            resumed: false,
            playing: None,
            restart: None,
            landing: Landing::default(),
            half: false,
            gear_bag: Bag::default(),
        }
    }
}

impl Machine {
    /// Picks the box up after a pause ended its voices: the pair that was sounding starts again
    /// as it was (the same alternate, no draw, no gear-change one-shots), so the draws after the
    /// pause are the ones an unpaused race makes. A box with no pair sounding has its gear's pair
    /// due again.
    pub fn resume(&mut self) {
        match self.playing {
            Some(band) => self.restart = Some(band),
            None => {
                self.retry(true);
                self.retry(false);
                self.resumed = true;
            }
        }
    }

    /// The gains the plain and `_G_` voices hold now.
    #[must_use]
    pub fn gains(&self) -> (f32, f32) {
        (self.plain, self.shifted)
    }

    /// The gear the box is in, `0` until it has first been reset.
    #[must_use]
    pub fn gear(&self) -> u8 {
        self.gear
    }

    /// A start the mixer refused is due again next tick, so the gear does not
    /// wait for a voice that never played.
    pub fn retry(&mut self, accel: bool) {
        if accel {
            self.accel_due = true;
        } else {
            self.decel_due = true;
        }
    }

    /// One tick of the box: `draw` gives the alternate, `1..=3`.
    pub fn step(&mut self, mut i: Inputs, mut draw: impl FnMut() -> u8) -> Vec<Action> {
        let mut out = Vec::new();
        if i.player && i.reversing {
            i.pedal = 0.0;
            out.push(Action::StopAccel);
        }
        if i.player && self.landing.cut() {
            i.pedal = 0.0;
            out.push(Action::StopAll);
        }
        if let Some(band) = self.restart.take() {
            out.push(Action::Start(band));
        }
        let held = i.pedal > 0.0;
        if held && i.speed_field > ENGAGE_FIELD {
            self.accelerating = true;
            self.idle = false;
        } else if held && i.speed_field < ENGAGE_FIELD {
            out.push(Action::StopAll);
        } else if !held && i.speed_field < ENGAGE_FIELD {
            self.accelerating = false;
            self.idle = true;
            self.gear = 1;
            self.accel_due = true;
            out.push(Action::StopAll);
        } else if !held {
            self.accelerating = false;
            self.idle = false;
            self.accel_due = true;
        }
        if !self.idle {
            if self.accelerating {
                self.accel_step(i, &mut draw, &mut out);
            } else {
                self.decel_step(i, &mut draw, &mut out);
            }
        }
        self.voice_step(i.lean.abs());
        self.pedal_shots(i, &mut out);
        self.half = !self.half;
        if self.half && self.landing.step(i.height) && i.player && i.lands {
            out.push(Action::Shot(if i.internal {
                Shot::LandCockpit
            } else {
                Shot::Land
            }));
        }
        for action in &out {
            match *action {
                Action::StopAll => self.playing = None,
                Action::Start(band) => self.playing = Some(band),
                Action::StopAccel if self.playing.is_some_and(|b| b.accel) => self.playing = None,
                Action::StopAccel | Action::Shot(_) => {}
            }
        }
        out
    }

    fn accel_step(&mut self, i: Inputs, draw: &mut impl FnMut() -> u8, out: &mut Vec<Action>) {
        self.decel_due = true;
        self.release_armed = true;
        let mut started = false;
        if self.gear != 0 && self.accel_due {
            self.accel_due = false;
            self.start(i, true, draw(), out);
            self.resumed = false;
            started = true;
        }
        // The pair just started cannot have ended.
        if !started && i.accel_over {
            self.gear = if self.gear >= TOP_GEAR {
                AFTER_TOP_GEAR
            } else {
                self.gear + 1
            };
            self.accel_due = true;
        }
    }

    fn decel_step(&mut self, i: Inputs, draw: &mut impl FnMut() -> u8, out: &mut Vec<Action>) {
        let mut started = false;
        if self.gear != 0 && self.decel_due {
            self.decel_due = false;
            self.start(i, false, draw(), out);
            self.resumed = false;
            started = true;
        }
        if !started && i.decel_over {
            self.gear = self.gear.saturating_sub(1).max(1);
            self.decel_due = true;
        }
    }

    fn start(&self, i: Inputs, accel: bool, variant: u8, out: &mut Vec<Action>) {
        out.push(Action::StopAll);
        if i.player && !self.resumed {
            if i.internal {
                out.push(Action::Shot(Shot::GearChange));
            }
            out.push(Action::Shot(if accel { Shot::GearUp } else { Shot::Gear }));
        }
        out.push(Action::Start(Band {
            accel,
            gear: self.gear,
            variant,
        }));
    }

    /// The `_G_` voice comes in as the craft leans into a turn and goes as it levels.
    fn voice_step(&mut self, lean: f32) {
        let step = if lean > self.last_lean {
            VOICE_STEP
        } else if lean < self.last_lean {
            -VOICE_STEP
        } else {
            return;
        };
        self.last_lean = lean;
        self.plain = (self.plain - step).clamp(0.0, 1.0);
        self.shifted = (self.shifted + step).clamp(0.0, 1.0);
    }

    /// The bend word the band voices hold now: a lean of either side lowers them.
    fn bend(&self) -> i32 {
        self.bend_times(1.0)
    }

    /// [`Self::bend`] scaled by `factor` before the word is clamped.
    fn bend_times(&self, factor: f32) -> i32 {
        ((LEAN_BEND * self.last_lean * factor).clamp(-1.0, 0.0) * FULL_BEND) as i32
    }

    fn pedal_shots(&mut self, i: Inputs, out: &mut Vec<Action>) {
        if !(i.player && i.racing) {
            return;
        }
        if i.pedal >= PEDAL_FULL && self.press_armed {
            self.press_armed = false;
            self.release_armed = true;
            let shot = if i.speed_field > XPRESS_HIGH_FIELD {
                Shot::Press
            } else {
                Shot::PressLow
            };
            out.push(Action::Shot(shot));
        } else if i.pedal == 0.0 && self.release_armed {
            self.press_armed = true;
            self.release_armed = false;
            out.push(Action::Shot(Shot::Release));
        }
    }
}

/// One band cue: its waveform and the semitones a full bend moves it.
#[derive(Debug, Clone)]
struct BandSound {
    sound: Arc<oag_audio::Sound>,
    limits: Limits,
    down: i8,
    up: i8,
}

/// One ship number's band cues, decoded: `[gear][accel][shifted][variant]`.
type Bands = BTreeMap<(&'static str, bool, bool, u8), BandSound>;

/// The decoded gearbox cues of a race's grid.
#[derive(Debug, Clone, Default)]
pub struct Set {
    /// By ship number.
    ships: BTreeMap<u8, Arc<Bands>>,
    /// A Zone race's held pair, by ship number ([`zone`]).
    zone: BTreeMap<u8, Arc<zone::Pair>>,
    /// The zones a Zone pair's bend is multiplied at.
    gear_ups: &'static [u16],
    /// The one-shots, as every alternate a play can start.
    shots: BTreeMap<Shot, Vec<Vec<CueVoice>>>,
}

impl Set {
    /// Whether any ship's band cues loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ships.is_empty() && self.zone.is_empty()
    }

    /// Ship `n`'s Zone pair, plain then `_G`.
    #[must_use]
    pub fn zone_pair(&self, n: u8) -> Option<&zone::Pair> {
        self.zone.get(&n).map(Arc::as_ref)
    }

    /// How many band cues loaded for ship number `n`.
    #[must_use]
    pub fn band_cues(&self, n: u8) -> usize {
        self.ships.get(&n).map_or(0, |b| b.len())
    }

    /// Whether `shot` loaded.
    #[must_use]
    pub fn has_shot(&self, shot: Shot) -> bool {
        self.shots.contains_key(&shot)
    }

    /// The alternates a play of `shot` picks from, empty when it did not load.
    #[must_use]
    pub fn alternates(&self, shot: Shot) -> &[Vec<CueVoice>] {
        self.shots.get(&shot).map_or(&[], Vec::as_slice)
    }

    /// This set with `shot` left out. A verification aid: a test renders a craft with and
    /// without one cue and subtracts, to show what that cue added.
    #[must_use]
    pub fn without(&self, shot: Shot) -> Self {
        let mut set = self.clone();
        set.shots.remove(&shot);
        set
    }
}

impl Set {
    /// This set with the title's Zone speed-class zones.
    pub(super) fn with_gear_ups(mut self, gear_ups: &'static [u16]) -> Self {
        self.gear_ups = gear_ups;
        self
    }
}

/// Reads the grid's gearbox cues out of the ship bank the crossfade reads.
///
/// Only a hashed (2048 `SBlk` version 5) bank is looked in, and only by these
/// names; a bank that authors none of them (the Zone bank) leaves the set empty
/// and says so once. Never fails.
pub(super) fn load(
    bank: &sblk::Bank,
    entry: &str,
    slot_teams: &[String],
    report: &mut Vec<String>,
) -> Set {
    let mut set = Set::default();
    if !bank.is_hashed() {
        return set;
    }
    let mut numbers: Vec<u8> = slot_teams.iter().filter_map(|t| ship_number(t)).collect();
    numbers.sort_unstable();
    numbers.dedup();
    for n in numbers {
        let mut bands = Bands::new();
        let mut missing = 0;
        for gear in 1..=TOP_GEAR {
            for accel in [true, false] {
                for shifted in [false, true] {
                    for variant in 1..=VARIANTS as u8 {
                        let band = BANDS[usize::from(gear) - 1];
                        let key = (band, accel, shifted, variant);
                        if bands.contains_key(&key) {
                            continue;
                        }
                        let name = cue_name(n, gear, accel, shifted, variant);
                        match band_sound(bank, &name) {
                            Some(sound) => {
                                bands.insert(key, sound);
                            }
                            None => missing += 1,
                        }
                    }
                }
            }
        }
        if bands.is_empty() {
            if let Some(pair) = zone::load(bank, n, report) {
                set.zone.insert(n, Arc::new(pair));
                continue;
            }
            report.push(format!(
                "gearbox: {entry} names no ~Ship{n}_ cue; no gearbox for that ship"
            ));
            continue;
        }
        report.push(format!(
            "gearbox: {} band cue(s) for ~Ship{n}_ from {entry}, {missing} not loaded",
            bands.len()
        ));
        set.ships.insert(n, Arc::new(bands));
    }
    if set.ships.is_empty() {
        return set;
    }
    for shot in Shot::ALL {
        match shot_voices(bank, shot) {
            Ok(alternates) => {
                set.shots.insert(shot, alternates);
            }
            Err(e) => report.push(format!("gearbox: {} not loaded: {e:#}", shot.name())),
        }
    }
    set
}

/// A band cue's waveform, or `None` when the bank does not hold it as a one-shot.
fn band_sound(bank: &sblk::Bank, name: &str) -> Option<BandSound> {
    let record = bank.cue_named_or_hashed(name)?;
    let descriptor = bank.cue_tree_sounds(&record).into_iter().next()?;
    let (loaded, _) = load_cue_record(bank, &record, name).ok()?;
    let limits = loaded.limits;
    let (sound, looping) = loaded.waveforms.into_iter().next()?;
    (!looping).then_some(BandSound {
        sound,
        limits,
        down: descriptor.bend_down,
        up: descriptor.bend_up,
    })
}

/// A one-shot's alternates: its timelines where the walk is complete, else each
/// waveform alone.
///
/// The two gear cues choose between a wide pair, a narrow pair and one centred voice by
/// cue variable 2, and their emitter holds `2` there for the whole race
/// (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "One-shots"). A walk with
/// variables also reads opcode `0x08`, which is how `Ship_Gear` reaches the child cues
/// that hold its waveforms. The other shots have neither.
fn shot_voices(bank: &sblk::Bank, shot: Shot) -> anyhow::Result<Vec<Vec<CueVoice>>> {
    let name = shot.name();
    let record = bank
        .cue_named_or_hashed(name)
        .ok_or_else(|| anyhow::anyhow!("{name:?} names no cue in {}", bank.name))?;
    let walking = layers::Walking {
        hashed: true,
        parameters: shot.variables(),
        ..layers::Walking::default()
    };
    if let Some(timelines) = layers::timelines(bank, name, SequenceTick::Vita, walking)? {
        // The bend draw is made here, once per load, with a fixed generator.
        let mut rng = Rng::new(u64::from(record.index));
        return Ok(timelines.iter().map(|t| t.voices(&mut rng)).collect());
    }
    let (loaded, _) = load_cue_record(bank, &record, name)?;
    Ok(loaded
        .waveforms
        .into_iter()
        .map(|(sound, looping)| vec![CueVoice::plain(sound, looping).limited(&loaded.limits)])
        .collect())
}

/// Alternates drawn without putting one back until all have played, as `Ship_Gear`'s group
/// is authored (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "One-shots").
#[derive(Debug, Clone, Default)]
struct Bag {
    played: Vec<usize>,
}

impl Bag {
    fn draw(&mut self, count: usize, rng: &mut Rng) -> usize {
        if self.played.len() >= count {
            self.played.clear();
        }
        let left: Vec<usize> = (0..count).filter(|i| !self.played.contains(i)).collect();
        let pick = left[rng.below(left.len() as u32) as usize];
        self.played.push(pick);
        pick
    }
}

/// The four band voice slots.
const ACCEL_PLAIN: usize = 0;
const ACCEL_SHIFTED: usize = 1;
const DECEL_PLAIN: usize = 2;
const DECEL_SHIFTED: usize = 3;

/// One craft's box playing on a mixer.
#[derive(Debug)]
pub struct Craft {
    set: Arc<Set>,
    ship: u8,
    machine: Machine,
    voices: [Option<VoiceId>; 4],
    /// The Zone pair, for a ship that has one in place of band cues.
    zone: zone::Held,
    /// The semitones a full bend down and up moves each of `voices`.
    ranges: [(i8, i8); 4],
    /// Where in its waveform each voice was when a pause ended it, to start the resumed pair from.
    playheads: [Option<f64>; 4],
    /// The shots that follow the craft, each with its own level.
    ringing: Vec<(Ringing, f32)>,
}

/// What a pause keeps of a craft's box: the machine and how far into its waveform each band
/// voice had played.
#[derive(Debug, Clone)]
pub struct Kept {
    machine: Machine,
    playheads: [Option<f64>; 4],
}

impl Kept {
    /// A box for a craft a seek found in the middle of a race, with no history to read the gear
    /// off: in the first gear with its pair due, which climbs from there as each pair ends.
    /// A box made from nothing sits in no gear until its craft next stands still with the pedal
    /// up, so a craft cruising at the seek's tick would stay silent. **Chosen, not measured:**
    /// the gear a craft really stands in comes from how long it has run since it last stood
    /// still, which a state frame does not carry.
    #[must_use]
    pub fn at_seek() -> Self {
        Self {
            machine: Machine {
                gear: 1,
                ..Machine::default()
            },
            playheads: [None; 4],
        }
    }
}

/// Where the craft is, as the box's voices are placed.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// World position.
    pub position: [f32; 3],
    /// The bus the band voices play on.
    pub bus: Bus,
    /// How far the craft's engine emitter is heard ([`super::Banks::engine_range`]); without it
    /// the box takes the crossfade's fitted distance factor and its shots keep their first level.
    pub range: Option<Range>,
}

impl Craft {
    /// A craft with ship number `n`, or `None` when `set` holds no cues for it.
    #[must_use]
    pub fn new(set: Arc<Set>, n: u8) -> Option<Self> {
        (set.ships.contains_key(&n) || set.zone.contains_key(&n)).then(|| Self {
            set,
            ship: n,
            machine: Machine::default(),
            voices: [None; 4],
            zone: zone::Held::default(),
            ranges: [(0, 0); 4],
            playheads: [None; 4],
            ringing: Vec::new(),
        })
    }

    /// The craft with its box as a pause kept it, resumed.
    #[must_use]
    pub fn with_kept(mut self, kept: Kept) -> Self {
        self.machine = kept.machine;
        self.machine.resume();
        self.playheads = kept.playheads;
        self
    }

    /// What a pause keeps of this craft: its box and where its band voices stand.
    #[must_use]
    pub fn keep(&self, mixer: &Mixer) -> Kept {
        Kept {
            machine: self.machine.clone(),
            playheads: std::array::from_fn(|slot| {
                self.voices[slot].and_then(|id| mixer.position(id))
            }),
        }
    }

    /// The box's state.
    #[must_use]
    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// Band voices open now.
    #[must_use]
    pub fn open_voices(&self, mixer: &Mixer) -> usize {
        self.voices
            .iter()
            .flatten()
            .filter(|&&id| mixer.is_playing(id))
            .count()
            + self.zone.open(mixer)
    }

    /// Releases every band voice.
    pub fn stop(&mut self, mixer: &mut Mixer) {
        self.zone.stop(mixer);
        for slot in &mut self.voices {
            if let Some(id) = slot.take() {
                mixer.stop(id);
            }
        }
    }

    /// One tick: runs the machine, starts what it asks, levels what is playing.
    /// `on` false releases everything, keeping the machine.
    pub fn tick(
        &mut self,
        mixer: &mut Mixer,
        rng: &mut Rng,
        mut inputs: Inputs,
        on: bool,
        place: Place,
        listener: &oag_audio::Listener,
    ) -> Vec<Action> {
        // A finished race still holds a Zone craft's pair, at its own gain.
        let zone = self.set.zone.get(&self.ship).map(Arc::clone);
        if !on && (zone.is_none() || !inputs.finished) {
            self.stop(mixer);
            return Vec::new();
        }
        let ended = |slot: Option<VoiceId>| slot.is_some_and(|id| !mixer.is_playing(id));
        inputs.accel_over = ended(self.voices[ACCEL_PLAIN]);
        inputs.decel_over = ended(self.voices[DECEL_PLAIN]);
        let actions = self
            .machine
            .step(inputs, || rng.below(VARIANTS as u32) as u8 + 1);
        let placed = oag_audio::Emitter {
            position: place.position,
            radius: f32::MAX,
            cone: None,
        }
        .place(listener, 1.0);
        let (distance, pan, front) = placed.map_or((0.0, None, 1.0), |p| {
            let factor = place.range.map_or_else(
                || distance_factor(p.distance),
                |range| range.level(p.distance, 1.0).unwrap_or(0.0),
            );
            (factor, Some(p.pan), p.front)
        });
        let heard = place.range.is_none() || distance > 0.0;
        // The cue's own level and the original's per-craft factor: chosen, not
        // measured, for these voices. Where no authored group scales them,
        // the engine's scale against this port's other cues stands in.
        let level = match place.bus {
            Bus::Group(_) => distance,
            _ => ENGINE_BUS_RATIO * distance,
        };
        if let Some(pair) = zone {
            self.machine.voice_step(inputs.lean.abs());
            let phase = match (inputs.finished, inputs.racing) {
                (true, _) => zone::Phase::Finished,
                (_, true) => zone::Phase::Racing,
                _ => zone::Phase::Countdown,
            };
            let at = zone::Placed {
                level,
                pan,
                front,
                bend_factor: zone::bend_factor(self.set.gear_ups, inputs.zone),
            };
            self.zone
                .tick(mixer, &pair, &self.machine, phase, at, place);
            return Vec::new();
        }
        for action in &actions {
            match *action {
                Action::StopAll => self.stop(mixer),
                Action::StopAccel => {
                    for slot in [ACCEL_PLAIN, ACCEL_SHIFTED] {
                        if let Some(id) = self.voices[slot].take() {
                            mixer.stop(id);
                        }
                    }
                }
                Action::Shot(shot) => {
                    let Some(alternates) = self.set.shots.get(&shot) else {
                        continue;
                    };
                    let pick = if shot == Shot::Gear {
                        self.machine.gear_bag.draw(alternates.len(), rng)
                    } else {
                        rng.below(alternates.len() as u32) as usize
                    };
                    let at = Where {
                        gain: level * shot.gain(),
                        pan,
                        front,
                    };
                    if !heard {
                        continue;
                    }
                    let ringing = Ringing::start(mixer, &alternates[pick], place.bus, at);
                    if place.range.is_some() {
                        self.ringing.extend(ringing.map(|r| (r, shot.gain())));
                    }
                }
                Action::Start(band) => self.open(mixer, band, level, pan, front, place.bus),
            }
        }
        self.ringing.retain_mut(|(ringing, gain)| {
            let at = heard.then_some(Where {
                gain: level * *gain,
                pan,
                front,
            });
            ringing.place(mixer, at)
        });
        let (plain, shifted) = self.machine.gains();
        for (slot, gain) in [
            (ACCEL_PLAIN, plain),
            (ACCEL_SHIFTED, shifted),
            (DECEL_PLAIN, plain),
            (DECEL_SHIFTED, shifted),
        ] {
            if let Some(id) = self.voices[slot] {
                let (down, up) = self.ranges[slot];
                mixer.set_gain(id, level * gain);
                mixer.set_pitch(id, bend_ratio(self.machine.bend(), down, up));
                mixer.set_pan(id, pan);
                mixer.set_front(id, front);
            }
        }
        actions
    }

    fn open(
        &mut self,
        mixer: &mut Mixer,
        band: Band,
        level: f32,
        pan: Option<f32>,
        front: f32,
        bus: Bus,
    ) {
        let Some(bands) = self.set.ships.get(&self.ship) else {
            return;
        };
        let name = BANDS[usize::from(band.gear.clamp(1, TOP_GEAR)) - 1];
        let (plain, shifted) = self.machine.gains();
        let first = if band.accel { ACCEL_PLAIN } else { DECEL_PLAIN };
        for (offset, shift, gain) in [(0, false, plain), (1, true, shifted)] {
            let Some(BandSound {
                sound,
                limits,
                down,
                up,
            }) = bands.get(&(name, band.accel, shift, band.variant))
            else {
                continue;
            };
            self.ranges[first + offset] = (*down, *up);
            let voice = CueVoice {
                pitch: bend_ratio(self.machine.bend(), *down, *up),
                ..CueVoice::plain(Arc::clone(sound), false).limited(limits)
            };
            let at = Where {
                gain: level * gain,
                pan,
                front,
            };
            self.voices[first + offset] = start_voices(mixer, &[voice], bus, at).first().copied();
            if let (Some(id), Some(at)) = (
                self.voices[first + offset],
                self.playheads[first + offset].take(),
            ) {
                mixer.seek(id, at);
            }
        }
        self.playheads = [None; 4];
        if self.voices[first].is_none() {
            self.machine.retry(band.accel);
        }
    }
}

pub mod landing;
#[cfg(test)]
pub(in crate::sfx) mod tests;
pub mod zone;
