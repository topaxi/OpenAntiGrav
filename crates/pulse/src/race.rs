//! What a Pulse race loads: the default circuit and team, and how a ship's
//! model entry is spelled.
//!
//! Names and defaults, in the [ADR-0022] sense. The mode that picks between a
//! Zone hull and a normal one is `oag_raceplay`'s, because `Mode` is the
//! engine's type and a title package must not grow one; what this file owns is
//! the four file names it picks between and the path they go into.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md

/// The three things a race needs before it has opened anything, as
/// [`oag_title::Title::race`] carries them.
///
/// The constants below are the same values, kept as named items because that is
/// where their evidence is written down; this is the table the engine reads.
pub const DEFAULTS: &oag_title::RaceDefaults = &oag_title::RaceDefaults {
    track: DEFAULT_TRACK,
    team: DEFAULT_TEAM,
    // The directory three of the four titles spell identically; Wipeout 2048 is
    // the one that does not. See `oag_title::RaceDefaults::ship_dir`.
    ship_dir: oag_title::race::SHIP_DIR,
    ship_hull: ships::HULL,
    // The same directory: this title keeps a team's tuning beside its models.
    handling_dir: oag_title::race::SHIP_DIR,
    effect_dir: oag_title::race::EFFECT_DIR,
    effect_dir_by_circuit: &[],
    hull_by_track_type: &[],
    circuit_kinds: &["Race"],
    circuit_lineages: &[],
    class_rules: &[],
    class_names: &[],
    zone: oag_title::ZoneCircuit::Prefixed(ZONE_TRACK_PREFIX),
    // The one variant with a recovered selector behind it rather than a name
    // probe: `Ship_LoadModel`'s `case 6`. See `ships::ZONE_HULL`.
    zone_craft: ZONE_CRAFT,
    // Measured: `Team Selection` runs in Zone - `zone-mode.md`, "`Team Selection` runs in Zone".
    zone_team_step: oag_title::ZoneTeamStep::OfferedAtFullRatings,
    // The one title with a standalone plume: `%s\%sboost.vex`, recovered at
    // `docs/ghidra/functions/psp-pulse-usa/exhaust.md`. `ships::BOOST` stays
    // where it is - see that constant's own doc comment - this just reads it
    // into the axis every other title answers `None` on.
    boost: Some(ships::BOOST),
    sounds: SOUND_BANKS,
    zone_announcer: Some(ZONE_ANNOUNCER),
    eliminator_skin: Some(ships::ELIMINATOR_SKIN),
    opponent_paint: Some(&OPPONENT_PAINT),
    player_skins: Some(&PLAYER_SKINS),
    countdown_voice: Some(COUNTDOWN_VOICE),
    // `PlayerStatus_Update` hides the HUD while the backward rig is live
    // (`docs/ghidra/functions/psp-pulse-usa/look-back.md`).
    look_back_hides_hud: oag_title::pre_race::Sourced::measured(true),
    // The literal `5.0` up: `look-back.md`, "The rig's per-title terms".
    look_back_rig: oag_title::look_back::LookBackRig::PSP,
    hud_waits_for_go: oag_title::pre_race::Sourced::chosen(&[]),
    launch_hover: None,
    hover_rig: None,
    zone_hover_rig: Some(&ZONE_HOVER_RIG),
    later_collider_wins_tie: oag_title::pre_race::Sourced::measured(false),
    exact_record_scale: false,
    grid_drop: None,
    free_lap_turbo: oag_title::pre_race::Sourced::measured(true),
    zone_handling: None,
    craft_laws: None,
    hull_shake: None,
    autopilot_engine: oag_title::autopilot_engine::MEASURED,
    opponent_autopilot: oag_title::opponent_autopilot::BY_CLASS_AND_DIFFICULTY,
    original_opponent: true,
    original_driver: None,
    // `AI_ResolveSkillScale` reads the circuit's `SkillLevels` curve on the PSP
    // (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`); the PS2 disc ships the same file.
    ambient_skill_from_circuit: oag_title::Rule {
        on: oag_title::Platforms::Any,
        origin: oag_title::Origin::Measured,
    },
    // Pulse's own `speech_zone.bnk` was listed alongside Pure's and HD's -
    // see `docs/formats/psp-audio.md`'s bank table - and names no `MR_*`-shaped
    // speed-class cues at all, only the numbered ladder.
    zone_class_announcer: None,
    // Searched, not skipped: two independently generated candidate lists
    // resolved no `.effectSettings`-shaped entry on this disc at all - see
    // `oag_title::ZonePalette`. A Zone race here escalates its speed alone,
    // with no colour grade to climb.
    zone_palette: None,
    // No stage table to index into, so nothing to map a zone number onto.
    zone_stages: None,
    // Unread on this title - see `oag_title::ZoneTransition`.
    zone_transition: None,
    zone_frame: None,
    zoom_ring: None,
    borrows_zoom_ring: true,
    // `Additional_Definition.xml`'s `Settings` screen on the PSP discs (USA and EU) lists
    // `Ghost Ship Visible`, `Auto Load Ghost` and `Multiplayer Tags`; the PS2 list has the first
    // only, and the PSP list wins (`docs/ui/menus-original.md`, "Game Options").
    game_options: oag_title::race::GameOptions {
        ship_visible: true,
        auto_load: true,
        multiplayer_tags: true,
    },
    zone_stage_textures: None,
    zone_fallback: None,
    // `None` on the same terms as the table above: Pulse ships no Zone
    // effectSettings and no located Zone sky.
    zone_sky: None,
    detonator: Some(DETONATOR),
    pad_donor: None,
    zone_battle: None,
    // Pulse authors one roster and no *second directory* for any team in it.
    team_variants: None,
    guest_roster: None,
    // It does author a second hull *file* per team, inside that one
    // directory - see `oag_title::race::HullVariant`'s own doc comment for
    // the evidence.
    hull_variants: Some(HULL_VARIANTS),
    // Four rungs, and the four are the *per-team* file's, not the global
    // one's. Pulse's `Data\XML\HandlingStats.xml` authors five `<GlobalClass>`
    // blocks with `VECTOR` first, and every one of the eight teams'
    // `Data\Ships\<Team>\handlingstats.xml` authors exactly four `<Class>`
    // rungs with no `VECTOR` among them - checked on both pressings. The
    // original's own parser discards the global `VECTOR` block (it matches
    // `name` against a four-entry table and leaves the previous index in
    // place), so four is what this title really has. See
    // `docs/formats/handling-stats.md`.
    fresh_team: None,
    fresh_variant: None,
    speed_classes: Some(oag_title::SpeedClasses {
        names: oag_title::SpeedClasses::PULSE_LADDER,
        union_only: &[],
    }),
};

