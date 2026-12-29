//! Which sound banks a title keeps each race cue in.
//!
//! Split out of [`super`] under this crate's 1,000-line ceiling: a move, with no behaviour change.

/// Which sound bank a title keeps each race cue in.
///
/// # Why this is an axis rather than a constant
///
/// The banks and the cue strings inside them are **shared across the lineage** -
/// Pulse, Pure and Wipeout HD all carry `SPEEDUPPAD`, `.COLLISIONS`, `ABSORB`,
/// `~SHIELD` and `shieldactive`, spelled identically. What moves is which file
/// they live in, and only on HD:
///
/// | Cue | Pulse and Pure | Wipeout HD |
/// | --- | --- | --- |
/// | `SPEEDUPPAD` | `hud.bnk` | **`weapons.bnk`** - HD has no `hud.bnk` |
/// | `.COLLISIONS` | `ship.bnk` | **`shiphd.bnk`** |
/// | `ABSORB`, `~SHIELD` | `weapons.bnk` | `weapons.bnk` |
/// | `shieldactive` | `speech.bnk` | `speech.bnk` |
///
/// So this is a five-field path table, measured per title, and not a
/// re-derivation of anything. `oag_gameplay::cue::Cue` maps a cue to a field
/// here; nothing else knows a filename.
///
/// # A missing cue is an ordinary state
///
/// HD has **no `~ENGINE` at all** - its ship audio is a per-event `c_*` set
/// (`c_CShipWall`, `c_ElecArcA`..`D`) rather than one held loop, which is a
/// different design and not a renamed cue. There is no field for "the bank a
/// cue this title has not got lives in": the loader reports the miss and the
/// engine voice never opens. See `docs/formats/psp-audio.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundBanks {
    /// How a cue's and a waveform's authored volume bytes compose into a voice's level:
    /// `Squared` is Pulse's pan pair, `2 * cue^2 * waveform^2`; `Linear` is `cue * waveform`
    /// ([`crate::group_volume::GroupVolumeLaw`] names the two curves).
    pub cue_level_law: crate::pre_race::Sourced<crate::group_volume::GroupVolumeLaw>,
    /// The per-state group mix this title's race and front end play, where the port applies one
    /// by each cue's own group; `None` elsewhere.
    pub group_mix: Option<crate::group_volume::GroupMix>,
    /// Where `SPEEDUPPAD` is. `hud.bnk` everywhere but HD.
    pub hud: &'static str,
    /// Where `~ENGINE` and `.COLLISIONS` are.
    pub ship: &'static str,
    /// The Zone counterpart of [`Self::ship`].
    ///
    /// Equal to `ship` on a title that ships no separate Zone bank, which is
    /// what HD does - the field is not an `Option` because "the same bank" is
    /// the honest answer there rather than "none".
    pub ship_zone: &'static str,
    /// Where `ABSORB` and `~SHIELD` are.
    pub weapons: &'static str,
    /// Where `shieldactive` is: the announcer, not an effect.
    pub speech: &'static str,
    /// The front end's navigation sounds: their bank and the cue each event
    /// plays, or [`None`] on a title whose menus are not known to play any.
    ///
    /// Pulse and Pure read the bank at boot into their first slot and every
    /// menu cue goes through it (`FUN_0893aba4`). HD's is the first of its five
    /// boot banks (`0x00301338`). 2048 and Omega leave it `None` until their
    /// own triggers are read, so a shared lookup cannot switch menu cues on
    /// there.
    pub frontend: Option<FrontEndSounds>,
    /// Where a circuit's authored emitters find their banks: the shared ones
    /// and the directory the circuit's own bank sits in.
    ///
    /// The odd one out in this struct, because the shared entries are the
    /// only ones no *cue* names. See [`TrackBanks`]. A circuit's `.vex` authors its own emitters and each of them
    /// spells the bank it wants by that bank's own seven-character label - and
    /// on Pulse, 568 of the 1,164 `sound` nodes spell `gentrak`, which is
    /// `generaltrack.bnk`'s label rather than any part of its path
    /// (`docs/formats/psp-audio.md`, "the field is an abbreviation, not a
    /// truncation"). The circuit-specific bank beside it is named by the
    /// circuit's own `trackstartup.xml` and so needs no field here; this one is
    /// named by nothing on the disc, only by the executable.
    ///
    /// See `oag_sound::sfx::TrackEmitters` in `oag-game`.
    pub track: TrackBanks,
    /// Where this title's crossfaded engine tables address their sounds, or
    /// [`None`] to read them from [`Self::ship`] / [`Self::ship_zone`] under
    /// the plain `xfship_<team>.xfx` names, which is what HD does.
    pub crossfade: Option<Crossfade>,
    /// The race cues a title posts as Wwise events, or [`None`] where every
    /// cue is a named cue in the banks above. Omega's: its fields above name
    /// 32-byte stub banks, and its executable posts `<cue>[_PC]__<bank>`
    /// (`docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`).
    pub wwise: Option<&'static WwiseCues>,
    /// The contact cues (`.COLLISIONS`, `.GRIND` and their Shield twins) a title keeps in one
    /// `SBlk` version 5 bank, found by hash and walked per block of cue variables, or [`None`]
    /// where they are spelled in [`Self::ship`]. 2048's: `shipHD.bnk`.
    pub hashed_contact_cues: Option<&'static HashedCues>,
    /// The race cues a title keeps in one `SBlk` version 5 bank under names of its own, or
    /// [`None`] where the cues are spelled the way [`Self::weapons`] and the others read them.
    /// 2048's: `Weapons_NGP.bnk` (`docs/formats/2048-audio.md`).
    pub hashed_cues: Option<&'static HashedCues>,
    /// The ship and weapon banks a circuit that asks for the title's VR presentation set
    /// (`TrackStartup.xml`'s `<VrFx>`) loads in place of [`Self::ship`] and [`Self::weapons`], or
    /// [`None`] where the title has no such set. See [`VrBanks`] and [`Self::for_circuit`].
    pub vr: Option<VrBanks>,
    /// The cue a weapon pad that refuses a person's craft plays, or [`None`] on a title whose
    /// craft author no `<WeaponSet>`. See [`PadRefusedCue`].
    pub pad_refused: Option<PadRefusedCue>,
    /// Whether the title holds `~AIRBRAKE_MONO` in [`Self::hud`] while an air brake is down, as
    /// Pulse and Pure do (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`).
    pub air_brake: bool,
    /// The tick `~AUTOPILOT` in [`Self::hud`] counts its command list in, where it is measured
    /// and no other cue of the title runs on it yet: the Autopilot alone then plays its list and
    /// its release. [`None`] where the title's other ticks already decide it, or it is unmeasured.
    /// Pure's (`docs/ghidra/functions/psp-pure-usa/sequencer-tick.md`).
    pub autopilot_list_tick: Option<crate::SequenceTick>,
    /// Whether this title's pause was read to mute the held air brake and Autopilot sounds and
    /// keep them, so ours holds their handles instead of ending them
    /// (`docs/ui/pause-menu.md`, "Sound"). `false` where the pause is unread.
    pub pause_holds_loops: bool,
    /// The instance limit rule [`Self::weapons`] is played by, where the bank is not hashed (a
    /// hashed one has the Vita's); [`None`] where no limit is applied. See [`CopyLaw`].
    pub weapon_copies: Option<crate::pre_race::Sourced<CopyLaw>>,
    /// Announcer lines kept as streamed files, where the title has them.
    pub streamed_speech: Option<&'static StreamedSpeech>,
    /// Where a locked LeachBeam's `~LEACHATTACH` is heard from. See [`LeachAttachEmitter`].
    pub leach_attach: LeachAttachEmitter,
    /// How far the title's emitters are heard, where its one-shots are levelled from where their
    /// emitter is now and end with it out of range; [`None`] where a cue keeps the radius and the
    /// curve of `oag_audio::Emitter`. See [`EmitterRanges`].
    pub emitter_ranges: Option<&'static EmitterRanges>,
}

