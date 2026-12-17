//! The engine's fixed cue set, decoded once at race load: [`Banks`] and the
//! one-per-cue [`Loaded`] audio it indexes. Split out of [`super`] under the
//! 1,000-line rule. [`load_named_cue`] is `pub(super)` because
//! [`super::announcer::Announcer`] shares it: a milestone's cue name is built
//! at load time from per-title data, so it cannot go through [`load_cue`].

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use log::warn;
use oag_assets::source::Archives;
use oag_audio::Sound;
use oag_core::Rng;
use oag_formats::sblk;
use oag_formats::wwise::name_hash;

use super::CueTables;
use super::copies::{self, Limits};
use super::hashed_cues::{self, View};
use super::layers::{self, CueVoice, Program, Timeline};
use super::pcm_memo::Codec;
use super::{BankName, Cue};

/// One cue's decoded audio: every waveform its command run binds.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// The alternates, in command order, each with its own loop flag from the
    /// descriptor's `+0x0e`. Never empty.
    ///
    /// Per waveform, not per cue: several banked cues mix the two (`hud.bnk`'s
    /// `~BLOWUP` has one looping waveform of two, `~AIRBRAKE_MONO` one of three).
    /// Every cue fired today is uniform, so collapsing them would play a loop as
    /// a one-shot the first time one of those was wired.
    pub waveforms: Vec<(Arc<Sound>, bool)>,
    /// The cue's instance limit, for a play of one waveform.
    pub limits: Limits,
}

/// The sound banks a race needs, decoded and indexed by cue.
#[derive(Debug, Default, Clone)]
pub struct Banks {
    /// The title's level law ([`oag_title::SoundBanks::cue_level_law`]), stamped on every bank
    /// these cues are read from. [`Self::load`] sets it.
    pub(super) levels: oag_title::group_volume::GroupVolumeLaw,
    // `pub(super)`: `sfx::tests` and `sfx::engine::tests` build a `Banks` by
    // struct literal to test `pick`/`pick_at` without decoding a bank, and are
    // siblings, not descendants, of this module.
    pub(super) sounds: BTreeMap<Cue, Loaded>,
    /// What loading did, for the race's own report.
    pub report: Vec<String>,
    /// The previous pick for each multi-alternate cue, mirroring `operand[3]`,
    /// the byte `0x19`'s handler mutates in the cue's command data on every
    /// play. `RefCell`, not `&mut self` on [`Self::pick`]: the original's cache
    /// belongs to the bank, not the calling voice, and every call site holds a
    /// shared `&Banks`. See
    /// [`sound.md`](../../../../../docs/ghidra/functions/ps3-hdfury-eu/sound.md#0x19---alternate-selection-decoded).
    ///
    /// One slot per [`Cue`], shared by every voice that plays it, including
    /// [`Cue::Engine`]'s eight live craft. That `operand[3]` sits in command
    /// data is read directly; that eight open `~ENGINE` voices contend on that
    /// one byte is not (`sound.md`'s `+0xa8` gate covers one voice's re-entry
    /// within a play, not two voices). Read as sharing from the storage
    /// location, not from a traced multi-voice case.
    pub(super) last_pick: RefCell<BTreeMap<Cue, usize>>,
    /// Cues that play as the timeline they author, one entry per alternate
    /// combination; absent where the flat [`Self::pick`] plays. See [`super::layers`].
    pub(super) timelines: BTreeMap<Cue, Vec<Timeline>>,
    /// Cues that repeat while held and play as the list runs, in place of the
    /// flat pick or the one-shot timeline. See [`Cue::repeats`].
    pub(super) programs: BTreeMap<Cue, Program>,
    /// Held cues whose timeline's voices all sound for as long as it is held,
    /// in place of one picked waveform (2048's `~NGP_MissileTravel`).
    pub(super) layered_holds: BTreeSet<Cue>,
    /// The list another craft's emitter runs for a cue every craft plays on its
    /// own, where [`Self::programs`] holds the player's: HD's `~SHIELD`, which
    /// branches on variable 2. See [`Self::others_program`].
    pub(super) others_programs: BTreeMap<Cue, Program>,
    /// Where the title plays `~LEACHATTACH` from.
    pub(super) leach_attach: oag_title::LeachAttachEmitter,
    /// How far each cue's emitter is heard, where the title authors it.
    pub(super) ranges: Option<Arc<super::ranges::Ranges>>,
    /// HD's per-team engine crossfade tables, keyed by the disc's team name;
    /// empty on a title with a `~ENGINE` cue. See [`super::xfade`].
    pub(super) xfade: BTreeMap<String, Arc<super::xfade::Team>>,
    /// 2048's engine gearbox cues for the grid's ships; empty elsewhere. See
    /// [`super::gearbox`].
    pub(super) gearbox: Arc<super::gearbox::Set>,
    /// 2048's air-brake cues; empty elsewhere. See [`super::flaps`].
    pub(super) flaps: Arc<super::flaps::Set>,
    /// HD's authored group volumes, read with the engine tables and gated the
    /// same way. See [`crate::hd_mix`].
    pub(super) mix: Option<Arc<crate::hd_mix::Maps>>,
    /// The sounds the race's mods ship, loaded by the race (`oag_raceplay::extension_sounds`).
    pub mod_sounds: super::ModSounds,
    /// The start a title's own events play, decoded beside the named pair and
    /// held until [`Banks::use_event_start`].
    pub(super) event_start: Option<Box<StagedStart>>,
    /// The player's own version of a cue where the title authors one (Omega's
    /// `<cue>_PC__<bank>`), played in place of [`Self::timelines`]'s from the
    /// player's emitter. See [`Self::load_wwise_cues`].
    pub(super) player_timelines: BTreeMap<Cue, Vec<Timeline>>,
    /// The player's own version heard from inside the craft, where the list tells that from
    /// outside it (2048's craft emitter). See [`Self::cockpit_voices`].
    pub(super) cockpit_timelines: BTreeMap<Cue, Vec<Timeline>>,
    /// [`Self::cockpit_timelines`] for a held cue that runs its list.
    pub(super) cockpit_programs: BTreeMap<Cue, Program>,
    /// Cues whose player version the title authors and this port cannot play:
    /// silent from the player's emitter, never the non-player event in its place.
    pub(super) player_silent: BTreeSet<Cue>,
    /// Cues loaded from the Wwise event a title posts for them
    /// ([`Self::load_wwise_cues`]), which [`Self::held_voices`] plays whole.
    pub(super) wwise: BTreeSet<Cue>,
    /// HD's contact cues as the list plays for each block of cue variables it can be handed,
    /// `[severity, surface, perspective, 0]`; a cue is here for all of its blocks or none.
    /// See [`Self::contact_voices`].
    pub(super) contacts: ContactTimelines,
}

/// [`Cue::Ready`] and [`Cue::Go`] as a title's own events play them.
#[derive(Debug, Default, Clone)]
pub(super) struct StagedStart {
    sounds: BTreeMap<Cue, Loaded>,
    timelines: BTreeMap<Cue, Vec<Timeline>>,
    programs: BTreeMap<Cue, Program>,
}