/// The hull a Zone run flies: `Zone.vex` inside the picked team.
const ZONE_CRAFT: oag_title::ZoneCraft = oag_title::ZoneCraft::ModelsInTeam {
    hull: ships::ZONE_HULL,
    boost: ships::ZONE_BOOST,
};

/// The Detonator hull drawn on the PSP's `Zone.vex`, a mod's fallback entry.
pub const OWN_HULL: &str = r"Data\Ships\Detonator_Pulse\hull.glb";

/// The same on the PS2's `Zone.vex`, a different model with other node and texture names.
pub const OWN_HULL_PS2: &str = r"Data\Ships\Detonator_Pulse\hull_ps2.glb";

/// Detonator on Pulse, which ships no such mode: HD's law on Pulse's own Zone circuits, Mine
/// and Bomb models (`docs/gameplay/detonator-pulse.md`). What Pulse has no data for (the layout,
/// the weapon table, the scoring) is this project's own file, carried as a mod's fallback entries
/// (ADR-0100), its figures chosen after HD's: the MODE row offers Detonator on Pulse only where a
/// mod that is on carries them. The pad look is the circuit's own weapon pad, held at its cycle's
/// red key.
pub const DETONATOR: &oag_title::Detonator = &oag_title::Detonator {
    own_circuits_under: None,
    palette: None,
    fallback_palette: None,
    stage_textures: None,
    fallback_stage_textures: None,
    camera_scale: 0.75,
    hull_scale: None,
    layouts: Some(oag_title::DetonatorLayouts {
        pattern_file: r"Data\XML\DetonatorLayouts_Pulse\PatternFile.xml",
        gameplay_values: r"Data\XML\DetonatorLayouts_Pulse\GamePlayValues.xml",
        scoring: r"Data\XML\DetonatorLayouts_Pulse\DetonatorScoring.xml",
    }),
    lap_rewards: oag_title::pre_race::Sourced::chosen(false),
    // The team's Zone hull carries this project's own Detonator geometry, painted with the
    // hull's own textures; the handling stays the team's (`docs/gameplay/detonator-pulse.md`).
    craft: Some(oag_title::DetonatorCraft {
        engine_light: ZONE_CRAFT,
        hull: ZONE_CRAFT,
        livery_fallback: None,
        own_hull: &[OWN_HULL, OWN_HULL_PS2],
    }),
    cannon_lights: false,
    emp_light: false,
    emp_borrows_repulsor: true,
    ammo_gauge: None,
    hull_charge: None,
    handling: None,
    objects: None,
    pads: oag_title::DetonatorPads {
        speed_pad_charges: oag_title::pre_race::Sourced::chosen(true),
        weapon_pad_charges: oag_title::pre_race::Sourced::chosen(true),
        replaces_circuit_pads: oag_title::pre_race::Sourced::chosen(true),
        // `READY_KEYFRAMES[0]`, the red one (`docs/rendering/pads.md`).
        circuit_weapon_pad_key: Some(0),
    },
    races_zone_circuit: true,
    voices: None,
    binds_emp_ready: oag_title::pre_race::Sourced::chosen(true),
    shows_medals: oag_title::pre_race::Sourced::chosen(false),
    medal_rig: oag_title::pre_race::Sourced::chosen(None),
    // HD's popup: Pulse ships none, so the widgets are the mod's layout's
    // (`docs/gameplay/detonator-pulse.md`, "The floating score").
    floats_score: oag_title::pre_race::Sourced::inherited(
        Some(oag_title::eliminator::PopupStyle::HD),
        "Wipeout HD",
    ),
    // `Pulse_Mine.vex` turns on its own authored animation.
    mine_spin: None,
    // Its Bomb is the race Bomb, which holds still.
    bomb_spin: None,
};

/// Pulse's Zone milestone announcer.
///
/// `Data\Sound\speech_zone.bnk` (`zone_vo`, `e66cdc25`) names these thirteen
/// cues in ascending order, on both the USA and EU discs - `oag-wad sounds
/// 'data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad' --bank vo`. See
/// `docs/formats/psp-audio.md#speech_zonebnk-names-the-zone-announcer-one-ladder-per-title`
/// and [`oag_title::ZoneAnnouncer`] for the confidence split between "the bank
/// holds these" (95) and "the counter reaching this number is the trigger"
/// (75, traced on this title's own executable).
pub const ZONE_ANNOUNCER: &oag_title::ZoneAnnouncer = &oag_title::ZoneAnnouncer {
    bank: r"Data\Sound\speech_zone.bnk",
    milestones: &[5, 10, 15, 20, 25, 30, 40, 50, 60, 70, 80, 90, 100],
    tick: oag_title::SequenceTick::Psp,
    post_offset: 0,
    streams: None,
};