/// How a title's build differs from the Vita in applying a cue's instance limit
/// (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`, "The other titles").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyLaw {
    /// The quietest copy gives way only to a strictly louder newcomer.
    pub quietest_needs_louder: bool,
    /// A copy that is stopping still counts.
    pub counts_stopping: bool,
    /// Platforms whose build does not ask a child cue's limit when its parent starts it.
    pub child_starts_unasked: crate::effects::Platforms,
    /// Cues outside this port's weapons bank whose limit the title applies too, by the name
    /// `oag_sound::sfx` gives them. A local seat's own play of one is neither counted nor cut.
    pub also_limited: &'static [&'static str],
}

impl CopyLaw {
    /// What HD/Fury's build does, which the other builds older than 2048 share but for what
    /// each sets over it.
    pub const OLDER: Self = Self {
        quietest_needs_louder: true,
        counts_stopping: false,
        child_starts_unasked: crate::effects::Platforms::Never,
        also_limited: &[],
    };

    /// This law with `cues` as [`Self::also_limited`].
    #[must_use]
    pub const fn also_limiting(self, cues: &'static [&'static str]) -> Self {
        Self {
            also_limited: cues,
            ..self
        }
    }
}

/// Which authored range each of a title's placed cues is heard in, and what carries the cue.
///
/// The ranges are the disc's own where it ships them (`GlobalAudioConfig.xml`,
/// `<EmitterRadii>`); a range the executable writes itself is a number here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmitterRanges {
    /// Where the ranges and the level curve come from.
    pub source: RangeSource,
    /// The entry of the emitter a craft's own cues are posted on.
    pub craft: &'static str,
    /// The entry of the emitter a craft's engine cues are posted on.
    pub engine: &'static str,
    /// What an entry the file does not author holds: the executable's compiled table.
    pub compiled: EmitterRange,
    /// Entries the executable fills itself, looked up where the file authors none, before
    /// [`Self::compiled`].
    pub fixed: &'static [(&'static str, EmitterRange)],
    /// Whether the emitter a craft's cues ride ([`CueEmitter::Craft`] and the like) takes the
    /// file's `<Gamma>` `<Ship>` curve, which bends with how many craft are audible, in place of
    /// the global one.
    pub ship_gamma: bool,
    /// This port's cue, by the name `oag_sound::sfx` gives it, to its emitter. A cue that is not
    /// here keeps what it has on a title without this table.
    pub cues: &'static [(&'static str, CueEmitter)],
}