impl Banks {
    /// Reads and decodes every cue in [`Cue::ALL`] out of `archives`.
    ///
    /// Never fails, and reports every cue either way: a cue can be missing for
    /// ordinary reasons (HD has no `~ENGINE`, its ship audio being a per-event
    /// `c_*` set), each a line in [`Self::report`] and silence, not an error or
    /// a substitute. A race refusing to start over a missing bank would make
    /// audio a precondition for every other kind of work. (Every title in the
    /// lineage carries banks, a claim this project got wrong about Pure for
    /// months.)
    #[must_use]
    pub fn load(
        archives: &mut Archives,
        banks: &oag_title::SoundBanks,
        zone: bool,
        tick: oag_title::SequenceTick,
    ) -> Self {
        let mut cues = Cue::ALL.to_vec();
        cues.retain(|&cue| {
            !Self::hashed_covers(banks.hashed_cues, cue)
                && !Self::hashed_covers(banks.hashed_contact_cues, cue)
        });
        if tick.walks_cue_variables() {
            cues.extend(Cue::HD_CONTACT);
            cues.extend(Cue::DETONATOR);
            cues.extend(
                Cue::HD_DESTROYED
                    .into_iter()
                    .filter(|&cue| !Self::hashed_covers(banks.hashed_cues, cue)),
            );
        }
        let mut loaded = Self::load_cues(
            archives,
            banks,
            zone,
            Reading::plain(tick, banks.cue_level_law.value),
            &cues,
            &|cue| cue.name(),
        );
        loaded.leach_attach = banks.leach_attach;
        loaded
    }

    /// Adds Detonator's explosion and pad charge cues, [`Cue::DETONATOR`], by name on a build
    /// whose [`Self::load`] does not carry them: a title that races Detonator on flat cues. The
    /// explosions are in the weapons bank and `WEAPONPICKUP` in the HUD bank, as Pulse's discs
    /// hold them. A cue its bank lacks is a report line and silence.
    pub fn load_detonator(
        &mut self,
        archives: &mut Archives,
        banks: &oag_title::SoundBanks,
        tick: oag_title::SequenceTick,
    ) {
        if tick.walks_cue_variables() {
            return;
        }
        let named = |cue: Cue| (cue, cue.name());
        self.load_named(
            archives,
            banks.weapons,
            tick,
            &[Cue::MineExplosion, Cue::BombExplosion].map(named),
        );
        self.load_named(archives, banks.hud, tick, &[named(Cue::WeaponPickup)]);
    }

    /// [`Self::load`]'s body over an explicit list of cues.
    pub(super) fn load_cues(
        archives: &mut Archives,
        banks: &oag_title::SoundBanks,
        zone: bool,
        read: Reading,
        cues: &[Cue],
        name_of: &dyn Fn(Cue) -> &'static str,
    ) -> Self {
        let mut sounds = BTreeMap::new();
        let mut timelines = BTreeMap::new();
        let mut programs = BTreeMap::new();
        let mut others_programs = BTreeMap::new();
        let mut player_timelines = BTreeMap::new();
        let mut contacts = BTreeMap::new();
        let mut report = Vec::new();
        let mut blobs: BTreeMap<BankName, Vec<u8>> = BTreeMap::new();

        for &cue in cues {
            let entry = cue.bank().entry(banks, zone);
            let blob = match blobs.get(&cue.bank()) {
                Some(blob) => blob,
                None => match archives.read_name(entry) {
                    Ok(blob) => blobs.entry(cue.bank()).or_insert(blob),
                    Err(e) => {
                        report.push(format!("sfx: {entry} not read: {e}"));
                        continue;
                    }
                },
            };
            load_one(
                blob,
                entry,
                (cue, name_of(cue)),
                read,
                &mut sounds,
                Tables {
                    timelines: &mut timelines,
                    programs: &mut programs,
                    others_programs: Some(&mut others_programs),
                    players: Some(&mut player_timelines),
                    cockpits: None,
                    contacts: Some(&mut contacts),
                },
                &mut report,
            );
        }

        Self {
            sounds,
            report,
            timelines,
            programs,
            others_programs,
            player_timelines,
            contacts,
            levels: read.levels,
            ..Default::default()
        }
    }

    /// Loads the start-of-race voice, [`Cue::COUNTDOWN`], from `entry` (the speech
    /// bank the mode opened) beside what [`Self::load`] decoded.
    ///
    /// A separate pass because the bank is the mode's: `speech.bnk`,
    /// `speech_elim.bnk` (Eliminator), `speech_zone.bnk` (Zone), see
    /// [`oag_title::CountdownVoice`]. The voice says how the build counts delays
    /// and whether the names are hashed; a title with its own **event start**
    /// ([`oag_title::CountdownEvent`]) has that pair decoded too and held back:
    /// [`Self::use_event_start`] swaps it in for [`Cue::Ready`] and [`Cue::Go`].
    ///
    /// A title whose names are hashed (2048) loads `ready` and `go` alone:
    /// [`Cue::ContElim`] would start resolving there with its trigger unread.
    /// Never fails, on [`Self::load`]'s terms.
    pub fn load_countdown(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        voice: &oag_title::CountdownVoice,
    ) {
        let mut report = Vec::new();
        if voice.event_every_mode
            && let Some(event) = voice.event
        {
            self.load_event_start(archives, &event, voice, None, &mut report);
            self.report.extend(report);
            return;
        }
        let mut named: Vec<(Cue, &str)> = if voice.hashed {
            vec![(Cue::Ready, "ready"), (Cue::Go, "go")]
        } else {
            Cue::COUNTDOWN
                .iter()
                .map(|&cue| (cue, cue.name()))
                .collect()
        };
        if let Some(beat) = voice.beat {
            named.push((Cue::StartBeat, beat));
        }
        self.load_start_cues(archives, entry, voice, &named, None, &mut report);
        if let Some(event) = voice.event {
            let mut staged = StagedStart::default();
            self.load_event_start(archives, &event, voice, Some(&mut staged), &mut report);
            self.event_start = Some(Box::new(staged));
        }
        self.report.extend(report);
    }

    /// Loads `cue` as the Wwise event `event` (the full name the title posts)
    /// out of the bank `entry`, one child of every random/sequence container it
    /// reaches drawn by `rng`. Returns whether it loaded; why not is one line
    /// of [`Self::report`], and the cue stays silent.
    pub fn load_wwise_event(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        cue: Cue,
        event: &str,
        rng: &mut Rng,
    ) -> bool {
        let line = match archives.read_name(entry) {
            Err(e) => format!("sfx: {entry} not read: {e}"),
            Ok(blob) => match super::wwise_start::load(&blob, event, rng, &[], &mut |_| None) {
                Ok(loaded) => {
                    self.report.push(format!(
                        "sfx: {event} -> {} voice(s) from {entry}, one child of {} container(s)",
                        loaded.timeline.layers.len(),
                        loaded.picks.len()
                    ));
                    self.report
                        .extend(loaded.notes.iter().map(|n| format!("sfx: {event}: {n}")));
                    self.sounds.insert(cue, loaded.loaded);
                    self.timelines.insert(cue, vec![loaded.timeline]);
                    return true;
                }
                Err(e) => format!("sfx: {event} not loaded: {e:#}"),
            },
        };
        warn!("{line}");
        self.report.push(line);
        false
    }

    /// Swaps the title's event start in for `ready`, `go` and the start beat,
    /// when it has one: the race is one of the title's own events, not a named
    /// mode. A cue the event start does not play
    /// ([`oag_title::StartCue::Unplayed`]) is silent there, not the named mode's,
    /// and an event plays no start beat. `false` (and nothing changes) when the
    /// title has no event start.
    pub fn use_event_start(&mut self) -> bool {
        let Some(staged) = self.event_start.take() else {
            return false;
        };
        for cue in [Cue::Ready, Cue::Go, Cue::StartBeat] {
            self.sounds.remove(&cue);
            self.timelines.remove(&cue);
            self.programs.remove(&cue);
        }
        self.sounds.extend(staged.sounds);
        self.timelines.extend(staged.timelines);
        self.programs.extend(staged.programs);
        true
    }