/// Where each race cue lives.
///
/// Every one of these is a literal string in the PSP executable and hashes to a
/// real archive entry on **both** Pulse pressings and on the PS2 disc - see
/// `docs/formats/psp-audio.md`'s table, which lists the `BOOT.BIN` address of
/// each. Nothing here is a guessed spelling.
pub const SOUND_BANKS: &oag_title::SoundBanks = &oag_title::SoundBanks {
    // `docs/ghidra/functions/psp-pulse-usa/positional-audio.md`, "`Scream_PanVolumePair`'s four terms".
    group_mix: None,
    cue_level_law: oag_title::pre_race::Sourced::measured(
        oag_title::group_volume::GroupVolumeLaw::Squared,
    ),
    hud: r"Data\Sound\hud.bnk",
    ship: r"Data\Sound\ship.bnk",
    ship_zone: r"Data\Sound\ship_zone.bnk",
    weapons: r"Data\Sound\weapons.bnk",
    speech: r"Data\Sound\speech.bnk",
    frontend: Some(oag_title::FrontEndSounds {
        hashed: None,
        bank: r"Data\Sound\frontend.bnk",
        cues: oag_title::MenuCues::PULSE,
        results: Some(oag_title::ResultsVoices {
            bank: r"Data\Sound\speech_results.bnk",
            law: oag_title::ResultsLaw {
                tournament: oag_title::TournamentPlace::StandingsFlip,
                place_in_campaign: true,
                medal_screen: oag_title::MedalScreen::Rewards,
            },
        }),
        voices: Some(r"Data\Sound\FRONT_END_VO.bnk"),
    }),
    // A literal string in the executable too, at the same confidence as the
    // five above, and the bank 568 of the 1,164 authored `sound` nodes name.
    track: oag_title::TrackBanks {
        shared: &[r"Data\Sound\generaltrack.bnk"],
        circuit: oag_title::CircuitBanks::BesideTrack,
        origin: oag_title::Origin::Measured,
    },
    crossfade: None,
    wwise: None,
    vr: None,
    air_brake: true,
    autopilot_list_tick: None,
    pause_holds_loops: true,
    pad_refused: None,
    weapon_copies: Some(oag_title::pre_race::Sourced::measured(oag_title::CopyLaw {
        child_starts_unasked: oag_title::effects::Platforms::Only(&[oag_title::Platform::Ps2]),
        ..oag_title::CopyLaw::OLDER.also_limiting(&["SPEEDUPPAD"])
    })),
    streamed_speech: None,
    hashed_cues: None,
    hashed_contact_cues: None,
    leach_attach: oag_title::LeachAttachEmitter::BeamMidpoint,
    emitter_ranges: Some(crate::emitter_ranges::EMITTER_RANGES),
};

/// The banks Pulse's `ready` and `go` are read from in the two modes that do
/// not use `speech.bnk`.
///
/// Read out of `World_LoadTrack` (`0x08883fa0`): the Zone branch opens
/// `Data\Sound\speech_zone.bnk`, the Eliminator branch
/// `Data\Sound\speech_elim.bnk`, and each stores the opened bank's slot where
/// `RaceMode_SetState` and `RaceMode_UpdateCountdown` read it back. Eliminator
/// confirmed live (the cue-start log names `elim_vo` at the countdown's two
/// cues); Zone from the loader alone. See
/// `docs/ghidra/functions/psp-pulse-usa/countdown-voice.md`.
pub const COUNTDOWN_VOICE: &oag_title::CountdownVoice = &oag_title::CountdownVoice {
    eliminator_bank: r"Data\Sound\speech_elim.bnk",
    zone_bank: r"Data\Sound\speech_zone.bnk",
    zone_streams: None,
    origin: oag_title::Origin::Measured,
    tick: oag_title::SequenceTick::Psp,
    hashed: false,
    event: None,
    event_every_mode: false,
    beat: None,
};

/// What Pulse puts on the front of a circuit's file name to reach the Zone
/// variant of the same circuit.
///
/// `Data\Environments\16_Track\track.vex` beside
/// `Data\Environments\16_Track\zone_track.vex`, and `track_reversed.vex` beside
/// `zone_track_reversed.vex` - the four names per circuit that
/// [`docs/formats/track.md`] derives from the binary's own `%s\%strack%s.vex`
/// template. This constant is that template's **first** `%s`.
///
/// **A Zone circuit is a different file, not a filter on the race one.** It
/// ships its own meshes, lights, `fogCube` and `Skycube`, and the sky is where
/// the difference is plainest: of the 40 skies on the PSP disc, the twelve with
/// a single material are exactly the Zone variants, against five or six for
/// every race circuit. So Zone's look is loaded rather than computed, which is
/// what `CLAUDE.md`'s rule about not inventing what the assets author asks for.
///
/// **Sixteen of the disc's twenty-four `PI_Track` entries have one**, and which
/// sixteen is declared rather than guessed - see
/// `oag_raceplay::catalogue::Track::available_in_zone`.
///
/// Confidence **94**: every one of the 24 entries was probed by name against
/// `pulse-psp-usa.chd` and the presence of the file matches the declaration
/// 24 times out of 24. `pulse-ps2-eu.chd` carries the same arrangement, so this
/// is a Pulse fact rather than a PSP one. The **selector inside the executable
/// is unread** - the branch that chooses the prefix, the analogue of
/// `Ship_LoadModel`'s `case 6` for the hull, has not been found - which is what
/// caps this below the confidence the hull swap carries.
///
/// [`docs/formats/track.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/track.md
pub const ZONE_TRACK_PREFIX: &str = "zone_";