/// Where a title's emitter ranges and its `<Gamma>` come from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RangeSource {
    /// Authored in the archive entry of this name, in `<EmitterRadii>` and `<Gamma>`.
    File(&'static str),
    /// Read from the executable: the title ships no file, so [`EmitterRanges::fixed`] and
    /// [`EmitterRanges::compiled`] are all the ranges there are, under the curve of `gamma`.
    Executable { gamma: f32 },
}

/// Full level up to `inner`, none from `outer`, world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmitterRange {
    /// The distance up to which the emitter is at full level.
    pub inner: f32,
    /// The distance from which it is not heard.
    pub outer: f32,
}

/// The emitter a cue is posted on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CueEmitter {
    /// The craft's own ([`EmitterRanges::craft`]).
    Craft,
    /// The craft's own for another craft; the local player's is posted straight to the sound
    /// manager, as [`Self::Manager`].
    CraftUnlessPlayer,
    /// One of its own, in this entry's range.
    Own(&'static str),
    /// One of its own that rides the craft that raised the cue, in this entry's range.
    CraftOwn(&'static str),
    /// None: the cue is posted straight to the sound manager, at full level and centred.
    Manager,
    /// [`Self::Manager`] for the local player's craft; another craft's posts nothing.
    PlayerManager,
    /// The projectile's that the cue launches: it rides the shot and stays where the shot ended.
    Shot(ShotEmitter),
}

/// The ranges a projectile's emitter has over the shot's life.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotEmitter {
    /// While the shot is still charging on the craft, where it does.
    pub charging: Option<EmitterRange>,
    /// The entry in flight.
    pub flying: &'static str,
    /// The entry the shot's end sets, under which what still sounds rings on.
    pub ended: &'static str,
}