    /// The event start's `ready` and `go` out of its bank, into `self` or into `staged`. Cues
    /// that play one after the other are loaded from one read of the bank (Omega's is 37 MB
    /// stored); a cue the event does not play says so in its place in `report`.
    fn load_event_start(
        &mut self,
        archives: &mut Archives,
        event: &oag_title::CountdownEvent,
        voice: &oag_title::CountdownVoice,
        mut staged: Option<&mut StagedStart>,
        report: &mut Vec<String>,
    ) {
        let mut plays: Vec<(Cue, &str)> = Vec::new();
        for (cue, event_cue) in [(Cue::Ready, event.ready), (Cue::Go, event.go)] {
            match event_cue {
                oag_title::StartCue::Plays(name) => plays.push((cue, name)),
                oag_title::StartCue::Unplayed { name, why } => {
                    if !plays.is_empty() {
                        let cues = std::mem::take(&mut plays);
                        let area = staged.as_deref_mut();
                        self.load_start_cues(archives, event.bank, voice, &cues, area, report);
                    }
                    report.push(format!("sfx: {name} not played: {why}"));
                }
            }
        }
        if !plays.is_empty() {
            self.load_start_cues(archives, event.bank, voice, &plays, staged, report);
        }
    }

    /// One bank blob, read once, and the start cues `cues` (each with the name
    /// it is looked up under) out of it: into `self`, or into `staged`.
    fn load_start_cues(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        voice: &oag_title::CountdownVoice,
        cues: &[(Cue, &str)],
        mut staged: Option<&mut StagedStart>,
        report: &mut Vec<String>,
    ) {
        let blob = match archives.read_name(entry) {
            Ok(blob) => blob,
            Err(e) => {
                let line = format!("sfx: {entry} not read: {e}");
                warn!("{line}");
                report.push(line);
                return;
            }
        };
        // A Wwise bank (Omega) plays its cues as the events the title posts.
        if blob.starts_with(b"BKHD") {
            for &(cue, name) in cues {
                let (sounds, timelines) = match staged.as_deref_mut() {
                    Some(area) => (&mut area.sounds, &mut area.timelines),
                    None => (&mut self.sounds, &mut self.timelines),
                };
                match super::wwise_start::load(
                    &blob,
                    name,
                    &mut Rng::new(u64::from(name_hash(name))),
                    &[],
                    &mut |_| None,
                ) {
                    Ok(event) => {
                        report.push(format!(
                            "sfx: {name} -> {} voice(s) from {entry}, the Wwise event's timeline",
                            event.timeline.layers.len()
                        ));
                        report.extend(event.notes.iter().map(|n| format!("sfx: {name}: {n}")));
                        sounds.insert(cue, event.loaded);
                        timelines.insert(cue, vec![event.timeline]);
                    }
                    Err(e) => report.push(format!("sfx: {name} not loaded: {e:#}")),
                }
            }
            return;
        }
        for &pair in cues {
            let (sounds, timelines, programs) = match staged.as_deref_mut() {
                Some(area) => (&mut area.sounds, &mut area.timelines, &mut area.programs),
                None => (&mut self.sounds, &mut self.timelines, &mut self.programs),
            };
            load_one(
                &blob,
                entry,
                pair,
                Reading {
                    levels: self.levels,
                    tick: voice.tick,
                    hashed: voice.hashed,
                    contact: false,
                    emitters: None,
                },
                sounds,
                Tables {
                    timelines,
                    programs,
                    others_programs: None,
                    players: None,
                    cockpits: None,
                    contacts: None,
                },
                report,
            );
        }
    }

    /// Loads the lap announcer, [`Cue::LAP_VOICES`], from `entry` under the
    /// names the title gives them (`oag_title::lap_hud::LapVoices`).
    ///
    /// A `None` name loads nothing and says so in [`Self::report`]: the title's
    /// bank has no such cue, or its executable never plays it, and silence is the
    /// answer. Never fails, on [`Self::load`]'s terms.
    pub fn load_lap_voices(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        tick: oag_title::SequenceTick,
        voices: oag_title::lap_hud::LapVoices,
    ) {
        let named = [
            (Cue::PerfectLap, voices.perfect_lap),
            (Cue::NewLapRecord, voices.new_lap_record),
        ];
        let mut blob = None;
        for (cue, name) in named {
            let Some(name) = name else {
                let line = format!(
                    "sfx: {} not played: this title names no such voice",
                    cue.name()
                );
                self.report.push(line);
                continue;
            };
            if blob.is_none() {
                match archives.read_name(entry) {
                    Ok(b) => blob = Some(b),
                    Err(e) => {
                        self.report.push(format!("sfx: {entry} not read: {e}"));
                        return;
                    }
                }
            }
            let mut report = Vec::new();
            if let Some(blob) = &blob {
                load_one(
                    blob,
                    entry,
                    (cue, name),
                    Reading::plain(tick, self.levels),
                    &mut self.sounds,
                    Tables {
                        timelines: &mut self.timelines,
                        programs: &mut self.programs,
                        others_programs: None,
                        players: None,
                        cockpits: None,
                        contacts: None,
                    },
                    &mut report,
                );
            }
            self.report.extend(report);
        }
    }

    /// Loads HD's in-race Speed Lap medal jingles, [`Cue::SPEED_LAP_MEDAL`], from
    /// the title's `speech_results.bnk` under its own names
    /// ([`oag_title::lap_hud::SpeedLapMedal`]). Never fails, on [`Self::load`]'s
    /// terms.
    pub fn load_speed_lap_medal(
        &mut self,
        archives: &mut Archives,
        tick: oag_title::SequenceTick,
        medal: oag_title::lap_hud::SpeedLapMedal,
    ) {
        let named = [
            (Cue::SpeedLapGold, medal.gold),
            (Cue::SpeedLapSilver, medal.silver),
            (Cue::SpeedLapBronze, medal.bronze),
        ];
        self.load_named(archives, medal.bank, tick, &named);
    }

    /// Loads each cue of `named` from the bank `entry` under the name the title gives it.
    /// Never fails, on [`Self::load`]'s terms: an unreadable bank or a missing name is a report
    /// line and silence.
    pub fn load_named(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        tick: oag_title::SequenceTick,
        named: &[(Cue, &str)],
    ) {
        self.load_named_as(archives, entry, tick, false, named);
    }

    /// [`Self::load_named`] for a bank whose cue names are `hashed` (2048's `SBlk` version 5)
    /// rather than spelled.
    pub fn load_named_as(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        tick: oag_title::SequenceTick,
        hashed: bool,
        named: &[(Cue, &str)],
    ) {
        self.load_named_in(archives, entry, tick, (hashed, false, None), named);
    }