/// The circuit a race loads when the caller names none.
///
/// **`16_Track` is Talon's Junction**, and the mapping is not guessable from the
/// directory number: the circuits are named in `Data\Plugins\PI001\Definition.xml`
/// and two entries can name one environment, differing only by `Reversed`. A
/// trace comparison run against the wrong circuit seeds the original's recorded
/// position into a different track's collision geometry, which reads as a
/// force-law failure and is a track-selection one. See `oag_raceplay`'s own
/// note on [`DEFAULT_TRACK`] for the full account of that day.
pub const DEFAULT_TRACK: &str = r"Data\Environments\16_Track\track.vex";

/// The circuits whose sea `enhanced` water draws on, and the embedded texture each draws it
/// on (`oag_title::water`). By name, from a census of every circuit's batches
/// (`crates/mesh-render/tests/enhanced_water_ground_truth.rs`) and each confirmed on a frame
/// (`docs/rendering/water.md`, "Enhanced"). Moa Therma (`03_Track`) and Fort Gale
/// (`14_Track`) bind `NewSeaTest`, `06_Track` binds `sea`, `16_Track` binds `water`.
pub const WATER_CIRCUITS: &[oag_title::water::Circuit] = &[
    oag_title::water::Circuit {
        directory: "03_Track",
        textures: &["NewSeaTest"],
        falls: &[],
    },
    oag_title::water::Circuit {
        directory: "06_Track",
        textures: &["sea"],
        falls: &[],
    },
    oag_title::water::Circuit {
        directory: "14_Track",
        textures: &["NewSeaTest"],
        falls: &["NWaterfall1", "NWaterfall2"],
    },
    oag_title::water::Circuit {
        directory: "16_Track",
        textures: &["water"],
        falls: &[],
    },
];

/// The team whose `handlingstats.xml` and model a race uses by default.
///
/// **Assegai, not Feisar** - chosen to match the reference scenario used for
/// every PPSSPP capture this project has taken (Time Trial, Venom, Talon's
/// Junction White, Assegai; see
/// `docs/reverse-engineering/ppsspp-debugger.md`'s "reference scenario"
/// section), so `just play --race`'s defaults and a captured trace are
/// directly comparable without passing `--team`/`--class` every time.
pub const DEFAULT_TEAM: &str = "Assegai";

/// The eight teams the base disc ships, one `handlingstats.xml` and one ship
/// directory each. **Not the whole roster** - see [`DLC_TEAMS`].
///
/// **Moved from `oag_tables::handling::TEAMS`, 2026-09-01.** A format crate
/// describing a game's own roster by name was the ADR-0022 smell, named and
/// never acted on; `oag_hd::names::TEAMS` already keeps HD's roster the same
/// way this keeps Pulse's. All eight files were located by hashing candidate
/// names built from this list; none of them appears as a string in the
/// executable, because the loader builds the path from a template. See
/// `docs/formats/fexml.md`.
pub const TEAMS: [&str; 8] = [
    "AG_Systems",
    "Assegai",
    "EGX",
    "Feisar",
    "Goteki",
    "Piranha",
    "Qirex",
    "Triakis",
];

/// The four teams Pulse's downloadable packs add, by **id** - the folder
/// under `Data\Ships\`, not the display name a player reads.
///
/// **Confidence 94.** `Mantis` is the id the Mirage pack's own manifest, the
/// PS2 disc and the PSP string tables all agree on; `Mirage` is shipped text
/// and was never a folder. See
/// [`docs/formats/dlc-pack.md`](https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/dlc-pack.md#the-roster-and-the-name-that-hid-it).
/// Each of the four ships in its own pack, so which of these resolve on a
/// given source depends on which packs are mounted - unlike [`TEAMS`], none
/// of these is guaranteed present.
pub const DLC_TEAMS: [&str; 4] = ["Auricom", "Harimau", "Icaras", "Mantis"];

/// The shell a fired Shield pickup draws around the craft, when no team's own
/// is on the source.
///
/// `Data\Weapons\shield.vex`, and **it is on both Pulse's disc and Pure's**,
/// byte-identical in tree and texture to Pulse's per-team
/// [`ships::SHIELD`]. Pure carries no per-team shell at all - no
/// `Data\Ships\<Team>\shipshield.vex` and no `shipboost.vex` either - so on that
/// title this is the only shield model there is, and on Pulse it is a leftover.
///
/// Pulse's own loader never assembles this name: `ShipShield_Construct`
/// (`0x0885db38`) builds `%s\%sshield.vex` from a directory *and* a prefix, so
/// the bare form cannot come out of it. It is here as the fallback a source
/// without the per-team model gets, which is what makes the shield visible on
/// Pure without reading Pure's own executable. See
/// `docs/ghidra/functions/psp-pulse-usa/shield-pickup.md`.
pub const SHARED_SHIELD: &str = r"Data\Weapons\shield.vex";