/// A speed pad's posts out of the ship banks: 2048 posts `Pad_General` and then `Pad_<team>`
/// out of [`Crossfade::ship`], and in Zone [`Self::zone`] alone out of [`Crossfade::ship_zone`]
/// (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedPadTeam {
    /// The player's team, as the grid spells it before any livery suffix (compared without
    /// case), to the cue it posts; a team not listed posts a name no bank holds.
    pub teams: &'static [(&'static str, &'static str)],
    /// The cue a Zone race posts in place of both.
    pub zone: Option<&'static str>,
    /// The post of a craft with a pad meter (2048's Feisar prototype), out of the ship bank.
    pub proto: Option<&'static str>,
}

impl SpeedPadTeam {
    /// The cue `team` (a grid team, `Feisar2048\3` or `feisar2048`) posts.
    #[must_use]
    pub fn cue_for(&self, team: &str) -> Option<&'static str> {
        let base = team.split(['\\', '/']).next().unwrap_or(team);
        self.teams
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(base))
            .map(|&(_, cue)| cue)
    }
}

/// A bank of streamed announcer lines (2048's `Speech_NGP.bnk`): each key-on names an ATRAC9 file
/// under `<streams>\<language>\` (`docs/formats/2048-audio.md`, "Streamed speech").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamedSpeech {
    /// The bank (names hashed).
    pub bank: &'static str,
    /// The folder holding one folder per language, each named by the language's English name.
    pub streams: &'static str,
    /// The folder used when the player's language has none.
    pub fallback_language: &'static str,
    /// This port's cue, by the name `oag_sound::sfx` gives it, to the bank's cue.
    pub cues: &'static [(&'static str, &'static str)],
    /// The player's team (as [`SpeedPadTeam::teams`] spells it) to the value of the cue variable
    /// the lines switch voice on.
    pub voices: &'static [(&'static str, i8)],
    /// The speech manager these lines go through: the ticks a waiting line of
    /// priority 0 and of priority 1 lives for.
    pub queue_ticks: [u16; 2],
    /// The lines a Zone race reads out of its own bank in place of [`Self::bank`]'s, or `None`
    /// where a Zone race has no bank of its own.
    pub zone: Option<StreamedZoneLines>,
}

/// The lines of [`StreamedSpeech`] that a Zone race takes from another bank. Their files are in
/// the same folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamedZoneLines {
    /// The bank (names hashed).
    pub bank: &'static str,
    /// As [`StreamedSpeech::cues`].
    pub cues: &'static [(&'static str, &'static str)],
}

impl StreamedSpeech {
    /// The cue variable `team` hands the lines, `0` for a team not listed.
    #[must_use]
    pub fn voice_of(&self, team: &str) -> i8 {
        let base = team.split(['\\', '/']).next().unwrap_or(team);
        self.voices
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(base))
            .map_or(0, |&(_, value)| value)
    }
}

/// Where a title keeps its refused-pad cue, `NGP_DenyWeapon`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadRefusedCue {
    /// A Wwise event out of the bank (Omega).
    Wwise {
        bank: &'static str,
        event: &'static str,
    },
}