    /// [`Self::load_named_as`] with `(hashed, contact, emitters)`: `contact` walks each cue per
    /// block of cue variables ([`Self::contact_voices`]), and `emitters` says which emitter each
    /// cue is posted on ([`hashed_cues::variables`]).
    pub(super) fn load_named_in(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        tick: oag_title::SequenceTick,
        (hashed, contact, emitters): (bool, bool, Option<&oag_title::EmitterRanges>),
        named: &[(Cue, &str)],
    ) {
        let blob = match archives.read_name(entry) {
            Ok(blob) => blob,
            Err(e) => {
                self.report.push(format!("sfx: {entry} not read: {e}"));
                return;
            }
        };
        let mut report = Vec::new();
        for &pair in named {
            load_one(
                &blob,
                entry,
                pair,
                Reading {
                    levels: self.levels,
                    tick,
                    hashed,
                    contact,
                    emitters,
                },
                &mut self.sounds,
                Tables {
                    timelines: &mut self.timelines,
                    programs: &mut self.programs,
                    others_programs: Some(&mut self.others_programs),
                    players: tick.vita_handlers().then_some(&mut self.player_timelines),
                    cockpits: tick
                        .vita_handlers()
                        .then_some((&mut self.cockpit_timelines, &mut self.cockpit_programs)),
                    contacts: contact.then_some(&mut self.contacts),
                },
                &mut report,
            );
        }
        self.report.extend(report);
    }

    /// Loads the contact cues `table` plays out of its hashed bank, each walked once per block of
    /// cue variables ([`Self::contact_voices`]); 2048's `.COLLISIONS` family in `shipHD.bnk`.
    /// A row that is not one of [`Cue::CONTACT`] is reported and ignored.
    pub fn load_hashed_contact_cues(
        &mut self,
        archives: &mut Archives,
        table: &oag_title::HashedCues,
    ) {
        let mut named = Vec::new();
        for cue in Cue::CONTACT {
            match table.get(cue.name()) {
                Some(oag_title::HashedCue::Plays(name)) => named.push((cue, name)),
                Some(oag_title::HashedCue::Unplayed { why }) => self
                    .report
                    .push(format!("sfx: {} not played: {why}", cue.name())),
                None => {}
            }
        }
        self.load_named_in(
            archives,
            table.bank,
            table.list_tick,
            (true, true, None),
            &named,
        );
    }

    /// Loads the crossfaded engine tables a grid needs, when this title's ship
    /// bank has no `~ENGINE` cue. Gated on the missing cue alone, so Pulse and
    /// Pure never read an `.xfx`. Never fails; see [`super::xfade::load`].
    pub fn load_xfade(
        &mut self,
        archives: &mut Archives,
        source: super::xfade::Source<'_>,
        slot_teams: &[String],
        report: &mut Vec<String>,
    ) {
        if self.sounds.contains_key(&Cue::Engine) {
            return;
        }
        let (xfade, gearbox, flaps) =
            super::xfade::load(archives, source, slot_teams, self.levels, report);
        self.xfade = xfade;
        self.gearbox = Arc::new(gearbox);
        self.flaps = Arc::new(flaps);
        // Only where tables loaded: the mix is HD's, and a title that reads no
        // `.xfx` keeps its own buses.
        if !self.xfade.is_empty() {
            self.mix = crate::hd_mix::Maps::load(archives).map(Arc::new);
        }
    }

    /// The gearbox cues loaded beside the crossfade tables.
    #[must_use]
    pub fn gearbox(&self) -> Arc<super::gearbox::Set> {
        Arc::clone(&self.gearbox)
    }

    /// The air-brake cues loaded beside the crossfade tables.
    #[must_use]
    pub fn flaps(&self) -> &super::flaps::Set {
        &self.flaps
    }

    /// The crossfade table for the team a slot flies, when one loaded.
    #[must_use]
    pub fn xfade_team(&self, slot_team: &str) -> Option<Arc<super::xfade::Team>> {
        self.xfade
            .get(&super::xfade::table_name(slot_team))
            .cloned()
    }

    /// The authored volume group `n` as a bus, when the title has an authored
    /// mix (HD); `None` leaves a cue on the bus it always had.
    #[must_use]
    pub fn group_bus(&self, n: u8) -> Option<oag_audio::Bus> {
        self.mix.as_ref().map(|_| oag_audio::Bus::Group(n))
    }

    /// Whether anything at all decoded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }

    /// One *named* waveform of a cue, by index, clamped to what it binds.
    ///
    /// For the one cue whose alternates are not interchangeable: [`Cue::LockOn`]
    /// binds two and the original's seeking/locked parameter chooses, not a draw.
    /// Every other cue uses [`Self::pick`]. Clamped, not `None`, out of range: a
    /// bank binding one waveform where two are expected plays the one it has.
    #[must_use]
    pub fn pick_at(&self, cue: Cue, index: usize) -> Option<(Arc<Sound>, bool)> {
        let loaded = self.sounds.get(&cue)?;
        let index = index.min(loaded.waveforms.len().checked_sub(1)?);
        let (sound, looping) = &loaded.waveforms[index];
        Some((Arc::clone(sound), *looping))
    }

    /// Whether `cue` decoded.
    #[must_use]
    pub fn voices_available(&self, cue: Cue) -> bool {
        self.sounds.contains_key(&cue)
    }

    /// The list of a cue that repeats while held, when it loaded as one.
    #[must_use]
    pub fn program(&self, cue: Cue) -> Option<&Program> {
        self.programs.get(&cue)
    }

    /// The list `cue` runs on a craft's emitter that is not the player's, where
    /// the title authors one apart from [`Self::program`]'s.
    #[must_use]
    pub fn others_program(&self, cue: Cue) -> Option<&Program> {
        self.others_programs.get(&cue)
    }

    /// Everything one play of a cue starts, drawn by `rng`.
    ///
    /// A cue with a [timeline](super::layers) gives its voices for one alternate
    /// combination (never-repeat rule as [`Self::pick`]) and one shared bend draw
    /// per `0x1b`; any other cue gives the waveform [`Self::pick`] would. `None`
    /// when the cue did not load. Not for [`Cue::Engine`], whose layers one voice drives.
    #[must_use]
    pub fn voices(&self, cue: Cue, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        let Some(variants) = self.timelines.get(&cue) else {
            let (sound, looping) = self.pick(cue, rng)?;
            return Some(vec![
                CueVoice::plain(sound, looping).limited(&self.limits(cue)),
            ]);
        };
        let index = self.draw(cue, variants.len(), rng);
        Some(variants[index].voices(rng))
    }

    /// The instance limit of `cue`, empty where it has none or did not load.
    #[must_use]
    pub fn limits(&self, cue: Cue) -> Limits {
        self.sounds
            .get(&cue)
            .map_or_else(Limits::default, |loaded| Arc::clone(&loaded.limits))
    }

    /// `cue` as an emitter hears it: the gifted Cannon's heavy shot, or the Cannon's own where
    /// the title loads no heavy one for that emitter. Omega's heavy event starts a sound only in
    /// its player version.
    #[must_use]
    pub(super) fn heard_shot(&self, cue: Cue, player: bool) -> Cue {
        let loaded =
            self.sounds.contains_key(&cue) || player && self.player_timelines.contains_key(&cue);
        if cue == Cue::CannonHeavy && !loaded {
            Cue::Cannon
        } else {
            cue
        }
    }

    /// [`Self::voices`], from the player's emitter when `player`: the cue's
    /// player version where the title authors one, nothing where that version
    /// is authored but did not load, else the same as anyone's.
    #[must_use]
    pub fn voices_for(&self, cue: Cue, player: bool, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        if player && self.player_silent.contains(&cue) {
            return None;
        }
        if player && let Some(variants) = self.player_timelines.get(&cue) {
            let index = self.draw(cue, variants.len(), rng);
            return Some(variants[index].voices(rng));
        }
        self.voices(cue, rng)
    }