/// The shield shells a craft can draw, best first.
///
/// **Two names rather than one, because the two discs disagree and neither is a
/// guess.** Pulse authors a per-team `Data\Ships\<Team>\shipshield.vex` and its
/// `ShipShield_Construct` (`0x0885db38`) assembles exactly that; Pure ships no
/// per-team shell at all and carries only `Data\Weapons\shield.vex`, which is
/// byte-identical in tree and texture. Both were checked by hashing the names
/// against each disc's own `Data.wad` directory. So the first entry is the
/// recovered Pulse path and the second is what a source without it falls back
/// to.
///
/// **The fallback is a title gap, not a rendering choice**, and the caller says
/// so in its report: Pure's own loader has not been read, so using the shared
/// model there is this project's reading of which model Pure must mean, not a
/// recovered one. Recording it that way is what keeps the pressure on to read
/// Pure's executable rather than letting a working picture close the question.
///
/// **The prefix is a per-build fact.** The PSP build assembles `shipshield`
/// from the `FE_TeamModel` config key; the PS2 build passes the literal
/// `extra`, so its shell is `extrashield.vex` - a different model with a
/// different texture (`pulse_shield_extra_ADD`, not `shipshield.vex`'s
/// `grid_GLOW` lattice). See [`ships::PS2_SHIELD`].
///
/// **`team_model` is the player's own hull stem, and it reaches every craft's
/// shell.** `ShipShield_Construct` reads the `FE_TeamModel` registry value
/// itself - the same value `Ship_LoadModel` builds the player's `%s\%s.vex`
/// hull from, `extra` for the Concept model - and formats it into `%s\%sshield.vex`
/// with the *constructed craft's* team directory, so a Concept player raises
/// `extrashield.vex` on the PSP, and so does every opponent beside them. `None`
/// (or the baseline `Ship`) is the literal default, `shipshield`. See
/// `docs/ghidra/functions/psp-pulse-usa/shield-pickup.md`, "The PSP's shell
/// follows the Concept model".
///
/// **No mode switch**, unlike `oag_title::race::ShipPaths::boost_entry_name`: no `Zoneshield.vex` exists
/// on either disc, and the original's own format string takes its prefix from a
/// config key rather than from the game mode. See
/// `docs/ghidra/functions/psp-pulse-usa/shield-pickup.md`.
#[must_use]
pub fn shield_entry_names(
    ship_dir: &str,
    team: &str,
    platform: oag_assets::Platform,
    team_model: Option<&str>,
) -> [String; 2] {
    let stem = if platform == oag_assets::Platform::Ps2 {
        ships::PS2_SHIELD.to_string()
    } else {
        match team_model {
            Some(model) if !model.eq_ignore_ascii_case(ships::HULL) => format!("{model}shield"),
            _ => ships::SHIELD.to_string(),
        }
    };
    [
        oag_title::race::entry_name_in(ship_dir, team, &stem),
        SHARED_SHIELD.to_string(),
    ]
}

/// The cockpit variant of the shield shell, `Data\Weapons\vr_shield_cockpit.vex`.
///
/// A noise-textured sphere the original draws **instead of** the hull-shaped
/// shell when the camera is inside the craft, at `1.8` times the shell's scale.
/// Also on both discs. Named here rather than left out because it is recovered
/// and because naming it is what stops the next reader concluding the shield has
/// one model; nothing loads it until this engine has an internal camera.
pub const COCKPIT_SHIELD: &str = r"Data\Weapons\vr_shield_cockpit.vex";

/// Every team's own hull *files*: `Ship.vex`, the baseline, `extra.vex` (`PI_TeamModel
/// name="Concept"`) and `zone01.vex` (`name="Zone"`, not the `Zone.vex` a Zone race flies). A team
/// offers the ones its definition authors. See [`oag_title::race::HullVariant`].
pub const HULL_VARIANTS: &[oag_title::race::HullVariant] = &[
    oag_title::race::HullVariant {
        stem: ships::HULL,
        label: "Normal",
    },
    oag_title::race::HullVariant {
        stem: "extra",
        label: "Concept",
    },
    oag_title::race::HullVariant {
        stem: "zone01",
        label: "Zone",
    },
];

/// The four per-team `.vex` models a race can ask for, and how the path is built.
pub mod ships {
    /// The hull every mode but Zone draws.
    pub const HULL: &str = "Ship";

    /// The hull Zone mode draws instead.
    ///
    /// Not a livery swap of convenience: `Ship_LoadModel` (`0x08843258`)
    /// switches on the same `DAT_08ab07e3 == 0 && DAT_08b31048 == 6` expression
    /// already established as the Zone selector (see
    /// `docs/ghidra/functions/psp-pulse-usa/zone-mode.md`), and only that case
    /// builds the `%s\Zone.vex` path. Every team's `Zone.vex` decodes to the
    /// same 1213 vertices / 1149 triangles / 8 meshes, so the hull itself is
    /// shared - only the livery painted on it still varies by team: each file embeds its own
    /// texture block (measured, `zone-mode.md`), and `case 6` applies no `PI_ModelSkin`.
    pub const ZONE_HULL: &str = "Zone";

    /// The `PI_ModelSkin` an Eliminator race forces on every craft: `Ship_LoadModel`'s
    /// `case 8`/`case 0x12` assigns the skin name `Eliminator` (`s_Eliminator_08a7ba58`).
    pub const ELIMINATOR_SKIN: &str = "Eliminator";

    /// The boost plume that goes with [`HULL`].
    pub const BOOST: &str = "shipboost";

    /// The boost plume that goes with [`ZONE_HULL`].
    ///
    /// Every team ships one beside its `Zone.vex`, so the pairing exists in the
    /// data; loading [`BOOST`] in a Zone race was a real mismatch rather than a
    /// simplification.
    pub const ZONE_BOOST: &str = "Zoneboost";

    /// The shell a fired Shield pickup draws around the craft.
    ///
    /// **Not a name this project chose.** `ShipShield_Construct` (`0x0885db38`)
    /// builds `%s\%sshield.vex` from the team's own directory and a prefix it
    /// reads from the `FE_TeamModel` config key, whose literal default in the
    /// binary is `"ship"` - so the assembled name is exactly this. All eight
    /// playable teams carry one, confirmed by hashing the assembled name against
    /// `Data.wad`'s directory. See
    /// `docs/ghidra/functions/psp-pulse-usa/shield-pickup.md`.
    ///
    /// **No Zone variant exists**, unlike [`BOOST`]/[`ZONE_BOOST`]: neither
    /// `Zoneshield` nor `Zoneshipshield` hashes to anything on the disc. So a
    /// Zone craft draws this same shell, which is what the format string does
    /// too - the prefix comes from a config key, not from the game mode.
    pub const SHIELD: &str = "shipshield";