/// The emitter a title plays `~LEACHATTACH` on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LeachAttachEmitter {
    /// The midpoint between the two craft, `600.0` wide: the radius is the beam
    /// emitter's (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
    /// "Assets and cues"), the midpoint chosen, as what its scene node tracks is unread.
    #[default]
    BeamMidpoint,
    /// The firing craft's own emitter, `200.0` wide. HD's `0x00154558` calls
    /// `SoundEmitter_PlayCue` on the owner's `ship+0x5ee0`
    /// (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Held cues the
    /// game starts and stops").
    OwnerCraft,
}

impl SoundBanks {
    /// The banks a race on a circuit loads: these, or with [`Self::vr`]'s pair swapped in when
    /// the circuit's own `<VrFx>` flag is on (`oag_tables::trackstartup::TrackStartup::vr_fx_on`).
    /// A title with no [`Self::vr`] keeps its own banks whatever the circuit asks.
    #[must_use]
    pub fn for_circuit(&self, vr_fx: bool) -> Self {
        match self.vr {
            Some(vr) if vr_fx => Self {
                ship: vr.ship,
                weapons: vr.weapons,
                ..*self
            },
            _ => *self,
        }
    }
}

/// The bank pair a circuit's VR flag swaps in. Pure's Classic circuits author
/// `<VrFx Type="1"/>` and the executable then reads `ship_classic.bnk` and
/// `weapons_classic.bnk` where it would read `ship.bnk` and `weapons.bnk`
/// (`docs/ghidra/functions/psp-pure-usa/ship-models.md`, "What selects the VR hull").
///
/// The Zone ship bank is not swapped: no Zone circuit authors the flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VrBanks {
    /// In place of [`SoundBanks::ship`].
    pub ship: &'static str,
    /// In place of [`SoundBanks::weapons`].
    pub weapons: &'static str,
    /// Where this came from: ADR-0058's per-entry provenance.
    pub origin: crate::Origin,
}

/// The race cues a title plays as Wwise events: which bank each slot loads and
/// which cue string the executable posts for each of this port's cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WwiseCues {
    /// Each bank slot a cue names, and the archive entries its events are
    /// looked up in, in order.
    pub banks: &'static [WwiseBank],
    /// This port's cue, by the name `oag_sound::sfx` gives it (Pulse's spelling,
    /// `ROCKET`, `~ROCKETTVL`), to what the title does with it. A cue absent
    /// from the list is unread.
    pub cues: &'static [(&'static str, WwiseCue)],
    /// The state group values the title sets before a race posts any cue, by
    /// name as the executable spells them. A switch container on a group
    /// listed here plays the value's case; one on any other group is refused.
    pub states: &'static [WwiseState],
    /// The switch group a ship's sound groups carry its team on, and the value
    /// for each team id, or [`None`] where the title has none. The race's
    /// player team picks the value.
    pub team_switch: Option<WwiseKeyedSwitch>,
    /// The state group the title holds the race's mode on, and the value for
    /// each mode (`oag_race::Mode::name`), or [`None`] where it has none.
    pub mode_switch: Option<WwiseKeyedSwitch>,
    /// The archive directories (with their trailing separator) a media id the
    /// banks do not embed is read from as a loose `<id>.wem`, first match.
    pub media_dirs: &'static [&'static str],
}

/// The race cues a title plays out of one `SBlk` version 5 bank, found by their names' hashes:
/// the bank, and what the title does with each of this port's cues. A cue the table does not
/// list is not read from [`SoundBanks::weapons`] either: it is silent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HashedCues {
    /// The archive entry holding every listed cue.
    pub bank: &'static str,
    /// The tick the bank's command lists count in, for the cues this port walks
    /// as lists; the rest play one waveform.
    pub list_tick: crate::SequenceTick,
    /// This port's cue, by the name `oag_sound::sfx` gives it (Pulse's spelling, `ROCKET`,
    /// `~ROCKETTVL`), to what the title does with it.
    pub cues: &'static [(&'static str, HashedCue)],
    /// The emitter the title posts each of these cues on, which is what its list reads the
    /// listener's perspective off; `None` for a title whose perspective is HD's, or whose cues
    /// here carry their variables themselves.
    pub emitters: Option<&'static EmitterRanges>,
}