    /// [`Self::voices_for`] the player's own craft heard from inside it, for a list that tells
    /// that from outside; every other cue plays as [`Self::voices_for`] has it.
    pub fn cockpit_voices(&self, cue: Cue, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        match self.cockpit_timelines.get(&cue) {
            Some(variants) => {
                let index = self.draw(cue, variants.len(), rng);
                Some(variants[index].voices(rng))
            }
            None => self.voices_for(cue, true, rng),
        }
    }

    /// [`Self::program`] for the player's craft, from inside it or outside.
    pub(super) fn seen_program(&self, cue: Cue, cockpit: bool) -> Option<&Program> {
        let inside = cockpit.then(|| self.cockpit_programs.get(&cue)).flatten();
        inside.or_else(|| self.program(cue))
    }

    /// Everything one play of a HD contact cue starts for the cue variables its caller hands the
    /// list, `[severity, surface, perspective, 0]`, drawn by `rng` as [`Self::voices`] draws.
    ///
    /// `None` when the cue has no timeline for that block (it did not build, or `variables` is
    /// not one the game hands it): a contact never falls back to the flat pick.
    #[must_use]
    pub fn contact_voices(
        &self,
        cue: Cue,
        variables: [i8; 4],
        rng: &mut Rng,
    ) -> Option<Vec<CueVoice>> {
        let variants = self.contacts.get(&(cue, variables))?;
        let index = self.draw(cue, variants.len(), rng);
        Some(variants[index].voices(rng))
    }

    /// Whether any cue plays from a Wwise event.
    #[must_use]
    pub fn has_wwise_cues(&self) -> bool {
        !self.wwise.is_empty()
    }

    /// Everything a held cue's Wwise event starts, its looping layers held until
    /// the game releases it and its one-shot layers fired once; `None` for a cue
    /// not loaded from a Wwise event, which keeps its title's own held path.
    #[must_use]
    pub fn held_voices(&self, cue: Cue, rng: &mut Rng) -> Option<Vec<CueVoice>> {
        (self.wwise.contains(&cue) || self.layered_holds.contains(&cue))
            .then(|| self.voices(cue, rng))
            .flatten()
    }

    /// The uniform, never-repeating draw among `len` alternates of `cue`.
    fn draw(&self, cue: Cue, len: usize, rng: &mut Rng) -> usize {
        match u32::try_from(len) {
            Ok(len) if len > 1 => {
                let draw = rng.below(len) as usize;
                let mut last_pick = self.last_pick.borrow_mut();
                let index = match last_pick.get(&cue) {
                    Some(&previous) if previous == draw => (draw + 1) % len as usize,
                    _ => draw,
                };
                last_pick.insert(cue, index);
                index
            }
            _ => 0,
        }
    }

    /// One waveform for a cue, chosen by `rng` when it has alternates; `None`
    /// when the cue did not load. Opcode `0x19` ([`Self::last_pick`]): a uniform
    /// draw never repeating the previous pick for the cue, re-rolled by
    /// advancing one alternate and wrapping, as the original does (a
    /// reject-and-retry would bias a small `count` differently).
    #[must_use]
    pub fn pick(&self, cue: Cue, rng: &mut Rng) -> Option<(Arc<Sound>, bool)> {
        let loaded = self.sounds.get(&cue)?;
        let index = self.draw(cue, loaded.waveforms.len(), rng);
        let (sound, looping) = &loaded.waveforms[index];
        Some((Arc::clone(sound), *looping))
    }
}

/// Decodes one cue out of an already-read bank blob into the maps [`Banks`]
/// keeps, one report line either way ([`load_one`] fills the per-cue tables).
struct Tables<'a> {
    timelines: &'a mut BTreeMap<Cue, Vec<Timeline>>,
    programs: &'a mut BTreeMap<Cue, Program>,
    /// Where [`Banks::others_programs`] go, for the loads that build them.
    others_programs: Option<&'a mut BTreeMap<Cue, Program>>,
    /// Where a cue's player-seat timelines go, for a title that builds them
    /// (HD's race cues); `None` where none is built.
    players: Option<&'a mut BTreeMap<Cue, Vec<Timeline>>>,
    /// Where [`Banks::cockpit_timelines`] and [`Banks::cockpit_programs`] go.
    cockpits: Option<(
        &'a mut BTreeMap<Cue, Vec<Timeline>>,
        &'a mut BTreeMap<Cue, Program>,
    )>,
    /// Where a contact cue's per-block timelines go ([`Banks::contacts`]); `None` where the
    /// cues loaded are not the contact cues.
    contacts: Option<&'a mut ContactTimelines>,
}

/// How a bank's cues are read: what its delays count in, and whether its cue
/// names are spelled or hashed (2048's `SBlk` version 5).
#[derive(Debug, Clone, Copy)]
pub(super) struct Reading<'a> {
    /// The emitter each cue is posted on, where the title says ([`hashed_cues::variables`]).
    pub(super) emitters: Option<&'a oag_title::EmitterRanges>,
    pub(super) tick: oag_title::SequenceTick,
    /// The title's level law, stamped on the parsed bank.
    pub(super) levels: oag_title::group_volume::GroupVolumeLaw,
    pub(super) hashed: bool,
    /// The cue is a contact cue walked once per block of cue variables, its guards reading them
    /// as the handler's parameters (2048), on any tick that does not walk cue variables itself.
    pub(super) contact: bool,
}

impl Reading<'_> {
    /// Spelled names, the reading every cue but the countdown's takes.
    pub(super) fn plain(
        tick: oag_title::SequenceTick,
        levels: oag_title::group_volume::GroupVolumeLaw,
    ) -> Self {
        Self {
            tick,
            levels,
            hashed: false,
            contact: false,
            emitters: None,
        }
    }
}

