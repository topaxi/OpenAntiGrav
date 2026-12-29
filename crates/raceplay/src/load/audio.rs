//! The race's decoded sound cues and its two Zone-mode voice ladders.
//!
//! Split out of `load.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;

#[cfg(feature = "view")]
/// What [`BanksJob`] needs to read the sound banks: nothing that waits on the track model, the
/// textures or the pads.
pub(super) struct BanksInputs {
    /// The craft's title: the banks are read from its source (ADR-0112).
    pub title: &'static oag_title::Title,
    /// Whether that source is a second disc, `Options::craft_source`.
    pub craft_source: bool,
    /// The circuit's `<VrFx>` where it was read off another disc; `None` reads it off the banks'.
    pub vr_fx: Option<bool>,
    pub mode: Mode,
    pub track: String,
    pub slot_teams: Vec<String>,
    /// The player's language, `Options::language`: the folder streamed announcer lines are read from.
    pub language: Option<String>,
    /// The sounds of the add-on campaign the race is of, `Options::add_on_campaign`.
    pub lineage: Option<&'static oag_title::lineage::LineageSounds>,
    pub no_effects: bool,
}

#[cfg(feature = "view")]
/// The banks and announcers as [`banks_and_announcers`] returns them, with the report lines they
/// wrote and the layer answers their reads recorded.
pub(super) struct BanksLoaded {
    sounds: oag_sound::sfx::Banks,
    announcer: oag_sound::sfx::Announcer,
    class_announcer: oag_sound::sfx::ClassAnnouncer,
    report: Vec<String>,
    layer_hits: Vec<oag_assets::layers::Hit>,
}

#[cfg(feature = "view")]
/// The circuit's sound banks and announcers, read on a thread of their own with their own
/// [`oag_assets::Archives`] while the load goes on with the track model, and handed back where
/// the serial load read them. The bytes are the same either way: the second handle is the same
/// source, packs and layers, and a read is a pure function of them.
///
/// Not on the web, where the load runs on a worker that spawns none: there [`Self::finish`]
/// reads with the load's own handle. Also when the second handle will not open.
pub(super) struct BanksJob {
    inputs: BanksInputs,
    #[cfg(not(target_arch = "wasm32"))]
    task: oag_thread::Task<Option<BanksLoaded>>,
}

#[cfg(feature = "view")]
impl BanksJob {
    /// Starts reading. `options` is what the load was given.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start(options: &Options, inputs: BanksInputs) -> Self {
        let (options, thread_inputs) = (options.clone(), inputs.clone_for_thread());
        let task = oag_thread::Task::spawn("race-banks", move || {
            let _trace = oag_assets::load_trace::join();
            oag_assets::load_trace::phase("sound banks: open handle");
            let mut archives = match thread_inputs.craft_source {
                true => super::second_handle::open_craft(&options)?,
                false => super::second_handle::open(&options)?,
            };
            oag_assets::load_trace::phase("sound banks: read");
            Some(read_banks(&mut archives, &thread_inputs))
        });
        Self { inputs, task }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn start(_options: &Options, inputs: BanksInputs) -> Self {
        Self { inputs }
    }

    /// The banks, waiting for the thread if it is still reading. `archives` is the load's own
    /// handle: it takes the layer answers the second one recorded, and reads the banks itself when
    /// there was no second handle.
    pub(super) fn finish(
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))] mut self,
        archives: &mut oag_assets::Archives,
        report: &mut Vec<String>,
    ) -> (
        oag_sound::sfx::Banks,
        oag_sound::sfx::Announcer,
        oag_sound::sfx::ClassAnnouncer,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        let read = self.task.join().and_then(Result::ok).flatten();
        #[cfg(target_arch = "wasm32")]
        let read = None;
        let loaded = read.unwrap_or_else(|| read_banks(archives, &self.inputs));
        super::second_handle::take_layer_hits(archives, loaded.layer_hits);
        report.extend(loaded.report);
        (loaded.sounds, loaded.announcer, loaded.class_announcer)
    }
}

#[cfg(feature = "view")]
impl BanksInputs {
    #[cfg(not(target_arch = "wasm32"))]
    fn clone_for_thread(&self) -> Self {
        Self {
            title: self.title,
            craft_source: self.craft_source,
            vr_fx: self.vr_fx,
            mode: self.mode,
            track: self.track.clone(),
            slot_teams: self.slot_teams.clone(),
            language: self.language.clone(),
            lineage: self.lineage,
            no_effects: self.no_effects,
        }
    }
}