/// What a title does with one of this port's race cues in a [`HashedCues`] bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashedCue {
    /// Played as the bank's cue of this name.
    Plays(&'static str),
    /// Not played here: what it is and why, for the load report.
    Unplayed { why: &'static str },
}

impl HashedCues {
    /// What the title does with the cue this port spells `name`, or [`None`] for a cue the
    /// table does not list.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<HashedCue> {
        self.cues.iter().find(|(n, _)| *n == name).map(|&(_, c)| c)
    }
}

/// A Wwise switch or state group whose value a key picks: the posting ship's
/// team, or the race's mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WwiseKeyedSwitch {
    pub group: &'static str,
    /// Key to the group's value; keys compare without case, so a roster's
    /// `ag_systems` finds `AG_Systems`.
    pub values: &'static [(&'static str, &'static str)],
}

impl WwiseKeyedSwitch {
    /// The value for `key`, or [`None`] for a key the table does not list.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<&'static str> {
        self.values
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key.trim()))
            .map(|&(_, v)| v)
    }
}

/// One Wwise state group and the value a title holds it at through a race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WwiseState {
    pub group: &'static str,
    pub value: &'static str,
}

/// One bank slot of a [`WwiseCues`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WwiseBank {
    /// The slot's bank name, the suffix of every event it posts
    /// (`Weapons_NGP`).
    pub slot: &'static str,
    /// The archive entries that hold the slot's events. An event's bank in its
    /// name is a namespace, not always the file it is in.
    pub entries: &'static [&'static str],
}

/// What a title does with one of this port's race cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WwiseCue {
    /// Posted as `cue + "__" + slot` from a non-player emitter and
    /// `cue + "_PC__" + slot` from the player's.
    Posts {
        cue: &'static str,
        slot: &'static str,
    },
    /// Not played here: what it is and why, for the load report.
    Unplayed { why: &'static str },
}

/// Where a circuit's own sound bank is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitBanks {
    /// In the circuit's own directory, beside its `trackstartup.xml`: Pulse,
    /// Pure and HD.
    BesideTrack,
    /// In these archive directories, first one that holds the file, and never
    /// beside the track.
    ///
    /// 2048's loader formats `data/audio/sound/%s` and, when that file does not
    /// exist, `data/audio/DLC1/%s`; it has no beside-the-track read at all, so
    /// the copies shipped beside the downloadable circuits are never loaded
    /// (`docs/formats/2048-audio.md`).
    Directories(&'static [&'static str]),
}

/// Which banks a circuit's authored `sound` nodes can resolve against.
///
/// A node spells its bank by the bank's own label, so the loader opens every
/// bank listed here plus the circuit's own and matches on the label each
/// reports (`oag_sound::sfx::TrackEmitters::load`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackBanks {
    /// Banks every circuit's nodes may name besides its own, as archive
    /// entries, in the order they are opened. Empty where the title has none.
    ///
    /// Pulse and Pure: `generaltrack.bnk`. 2048: `crowd_NGP.bnk` (label
    /// `crowd`) and `generaltrack.bnk` (`gentrak`).
    pub shared: &'static [&'static str],
    /// Where a circuit's own bank, the `trackstartup.xml` `<LoadSoundBank>`
    /// filename, is read from.
    pub circuit: CircuitBanks,
    /// Where this came from: ADR-0058's per-entry provenance.
    pub origin: crate::Origin,
}