/// The body of [`Banks::load`]'s loop, lifted so [`Banks::load_countdown`] can
/// load from the *mode's* speech bank on the same terms.
fn load_one(
    blob: &[u8],
    entry: &str,
    (cue, name): (Cue, &str),
    read: Reading,
    sounds: &mut BTreeMap<Cue, Loaded>,
    tables: Tables,
    report: &mut Vec<String>,
) {
    let Tables {
        timelines,
        programs,
        others_programs,
        players,
        cockpits,
        contacts,
    } = tables;
    match load_cue(blob, (cue, name), read) {
        Ok(Decoded {
            loaded,
            skipped,
            timeline,
            program,
            others_program,
            cockpit_program,
            contact,
        }) => {
            let (timeline, player, cockpit) = match timeline {
                Ok(Some(variants)) => {
                    (Ok(Some(variants.anyone)), variants.player, variants.cockpit)
                }
                Ok(None) => (Ok(None), None, None),
                Err(e) => (Err(e), None, None),
            };
            if let Some((cockpit_timelines, cockpit_programs)) = cockpits {
                if let Some(cockpit) = cockpit {
                    cockpit_timelines.insert(cue, cockpit);
                }
                match cockpit_program {
                    Ok(Some(p)) => {
                        cockpit_programs.insert(cue, p);
                    }
                    Ok(None) => {}
                    Err(e) => report.push(format!("sfx: {name} cockpit list not built: {e}")),
                }
            }
            let undecoded = if skipped == 0 {
                String::new()
            } else {
                format!(", {skipped} skipped: decoded to no samples")
            };
            // One line per cue: the timeline note rides on it.
            let mut line = format!(
                "sfx: {name} -> {} waveform(s) from {entry}{undecoded}",
                loaded.waveforms.len()
            );
            let mut extra = None;
            let mut contact_built = false;
            let mut contact_failed = None;
            if let (Some(result), Some(contacts)) = (contact, contacts) {
                match result {
                    Ok(blocks) => {
                        let voices = blocks
                            .iter()
                            .flat_map(|(_, t)| t.iter().map(|v| v.layers.len()))
                            .max()
                            .unwrap_or(0);
                        line.push_str(&format!(
                            "; plays its timeline: {} contact variant block(s) of up to {voices} voice(s)",
                            blocks.len()
                        ));
                        for (variables, built) in blocks {
                            contacts.insert((cue, variables), built);
                        }
                        contact_built = true;
                    }
                    Err(e) => {
                        contact_failed =
                            Some(format!("sfx: {name} contact variants not built: {e:#}"));
                    }
                }
            }
            match timeline {
                Ok(Some(t)) => {
                    line.push_str(&format!(
                        "; plays its timeline: {} variant(s) of {} voice(s)",
                        t.len(),
                        t.iter().map(|v| v.layers.len()).max().unwrap_or(0)
                    ));
                    timelines.insert(cue, t);
                    if let (Some(player), Some(players)) = (player, players) {
                        line.push_str(&format!(
                            "; the player's own: {} variant(s) of {} voice(s)",
                            player.len(),
                            player.iter().map(|v| v.layers.len()).max().unwrap_or(0)
                        ));
                        players.insert(cue, player);
                    }
                }
                Ok(None) if contact_built => {}
                Ok(None) => {
                    extra = not_one_event(cue, &loaded).map(|flat| match &program {
                        Ok(Some(_)) => format!(
                            "sfx: {name}'s {} waveform(s) are the parts of its list, not alternates of one event",
                            loaded.waveforms.len()
                        ),
                        _ => flat,
                    });
                }
                Err(e) => line.push_str(&format!("; timeline not built, flat pick kept: {e}")),
            }
            match program {
                Ok(Some(p)) => {
                    line.push_str(&format!(
                        "; plays its list as a repeating program ({} key-on(s))",
                        p.layers.len()
                    ));
                    programs.insert(cue, p);
                }
                Ok(None) => {}
                Err(e) => line.push_str(&format!("; program not built: {e}")),
            }
            if let Some(others_programs) = others_programs {
                match others_program {
                    Ok(Some(p)) => {
                        others_programs.insert(cue, p);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        report.push(format!("sfx: {name} another craft's list not built: {e}"));
                    }
                }
            }
            report.push(line);
            report.extend(extra);
            report.extend(contact_failed);
            sounds.insert(cue, loaded);
        }
        // A report line, not a fallback: nothing is substituted for a cue that
        // will not resolve.
        Err(e) => report.push(format!("sfx: {name} not loaded: {e}")),
    }
}

/// What building a cue's timeline came to: none worth having, or a failure that
/// leaves the flat pick in place.
type TimelineResult = anyhow::Result<Option<Variants>>;

/// A cue's timelines, and the player's own version where the title hands the
/// cue's list a different perspective for the player's craft.
struct Variants {
    anyone: Vec<Timeline>,
    player: Option<Vec<Timeline>>,
    cockpit: Option<Vec<Timeline>>,
}

/// HD's contact cues' timelines, by cue and by the block of cue variables the list is handed.
type ContactTimelines = BTreeMap<(Cue, [i8; 4]), Vec<Timeline>>;

/// What [`load_cue`] decoded: the waveforms and the ways the cue plays.
struct Decoded {
    loaded: Loaded,
    skipped: usize,
    timeline: TimelineResult,
    program: anyhow::Result<Option<Program>>,
    others_program: anyhow::Result<Option<Program>>,
    cockpit_program: anyhow::Result<Option<Program>>,
    contact: ContactResult,
}

/// A contact cue's timelines for each block of cue variables it can be handed, or why not all
/// could be built; `None` for a cue that is not walked as one.
type ContactResult = Option<anyhow::Result<Vec<([i8; 4], Vec<Timeline>)>>>;

/// The blocks of cue variables the game can hand a contact cue's list, `[severity, surface,
/// perspective, 0]`: the player's `.COLLISIONS` carries perspective 1 and another craft's 2,
/// `.COLLSHIELD` is the player's alone, and the grind pair never sets one (collision-cues.md,
/// "`Ship_UpdateCollisionCues`").
fn contact_blocks(cue: Cue) -> Option<Vec<[i8; 4]>> {
    let perspectives: &[i8] = match cue {
        Cue::Collision => &[1, 2],
        Cue::CollisionShield => &[1],
        Cue::Grind | Cue::GrindShield => &[0],
        _ => return None,
    };
    let mut blocks = Vec::new();
    for severity in 0..=2 {
        for surface in 0..=1 {
            for &perspective in perspectives {
                blocks.push([severity, surface, perspective, 0]);
            }
        }
    }
    Some(blocks)
}

/// Every block of `cue`'s contact variables as a timeline, all or none. A child cue sees its
/// parent's four variables (`Scream_DoGrainPlayChild`), so the replacing child (`0x08`) is
/// walked with them (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Where the four
/// variables come from").
fn contact_variants(
    bank: &sblk::Bank,
    (cue, name): (Cue, &str),
    Reading {
        tick,
        hashed,
        contact,
        ..
    }: Reading,
) -> ContactResult {
    let blocks = contact_blocks(cue)?;
    let build = || -> anyhow::Result<Vec<([i8; 4], Vec<Timeline>)>> {
        let mut built = Vec::with_capacity(blocks.len());
        for variables in blocks {
            let timelines = layers::timelines(
                bank,
                name,
                tick,
                layers::Walking {
                    cue_variables: (!contact).then_some(variables),
                    parameters: contact.then_some(variables),
                    hashed,
                    replace_with_child: true,
                    ..layers::Walking::default()
                },
            )?;
            let Some(timelines) = timelines else {
                anyhow::bail!("the walk at variables {variables:?} is not a complete timeline");
            };
            built.push((variables, timelines));
        }
        Ok(built)
    };
    Some(build())
}