    /// The shell the **PS2** build draws, `extrashield`: the `%s\%sshield.vex`
    /// format of [`SHIELD`] with the literal `"extra"` as its prefix.
    ///
    /// **Read, then seen formed.** `ShipShield_Construct` (`0x00169168` in
    /// `SCES_547.48`) passes the string at `0x002a7920`, which reads `extra`,
    /// where the PSP build passes the `FE_TeamModel` config key's `"ship"`. A
    /// PCSX2 run shows the assembled `Data\Ships\Assegai\extrashield.vex` and
    /// `Data\Ships\AG_Systems\extrashield.vex` in EE RAM and no `shipshield`
    /// anywhere, and a GS dump of the raised shell draws this model's
    /// `pulse_shield_extra_ADD` texture rather than the `grid_GLOW` lattice
    /// `shipshield.vex` carries. See
    /// `docs/ghidra/functions/ps2-pulse-eu/shield-pickup.md`.
    pub const PS2_SHIELD: &str = "extrashield";

    /// The model the craft becomes once it has blown up: `%s\%swreck.vex` with
    /// the same `"ship"` prefix [`SHIELD`] takes, so `shipwreck`.
    ///
    /// `Ship_LoadModel` (`0x08843258`) reads it into `entity+0x8b8` beside the
    /// hull at `+0x8b4`, and `Ship_SetState`'s case 5 makes it the live model
    /// - see `docs/ghidra/functions/psp-pulse-usa/ship-wreck-model.md`.
    pub const WRECK: &str = "shipwreck";

    /// The wreck a Zone craft becomes: the `local_38 == 6` guard that swaps the
    /// hull for `Zone.vex` swaps this in for [`WRECK`] too
    /// (`docs/ghidra/functions/psp-pulse-usa/zone-mode.md`).
    pub const ZONE_WRECK: &str = "zonewreck";

    /// [`oag_title::race::entry_name_in`] under
    /// [`oag_title::race::SHIP_DIR`](oag_title::race::SHIP_DIR), which is where
    /// Pulse, Pure and Wipeout HD all keep their rosters.
    #[must_use]
    pub fn entry_name(team: &str, model: &str) -> String {
        oag_title::race::entry_name_in(oag_title::race::SHIP_DIR, team, model)
    }
}

/// Where Pulse keeps each weapon's own body model.
///
/// **`oag_pure::TITLE` restates these same five literals rather than
/// depending on this crate at runtime** - a title package does not depend on
/// another outside `[dev-dependencies]`, per ADR-0022; `oag_2048::TITLE`
/// carries no restatement at all, since 2048's tree is Vita/PSP2 and none of
/// these paths is checked to resolve there. Moved here 2026-09-17 off
/// `oag_raceplay`'s own `ROCKET_MODEL_ENTRY` and friends, which stay as
/// `pub use` aliases so no doc link or call site moved - see that module's
/// own doc comment for the confidence and evidence each entry carries; only
/// the location changed, not the reading.
pub const WEAPON_MODELS: &oag_title::weapons::WeaponModels = &oag_title::weapons::WeaponModels {
    rocket: Some(r"Data\Weapons\Rocket.vex"),
    mine: Some(r"Data\Weapons\Pulse_Mine.vex"),
    bomb: Some(r"Data\Weapons\Pulse_Bomb.vex"),
    cannon: Some(r"Data\Weapons\pulse_muzzleflash.vex"),
    // Pulse rides the charge/travel glow alone; it authors no bolt-head mesh.
    plasma_ball: None,
    plasma_blast_pulse: Some(oag_title::weapons::PulsePlasmaBlast {
        halo: r"Data\Weapons\pulse_plasma_halo1.vex",
        hemisphere2: r"Data\Weapons\pulse_plasma_hemisphere2.vex",
        hemisphere1: r"Data\Weapons\pulse_plasma_hemisphere1.vex",
        // The tint ramps and the 1.5 s life are read to the byte off the GE dumps; the scale
        // targets are fitted to them (`oag_raceplay`'s `PULSE_MODEL_UNIT` is the unit), the halo's
        // hide age is chosen between two dumped frames. The hemispheres' `-3.5 x row1` drop is
        // read in the executable and in the dumps (hemispheres 3.5 below the halo, along minus
        // the frame's up) (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the hemisphere drop").
        law: oag_title::weapons::PlasmaBlastLaw {
            tint: [(0.2, 1.0), (0.3, 1.5), (0.0, 1.0)],
            ease_targets: [320.0, 135.3, 112.75],
            ease_rates: [0.1, 0.07, 0.07],
            life: 1.5,
            halo_hide_at: Some(0.65),
            hemisphere_drop: 3.5,
            origin: oag_title::Origin::Measured,
        },
    }),
    plasma_blast_hd: None,
    disruptor_halo: None,
    disruptor_craft: None,
    // `BombBlast_Construct`'s own load order - see
    // `docs/ghidra/functions/psp-pulse-usa/mine.md`.
    bomb_blast_pulse: Some(oag_title::weapons::PulseBombBlast {
        hemisphere: r"Data\Weapons\explosion_hemisphere.vex",
        shockwave: r"Data\Weapons\Bomb_Shockwave.vex",
        shockwave_fades: true,
    }),
    bomb_blast_hd: None,
    missile_blast_hd: None,
    mine_halo: None,
    // `Repulser_Construct` (`0x08875008`), format string `0x08a7ccdc`.
    repulser_field: Some(r"Data\Weapons\pulse_repulsorwave.vex"),
    // `MagFloorFx_Construct` (`0x088590a8`), strings `0x08a7bfa8`/`0x08a7bfcc`.
    mag_floor: Some([
        r"Data\visual_effects\MagEffect1.vex",
        r"Data\visual_effects\MagEffect2.vex",
    ]),
    magstrip_wake: None,
    magstrip_pob: false,
    rocket_trail: None,
    missile_trail: None,
    leach_strip: None,
    leachbeam_ball: None,
    missile_head: None,
    // `Shuriken_Init`'s model string `0x08a7cd74`.
    cockpit_shield: None,
    shuriken: Some(r"Data\Weapons\pulse_shuriken.vex"),
    // `None` is this title's own reading - see the field's doc comment.
    cannon_look: None,
    // `MeshNode_Ghost_LoadStaticGlow` (`0x08910ef8`) names it.
    ghost_static: Some(oag_title::weapons::GhostStatic {
        entry: r"Data\Tex\staticglow.mip",
        origin: oag_title::Origin::Measured,
    }),
    // `CockpitHitFx_LoadNoiseTexture` (`0x088ef10c`) names it; `Ship_Damage` arms
    // the node and `CockpitHitFx_Draw` draws it, read and watched live.
    cockpit_hit: Some(oag_title::weapons::CockpitHit {
        entry: r"Data\Tex\noisematt.mip",
        origin: oag_title::Origin::Measured,
    }),
};