/// A title whose engine tables address a bank other than its `ship` bank, and
/// keep a second set of tables for Zone.
///
/// Wipeout 2048 is the one: its five `<team>2048` tables name their sounds by
/// **cue index**, and those indices bind looping waveforms only in
/// `Ship_NGP.bnk` (Zone's three tables in `Ship_NGP_Zone.bnk`), where
/// `shipHD.bnk` binds one-shots under the same numbers. The measurement is
/// `crates/formats/tests/xfx_2048_ground_truth.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crossfade {
    /// The ship bank the engine layers of an HD-family craft are read from where `ship` is not
    /// it: chosen, as the original has no race mixing the two families. Zone needs none, its
    /// bank holds both.
    pub hd_ship: Option<&'static str>,
    /// The bank a race's tables address.
    pub ship: &'static str,
    /// The bank a Zone race's tables address.
    pub ship_zone: &'static str,
    /// The infix a Zone race's table names carry (`xfship_ZONE_<team>.xfx`),
    /// or [`None`] where Zone reads the same tables as any race.
    pub zone_infix: Option<&'static str>,
    /// The speed pad's posts out of these two banks, where the title makes them.
    pub speed_pad: Option<SpeedPadTeam>,
    /// The posts a Zone race makes where another posts the Turbo cue (a barrel roll's payout,
    /// a perfect start, a fired Turbo), as `(cue, level in percent)` out of [`Self::ship_zone`]; empty
    /// where the title keeps the Turbo cue.
    pub zone_turbo: &'static [(&'static str, u8)],
    /// The cue out of [`Self::ship_zone`] one of the title's own events in a Zone race posts
    /// beside its `go`, at the countdown's end; `None` where the title posts none.
    pub zone_event_go: Option<&'static str>,
    /// The zones at which a Zone race changes speed class, ascending, each of which multiplies
    /// the pitch bend of a Zone engine pair; empty where the title holds none.
    pub zone_gear_up: &'static [u16],
}

/// The front end's navigation sounds: where they are and which cue each menu
/// event plays.
///
/// The cue *names* are per title (Pulse's `UPDOWN`, HD's `navUp`), so they are
/// data here, read off each executable's own play call sites, and no crate
/// above this one branches on the title to choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrontEndSounds {
    /// The archive entry of the bank, `Data\Sound\frontend.bnk`.
    pub bank: &'static str,
    /// The cue each event plays.
    pub cues: MenuCues,
    /// The end-of-race place and medal lines (`Data\Sound\speech_results.bnk`:
    /// `FIRST_PLACE`.. and `gold_med`..) and the law of when they sound, or
    /// [`None`] where this title's executable was not read playing them. A
    /// title with no entry here loads no such cue, so a shared lookup cannot
    /// switch the lines on beyond the title they were measured on.
    pub results: Option<ResultsVoices>,
    /// The bank of the team and circuit **name voices**
    /// (`Data\Sound\FRONT_END_VO.bnk`: `TMTX_NAME` and `TRTX_NAME`), or
    /// [`None`] where this title's executable was not read playing them. Same
    /// gate as [`Self::results`]: a title that names none loads none.
    pub voices: Option<&'static str>,
    /// Set where the bank's cue names are hashed (2048's `SBlk` version 5),
    /// with the tick its lists count their delays in. `None` reads spelled
    /// names at the caller's tick.
    pub hashed: Option<crate::SequenceTick>,
}

/// The cue names of a touch front end, one per `oag_gameplay::cue::TouchCue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchCues {
    /// Every move of the focus, on any screen, by any device; `None` is silent. It stands in
    /// for [`MenuCues`]'s four cursor names, which are not read on a title with these cues.
    pub focus: Option<&'static str>,
    /// A tile or button tapped.
    pub select: &'static str,
    /// An event card's Launch, or a results screen's continue.
    pub confirm: &'static str,
    /// An event card's Back.
    pub deny: &'static str,
    /// A slider stepped, or a press on a screen's `<Redirect>` that went through.
    pub step: &'static str,
    /// A list's choice or a card's page changed.
    pub change: &'static str,
    /// The profile screens came up.
    pub profile_enter: &'static str,
    /// The title screen came up, or an event opened from the map.
    pub reveal: &'static str,
    /// The objective summary came up.
    pub objective: &'static str,
    /// The race summary came up, or the home square was tapped.
    pub summary: &'static str,
}