/// Whether the circuit's own `<VrFx>` is on. A Zone race takes `FUN_08847a54`'s own branch and
/// never reads the flag, though `Data\Zone\01_Zone` authors it.
pub(crate) fn circuit_vr_fx(archives: &mut oag_assets::Archives, track: &str, mode: Mode) -> bool {
    mode != Mode::Zone
        && oag_sound::sfx::circuit_manifest(archives, track)
            .is_some_and(|manifest| manifest.vr_fx_on())
}

#[cfg(feature = "view")]
fn read_banks(archives: &mut oag_assets::Archives, inputs: &BanksInputs) -> BanksLoaded {
    let vr_fx = inputs
        .vr_fx
        .unwrap_or_else(|| circuit_vr_fx(archives, &inputs.track, inputs.mode));
    let mut report = Vec::new();
    // A waveform many cues bind decodes once (`oag_sound::sfx::pcm_memo`).
    let (sounds, announcer, class_announcer) = oag_sound::sfx::pcm_memo::scoped(|| {
        banks_and_announcers(
            archives,
            inputs.title,
            inputs.mode,
            vr_fx,
            (
                &inputs.slot_teams,
                inputs.language.as_deref(),
                inputs.lineage,
            ),
            inputs.no_effects,
            &mut report,
        )
    });
    BanksLoaded {
        sounds,
        announcer,
        class_announcer,
        report,
        layer_hits: std::mem::take(&mut archives.layer_hits),
    }
}