/// Resolves one cue in one bank blob and decodes what it binds.
fn load_cue(blob: &[u8], (cue, name): (Cue, &str), read: Reading) -> anyhow::Result<Decoded> {
    let Reading { tick, hashed, .. } = read;
    let mut bank = sblk::Bank::parse(blob)?;
    bank.linear_levels = read.levels == oag_title::group_volume::GroupVolumeLaw::Linear;
    // 2048's `EXPLBIG_PC` plays five children named by hash alone
    // (`docs/ghidra/functions/vita-2048-eu-v104/destroyed-sound.md`).
    let children_by_hash = read.contact || (hashed && Cue::HD_DESTROYED.contains(&cue));
    let (loaded, skipped) = if children_by_hash {
        let record = bank.cue_named_or_hashed(name).ok_or_else(|| NoSuchCue {
            name: name.to_string(),
            bank: bank.name.clone(),
        })?;
        load_cue_record_with(&bank, &record, name, true)?
    } else if hashed {
        load_track_cue(&bank, name)?
    } else {
        load_named_cue(&bank, name)?
    };
    // The engine is driven by one voice's per-tick pitch and volume, and how
    // that law spreads over layers is unread: it keeps its flat set.
    let variables = |view| hashed_cues::variables(read.emitters, cue, view);
    let timeline = if cue == Cue::Engine {
        Ok(None)
    } else if tick.walks_cue_variables() && cue.walks_variables() {
        race_variants(&bank, name, tick, variables, |variables| layers::Walking {
            cue_variables: Some(variables),
            ..layers::Walking::default()
        })
    } else if tick.vita_handlers() && !read.contact && hashed_cues::switches_on_perspective(cue) {
        race_variants(&bank, name, tick, variables, |variables| layers::Walking {
            hashed,
            parameters: Some(hashed_cues::handed(cue, variables)),
            keep_flat: true,
            ..layers::Walking::default()
        })
    } else {
        layers::timelines(
            &bank,
            name,
            tick,
            layers::Walking {
                front_end: cue.bank() == BankName::Frontend,
                replace_with_child: Cue::COUNTDOWN.contains(&cue) || cue == Cue::StartBeat,
                hashed,
                ..layers::Walking::default()
            },
        )
        .map(|t| {
            t.map(|anyone| Variants {
                anyone,
                player: None,
                cockpit: None,
            })
        })
    };
    // No timeline plays it, or a modulator keeps its handler open past the list.
    let stays_open = |t: &Option<Variants>| {
        t.as_ref().is_none_or(|v| {
            let mut every = v
                .anyone
                .iter()
                .chain(v.player.iter().flatten())
                .chain(v.cockpit.iter().flatten());
            every.any(|t| !t.modulated.is_empty())
        })
    };
    let runs_vita_list = tick.vita_handlers()
        && !read.contact
        && cue.held()
        && timeline.as_ref().is_ok_and(stays_open);
    let program = if cue.repeats()
        || runs_vita_list
        || (tick == oag_title::SequenceTick::Ps3 && cue.runs_hd_list())
    {
        layers::program(&bank, name, tick, variables(View::Player), hashed)
    } else {
        Ok(None)
    };
    let cockpit_program = if cue == Cue::Shield
        && tick.vita_handlers()
        && variables(View::Cockpit) != variables(View::Player)
    {
        layers::program(&bank, name, tick, variables(View::Cockpit), hashed)
    } else {
        Ok(None)
    };
    let others_program =
        if cue == Cue::Shield && (tick == oag_title::SequenceTick::Ps3 || tick.vita_handlers()) {
            layers::program(&bank, name, tick, variables(View::Other), hashed)
        } else {
            Ok(None)
        };
    let contact = if tick.walks_cue_variables() || read.contact {
        contact_variants(&bank, (cue, name), read)
    } else {
        None
    };
    Ok(Decoded {
        loaded,
        skipped,
        timeline,
        program,
        others_program,
        cockpit_program,
        contact,
    })
}

/// An HD race cue walked with its cue variables: what everyone hears, and the
/// player's own version when the variables differ for the player's craft.
///
/// Both or neither: a cue whose player version cannot be built keeps its flat
/// pick for everyone, never the other craft's mix in the player's ear.
fn race_variants(
    bank: &sblk::Bank,
    name: &str,
    tick: oag_title::SequenceTick,
    variables: impl Fn(View) -> [i8; 4],
    walking: impl Fn([i8; 4]) -> layers::Walking,
) -> TimelineResult {
    let build = |view| layers::timelines(bank, name, tick, walking(variables(view)));
    let silent = |timelines: &[Timeline]| timelines.iter().all(|t| t.layers.is_empty());
    let Some(anyone) = build(View::Other)? else {
        return Ok(None);
    };
    let player = if variables(View::Player) == variables(View::Other) {
        None
    } else {
        let Some(player) = build(View::Player)? else {
            return Ok(None);
        };
        Some(player)
    };
    let cockpit = if variables(View::Cockpit) == variables(View::Player) {
        None
    } else {
        build(View::Cockpit)?
    };
    let heard = !silent(&anyone) || player.as_ref().is_some_and(|player| !silent(player));
    Ok(heard.then_some(Variants {
        anyone,
        player,
        cockpit,
    }))
}

/// The length ratio past which a cue's waveforms cannot all be alternates of one
/// event.
///
/// `crates/game/tests/sfx_ground_truth.rs` applies this to Pulse's `.COLLISIONS`
/// and asserts the fifteen span under 0.2 s ("a cue whose commands were meant to
/// play *together* would be a stack of different lengths"). Two is generous:
/// Pulse's fifteen span 0.204 s to 0.350 s, a ratio of 1.7.
const ALTERNATE_LENGTH_RATIO: f32 = 2.0;

/// How many waveforms a cue needs before the ratio above means anything.
/// A cue binding two is a pair, and a long one beside a short one is ordinary
/// (Pulse's `~SHIELD` is 0.501 s and 1.087 s, `~BLOWUP` 0.091 s and 0.276 s;
/// neither is a severity tree). What is worth reporting is *many* waveforms over
/// a wide range, a flattened tree rather than a set of takes.
const ALTERNATE_COUNT: usize = 4;

/// Says so when a cue's waveforms are too unalike to be alternates.
///
/// [`Banks::pick`] chooses uniformly among whatever a cue resolves to: right for
/// takes of one event, wrong for a tree. HD's `.COLLISIONS` binds nothing itself
/// and plays `c_CShipShip` and `c_CShipWall`, each with Small/Medium/Large
/// children: 112 waveforms spanning 0.410 s to 3.266 s, the longest 1.4 s
/// impacts with half their energy below 120 Hz (peak 0.809 of full scale in that
/// band). Picked at random for a light graze, one is a bass thump, and on HD it
/// lands in near-silence because the ship bank has no `~ENGINE`.
///
/// Choosing correctly needs the contact's surface and severity, and which the
/// original reads for which is not recovered, so this reports rather than
/// guesses, as `Banks::load` does for an undecodable cue.
fn not_one_event(cue: Cue, loaded: &Loaded) -> Option<String> {
    let mut shortest = f32::MAX;
    let mut longest: f32 = 0.0;
    for (sound, _) in &loaded.waveforms {
        shortest = shortest.min(sound.seconds());
        longest = longest.max(sound.seconds());
    }
    (loaded.waveforms.len() > ALTERNATE_COUNT
        && shortest > 0.0
        && longest / shortest > ALTERNATE_LENGTH_RATIO)
        .then(|| {
            format!(
                "sfx: {}'s {} waveform(s) span {shortest:.3}s to {longest:.3}s, \
             which is a tree and not alternates of one event - this engine picks \
             among them uniformly, so a light event can play a heavy one's sound",
                cue.name(),
                loaded.waveforms.len()
            )
        })
}

/// Resolves one **named** cue in an already-parsed bank and decodes what it
/// binds. Split from [`load_cue`] so [`super::announcer::Announcer`] can decode
/// a name built at load time (`"zone_5"`, `"zone_10"`): the milestone ladder is
/// per-title data, so it cannot be a `Cue` variant.
pub(super) fn load_named_cue(bank: &sblk::Bank, name: &str) -> anyhow::Result<(Loaded, usize)> {
    let record = bank
        .cue_named(name)
        .ok_or_else(|| anyhow::anyhow!("{name:?} names no cue in {}", bank.name))?;
    load_cue_record(bank, &record, name)
}

/// [`load_named_cue`] for a circuit's authored emitter, which on a hashed bank
/// (2048's `SBlk` version 5) spells the cue and finds it by [`name_hash`].
///
/// Only the track emitters and the crossfade engine take the hashed path; the
/// race's own cues keep [`load_named_cue`], whose 2048 triggers are unchecked
/// (`sblk::Bank::cue_named`).
///
/// [`name_hash`]: oag_formats::sblk::cue::name_hash
pub(super) fn load_track_cue(bank: &sblk::Bank, name: &str) -> anyhow::Result<(Loaded, usize)> {
    let record = bank.cue_named_or_hashed(name).ok_or_else(|| NoSuchCue {
        name: name.to_string(),
        bank: bank.name.clone(),
    })?;
    load_cue_record(bank, &record, name)
}