/// The absorb hull overlay's texture, a literal in the executable: string at
/// `0x08a88378`, loaded by `Texture_LoadEffectSurfaces` (`0x0890cc1c`) into
/// `DAT_08af2800`, which `HullOverlay_DrawAbsorb` binds.
pub const OVERLAY_TEXTURE: &str = r"Data\Tex\Weapons\absorb_surface.mip";

/// The LeachBeam hull overlay's texture, the other half of the same pair:
/// string at `0x08a8839c`, loaded by `Texture_LoadEffectSurfaces` into
/// `DAT_08af2804`, which `HullOverlay_SubmitLeachBeamBatched` (`0x0890e140`)
/// binds - measured reading it about ten times a frame for the whole life of
/// a beam. See `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
pub const LEACH_OVERLAY_TEXTURE: &str = r"Data\Tex\Weapons\leachbeam_surface.mip";

#[cfg(test)]
mod tests {
    use super::ships;

    /// The template is the loader's, backslashes included, so a forward slash
    /// here would hash to nothing and find no entry.
    #[test]
    fn a_model_entry_is_spelled_the_way_the_name_hash_needs() {
        assert_eq!(
            ships::entry_name("Feisar", ships::HULL),
            r"Data\Ships\Feisar\Ship.vex"
        );
        assert_eq!(
            ships::entry_name("Feisar", ships::ZONE_BOOST),
            r"Data\Ships\Feisar\Zoneboost.vex"
        );
    }
}

/// Where the track-description screen is authored: `InGame_Definition.xml`, the file `Skin.xml`'s
/// `LoadXML` list names last. It holds `InGameTrackDescriptionScreen`, the panel the original
/// puts over the pre-race flyby - see `docs/gameplay/race-intro.md`.
pub const TRACK_DESCRIPTION_DEFINITION: &str = r"Data\Plugins\PI001\GUI\InGame_Definition.xml";

/// The screen name in [`TRACK_DESCRIPTION_DEFINITION`].
pub const TRACK_DESCRIPTION_SCREEN: &str = "InGameTrackDescriptionScreen";

/// The panel's two `Text` widgets: the circuit's name, and its paragraph. Both author
/// `string=""`; the race constructor (`RaceManager_Construct`, `0x08829124`) fills them.
pub const TRACK_NAME_WIDGET: &str = "InGameTrackName";

/// See [`TRACK_NAME_WIDGET`].
pub const TRACK_TEXT_WIDGET: &str = "InGameTrackText";

/// The string-table id of a circuit's paragraph: `MSC_TRACK_%.2s` of its `PI_Track` id, so
/// `16_Track` and `32_Track` read `MSC_TRACK_16` and `MSC_TRACK_32`. The name is the id itself,
/// looked up in the same table (`16_Track` is "Talon's Junction White").
///
/// Read from the format string at `0x08a7a720` and its one caller, `RaceManager_Construct`
/// (`0x08829124`, the references at `0x088296a0` and `0x088296ec`), which passes the current race's circuit id (`*(DAT_08b310b4 + 0x74)`) to the name widget unchanged
/// and to `sprintf` for the paragraph. `None` for an id shorter than two characters.
#[must_use]
pub fn track_description_id(track_id: &str) -> Option<String> {
    let digits: String = track_id.chars().take(2).collect();
    (digits.chars().count() == 2).then(|| format!("MSC_TRACK_{digits}"))
}

/// Every team id Pulse can name (the base disc's [`TEAMS`] and the packs' [`DLC_TEAMS`]) and the
/// identity loyalty keeps it under. **`Mantis` is the same team as HD's `Mirage`**
/// (maintainer, 2026-10-16: the pack is sold as Mirage's), so it is kept under `mirage`
/// (`docs/architecture/persistence.md`).
pub const TEAM_IDENTITIES: oag_title::team::Roster = &[
    oag_title::team::team("AG_Systems", "ag_systems"),
    oag_title::team::team("Assegai", "assegai"),
    oag_title::team::team("EGX", "egx"),
    oag_title::team::team("Feisar", "feisar"),
    oag_title::team::team("Goteki", "goteki"),
    oag_title::team::team("Piranha", "piranha"),
    oag_title::team::team("Qirex", "qirex"),
    oag_title::team::team("Triakis", "triakis"),
    oag_title::team::team("Auricom", "auricom"),
    oag_title::team::team("Harimau", "harimau"),
    oag_title::team::team("Icaras", "icaras"),
    oag_title::team::team("Mantis", "mirage"),
];

#[cfg(test)]
mod track_description_tests {
    use super::*;