/// [`oag_sound::sfx::Banks`], [`oag_sound::sfx::Announcer`] and
/// [`oag_sound::sfx::ClassAnnouncer`], each loaded on the same "never
/// fails, an empty result costs nothing to carry" terms.
pub(crate) fn banks_and_announcers(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    mode: Mode,
    vr_fx: bool,
    (slot_teams, language, lineage): (
        &[String],
        Option<&str>,
        Option<&'static oag_title::lineage::LineageSounds>,
    ),
    no_effects: bool,
    report: &mut Vec<String>,
) -> (
    oag_sound::sfx::Banks,
    oag_sound::sfx::Announcer,
    oag_sound::sfx::ClassAnnouncer,
) {
    // Nothing is read, so nothing decodes and nothing is reported: the race has no cue to play.
    if no_effects {
        return Default::default();
    }
    let (race, lap_hud, destroyed) = (title.race, title.hud_art.lap_hud, title.destroyed.value);
    // Adding a cue is adding its name and its trigger, never a loader. Zone
    // races read `ship_zone.bnk` instead of `ship.bnk` - a different bank
    // with the same cue names.
    let cfg = SoundCfg::of(title, mode, lineage);
    let tick = cfg
        .zone_announcer
        .map_or(oag_title::SequenceTick::Unknown, |z| z.tick);
    let banks = cfg.banks.for_circuit(vr_fx);
    match (vr_fx, cfg.banks.vr) {
        (true, Some(vr)) => report.push(format!(
            "sfx: the circuit's <VrFx> is on: {} and {} in place of {} and {}",
            vr.ship, vr.weapons, cfg.banks.ship, cfg.banks.weapons
        )),
        (true, None) => report.push(
            "sfx: the circuit's <VrFx> is on and this title names no VR sound banks; keeping its own"
                .to_string(),
        ),
        (false, _) => {}
    }
    let mut sounds = oag_sound::sfx::Banks::load(archives, &banks, mode == Mode::Zone, tick);
    if mode == Mode::Detonator {
        sounds.load_detonator(archives, &banks, tick);
    }
    // A Zone craft's end plays `shipdestroy` out of the environment bank
    // (`oag_title::destroyed::ZoneEnd::cue`).
    if let (Mode::Zone, Some(cue)) = (mode, destroyed.zone_end.and_then(|end| end.cue)) {
        sounds.load_named_as(
            archives,
            cue.bank,
            cue.tick,
            cue.hashed,
            &[(oag_gameplay::cue::Cue::ShipDestroy, "shipdestroy")],
        );
    }
    // `EXPLSMALL` and `EXPLBIG` out of the ship bank, for every craft, and where the title has
    // them the local player's `_PC` names. A Zone ship bank holds no `_PC` name, so the report
    // says so and the player's blasts stay silent there.
    if destroyed.sound.has_blasts() {
        let bank = if mode == Mode::Zone {
            banks.ship_zone
        } else {
            banks.ship
        };
        sounds.load_named(
            archives,
            bank,
            tick,
            &[
                (oag_gameplay::cue::Cue::ShipExplosionSmall, "EXPLSMALL"),
                (oag_gameplay::cue::Cue::ShipExplosion, "EXPLBIG"),
            ],
        );
        if destroyed.sound == oag_title::destroyed::DestroyedSound::BlowupAndPlayerBlasts {
            sounds.load_named(
                archives,
                bank,
                tick,
                &[
                    (
                        oag_gameplay::cue::Cue::ShipExplosionSmallPlayer,
                        "EXPLSMALL_PC",
                    ),
                    (oag_gameplay::cue::Cue::ShipExplosionPlayer, "EXPLBIG_PC"),
                ],
            );
            let results = cfg.banks.frontend.and_then(|front| front.results);
            if mode == Mode::Zone {
                match results {
                    Some(voices) => sounds.load_named(
                        archives,
                        voices.bank,
                        tick,
                        &[(oag_gameplay::cue::Cue::ShipDestroyedLine, "SHIP_DEST")],
                    ),
                    None => report.push(
                        "sfx: SHIP_DEST not played: this title names no results speech bank"
                            .to_string(),
                    ),
                }
            }
        }
    }
    // A title whose cues are Wwise events (Omega) plays those in place of the
    // named cues, which its stub banks do not hold.
    if let Some(wwise) = cfg.banks.wwise {
        sounds.load_wwise_cues(
            archives,
            wwise,
            slot_teams.first().map(String::as_str),
            mode.name(),
        );
    }
    if let Some(table) = cfg.contact_table {
        sounds.load_hashed_contact_cues(archives, &table);
    }
    if let Some(table) = cfg.weapon_table {
        sounds.load_hashed_cues(archives, &table);
    }
    if let Some(crossfade) = cfg.banks.crossfade {
        let table = cfg.banks.hashed_cues;
        sounds.load_speed_pad_team(
            archives,
            &crossfade,
            (slot_teams.first().map(String::as_str), mode == Mode::Zone),
            table.map_or(tick, |table| table.list_tick),
            table.and_then(|table| table.emitters),
        );
    }
    // A Zone race's Turbo posts, where the title makes its own out of the Zone ship bank.
    if mode == Mode::Zone
        && let Some(crossfade) = cfg.banks.crossfade
    {
        let table = cfg.banks.hashed_cues;
        sounds.load_zone_turbo(
            archives,
            &crossfade,
            table.map_or(tick, |table| table.list_tick),
            table.and_then(|table| table.emitters),
        );
    }
    // The Zone stage wave's and pulse's cues, out of the Zone ship bank. Which circuit posts
    // them is the grade's (`ZoneGrade::wave_cues`); a circuit that does not leaves them unasked.
    if mode == Mode::Zone
        && let Some(banks) = cfg.banks.crossfade
        && let Some(pulse) = race.zone_transition.and_then(|law| law.pulse)
    {
        sounds.load_zone_waves(archives, &banks, &pulse, tick, cfg.banks.hashed_cues);
    }
    // Announcer lines kept as streamed files, in the player's voice and language.
    if let Some(table) = cfg.banks.streamed_speech {
        let team = slot_teams.first().map(String::as_str);
        sounds.load_streamed_speech(archives, table, team, language, mode == Mode::Zone);
    }
    // An HD or Fury campaign race takes HD's lap lines.
    if let Some(lineage) = lineage {
        sounds.load_lineage_lines(archives, lineage, lineage_mode(mode));
    }
    if let Some(table) = cfg.banks.emitter_ranges {
        match table.source {
            oag_title::RangeSource::Executable { .. } => sounds.set_emitter_ranges(table, ""),
            oag_title::RangeSource::File(name) => match archives.read_name(name) {
                Ok(blob) => sounds.set_emitter_ranges(table, &String::from_utf8_lossy(&blob)),
                Err(e) => report.push(format!(
                    "sfx: emitter ranges not read from {name}: {e}; no cue follows its emitter"
                )),
            },
        }
    }
    if cfg.banks.air_brake {
        let cue = oag_gameplay::cue::Cue::AirBrake;
        sounds.load_named(archives, cfg.banks.hud, tick, &[(cue, "~AIRBRAKE_MONO")]);
    }
    if let Some(autopilot_tick) = cfg.banks.autopilot_list_tick {
        let cue = oag_gameplay::cue::Cue::Autopilot;
        sounds.load_named(
            archives,
            cfg.banks.hud,
            autopilot_tick,
            &[(cue, "~AUTOPILOT")],
        );
    }
    match cfg.banks.pad_refused {
        Some(oag_title::PadRefusedCue::Wwise { bank, event }) => {
            let mut rng = oag_core::rng::Rng::new(0);
            sounds.load_wwise_event(
                archives,
                bank,
                oag_gameplay::cue::Cue::PadRefused,
                event,
                &mut rng,
            );
        }
        None => {}
    }
    // The start-of-race voice, from the speech bank this mode opened rather
    // than the title's: Zone and Eliminator each load their own. See
    // `oag_title::CountdownVoice`.
    let speech = match (lineage, cfg.countdown) {
        (Some(lineage), _) => lineage_mode(mode).speech_bank(lineage),
        (None, Some(voice)) => match mode {
            Mode::Zone => voice.zone_bank,
            Mode::Eliminator => voice.eliminator_bank,
            _ => cfg.banks.speech,
        },
        (None, None) => cfg.banks.speech,
    };
    if let Some(voice) = cfg.countdown {
        sounds.load_countdown(archives, speech, voice, language);
    }
    // What an event's Zone start adds beside its `go`, into the start `load_countdown` holds back.
    if mode == Mode::Zone
        && let Some(crossfade) = cfg.banks.crossfade
    {
        let table = cfg.banks.hashed_cues;
        sounds.load_zone_event_go(
            archives,
            &crossfade,
            table.map_or(tick, |table| table.list_tick),
            table.and_then(|table| table.emitters),
        );
    }
    // The lap announcer shares the mode's speech slot on Pulse
    // (`DAT_08ac1dfc`, `FUN_08829778`) and is the title's `speech.bnk` on HD.
    if let Some(lap) = lap_hud {
        sounds.load_lap_voices(archives, speech, tick, lap.voices);
        if let Some(medal) = lap.speed_lap_medal {
            sounds.load_speed_lap_medal(archives, tick, medal);
        }
    }
    // Detonator's EMP announcer lines, from the bank the title names (HD: `speech_det.bnk`).
    if mode == Mode::Detonator {
        match race.detonator.and_then(|detonator| detonator.voices) {
            Some(voices) => sounds.load_named(
                archives,
                voices.bank,
                tick,
                &[
                    (oag_gameplay::cue::Cue::EmpReady, voices.ready),
                    (oag_gameplay::cue::Cue::EmpFull, voices.full),
                ],
            ),
            None => report.push(
                "sfx: EMPREADY and EMPFULL not played: this title names no Detonator voices"
                    .to_string(),
            ),
        }
    }
    // The engine is a per-team crossfade table on HD and 2048, not a cue:
    // loaded only where the ship bank has no `~ENGINE`. 2048 addresses a bank
    // of its own and keeps a second set of tables for Zone. See
    // `oag_sound::sfx::XfadeTeam` and `oag_title::Crossfade`.
    let zone = mode == Mode::Zone;
    let source = match cfg.banks.crossfade {
        Some(c) => oag_sound::sfx::XfadeSource {
            bank: if zone { c.ship_zone } else { c.ship },
            hd_bank: c.hd_ship.filter(|_| !zone),
            infix: c.zone_infix.filter(|_| zone).unwrap_or(""),
        },
        None => oag_sound::sfx::XfadeSource {
            bank: if zone { banks.ship_zone } else { banks.ship },
            hd_bank: None,
            infix: "",
        },
    };
    sounds.load_xfade(archives, source, slot_teams, report);
    report.extend(sounds.report.iter().cloned());

    // Loaded regardless of mode, on the same terms `sounds` is: an announcer
    // with nothing to say (not Zone, or a title with no recovered ladder) is
    // an empty map. A load that keeps waveforms compressed pays for every byte,
    // so it reads only the announcers this race can raise.
    let compressed = oag_sound::sfx::pcm_memo::compressed();
    let mut announcer = if compressed && !crate::player_step::raises_milestones(mode) {
        oag_sound::sfx::Announcer::default()
    } else {
        oag_sound::sfx::Announcer::load(
            archives,
            cfg.zone_announcer,
            banks.cue_level_law.value,
            language,
        )
    };
    if let (Mode::Zone, Some(lineage)) = (mode, lineage) {
        announcer.load_class_lines(
            archives,
            lineage.ladder.bank,
            lineage.class_lines,
            lineage.ladder.tick,
            banks.cue_level_law.value,
        );
    }
    report.extend(announcer.report.iter().cloned());

    // `announcer`'s sibling, keyed by stage instead of milestone.
    let class_announcer =
        if compressed && !crate::player_step::raises_classes(mode, race.zone_stages) {
            oag_sound::sfx::ClassAnnouncer::default()
        } else {
            oag_sound::sfx::ClassAnnouncer::load(
                archives,
                lineage.map_or(race.zone_class_announcer, |l| Some(l.class_tone)),
                banks.cue_level_law.value,
                language,
            )
        };
    report.extend(class_announcer.report.iter().cloned());

    (sounds, announcer, class_announcer)
}