/// The end-of-race voice lines: the bank they live in and when the title's
/// screens play them. Both are read off each executable's own call sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultsVoices {
    /// The archive entry of the bank.
    pub bank: &'static str,
    /// When the lines sound.
    pub law: ResultsLaw,
}

/// Where the place and medal lines differ between titles. What they share (the
/// place is spoken in a Single Race, an Eliminator and a Tournament, first to
/// third only) is the same in every title read, so it is not data here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultsLaw {
    /// Which place a Tournament speaks, and when.
    pub tournament: TournamentPlace,
    /// Whether the place line sounds in a campaign cell. Where it does not, the
    /// medal line is the cell's voice instead.
    pub place_in_campaign: bool,
    /// The screen whose entry plays the medal line.
    pub medal_screen: MedalScreen,
}

/// What a Tournament's results speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TournamentPlace {
    /// The standings rank, at the first flip to the standings page.
    StandingsFlip,
    /// The leg's own place, on entering the results screen.
    OnEntry,
}

/// Which screen's entry plays the medal line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MedalScreen {
    /// `EndRace Rewards`.
    Rewards,
    /// The first end-of-race screen the title's flow shows, `EndRace Results`.
    Results,
}

/// The cue name for each menu event, in the title's front-end bank.
///
/// Pulse plays one cue for any cursor move and one for any value step, so its
/// four move fields repeat `UPDOWN`. HD plays a cue per direction for both
/// kinds of event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuCues {
    /// The cursor moved up.
    pub up: &'static str,
    /// The cursor moved down.
    pub down: &'static str,
    /// The cursor moved left.
    pub left: &'static str,
    /// The cursor moved right.
    pub right: &'static str,
    /// A row's value stepped left.
    pub step_left: &'static str,
    /// A row's value stepped right.
    pub step_right: &'static str,
    /// A confirm that went through.
    pub accept: StyledCue,
    /// A back, or a confirm that was refused.
    pub decline: StyledCue,
    /// Whether pausing a race plays [`Self::accept`]. Measured on Pulse and
    /// HD. A title with [`Self::touch`] and `false` here pauses through a
    /// `<Redirect>`, which posts [`TouchCues::step`].
    pub pause_accepts: bool,
    /// The cues of a touch front end, or `None` where the title has none.
    pub touch: Option<&'static TouchCues>,
}

/// A cue with a second spelling for the Fury style of the front end.
///
/// HD's executable asks `FrontEnd_IsFuryStyle` before each confirm and back
/// and plays `accept_fury` or `accept`, `reject_fury` or `reject`. A title
/// with one style repeats the name in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyledCue {
    /// The cue in the title's ordinary style.
    pub plain: &'static str,
    /// The cue in the Fury style.
    pub fury: &'static str,
}

impl StyledCue {
    /// A cue that does not change with the style.
    #[must_use]
    pub const fn same(name: &'static str) -> Self {
        Self {
            plain: name,
            fury: name,
        }
    }

    /// The name for the style the front end is in.
    #[must_use]
    pub const fn name(self, fury: bool) -> &'static str {
        if fury { self.fury } else { self.plain }
    }
}

impl MenuCues {
    /// Pulse's and Pure's: one cue for a cursor move, one for a value step.
    pub const PULSE: Self = Self {
        up: "UPDOWN",
        down: "UPDOWN",
        left: "UPDOWN",
        right: "UPDOWN",
        step_left: "LEFTRIGHT",
        step_right: "LEFTRIGHT",
        accept: StyledCue::same("ACCEPT"),
        decline: StyledCue::same("DECLINE"),
        pause_accepts: true,
        touch: None,
    };
}