/// A name a bank that did parse does not author: the reference dangles.
#[derive(Debug)]
pub struct NoSuchCue {
    name: String,
    bank: String,
}

impl std::fmt::Display for NoSuchCue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} names no cue in {}", self.name, self.bank)
    }
}

impl std::error::Error for NoSuchCue {}

/// [`load_named_cue`] for a cue reached by index: a crossfade layer whose name
/// is empty addresses its bank by the cue number alone.
pub(super) fn load_indexed_cue(
    bank: &sblk::Bank,
    index: u16,
) -> anyhow::Result<(Loaded, sblk::Cue)> {
    let name = format!("cue {index}");
    let record = bank.cue(index).ok_or_else(|| {
        anyhow::anyhow!(
            "{name} is past the {} cue(s) of {}",
            bank.cue_count,
            bank.name
        )
    })?;
    let (loaded, _) = load_cue_record(bank, &record, &name)?;
    Ok((loaded, record))
}

/// A cue that binds no waveform because every command it runs is a no-op or a
/// register write, or because it has no command at all (2048's `DLC1` banks
/// carry six such cues in each of the 63-cue banks): it authors no sound, and
/// nothing is missing.
#[derive(Debug)]
pub struct ControlOnlyCue {
    name: String,
    opcodes: Vec<u8>,
}

impl std::fmt::Display for ControlOnlyCue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.opcodes.is_empty() {
            return write!(
                f,
                "{} is an empty cue: it has no command, so it authors no sound",
                self.name
            );
        }
        write!(
            f,
            "{} is a control cue: its commands run only {:02x?}, which do nothing or write \
             a register, so it authors no sound",
            self.name, self.opcodes
        )
    }
}

impl std::error::Error for ControlOnlyCue {}

/// Decodes what an already-found cue binds; `name` only labels errors.
pub(super) fn load_cue_record(
    bank: &sblk::Bank,
    record: &sblk::Cue,
    name: &str,
) -> anyhow::Result<(Loaded, usize)> {
    load_cue_record_with(bank, record, name, false)
}

/// [`load_cue_record`], following a hashed bank's children by their hash when `by_hash`.
fn load_cue_record_with(
    bank: &sblk::Bank,
    record: &sblk::Cue,
    name: &str,
    by_hash: bool,
) -> anyhow::Result<(Loaded, usize)> {
    // The tree, not the cue's own run. On the PSP, PS2 and Pure discs no wired
    // cue plays a child, so this is `cue_sounds` there. HD's `.COLLISIONS` plays
    // `c_CShipShip` and `c_CShipWall`, each with S/M/L children (112 waveforms
    // in all). See `oag_formats::sblk::child`.
    let sounds = if by_hash {
        bank.cue_tree_sounds_by_hash(record)
    } else {
        bank.cue_tree_sounds(record)
    };
    // A cue whose every command was read and none starts a waveform is a
    // control cue, silent by design, not a decode gap: `0x14` is a bare no-op
    // and `0x1e` writes a register byte
    // (`docs/ghidra/functions/psp-pulse-usa/track-sound-emitters.md`).
    if sounds.is_empty() && record.commands == 0 {
        return Err(ControlOnlyCue {
            name: name.to_string(),
            opcodes: Vec::new(),
        }
        .into());
    }
    if sounds.is_empty() {
        let timeline = bank.cue_timeline(record);
        if timeline.is_complete() && timeline.grains.is_empty() && !timeline.passed.is_empty() {
            return Err(ControlOnlyCue {
                name: name.to_string(),
                opcodes: cue_opcodes(bank, record),
            }
            .into());
        }
    }
    // The opcodes go in the message: which opcode blocked a cue is the
    // question for anything that is not a control cue.
    anyhow::ensure!(
        !sounds.is_empty(),
        "{name} binds no waveform: its {} command(s) run only {:02x?}, opcodes this does not read",
        record.commands,
        cue_opcodes(bank, record)
    );

    let mut waveforms = Vec::with_capacity(sounds.len());
    let mut skipped = 0;
    for sound in &sounds {
        let pcm = decode_waveform(bank, sound, name)?;
        if pcm.is_empty() {
            skipped += 1;
            continue;
        }
        // `record`'s own cue, not each waveform's: right wherever
        // `cue_tree_sounds` is `cue_sounds`. HD's `.COLLISIONS` is the one case
        // where a waveform's binding cue differs from `record`
        // (`c_CShipShip` and its children); using `record`'s byte there is a
        // stated approximation (`oag_audio::spatial::pan_volume_gain`).
        let pan_volume_gain = super::voice_level(bank, record.volume, sound.volume);
        waveforms.push((
            Arc::new(
                // Each waveform at the rate its descriptor keys it on with:
                // `Sound::pitch` is the `sceSasSetPitch` word for an unmodulated
                // play (`oag_formats::sblk::pitch`).
                Sound::shared(pcm, 1, sound.sample_rate())?.with_pan_volume_gain(pan_volume_gain),
            ),
            sound.is_looping(),
        ));
    }
    anyhow::ensure!(
        !waveforms.is_empty(),
        "all {skipped} of {name}'s waveforms decoded to nothing"
    );
    let limits = copies::of_cue(bank, record);
    Ok((Loaded { waveforms, limits }, skipped))
}

/// Decodes one waveform a bank binds, in the codec its descriptor names.
///
/// `name` is only for the error: the cue the waveform was reached from.
pub(super) fn decode_waveform(
    bank: &sblk::Bank,
    sound: &sblk::Sound,
    name: &str,
) -> anyhow::Result<Arc<Vec<i16>>> {
    let data = bank
        .waveform(sound)
        .ok_or_else(|| anyhow::anyhow!("{name} reaches outside the waveform section"))?;
    // Not every waveform is PS-ADPCM: on HD about a third set `+0x0e`'s `0x80`,
    // SCREAM's second voice type, 16-bit PCM behind a 16-byte header. See
    // `oag_formats::sblk::{NOT_ADPCM_FLAG, decode_pcm16}`.
    Ok(if sound.is_adpcm() {
        // The span's run-out block is not played: the encoder appends one past
        // the flagged end block and the hardware stops at the flag, so decoding the
        // whole span would replay it each loop (`oag_formats::sblk::adpcm_played`).
        super::pcm_memo::decoded(Codec::Adpcm, sblk::adpcm_played(data), sblk::decode_adpcm)
    } else {
        super::pcm_memo::decoded(Codec::Pcm16(sound.order), data, |data| {
            sblk::decode_pcm16(data, sound.order)
        })
    })
}

/// The opcode byte of each command in a cue's own run, in command order: the high
/// byte of the command's first word (byte 3 in memory, as
/// `Scream_StepCommandList` reads it). Duplicated from
/// `oag_formats::sblk::Bank::sounds`, which does not expose it.
fn cue_opcodes(bank: &sblk::Bank, cue: &sblk::Cue) -> Vec<u8> {
    cue.range()
        .filter_map(|at| {
            let word = bank.commands.get(at * sblk::COMMAND_LEN..)?;
            Some((bank.order.u32(word, 0) >> 24) as u8)
        })
        .collect()
}