fn lineage_mode(mode: Mode) -> oag_sound::sfx::LineageMode {
    use oag_sound::sfx::LineageMode;
    match mode {
        Mode::Zone => LineageMode::Zone,
        Mode::Eliminator => LineageMode::Eliminator,
        Mode::Detonator => LineageMode::Detonator,
        Mode::ZoneBattle => LineageMode::ZoneBattle,
        Mode::TimeTrial | Mode::SpeedLap => LineageMode::Trial,
        _ => LineageMode::Race,
    }
}

/// The sound data a race loads: the title's own, or an add-on campaign's with the weapons bank
/// and the contact cues' bank of the mode.
struct SoundCfg {
    banks: oag_title::SoundBanks,
    weapon_table: Option<oag_title::HashedCues>,
    contact_table: Option<oag_title::HashedCues>,
    countdown: Option<&'static oag_title::CountdownVoice>,
    zone_announcer: Option<&'static oag_title::ZoneAnnouncer>,
}

impl SoundCfg {
    fn of(
        title: &oag_title::Title,
        mode: Mode,
        lineage: Option<&'static oag_title::lineage::LineageSounds>,
    ) -> Self {
        let banks = lineage.map_or(*title.race.sounds, |lineage| *lineage.banks);
        let mut weapon_table = banks.hashed_cues.copied();
        let mut contact_table = banks.hashed_contact_cues.copied();
        if let Some(lineage) = lineage {
            let bank = match mode {
                Mode::Detonator => Some(lineage.detonator_weapons),
                Mode::ZoneBattle => Some(lineage.zone_battle_weapons),
                _ => None,
            };
            if let (Some(bank), Some(table)) = (bank, weapon_table.as_mut()) {
                table.bank = bank;
            }
            if let (Mode::Zone, Some(table)) = (mode, contact_table.as_mut()) {
                table.bank = banks.ship_zone;
            }
        }
        Self {
            banks,
            weapon_table,
            contact_table,
            countdown: lineage.map_or(title.race.countdown_voice, |l| Some(l.countdown)),
            zone_announcer: lineage.map_or(title.race.zone_announcer, |l| Some(l.ladder)),
        }
    }
}

/// The circuit's own authored sound emitters, read off the track `.vex` already
/// in hand.
///
/// Separate from [`banks_and_announcers`] because it is keyed by *circuit*
/// rather than by title: one disc's twelve tracks author twelve different sets
/// and a Zone circuit authors none, where the bank table is one per release.
/// See [`oag_sound::sfx::TrackEmitters`].
#[cfg(feature = "view")]
pub(crate) fn track_emitters(
    archives: &mut oag_assets::Archives,
    banks: &oag_title::SoundBanks,
    track: &str,
    blob: &[u8],
    report: &mut Vec<String>,
) -> oag_sound::sfx::TrackEmitters {
    let loaded = oag_sound::sfx::TrackEmitters::load(archives, banks, track, blob);
    report.extend(loaded.report.iter().cloned());
    loaded
}