    #[test]
    fn the_paragraph_id_is_the_first_two_characters_of_the_circuit_id() {
        assert_eq!(
            track_description_id("16_Track").as_deref(),
            Some("MSC_TRACK_16")
        );
        assert_eq!(
            track_description_id("32_Track").as_deref(),
            Some("MSC_TRACK_32")
        );
        assert_eq!(track_description_id("7"), None);
    }
}

#[cfg(test)]
mod team_identity_tests {
    use oag_title::team::identity_of;

    #[test]
    fn mantis_is_mirage() {
        assert_eq!(identity_of(super::TEAM_IDENTITIES, "Mantis"), "mirage");
    }
}

/// Pulse's Zone hover: [`oag_title::hover_rig::HoverRig`] for `Ship_HoverFourCorner`
/// (`0x0884ae90`), which `Ship_UpdateHover` runs on game mode 6.
///
/// Four probes at `(+/-2.5, 0, +/-5.0)` times `g_craft_scale` (`0.75`), built at
/// `0x0884aeec`-`0x0884b060`, with **no drop**: the racing law's probes hang `1.125` below the
/// centre, these sit level with it. All four are cast every frame (no speed test, no derived
/// hit), `0.15` of the load each (`0x3e19999a` at `0x0884b4c4`), the spring along the craft's
/// up axis (`craft+0x160`). The original's row 0 is the craft's left and row 2 its forward, so
/// probe 0, `(+2.5, 0, +5.0)`, is the left front in this engine's frame. Read live: every probe
/// point equals the basis times the offset plus the position to the bit, on 340 frames
/// (`docs/ghidra/functions/psp-pulse-usa/zone-hover.md`, confidence 92).
pub const ZONE_HOVER_RIG: oag_title::hover_rig::HoverRig = oag_title::hover_rig::HoverRig {
    probes: oag_title::pre_race::Sourced::measured(&[
        [-1.875, 0.0, -3.75],
        [1.875, 0.0, -3.75],
        [-1.875, 0.0, 3.75],
        [1.875, 0.0, 3.75],
    ]),
    spring_share: oag_title::pre_race::Sourced::measured(0.15),
    cast_every_probe: oag_title::pre_race::Sourced::measured(true),
    along_hit_normal: oag_title::pre_race::Sourced::measured(false),
    quarter_sum_normal: oag_title::pre_race::Sourced::measured(false),
    // Moot: no probe escapes (`probe_escape`).
    sum_escapes: oag_title::pre_race::Sourced::measured(false),
    // The probe loop (`0x0884b11c`-`0x0884b564`) calls only the raycast and
    // `Body_AddForceAtPoint`: nothing moves the body out of a penetrating probe.
    probe_escape: oag_title::pre_race::Sourced::measured(false),
    // Moot: no probe escapes (`probe_escape`).
    mag_floor_escape: oag_title::pre_race::Sourced::measured(
        oag_title::hover_rig::MagFloorEscape::Always,
    ),
    // `((((t - h) * K) * gravity) * 0.15) * mass * (1 + 0.8 * clamp(-0.1 vn, -1, 1))`
    // (`0x0884b4a8`-`0x0884b538`), live to one ulp on 340 probe calls.
    four_corner_spring: oag_title::pre_race::Sourced::measured(true),
    // `sum * (1.0 / n)` (`0x0884b6c0`, `0x0884b6d8`), live length `0.99979`-`1.0`.
    plain_mean_normal: oag_title::pre_race::Sourced::measured(true),
    // `-400 * (up x n)` straight to `Body_AddTorqueWorld` (`0x0884b704`-`0x0884b758`); live, its
    // component along the right axis reads `-3.80`..`+2.76`.
    alignment_pitches: oag_title::pre_race::Sourced::measured(true),
    // `-(track_gravity * mass)` along the normal (`0x0884b7b0`-`0x0884b818`); live, the whole
    // `-80` on two-contact frames where the racing law would give half.
    downforce_unscaled: oag_title::pre_race::Sourced::measured(true),
    // `0x0884b824`-`0x0884b9c0`: `n * (3 - d) * 0.25` for `3 < d < 10`, every frame; live
    // exactly on four frames.
    snap: oag_title::pre_race::Sourced::measured(Some(0.25)),
    // `Ship_UpdateCraft` skips `Ship_UpdateBrakes` on mode 6 (`0x08849ab8`-`0x08849ac4`); live,
    // never entered with the mode at 6, entered every frame at 1.
    brakes_off: oag_title::pre_race::Sourced::measured(true),
    grid_damped: oag_title::pre_race::Sourced::chosen(false),
};

/// The paint names `Ship_LoadModel` looks up for the field.
pub const OPPONENT_PAINT: oag_title::player_skin::OpponentPaintRule =
    oag_title::player_skin::OpponentPaintRule {
        alternative: Some("Alternative"),
        eliminator: Some(ships::ELIMINATOR_SKIN),
    };

/// A player's own skin picture on a Pulse ship (`docs/gameplay/player-skins.md`, "The PS2 atlas").
/// The PS2 hull's one atlas holds `texture1` bottom left, `texture2` bottom right and `texture3`
/// top left, the layout of the quarter atlas the PSP composes into `texture4`; Assegai's holds
/// them top left, bottom left and bottom right. Measured off all twelve teams of both discs.
pub const PLAYER_SKINS: oag_title::player_skin::PlayerSkins = oag_title::player_skin::PlayerSkins {
    folder: "wipeout-pulse",
    // The names Ship Select shows where folding the id does not give them.
    aliases: &[("Mantis", "Mirage"), ("Goteki", "Goteki 45")],
    sheet: oag_title::player_skin::Sheet::Editor {
        atlas: [(0, 1), (1, 1), (0, 0)],
        atlas_exceptions: &[("Assegai", [(0, 0), (0, 1), (1, 1)])],
    },
    hull_folders: &[],
    downloadable_teams: &[],
};
