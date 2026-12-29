//! What a Wipeout 2048 race loads: the default circuit and team, where its
//! ships live, and which bank each cue is in.
//!
//! Names and defaults in the [ADR-0022] sense, the counterpart to
//! [`oag_hd::race`]. Every entry name here was probed against
//! `PCSF00007/base/PSP2/data.psarc` by asking the manifest for it, the same
//! bar `oag_pure::race` sets: **confidence 90** for a name that resolves to an
//! entry, and no more than that, because nothing here has been watched
//! running.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
//! [`oag_hd::race`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/race.rs

/// What a race needs before it has opened anything, as
/// [`oag_title::Title::race`] carries it.
///
/// `zone_craft` is the native roster's: the player's own craft in its `Textures_4` paint. The
/// HD-derived roster, which the HD and Fury campaigns fly, has the shared `hdships\Zone` hull
/// ([`GUEST_ROSTER`]'s). The original decides by the event (a native one is a game mode object of
/// kind Zone, an HD or Fury cell is game mode 6) and the two campaigns field one roster each, so
/// the roster answers the same question
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-craft.md`).
///
/// `zone` used to be [`oag_title::ZoneCircuit::Separate`], pointed at one of
/// four Zone-named environments `dlc2.psarc` ships - which
/// `docs/formats/track.md` had already shown are Wipeout HD's own dedicated
/// Zone circuits, reshipped verbatim splines and all, so this read as the
/// Pure/HD shape reused. Playing the mode said otherwise: it ran on an
/// ordinary circuit, not a separate environment - consistent with a fact
/// noted here unread since before that guess was made: every circuit in the
/// base package ships a `ZoneMode2048.effectSettings` beside its `track.vex`,
/// which only makes sense if Zone runs on the circuit that file sits next to.
/// See [`oag_title::ZoneCircuit::SameCircuit`]. The four ported `zone_N`
/// environments are real disc content; they are simply not what this axis
/// answers, and nothing here still names them.
pub const DEFAULTS: &oag_title::RaceDefaults = &oag_title::RaceDefaults {
    track: DEFAULT_TRACK,
    team: DEFAULT_TEAM,
    ship_dir: SHIP_DIR,
    ship_hull: "Ship",
    handling_dir: HANDLING_DIR,
    effect_dir: EFFECT_DIR,
    effect_dir_by_circuit: &[],
    hull_by_track_type: &[],
    circuit_kinds: &["Race"],
    circuit_lineages: &[],
    class_rules: CLASS_RULES,
    class_names: CLASS_NAMES,
    zone: oag_title::ZoneCircuit::SameCircuit,
    zone_craft: oag_title::ZoneCraft::PlayerShip {
        livery_key: "textures_1",
        livery: "textures_4",
    },
    // Not measured: 2048 inherits HD's rule through Omega, which inherits Pulse's.
    zone_team_step: oag_title::ZoneTeamStep::Offered,
    // Unread: this title's own boost-plume path (if it authors a standalone
    // one at all, off either roster) has not been searched for. `None` here
    // is silence, not the measured absence Pure's own row records.
    boost: None,
    sounds: SOUND_BANKS,
    zone_announcer: Some(ZONE_ANNOUNCER),
    eliminator_skin: None,
    opponent_paint: None,
    player_skins: None,
    // A named mode plays `ready`, `HBEAT` and `go`, an event `Go_NGP`; the spacing is Pulse's lent,
    // chosen, not measured: see `COUNTDOWN_VOICE`.
    countdown_voice: Some(COUNTDOWN_VOICE),
    // Not read on 2048's executable (`docs/ghidra/functions/ps3-hdfury-eu/hud-start-gate.md`,
    // "Omega and 2048").
    // The HUD keeps drawing while looking back, swapped to its look-back layer
    // (`oag_hud::reverse_view`; `docs/ghidra/functions/psp-pulse-usa/look-back.md`, "Other titles").
    look_back_hides_hud: oag_title::pre_race::Sourced::measured(false),
    // No rise: `look-back.md`, "The rig's per-title terms".
    look_back_rig: oag_title::look_back::LookBackRig::HD_FAMILY,
    hud_waits_for_go: oag_title::pre_race::Sourced::inherited(
        &["zone"],
        "Wipeout Omega Collection",
    ),
    // Omega's re-shipped craft update carries HD's grid clamp, unread on this build: see `LAUNCH_HOVER`.
    launch_hover: Some(&LAUNCH_HOVER),
    hover_rig: None,
    zone_hover_rig: None,
    later_collider_wins_tie: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    exact_record_scale: true,
    // `docs/ghidra/functions/ps4-omega-eu/grid-layout.md`, "The other titles".
    grid_drop: Some(oag_title::race::GridDrop {
        rise: 2.0,
        reach: 20.0,
        clearance: Some(2.2),
    }),
    // The mode's update writes no weapon on a crossing, and its craft has no weapon slot
    // (`docs/ghidra/functions/vita-2048-eu-v104/free-lap-turbo.md`).
    free_lap_turbo: oag_title::pre_race::Sourced::measured(false),
    // Unread: whether this title's Zone reads a Zone file, and which (`hover-four-point.md`).
    zone_handling: None,
    craft_laws: Some(&CRAFT_LAWS),
    // Not read on the Vita; HD's law through Omega, as the other craft laws are.
    hull_shake: Some(oag_title::pre_race::Sourced::inherited(
        oag_title::hull_shake::HullShake::HD,
        "Wipeout HD",
    )),
    autopilot_engine: oag_title::autopilot_engine::MEASURED,
    opponent_autopilot: oag_title::opponent_autopilot::BY_CLASS_AND_DIFFICULTY,
    // The campaign's events fly the original opponent (the maintainer's AI
    // mode 3); race box and a two-title race keep this project's driver.
    original_opponent: true,
    original_driver: Some(&ORIGINAL_DRIVER),
    ambient_skill_from_circuit: oag_title::Rule::UNREAD,
    // Unread on this title: `data.psarc` is not extracted in this tree, so
    // its own speed-class bank (if it has one) has not been listed.
    zone_class_announcer: Some(ZONE_CLASS_ANNOUNCER),
    // One copy per circuit, which is the arrangement that makes
    // `ZoneCircuit::SameCircuit` above work: the table sits beside the very
    // circuit a Zone race runs on. All ten base circuits ship a byte-identical
    // copy, checked in `effectsettings_ground_truth.rs`.
    zone_palette: Some(oag_title::ZonePalette::BesideCircuit(ZONE_PALETTE)),
    // The only recovered zone-number-to-stage ladder on any title. See
    // `ZONE_STAGES`.
    zone_stages: Some(ZONE_STAGES),
    // A native circuit's own wave; HD's circuits take HD's (`ZONE_FALLBACK`).
    zone_transition: Some(ZONE_TRANSITION),
    // Inherited from Wipeout HD: the lit frame (`docs/rendering/2048-zone-frame.md`).
    zone_frame: Some(ZONE_FRAME),
    zoom_ring: None,
    borrows_zoom_ring: false,
    game_options: oag_title::race::GameOptions::NONE,
    zone_stage_textures: Some(ZONE_GROWING_TEXTURES),
    zone_fallback: Some(ZONE_FALLBACK),
    // `None`: no Zone sky swap has been looked for on this title. HD/Fury's is
    // a named file its loader picks by a mode gate; nothing equivalent has been
    // read here.
    zone_sky: None,
    detonator: Some(DETONATOR),
    pad_donor: None,
    zone_battle: Some(ZONE_BATTLE),
    team_variants: Some(&TEAM_VARIANTS),
    guest_roster: Some(&GUEST_ROSTER),
    // 2048's own reskins are `team_variants`' own measured shape too - a
    // numbered subdirectory, not a second file inside one. See
    // `oag_title::race::HullVariant`.
    hull_variants: None,
    // The native roster's ladder, read off its five teams' `handlingstats.xml`
    // (`oag-tables`' `speed_ladder_ground_truth`). The title ships no race box -
    // racing is entered from the campaign event grid - so no menu authors a
    // ladder; this one is the files'. `SUPERPHANTOM` is confined to a two-title race page
    // (chosen, not measured; 2048 has no race box). The twelve HD teams
    // 2048 reships author four: see `GUEST_ROSTER`.
    //
    // Note that `ZONE_STAGES` below is a *different* ladder and is not
    // evidence for this one: it maps a zone count onto `MX_CLASS`/`A_CLASS`
    // and friends for the Zone HUD, which is a per-zone escalation rather
    // than the speed class a race is started in.
    fresh_team: None,
    fresh_variant: None,
    speed_classes: Some(oag_title::SpeedClasses {
        names: oag_title::SpeedClasses::WIPEOUT_2048_LADDER,
        union_only: &[oag_title::SpeedClasses::SUPER_PHANTOM],
    }),
};

/// 2048's own circuits are raced in its D to A+ classes; the DLC's HD and Fury circuits
/// (`Data\art\published\DLC1\environments\`) keep HD's names.
pub const CLASS_NAMES: &[oag_title::race::ClassNames] = &[oag_title::race::ClassNames {
    circuits: OWN_CIRCUITS,
    names: oag_title::race::ClassNames::WIPEOUT_2048,
}];

/// Sol is raced in PHANTOM and SUPERPHANTOM alone, **Omega's Racebox rule** (`oag_omega`'s
/// `CLASS_RULES`), chosen for this title: 2048 has no race box, and its campaign's events, which
/// name circuit, class and craft together, are not bound by the rule. The weaker craft fall short
/// of Sol's gaps in the slow classes
/// (`docs/ghidra/functions/ps4-omega-eu/track-selection.md`, "Why Sol").
pub const CLASS_RULES: &[oag_title::race::ClassRule] = &[oag_title::race::ClassRule {
    circuit: r"Data\art\published\environments\sol",
    refused: &["VENOM", "FLASH", "RAPIER"],
    modes: &[
        "time_trial",
        "speed_lap",
        "single_race",
        "eliminator",
        "tournament",
    ],
    hint: "",
    row_reason: "OAG_RACE_SOL_CLASS",
}];

/// A Zone race's frame, **inherited from Wipeout HD** ([`oag_hd::race::ZONE_FRAME`]) but for the
/// Zone surface's light and its visualiser glow, which are 2048's own: its HD-lineage Zone
/// programs multiply by half the stage's ambient and have no sun
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-surface-light.md`), scale the glow by
/// `max(N.y, 0)` and read a strip nothing gamma-decodes
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md`). Its hull keeps the probes' own
/// gain, which nothing writes, and takes neither sun nor reflection
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`). 2048's Detonator is
/// unmeasured, so its arm is off (`docs/rendering/2048-zone-frame.md`).
pub const ZONE_FRAME: &oag_title::ZoneFrame = &oag_title::ZoneFrame {
    surface_ambient_scale: 0.5,
    surface_sun_scale: 0.0,
    glow_vis_srgb: false,
    glow_up_bias: 0.0,
    detonator_arm: false,
    hull_probe_tint_scale: None,
    hull_maps_drawn: false,
    ..*oag_hd::race::ZONE_FRAME
};

/// Wipeout 2048's zone-number to speed-class ladder, read out of the
/// executable rather than fitted to anything.
///
/// # The evidence
///
/// `Hud_UpdateZoneSpeedClassWidget` (`0x81197d6c`, confidence 82) walks
/// seventeen 16-byte records at `0x8151faf8`, each record's first word a
/// descending threshold and its second a pointer into the class-name blob at
/// `0x8148a4a0`. The thresholds and the pointers below were read with
/// `read_memory` directly, not inferred: the pointers step 12 bytes apart
/// through the twelve-byte names and 8 apart through the four short ones,
/// resolving one-for-one onto `MX_CLASS`, `M1_9_CLASS` .. `M1_1_CLASS`,
/// `M1_CLASS`, `AP_CLASS`, `A_CLASS`, `B_CLASS`, `C_CLASS`, `D_CLASS`.
///
/// The value walked against these is `*(*(widget + 0xc) + 0x20)`, which the
/// same block `sprintf`s as the first `%d` of `"%d/%d"` into the scene node
/// `Hud_InitZoneSpeedClassWidget` (`0x81197c24`) looked up by the authored
/// name **`ZoneNumber`** - so it is the zone counter the HUD shows, and the
/// second `%d` is `FUN_812c4e0c`'s event-type-keyed target. The same block
/// also writes the matched record's own threshold and the record above it
/// into the race state (`+0x640`/`+0x644`), which is a progress bar *between
/// two class boundaries* and only makes sense if the walked value climbs in
/// the thresholds' own units. **Confidence 78** on "these are zone numbers":
/// four converging reads, no traced increment of the field itself.
///
/// # What the numbers say, and what the play lead said
///
/// A class holds for a band of zones - `0`-`1`, `2`-`8`, `9`-`16`, `17`-`32`,
/// `33`-`39`, then every five to `90`. That is escalation **every few zones**,
/// which is what the recollection this work started from described. What the
/// mechanism does *not* do is single out the named stages: the boundaries
/// alternate `Sub`/named all the way up, one class step each, nothing skipped.
/// Recorded as corroborated on the first half and not on the second, rather
/// than reshaped to fit either.
///
/// # The sentinel
///
/// Record `0`'s threshold `9999` is unreachable and shares record `1`'s name
/// pointer. `docs/ghidra/functions/vita-2048-eu-v104/zone-environment-fallback.md`'s
/// fourth pass read that duplicate as the table not making sense and stopped;
/// it is a guard entry, and it is transcribed here as it is stored so the row
/// count matches the executable's own `while (i < 0x11)`.
pub const ZONE_STAGES: &oag_title::ZoneStages = &oag_title::ZoneStages {
    records: &[
        (9999, "MX_CLASS"),
        (90, "MX_CLASS"),
        (85, "M1_9_CLASS"),
        (80, "M1_8_CLASS"),
        (75, "M1_7_CLASS"),
        (70, "M1_6_CLASS"),
        (65, "M1_5_CLASS"),
        (60, "M1_4_CLASS"),
        (55, "M1_3_CLASS"),
        (50, "M1_2_CLASS"),
        (45, "M1_1_CLASS"),
        (40, "M1_CLASS"),
        (33, "AP_CLASS"),
        (17, "A_CLASS"),
        (9, "B_CLASS"),
        (2, "C_CLASS"),
        (0, "D_CLASS"),
    ],
};

/// Wipeout 2048's Zone milestone announcer.
///
/// The bank is the one the track-load dispatch opens for a base circuit
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-audio.md`; a pack circuit's
/// `DLC1/speech_zone.bnk` is not selected, chosen). The lines are posted by
/// `GameModeZoneRace_Update` (`0x812c4052`) off the table at `0x81524efc`, one
/// zone after the number they name
/// (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The class step's two
/// sounds").
pub const ZONE_ANNOUNCER: &oag_title::ZoneAnnouncer = &oag_title::ZoneAnnouncer {
    bank: r"Data\audio\sound\speech_zone_NGP.bnk",
    milestones: &[5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 70, 80, 90, 100],
    // Also the tick every other cue of a 2048 race is walked on, which is unread
    // for them: the streamed lines walk on the Vita's own.
    tick: oag_title::SequenceTick::Unknown,
    // `zone_5` sits at record zone 6 of the table, through `zone_100` at 101.
    post_offset: 1,
    streams: Some(LINE_STREAMS),
};

/// The streamed files `speech_zone_NGP.bnk` names.
const LINE_STREAMS: oag_title::LineStreams = oag_title::LineStreams {
    folder: r"Data\audio\sound\streams\atrac",
    fallback_language: "english",
};

/// Wipeout 2048's Zone speed-class step: the line and the one-shot
/// `GameModeZoneRace_Update` posts
/// (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The Zone pair").
///
/// Stage `1` is `Z_D_Class`, which the table at `0x81524efc` never posts.
/// The bank is [`ZONE_ANNOUNCER`]'s, so a pack circuit takes it too (chosen:
/// the original reads `DLC1/speech_zone.bnk` there).
pub const ZONE_CLASS_ANNOUNCER: &oag_title::ZoneClassAnnouncer = &oag_title::ZoneClassAnnouncer {
    bank: r"Data\audio\sound\speech_zone_NGP.bnk",
    classes: &[
        "Z_D_Class",
        "Z_C_Class",
        "Z_B_Class",
        "Z_A_Class",
        "Z_Aplus_Class",
        "Z_M1",
        "Z_M1_1",
        "Z_M1_2",
        "Z_M1_3",
        "Z_M1_4",
        "Z_M1_5",
        "Z_M1_6",
        "Z_M1_7",
        "Z_M1_8",
        "Z_M1_9",
        "Z_MX",
    ],
    tick: oag_title::SequenceTick::Vita,
    tone: Some(oag_title::ZoneClassTone {
        bank: r"Data\audio\sound\Ship_NGP_Zone.bnk",
        cue: "Ship_Gear_up_PirProto",
        tick: oag_title::SequenceTick::Vita,
    }),
    streams: Some(LINE_STREAMS),
};

/// Where this title keeps the **tuning** for the roster [`SHIP_DIR`] holds the
/// models of.
///
/// A second directory, and 2048 is the only title that needs one: its own five
/// teams keep their models under [`SHIP_DIR`] and their `handlingstats.xml`
/// here, one tree apart. Its HD-derived roster keeps both together under
/// `Data\art\published\hdships\<Team>\`, the way every other title does -
/// so the split is a fact about *this roster*, not about the title.
pub const HANDLING_DIR: &str = r"Data\HandlingStats";

/// Where this title keeps the `.pob` effects a race plays.
///
/// The executable builds an effect's path in `FUN_812a6a2e` (v1.04 eboot): a
/// game-mode id **below 23** gets `Data/Particles/%s` (HD's authoring), any
/// other id `Data/Particles2048/%s`. A campaign or multiplayer event's id is
/// `FUN_810016ba(name)` of its own `m_name` (`FUN_812b0d52`, called from
/// `CampaignEventCard_HandleInput`); a name outside the 23-entry table
/// (`Arcade`, `Zone`, ...) falls to a CRC-32, and none of the 577 instance names
/// in `SP.xml` and `MP.xml` is in the table or hashes below 23. So **2048's own
/// events read `Data/Particles2048`**, which is this directory. The named
/// modes (HD-lineage content) read `Data/Particles`; this port plays none of
/// them, so nothing here reaches that side. Confidence 70: the launch path is
/// read, whether a later writer overwrites `state+0xe4` was not walked
/// (`docs/ghidra/functions/vita-2048-eu-v104/particle-paths.md`).
pub const EFFECT_DIR: &str = r"Data\Particles2048";

/// Where this title keeps its roster - **the one axis 2048 forced into
/// existence**.
///
/// `Data\Ships\<Team>\` is what Pulse, Pure and Wipeout HD all spell, and
/// [`oag_title::race::SHIP_DIR`]'s own docs used to argue it was shared
/// vocabulary rather than a title fact. 2048 disagrees: its fourteen
/// HD-derived teams are at `Data\art\published\hdships\<Team>\`, carrying
/// `ship.vex`, `handlingstats.xml`, `shipshield.vex`, `Engineflare.vex`,
/// `Locators.vex` and four LODs each - the same file set under the same names,
/// one directory up and three deep.
///
/// **2048's own five teams**, one directory each: `ag_systems2048`,
/// `auricom2048`, `feisar2048`, `piranha2048` and `qirex2048`, each holding
/// four numbered craft - see [`SHIP_TYPES`]. Every one of the twenty carries a
/// `Ship.vex` and a `ship.rcsmodel`, checked against the manifest.
///
/// The team id this build hands to the loader is therefore **two levels**,
/// `feisar2048\3` rather than `feisar2048`, which the path template joins with
/// a separator exactly as it joins any other id. That works because the id is
/// opaque to everything that composes a path with it.
///
/// **What it costs is the HD-derived roster** - see [`HD_SHIP_DIR`].
pub const SHIP_DIR: &str = r"Data\art\published\Ships";

/// Where 2048's **HD-derived** twelve teams keep both their models and their
/// tuning, the way every other title keeps a roster.
///
/// Not [`SHIP_DIR`] - a second tree, reached per-team through
/// [`GUEST_ROSTER`] rather than through [`oag_title::RaceDefaults::ship_dir`],
/// which holds one string and cannot address both of this title's rosters at
/// once. Every file is here - `Ship.vex`, `ship.rcsmodel`,
/// `handlingstats.xml`, `Engineflare.vex`, four LODs - for all twelve teams
/// and their `_c1`/`_n1` Fury variants; see [`GUEST_TEAM_VARIANTS`] for the
/// twelve spelled out and confirmed against the manifest.
pub const HD_SHIP_DIR: &str = r"Data\art\published\hdships";

/// The directory under [`HD_SHIP_DIR`] the HD-derived roster's one Zone hull sits in.
pub const ZONE_SHIP: &str = "Zone";

/// The HD-derived roster's Zone craft, and where a Detonator race's engine light is read.
pub const HD_ZONE_CRAFT: oag_title::ZoneCraft = oag_title::ZoneCraft::OwnShipAt {
    root: HD_SHIP_DIR,
    ship: ZONE_SHIP,
    livery_key: "zoneship_zone",
};

/// What the numbered directory under a native team selects: **the four craft
/// each of 2048's five teams flies**.
///
/// Recovered from the liveries each one ships, which name their own type:
/// `qirex2048\1\Textures_1\Qirex_Fighter_Livery.gxt`, then `_Agility_`,
/// `_Speed_` and `_Prototype_` in order. Confirmed on two teams independently,
/// and corroborated by the front end's own locked-ship art
/// (`data/FE/NewImages/lockedships/locked_Feisar2048_speed.gxt` and its three
/// siblings) - which is the same four names from a different direction.
///
/// **Feisar spells the first one `Combat` and Qirex spells it `Fighter`**, on
/// the same slot; the game's own word for it is fighter. Confidence **90**: two
/// independent naming schemes on the disc agree on the set and the order, and
/// nothing has been watched running.
pub const SHIP_TYPES: [&str; 4] = ["fighter", "agility", "speed", "prototype"];

/// [`SHIP_TYPES`]' own labels, as string-table ids - **confirmed on the
/// disc**, `english/entries.xml`: `FE_SHIP_COMBAT` -> `"FIGHTER"`,
/// `FE_SHIP_AGILITY` -> `"AGILITY"`, `FE_SHIP_SPEED` -> `"SPEED"`,
/// `FE_SHIP_PROTO` -> `"PROTOTYPE"` - the same four words in the same order,
/// this title's own name for the axis rather than a label invented for the
/// front end's Team screen. Confidence 92, the disc's own string table.
pub const SHIP_TYPE_LABELS: [&str; 4] = [
    "FE_SHIP_COMBAT",
    "FE_SHIP_AGILITY",
    "FE_SHIP_SPEED",
    "FE_SHIP_PROTO",
];

/// The five native teams, spelled exactly as `Data\Plugins\teams\Definition.xml`
/// declares their `PI_Team` `location` - which is not [`SHIP_DIR`]'s own
/// lowercase folder names (`feisar2048` against `Feisar2048`). Both spellings
/// resolve against the manifest, which case-folds, the same way
/// [`oag_title::RaceDefaults::team`]'s own doc comment records for HD's
/// `assegai`/`Assegai`. Kept in the plugin's own case here because this is
/// matched against `crate::catalogue::teams`' output, which reads the
/// plugin.
pub const NATIVE_TEAMS: [&str; 5] = [
    "AG_Systems2048",
    "Auricom2048",
    "Feisar2048",
    "Piranha2048",
    "Qirex2048",
];

/// [`oag_title::RaceDefaults::team_variants`] for 2048's native roster - not
/// its HD-derived one, which carries none. See [`SHIP_TYPES`] and
/// [`NATIVE_TEAMS`].
pub const TEAM_VARIANTS: oag_title::TeamVariants = oag_title::TeamVariants {
    teams: &NATIVE_TEAMS,
    variants: &[
        oag_title::TeamVariant {
            suffix: "1",
            label: SHIP_TYPES[0],
        },
        oag_title::TeamVariant {
            suffix: "2",
            label: SHIP_TYPES[1],
        },
        oag_title::TeamVariant {
            suffix: "3",
            label: SHIP_TYPES[2],
        },
        oag_title::TeamVariant {
            suffix: "4",
            label: SHIP_TYPES[3],
        },
    ],
    join: oag_title::VariantJoin::Subdirectory,
    opponents_match_player_variant: false,
};

/// The twelve teams 2048 reships from Wipeout HD/Fury's own roster,
/// spelled exactly as `Data\Plugins\teams\Definition.xml` declares their
/// `PI_Team` `location` - which is the same spelling
/// [`oag_hd::race::TEAMS`](https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/race.rs)
/// carries, confirmed against 2048's own manifest rather than assumed from
/// the name. **Not fourteen** - an earlier doc comment on this file
/// overcounted before all twelve were confirmed one by one; `detonator`,
/// which sits alongside them under [`HD_SHIP_DIR`], is Detonator mode's own
/// craft, not a thirteenth team.
pub const GUEST_TEAMS: [&str; 12] = [
    "AG_Systems",
    "Assegai",
    "Auricom",
    "EGX",
    "Feisar",
    "Goteki",
    "Harimau",
    "Icaras",
    "Mirage",
    "Piranha",
    "Qirex",
    "Triakis",
];

/// [`oag_title::GuestRoster::variants`] for 2048's own copy of Wipeout
/// HD/Fury's roster - **duplicated rather than borrowed**: this crate does
/// not depend on `oag-hd`, so this is 2048's own measurement of the same
/// suffix scheme, not a reference to `oag_hd::race::TEAM_VARIANTS`. Confirmed
/// to resolve identically under [`HD_SHIP_DIR`]:
/// The team-variant check covers this title too.
pub const GUEST_TEAM_VARIANTS: oag_title::TeamVariants = oag_title::TeamVariants {
    teams: &GUEST_TEAMS,
    variants: &[
        oag_title::TeamVariant {
            suffix: "",
            label: "HD",
        },
        oag_title::TeamVariant {
            suffix: "_c1",
            label: "Fury Concept",
        },
        oag_title::TeamVariant {
            suffix: "_n1",
            label: "Fury Nitro",
        },
    ],
    join: oag_title::VariantJoin::Suffix,
    // An HD or Fury Campaign grid wears the player's variant: a Feisar Concept
    // pick fielded seven `_c1` rivals, a plain Feisar pick seven plain ones
    // (`docs/gameplay/2048-grid-field.md`).
    opponents_match_player_variant: true,
};

/// [`oag_title::RaceDefaults::guest_roster`] for this title: the twelve
/// HD-derived teams, under [`HD_SHIP_DIR`], on [`GUEST_TEAM_VARIANTS`]' own
/// terms.
pub const GUEST_ROSTER: oag_title::GuestRoster = oag_title::GuestRoster {
    dir: HD_SHIP_DIR,
    handling_dir: None,
    variants: &GUEST_TEAM_VARIANTS,
    zone_craft: HD_ZONE_CRAFT,
    // `docs/formats/2048-status.md`: 2048 reships HD/Fury's twelve teams under
    // a tree of its own. Spelled out rather than read from `oag-hd`, which a
    // title package does not depend on (a test pins it to `oag_hd::TITLE.name`).
    reships: "Wipeout HD",
    alongside_label: None,
    offer: oag_title::GuestOffer::WithAnAddOn,
    // The twelve author four classes (`oag-tables`' `speed_ladder_ground_truth`,
    // 2048's `hdships` tree, both regions): no `SUPERPHANTOM`.
    speed_classes: Some(oag_title::SpeedClasses::PULSE_LADDER),
    // Read live out of the original's racer records: an HD or Fury Campaign pick
    // fields HD-derived rivals only, and every campaign event that races a
    // native pick authors native craft (`docs/gameplay/2048-grid-field.md`).
    grid_split: Some(GRID_SPLIT),
    origin: oag_title::Origin::Measured,
};

/// 2048's [`oag_title::GridSplit`]. No authored grid fields a prototype, so the
/// draw never gives a native opponent `4` on its own.
pub const GRID_SPLIT: oag_title::GridSplit = oag_title::GridSplit {
    numbered_craft: &["1", "2", "3"],
    prototype_craft: Some("4"),
    origin: oag_title::Origin::Measured,
};

/// The circuit a race loads when the caller names none.
///
/// **Altima, the circuit 2048's own campaign opens on**, and the one whose
/// `WO Track` payload the version `0x107` control-point layout was recovered
/// against - 6 paths, 4 junctions, 2,029 control points, `encoded_len()`
/// landing on the payload length to the byte. See `docs/formats/track.md`.
///
/// Its drivable geometry is another matter: `track.rcsmodel` is 17.4 MiB of a
/// container this build cannot decode, so a race here comes up as the derived
/// ribbon rather than the authored surface, exactly as a Wipeout HD race does.
/// The per-stage colour grade a Zone race climbs, one copy per circuit.
///
/// **Per-circuit rather than title-wide**, and the reason
/// [`oag_title::ZoneCircuit::SameCircuit`] above reads the way it does: this
/// file sits beside the `track.vex` of whichever ordinary circuit the player
/// picked, which only makes sense if Zone runs on that circuit. All ten base
/// circuits ship a byte-identical 43,812-byte copy naming thirteen stages -
/// HD's fifteen with `Sub Venom`/`Venom` dropped - checked against the disc in
/// `effectsettings_ground_truth.rs`.
///
/// **The title-wide `ZoneMode2048default.effectSettings` this title's own
/// loader also reaches for does not exist on any of the three packages**, nor
/// do the four `ZoneEnvironmentHDFury\*` paths its DLC fallback names; see
/// `docs/formats/effectsettings.md`. So this is the only copy there is.
pub const ZONE_PALETTE: &str = "ZoneMode2048.effectSettings";

/// Where 2048 keeps its own circuits; the ported HD/Fury ones are under `DLC1`.
const OWN_CIRCUITS: &str = r"Data\art\published\environments\";

/// 2048's Detonator (the Fury pack): the same fourteen-stage law as HD's
/// (`FUN_8117e9c2`, `docs/ghidra/functions/ps3-hdfury-eu/detonator-mode.md`, "The same law
/// on 2048 and Omega"), the `0.7` camera its craft constructors write on mode `14`
/// (`docs/ghidra/functions/vita-2048-eu-v104/camera.md`), and the grade
/// `Environment_Load` picks: the circuit's own [`ZONE_PALETTE`] and, for HD's ported circuits
/// with no environment tree of their own, HD/Fury's Detonator table out of the v1.04 patch
/// (`data2.psarc`), the DLC3 revision on the four `zone_N`
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-environment-fallback.md`). The per-stage
/// textures are `.gxt` and ride with that fallback alone, as Zone's do ([`ZONE_FALLBACK`]): the
/// base package's `detonatorMode<n>` and the patch's `detonatorModeTrack<n>`.
pub const DETONATOR: &oag_title::Detonator = &oag_title::Detonator {
    own_circuits_under: Some(OWN_CIRCUITS),
    palette: Some(oag_title::ZonePalette::BesideCircuit(ZONE_PALETTE)),
    fallback_palette: Some(oag_title::ZonePalette::TitleWide {
        entry: "data/ZoneEnvironmentHDFury/DetonatorModeHDFury.effectSettings",
        zone_circuits: HD_ZONE_CIRCUITS,
        zone_circuit_entry: "data/ZoneEnvironmentHDFury/DetonatorModeHDFuryDLC3.effectSettings",
    }),
    stage_textures: None,
    fallback_stage_textures: Some(&oag_title::ZoneStageTextures {
        general: "data/Tex/detonatorMode",
        track: "data/Tex/detonatorModeTrack",
        extension: ".gxt",
        stages: 15,
        digits: 1,
        track_single_level: oag_title::Rule::UNREAD,
    }),
    cannon_lights: false,
    // `FUN_811e8650`, the EMP vtable's slot 5.
    emp_light: true,
    emp_borrows_repulsor: false,
    // The mine's animate function is unread (`detonator-mine-draw.md`, "Lineage").
    mine_spin: None,
    // The bomb's animate function is unread.
    bomb_spin: None,
    ammo_gauge: None,
    hull_charge: None,
    camera_scale: 0.7,
    hull_scale: None,
    layouts: Some(oag_title::DetonatorLayouts {
        pattern_file: r"Data\XML\DetonatorLayouts\PatternFile.xml",
        gameplay_values: r"Data\XML\DetonatorLayouts\GamePlayValues.xml",
        scoring: r"Data\XML\DetonatorScoring.xml",
    }),
    lap_rewards: oag_title::pre_race::Sourced::measured(true),
    craft: Some(DETONATOR_CRAFT),
    handling: Some(DETONATOR_HANDLING),
    objects: Some(DETONATOR_OBJECTS),
    // Both pad arms are HD's: a speed pad charges in place of its boost, a weapon pad charges
    // in place of its pickup (`docs/ghidra/functions/vita-2048-eu-v104/detonator-pads.md`).
    pads: oag_title::DetonatorPads {
        speed_pad_charges: oag_title::pre_race::Sourced::measured(true),
        weapon_pad_charges: oag_title::pre_race::Sourced::measured(true),
        replaces_circuit_pads: oag_title::pre_race::Sourced::measured(true),
        circuit_weapon_pad_key: None,
    },
    races_zone_circuit: false,
    // 2048's cue names are hashed and its Detonator speech bank is not located.
    voices: None,
    // Its skin binds `EmpCharge`/`EmpFull`; the executable has no `EmpReady` string
    // (`detonator-hud.md`, "2048: checked, differs").
    binds_emp_ready: oag_title::pre_race::Sourced::measured(false),
    // Its own skin authors the medals at `ImageX 720` on a 960x540 grid; that layout is left
    // undrawn (`detonator-hud.md`, "2048: checked, differs").
    shows_medals: oag_title::pre_race::Sourced::chosen(false),
    medal_rig: oag_title::pre_race::Sourced::chosen(None),
    // Its skin authors sixteen smaller widgets; its caller of them is not located
    // (`detonator-hud.md`, "The floating score").
    floats_score: oag_title::pre_race::Sourced::chosen(None),
};

/// 2048's Detonator object models. The archives ship each under both `Data\Weapons` (HD's own
/// names) and `Data\Weapons2048`, and the pad under `Data\New_Mode_Pads`. Detonator is mode
/// `0xe`, below the `0x17` at which the object loaders' helper switches to `Data\Weapons2048`,
/// so the executable takes `Data\Weapons`
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md`).
pub const DETONATOR_OBJECTS: oag_title::DetonatorObjects = oag_title::DetonatorObjects {
    mine: [
        r"Data\Weapons\mine_rita_football.vex",
        r"Data\Weapons\mine_rita_spikes.vex",
    ],
    mine_visualiser: Some(r"Data\Weapons\electric_visualiser.vex"),
    bomb: [
        r"Data\Weapons\detonator_bomb_final.vex",
        r"Data\Weapons\detonator_bomb_final_equalisers.vex",
        r"Data\Weapons\detonator_bomb_glowedges.vex",
    ],
    pad: r"Data\New_Mode_Pads\Detonator_Pad\Detonator_Pad.vex",
    cannon: [
        r"Data\Weapons\detonator_cannonbolt.vex",
        r"Data\Weapons\hd_muzzleflash_detonator.vex",
    ],
};

/// 2048's Detonator craft: `hdships\Detonator\Ship.vex` for every team, under the same
/// `zoneship_zone` key as HD's (`Ship_LoadModelSet`, mode `0xe`;
/// `docs/ghidra/functions/vita-2048-eu-v104/detonator-hull.md`, 80). No livery literal is known
/// for a team that authors none.
pub const DETONATOR_CRAFT: oag_title::DetonatorCraft = oag_title::DetonatorCraft {
    hull: oag_title::ZoneCraft::OwnShipAt {
        root: HD_SHIP_DIR,
        ship: "Detonator",
        livery_key: "zoneship_zone",
    },
    livery_fallback: None,
    engine_light: HD_ZONE_CRAFT,
    own_hull: &[],
};

/// 2048's Detonator handling: the loader (`0x810bfd54`) tests mode `0xe` first and the file is
/// byte-identical to HD's, so its unauthored values are **inherited from HD**.
pub const DETONATOR_HANDLING: oag_title::zone_handling::ZoneHandling =
    oag_title::zone_handling::ZoneHandling {
        entry: oag_title::pre_race::Sourced::measured(
            r"Data\art\published\hdships\Detonator\handlingstats.xml",
        ),
        landing_rebound: oag_title::pre_race::Sourced::inherited(0.0, "Wipeout HD"),
        rebound_jump_time: oag_title::pre_race::Sourced::inherited(2.0, "Wipeout HD"),
    };

/// HD's four Zone circuits as the DLC packs ship them, the ones `Environment_Load` matches by
/// the `Zone_1`..`Zone_4` substring and gives the `DLC3` table
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-environment-fallback.md`).
const HD_ZONE_CIRCUITS: &[&str] = &[
    "data/art/published/DLC1/environments/zone_1/track.vex",
    "data/art/published/DLC1/environments/zone_2/track.vex",
    "data/art/published/DLC1/environments/zone_3/track.vex",
    "data/art/published/DLC1/environments/zone_4/track.vex",
];

/// The wave a stage change runs on a native circuit, and the pulse between them.
///
/// `Zone_UpdateStage` (`0x81044cfc`) starts the radius `0x816c6bc4` at `0.5` and the speed
/// `0x8151c704` at `5`, then runs `r += v dt + 50 dt^2`, `v += 100 dt` until `5000`; the
/// colour weight is `min(r * 0.0002, 1)`. At one tick per step that is the per-frame advance
/// below. A pulse is the same growth when `zone / 5` steps with no wave running, faded by
/// `r = 1000` (confidence 88, `docs/rendering/2048-zone-growing.md`).
pub const ZONE_TRANSITION: &oag_title::ZoneTransition = &oag_title::ZoneTransition {
    start_radius: 0.5,
    start_speed: 5.0 / 60.0 + 50.0 / 3600.0,
    acceleration: 100.0 / 3600.0,
    radius_cap: 5_000.0,
    weight: oag_title::ZoneWeight::OfRadius(0.0002),
    pulse: Some(oag_title::ZonePulse {
        every_seconds: 5.0,
        fade_radius: 1_000.0,
        wave_cue: "ZONE_Wave",
        pulse_cue: "ZONE_Pulse",
        // Read, not timed: the original's front runs on the process clock, so its length
        // past a boot's first Zone race is not read, and ours runs the full 9.9 s from the
        // race's first tick (`docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`,
        // "The race start").
        opens_with_wave: true,
    }),
};

/// The thirteen textures a native circuit's wave front grows through, one per stage
/// (`0x81043b1c` loads them, wrapped; `docs/rendering/2048-zone-growing.md`).
pub const ZONE_GROWING_TEXTURES: &oag_title::ZoneStageTextures = &oag_title::ZoneStageTextures {
    general: "",
    track: "data/Tex/zone2048_GrowingTexture_",
    extension: ".gxt",
    stages: 13,
    digits: 2,
    track_single_level: oag_title::Rule::UNREAD,
};

/// What a Zone race takes on HD's ported circuits, which ship no `ZoneMode2048.effectSettings`:
/// HD/Fury's title-wide table out of the v1.04 patch (`data2.psarc`), the `DLC3` revision on the
/// four `zone_N`, and HD's two fifteen-entry texture sets as `.gxt`
/// (`data/Tex/zoneMode<n>.gxt`, `zoneModeTrack<n>.gxt`). The circuits' materials declare HD's
/// Zone variant (`zoneColourTint`, `zoneEffectInner`, `zoneTexInner`: 9,392 programs under
/// `DLC1/environments`, none outside it), so it is HD's surface law on them.
pub const ZONE_FALLBACK: &oag_title::ZoneFallback = &oag_title::ZoneFallback {
    palette: oag_title::ZonePalette::TitleWide {
        entry: "data/ZoneEnvironmentHDFury/ZoneModeHDFury.effectSettings",
        zone_circuits: HD_ZONE_CIRCUITS,
        zone_circuit_entry: "data/ZoneEnvironmentHDFury/ZoneModeHDFuryDLC3.effectSettings",
    },
    stage_textures: &oag_title::ZoneStageTextures {
        general: "data/Tex/zoneMode",
        track: "data/Tex/zoneModeTrack",
        extension: ".gxt",
        stages: 15,
        digits: 1,
        // Min and mag linear, mip filter off, and a point-filtered copy: read statically
        // for all fifteen and live on two boots (confidence 92).
        track_single_level: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
    },
    stages: FALLBACK_ZONE_STAGES,
    transition: Some(oag_hd::race::ZONE_TRANSITION),
    own_model_under: None,
    stage_sky: true,
    detonator_shares_billboards: true,
    composite: Some(oag_title::ZoneFallbackComposite {
        uv_scale: [1.005, 1.005],
        bloom_factor: 0.2,
        bloom_gate: 0.1,
        luminance: [0.3, 0.59, 0.11],
    }),
};

/// The ladder that steps HD's fifteen-stage table on HD's ported circuits: HD's own
/// fourteen-record zone-number table (`stage = 14 - i`), the thresholds the Zone HUD's class
/// name walks at `0x8151f434` byte for byte ([`crate::hud::ZONE_SPEED_CLASSES`]).
///
/// **Inherited from HD, with one frame behind it.** The seventeen-record [`ZONE_STAGES`]
/// would hold zone 5 on stage 2 (`Venom`, green); the original's frame on Vineta K at zone 5
/// (`68-zone-5.png`) draws stage 4's `Flash` colours (yellow-green scene, purple rims). Which
/// function writes the stage on these circuits is not read.
pub const FALLBACK_ZONE_STAGES: &oag_title::ZoneStages = &oag_title::ZoneStages {
    records: &[
        (75, "IG_HUD_SUPSON"),
        (60, "IG_HUD_MACH1"),
        (50, "IG_HUD_SUBSON"),
        (42, "IG_HUD_SUPZEN"),
        (35, "MSC_ZEN"),
        (27, "MSC_SPPHANTOM"),
        (20, "Phantom"),
        (16, "MSC_SPHANTOM"),
        (12, "Rapier"),
        (7, "MSC_SRAPIER"),
        (5, "Flash"),
        (3, "MSC_SFLASH"),
        (2, "Venom"),
        (0, "MSC_SVENOM"),
    ],
};

pub const DEFAULT_TRACK: &str = r"Data\art\published\environments\altima\track.vex";

/// The team whose `handlingstats.xml` a race uses by default.
///
/// **Feisar's speed craft, and this is the one default that deliberately does
/// *not* match the rest of the lineage.** Pulse, Pure and Wipeout HD all
/// default to Assegai so that a race is directly comparable with the PPSSPP
/// captures under `data/traces/`, every one of which was flown with it. There
/// is no 2048 capture to match, and Assegai on this title is a *ported* craft:
/// defaulting to it would mean a Wipeout 2048 race that flies a Wipeout HD
/// ship, which is the wrong first impression of what this title is.
///
/// Feisar because it is the lineage's starter team, and `3` because that is
/// the speed craft - see [`SHIP_TYPES`] for how the numbering was recovered.
pub const DEFAULT_TEAM: &str = r"feisar2048\3";

pub mod contact_cues;
mod emitter_ranges;
pub mod lineage;
mod ngp_cues;

/// The front end's sounds. The `nav*` names are what the executable posts for a
/// cursor move on its HD-lineage widgets: this bank holds no such cue, so the
/// original's move is silent. Ours plays [`oag_title::TouchCues::focus`] instead.
pub const FRONT_END_SOUNDS: oag_title::FrontEndSounds = oag_title::FrontEndSounds {
    hashed: Some(oag_title::SequenceTick::Vita),
    bank: r"Data\audio\sound\frontend.bnk",
    cues: oag_title::MenuCues {
        up: "navUp",
        down: "navDown",
        left: "navLeft",
        right: "navRight",
        // A `Touchlist`'s change: what every value row of this build is.
        step_left: "NGP_Change",
        step_right: "NGP_Change",
        // Our own menus have no counterpart; the cue of the same kind of action.
        accept: oag_title::StyledCue::same("newGUI_select"),
        decline: oag_title::StyledCue::same("newGUI_deny"),
        pause_accepts: false,
        touch: Some(&oag_title::TouchCues {
            // Chosen: a cue of the bank that nothing found in the executable posts
            // (`docs/ghidra/functions/vita-2048-eu-v104/menu-sounds.md`, "A focus move").
            focus: Some("NGP_Click"),
            select: "newGUI_select",
            confirm: "newGUI_confirm",
            deny: "newGUI_deny",
            step: "newGUI_move",
            change: "NGP_Change",
            profile_enter: "newGUI_trans01",
            reveal: "newGUI_trans03",
            objective: "newGUI_trans04",
            summary: "newGUI_trans05",
        }),
    },
    results: None,
    voices: None,
};

/// Where each race cue lives.
///
/// The weapon cues are 2048's own: `Weapons_NGP.bnk`, by the names `ngp_cues::WEAPON_CUES`
/// lists (`docs/formats/2048-audio.md`, "Weapon cues"); a weapon cue that table does not list
/// is silent, never read from HD's `weapons.bnk`. `hud` is that bank too (`Pad_General` and the
/// lock-on are in it; there is no `hud.bnk`).
///
/// The ship bank is still `shipHD.bnk`, HD's spelling, chosen: a `Ship_NGP.bnk` and a
/// `Ship_NGP_Zone.bnk` sit beside it and parse, but which cue a collision plays is unread, so
/// the move is not mechanical. A race reports every cue it cannot find.
///
/// [`oag_hd::race::SOUND_BANKS`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/race.rs
pub const SOUND_BANKS: &oag_title::SoundBanks = &oag_title::SoundBanks {
    // Straight, `docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`, "The level chain".
    group_mix: Some(oag_title::group_volume::GroupMix {
        config: r"Data\audio\sound\GlobalAudioConfig.xml",
        // `FUN_8115dc4c` (`group-volumes.md`, "Which state is active").
        critical: oag_title::group_volume::CriticalEnergy {
            from: 10.0,
            below: 20.0,
        },
    }),
    cue_level_law: oag_title::pre_race::Sourced::measured(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    hud: r"Data\audio\sound\Weapons_NGP.bnk",
    ship: r"Data\audio\sound\shipHD.bnk",
    ship_zone: r"Data\audio\sound\shipHD.bnk",
    weapons: r"Data\audio\sound\Weapons_NGP.bnk",
    speech: r"Data\audio\sound\speech.bnk",
    // `SoundManager_Construct` (`0x81262c5a`) loads it; its names are hashed (`SBlk` version 5).
    // The cues and their call sites: `docs/ghidra/functions/vita-2048-eu-v104/menu-sounds.md`.
    frontend: Some(FRONT_END_SOUNDS),
    // Measured by an archive census, not the executable's loader (the
    // handover thread's 60): the circuit bank is not beside the track, and
    // `Data\audio\sound\` holds `crowd_NGP.bnk` (label `crowd`) and
    // `generaltrack.bnk` (`gentrak`), the two shared labels the nodes spell
    // besides the circuit's own. `docs/formats/2048-audio.md`.
    track: oag_title::TrackBanks {
        shared: &[
            r"Data\audio\sound\crowd_NGP.bnk",
            r"Data\audio\sound\generaltrack.bnk",
        ],
        circuit: oag_title::CircuitBanks::Directories(&[r"Data\audio\sound", r"Data\audio\DLC1"]),
        origin: oag_title::Origin::Measured,
    },
    // The engine does not play out of `shipHD.bnk`. The five `<team>2048`
    // tables name their layers by cue index, and `Ship_NGP.bnk` is the only
    // bank where those indices bind looping waveforms; Zone's three tables
    // resolve the same way in `Ship_NGP_Zone.bnk`. The executable's loader
    // (`FUN_8121bce2`) names both banks and `FUN_81263f6c` builds the table
    // names. `docs/formats/2048-xfx.md`.
    crossfade: Some(oag_title::Crossfade {
        ship: r"Data\audio\sound\Ship_NGP.bnk",
        hd_ship: Some(r"Data\audio\sound\shipHD.bnk"),
        ship_zone: r"Data\audio\sound\Ship_NGP_Zone.bnk",
        zone_infix: Some("ZONE_"),
        speed_pad: Some(SPEED_PAD),
        zone_turbo: ZONE_TURBO,
        // `0x81175d12`, the event branch: after `Go_NGP`, on the Zone-family test.
        zone_event_go: Some("Ship_Gear_up_PirProto"),
        zone_gear_up: ZONE_GEAR_UP,
    }),
    wwise: None,
    vr: None,
    hashed_cues: Some(ngp_cues::WEAPON_CUES),
    hashed_contact_cues: Some(contact_cues::SHIP_CONTACT_CUES),
    air_brake: false,
    autopilot_list_tick: None,
    pause_holds_loops: false,
    pad_refused: None,
    weapon_copies: None,
    streamed_speech: Some(STREAMED_SPEECH),
    leach_attach: oag_title::LeachAttachEmitter::BeamMidpoint,
    emitter_ranges: Some(emitter_ranges::EMITTER_RANGES),
};

/// The zones `GameModeZoneRace_Update` changes speed class at, from its milestone table at
/// `0x81524efc` (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The Zone pair").
const ZONE_GEAR_UP: &[u16] = &[2, 9, 17, 33, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90];

/// The announcer lines an event race plays out of `Speech_NGP.bnk` (the speech slot `0x8121bce2`
/// fills for a non-Zone event), each a streamed ATRAC9 file in the team's voice
/// (`docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md`). The voice is cue variable 0, which
/// `WeaponPickup_DrawPerson_q` sets from the player's team.
pub const STREAMED_SPEECH: &oag_title::StreamedSpeech = &oag_title::StreamedSpeech {
    bank: r"Data\audio\sound\Speech_NGP.bnk",
    streams: r"Data\audio\sound\streams\atrac",
    fallback_language: "english",
    // 1.5 s and 5.0 s (`0x814c5ee4`).
    queue_ticks: [90, 300],
    cues: &[
        ("PICKUP_ROCKETS", "NGP_PICKUP_Rockets"),
        ("PICKUP_MISSILE", "NGP_PICKUP_Missile"),
        ("PICKUP_MINES", "NGP_PICKUP_Mines"),
        ("PICKUP_PLASMA", "NGP_PICKUP_Plasma"),
        ("PICKUP_CANNON", "NGP_PICKUP_Canon"),
        ("PICKUP_QUAKE", "NGP_PICKUP_Quake"),
        ("PICKUP_LEACHBEAM", "NGP_PICKUP_Leechbeam"),
        ("PICKUP_SHIELD", "NGP_PICKUP_Shield"),
        ("PICKUP_TURBO", "NGP_PICKUP_Turbo"),
        ("PICKUP_AUTOPILOT", "NGP_PICKUP_Autopilot"),
        ("PICKUP_BOMB", "NGP_PICKUP_Bomb"),
        // The race summary's verdict (`0x810cf5fe`).
        ("PASS_VOICE", "RACE_Pass"),
        ("ELITE_PASS_VOICE", "RACE_Elite_pass"),
        // The race's own lines (`race-voices.md`). `RACE_Lap_2` to `_4` are in the bank and no
        // string of the executable names them.
        ("PERFECT_LAP", "RACE_Perfect_lap"),
        ("NEW_LAP_REC", "RACE_New_lap_record"),
        ("FINAL_LAP_VOICE", "RACE_Final_lap"),
        ("RACE_COMPLETE_VOICE", "RACE_Race_complete"),
        ("PLACE_1_VOICE", "RACE_1st_place"),
        ("PLACE_2_VOICE", "RACE_2nd_place"),
        ("PLACE_3_VOICE", "RACE_3rd_place"),
        ("PLACE_4_VOICE", "RACE_4th_place"),
        ("PLACE_5_VOICE", "RACE_5th_place"),
        ("PLACE_6_VOICE", "RACE_6th_place"),
        ("PLACE_7_VOICE", "RACE_7th_place"),
        ("PLACE_8_VOICE", "RACE_8th_place"),
    ],
    voices: &[
        ("Feisar2048", 1),
        ("Qirex2048", 2),
        ("Piranha2048", 3),
        ("Auricom2048", 4),
        ("AG_Systems2048", 5),
    ],
    // `speech_zone_NGP.bnk` is the Zone event's speech slot; it holds no record line, so that
    // post is silent there.
    zone: Some(oag_title::StreamedZoneLines {
        bank: r"Data\audio\sound\speech_zone_NGP.bnk",
        cues: &[
            ("PERFECT_LAP", "RACE_Perfect_lap"),
            ("PASS_VOICE", "RACE_Pass"),
            ("ELITE_PASS_VOICE", "RACE_Elite_pass"),
        ],
    }),
};

/// What `0x81272bd4` (the perfect start) and `0x81272ee8` (a roll's payout and a fired Turbo)
/// post for the player in Zone in place of `NGP_Turbo`
/// (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`, "Zone's Turbo posts").
pub const ZONE_TURBO: &[(&str, u8)] = &[("ZONE_Pads", 100), ("ZONE_Land", 70)];

/// The speed pad's ship-bank posts: `0x8127296a` compares the player's team against the five
/// names and posts its `Pad_<team>` after `Pad_General`; Zone posts `ZONE_Pads` alone
/// (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`). `Pad_AGsystems` is in no bank the
/// disc ships, so an AG Systems craft hears `Pad_General` alone, as on the original.
pub const SPEED_PAD: oag_title::SpeedPadTeam = oag_title::SpeedPadTeam {
    teams: &[
        ("Feisar2048", "Pad_Feisar"),
        ("Qirex2048", "Pad_Qirex"),
        ("AG_Systems2048", "Pad_AGsystems"),
        ("Piranha2048", "Pad_Piranha"),
        ("Auricom2048", "Pad_Auricom"),
    ],
    zone: Some("ZONE_Pads"),
    proto: Some("FeisarProtoSpeedPad"),
};

/// The craft-body laws. The box mass, the wall point rate and the shield slot are read in this
/// title's executable (`docs/ghidra/functions/vita-2048-eu-v104/craft-laws.md`); the steering
/// ramp is Pulse's; the rest is HD's, inherited via Omega.
pub const CRAFT_LAWS: oag_title::craft_laws::CraftLaws = oag_title::craft_laws::CraftLaws {
    // Both ship constructors pass `1.0` to the box builder (`0x811b975e`, `0x811c8a7c`).
    inertia_mass: oag_title::pre_race::Sourced::measured(1.0),
    steer_ramp_clamped: oag_title::pre_race::Sourced::inherited(false, "Pulse"),
    // HD's in-air `weight_distribution` torque, inherited via Omega: held off until HD's was
    // re-measured under player input (2026-10-20, `docs/physics/airborne-ground-truth.md`), then
    // switched to the original's by the maintainer's decision. 2048's own pitch update is unread.
    air_pitch_bias: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    pitch_gate: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    // HD has none (`docs/ghidra/functions/ps3-hdfury-eu/craft-flags.md`), and 2048 v1.04 has no
    // store that sets `craft+0x264 & 0x200` either. Open: 2048 also overrides the controls under
    // `0x800` (`0x811cfb2c`), which `FUN_812bda96` sets for a reason unread (same page).
    eliminator_wrong_way_kill: oag_title::pre_race::Sourced::inherited(false, "Wipeout HD"),
    sideshift_grid_gate: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    turbo_running_laws: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    class_gravity_on_flight: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    inertia_rotates: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    engine_output_double: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    drag_ground: oag_title::pre_race::Sourced::inherited(-0.005, "Wipeout HD"),
    bank_to_yaw: oag_title::pre_race::Sourced::inherited(30.0, "Pulse"),
    // Zone's hover is not read on this title: Wipeout HD's `30`.
    // The damage-off arm of the craft update: `max(shield + 10 * dt, 20)`.
    damage_off_recovery: oag_title::pre_race::Sourced::measured(
        oag_title::craft_laws::DamageOffRecovery {
            per_second: 10.0,
            floor: 20.0,
        },
    ),
    bank_to_yaw_zone: oag_title::pre_race::Sourced::inherited(30.0, "Wipeout HD"),
    // `Body_ResolveContact` (`0x811d3eaa`): the separating gate and the `5 * clamp(.., -20, 20)`
    // yaw torque, as HD's.
    wall_one_sided: oag_title::pre_race::Sourced::measured(true),
    wall_steer_away: oag_title::pre_race::Sourced::measured(true),
    // The wall resolver crosses the lever arm with the stored body-local rate unrotated
    // (`0x811d3eaa`), where the craft-craft resolver rotates it to world first (`0x811d38f6`).
    wall_point_rate_body_local: oag_title::pre_race::Sourced::measured(true),
    pending_impulse_on_side: oag_title::pre_race::Sourced::chosen(false),
    body_linear_damping: oag_title::pre_race::Sourced::inherited(0.01, "Wipeout HD"),
    body_angular_damping: oag_title::pre_race::Sourced::inherited(0.01, "Wipeout HD"),
    // `Physics_StepWorld` (`0x811d41c4`) calls the integrator (`0x811d2742`) once per body at
    // `0x811d4242`, and it has no loop: one Euler step, as HD's. Confidence 84.
    integrator_steps: oag_title::pre_race::Sourced::measured(1),
    // The pair resolver (`0x811d38f6`): the file's `shipShipCofR` as `e`, each impulse at the
    // contact point and the `immovability` weights, term for term Omega's; its broadphase
    // (`0x81191292`) lists a pair once
    // (`docs/ghidra/functions/vita-2048-eu-v104/craft-pair-contact.md`).
    update: oag_title::craft_laws::UpdateLaws {
        pair_restitution_from_file: oag_title::pre_race::Sourced::measured(true),
        pair_spins: oag_title::pre_race::Sourced::measured(true),
        pair_immovability: oag_title::pre_race::Sourced::measured(true),
        pair_from_both_sides: oag_title::pre_race::Sourced::measured(false),
        ..oag_title::craft_laws::UpdateLaws::PULSE
    },
    cage_from_track_header: oag_title::pre_race::Sourced::inherited(false, "Wipeout HD"),
    // Not read: the view matrix is Pulse's orthonormal look-at until measured.
    chase_view_sheared: oag_title::pre_race::Sourced::inherited(false, "Pulse"),
    // `Ship_SetShield` (`0x811bb524`) clamps to `stats + 0x98 + level * 4`; a campaign event's
    // level is `1`, the Medium slot (`docs/formats/handling-stats.md`, "Which difficulty picks
    // the shield slot").
    shield_by_skill: oag_title::pre_race::Sourced::measured(true),
    code_pitch: None,
    code_sideshift: None,
    code_start_boost: None,
    // `FUN_811c082a` runs HD's two lean filters on the four `<Tilt>` gains: the hull's at 10,
    // the cockpit's at 6 with the sideshift's `0.5` (`docs/formats/2048-xfx.md`, "The steer lean").
    tilt_steer_lean: Some(oag_title::pre_race::Sourced::measured(10.0)),
    cockpit_lean_tilt: Some(oag_title::pre_race::Sourced::measured(0.5)),
    tilt_camera_lean: Some(oag_title::pre_race::Sourced::measured(
        oag_title::craft_laws::TiltCameraLean {
            smooth_rate: 6.0,
            sideshift_offset: 0.5,
        },
    )),
};

#[cfg(test)]
mod zone_stage_tests {
    use super::{ZONE_GEAR_UP, ZONE_STAGES};

    /// The class changes the Zone mode makes are the ones its stage ladder steps at.
    #[test]
    fn the_zone_gear_ups_are_the_stage_boundaries() {
        let mut boundaries: Vec<u16> = ZONE_STAGES
            .records
            .iter()
            .map(|&(zone, _)| zone)
            .filter(|&zone| zone != 0 && zone != 9999)
            .collect();
        boundaries.sort_unstable();
        assert_eq!(ZONE_GEAR_UP, boundaries);
    }

    /// The table as the executable stores it: seventeen records, the first a
    /// sentinel, the last matching zone `0` so the walk can never fall off the
    /// end during a real race.
    #[test]
    fn the_table_is_the_seventeen_records_the_executable_holds() {
        assert_eq!(ZONE_STAGES.records.len(), 17);
        assert_eq!(ZONE_STAGES.records[0], (9999, "MX_CLASS"));
        assert_eq!(
            ZONE_STAGES.records[1].1, "MX_CLASS",
            "record 0 is a sentinel"
        );
        assert_eq!(ZONE_STAGES.records[16], (0, "D_CLASS"));
        // Sixteen distinct names across seventeen records.
        let mut names: Vec<_> = ZONE_STAGES.records.iter().map(|r| r.1).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 16);
    }

    /// Strictly descending below the sentinel, which is what makes
    /// "first record the zone has reached" well defined.
    #[test]
    fn the_thresholds_descend() {
        for pair in ZONE_STAGES.records.windows(2) {
            assert!(pair[0].0 > pair[1].0, "{pair:?} is not descending");
        }
    }

    /// `0x11 - i`, read off `Hud_UpdateZoneSpeedClassWidget` at `0x81197d6c`.
    #[test]
    fn a_zone_maps_to_its_records_index_counted_from_the_bottom() {
        assert_eq!(ZONE_STAGES.stage_for(0), Some(1));
        assert_eq!(ZONE_STAGES.stage_for(1), Some(1));
        assert_eq!(ZONE_STAGES.stage_for(2), Some(2));
        assert_eq!(ZONE_STAGES.stage_for(8), Some(2));
        assert_eq!(ZONE_STAGES.stage_for(9), Some(3));
        assert_eq!(ZONE_STAGES.stage_for(17), Some(4));
        assert_eq!(ZONE_STAGES.stage_for(33), Some(5));
        assert_eq!(ZONE_STAGES.stage_for(40), Some(6));
        assert_eq!(ZONE_STAGES.stage_for(70), Some(12));
        assert_eq!(ZONE_STAGES.stage_for(90), Some(16));
        // The sentinel is reachable only by a zone number no run reaches.
        assert_eq!(ZONE_STAGES.stage_for(9999), Some(17));
    }

    /// The class name and the stage come off the same record, so a report
    /// naming one cannot disagree with the picture drawn from the other.
    #[test]
    fn the_class_name_comes_off_the_same_record_as_the_stage() {
        assert_eq!(ZONE_STAGES.class_for(0), Some("D_CLASS"));
        assert_eq!(ZONE_STAGES.class_for(2), Some("C_CLASS"));
        assert_eq!(ZONE_STAGES.class_for(17), Some("A_CLASS"));
        assert_eq!(ZONE_STAGES.class_for(33), Some("AP_CLASS"));
        assert_eq!(ZONE_STAGES.class_for(40), Some("M1_CLASS"));
    }

    /// **The escalation is every few zones, not every zone** - the half of the
    /// play-based lead this session started from that the numbers corroborate.
    /// The other half ("especially the named ones") they do not: every band
    /// boundary is one class step, alternating `Sub`/named all the way up, with
    /// nothing skipped and nothing singled out.
    #[test]
    fn a_class_holds_for_a_band_of_zones() {
        let boundaries: Vec<u16> = (0..=90u16)
            .filter(|&zone| {
                zone == 0 || ZONE_STAGES.stage_for(zone) != ZONE_STAGES.stage_for(zone - 1)
            })
            .collect();
        assert_eq!(
            boundaries,
            vec![0, 2, 9, 17, 33, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90],
        );
    }
}

#[cfg(test)]
mod effect_dir_tests {
    #[test]
    fn this_title_reads_its_own_particle_directory_not_the_shared_one() {
        assert_eq!(super::DEFAULTS.effect_dir, r"Data\Particles2048");
        assert_ne!(super::DEFAULTS.effect_dir, oag_title::race::EFFECT_DIR);
    }
}

/// Where 2048's original opponent differs from Pulse's, read off the v1.04
/// `eboot.elf` (`docs/ghidra/functions/vita-2048-eu-v104/ai-controls.md`):
/// HD's driver, whose four branches it keeps, plus four of its own that a
/// 2048 event's mode switches on.
///
/// Its thrust law was reproduced live on Vita3K, 528 samples at skill `1.0`
/// and `3.0` on "2048 - Event 4"; the every-tick flag and the ring rate were
/// read live on all eight drivers. The search coin and the preferred-lane
/// rule rest on the instructions.
pub const ORIGINAL_DRIVER: oag_title::original_driver::OriginalDriver =
    oag_title::original_driver::OriginalDriver {
        // `75.0` built at `0x81199f90`, the finished branch of `0x81199dc8`.
        finished_spread: oag_title::pre_race::Sourced::measured(75.0),
        // `0x811995d6..0x811995f8`: `8 - place` into the slot, start and end.
        finished_wander_to_place: oag_title::pre_race::Sourced::measured(true),
        // `FUN_8100193c` (modes `8`/`0x14`, or a game mode flagged `1`/`4`)
        // skips the `WhenBehind` subtraction (`0x8119a1dc`).
        eliminator_drops_when_behind: oag_title::pre_race::Sourced::measured(true),
        // `0x8119fa02` increments `mgr+0xa8`, then flags that racer.
        round_robin_pre_increment: oag_title::pre_race::Sourced::measured(true),
        // `Ai_Construct` still compares the circuit record's path with
        // `05_Track`/`20_Track`, which a 2048 circuit's path never equals.
        halved_lookahead: &[],
        // `driver+0x98` is `GameMode_IsHdLineage()`, clear in every 2048
        // event: `AI_UpdateCraft` flags the racer every tick. 2048 ticks at
        // 30 fps and this engine at 60 Hz, so the per-call terms (the score
        // smoothing, the `1/400` and `1/200` draws, the push decay) run at
        // twice the original's rate a second: that mapping is chosen, not
        // measured. The thrust law keeps no state between calls.
        every_tick: oag_title::pre_race::Sourced::measured(true),
        // `FUN_8119853c`: the ring rate from `m_aiPadTrackingSkill` and
        // `m_aiWeaponAvoidanceSkill`; `0.00165` read live.
        event_ring_rate: oag_title::pre_race::Sourced::measured(true),
        // `Ai_PlanLane`, `0x8119d53a`: the search order by `driver+0xc8`.
        coin_ordered_search: oag_title::pre_race::Sourced::measured(true),
        // `Ai_PlanLane`, `0x8119dcc4`.
        preferred_follows_choice: oag_title::pre_race::Sourced::measured(true),
        event_ai: Some(EVENT_AI_DEFAULTS),
        tables: oag_title::original_driver::AiTables::PerClassFiles,
        // 2048's driver is HD's here; Pulse's rail and
        // pitch, as before: neither was compared for Pure's two differences.
        rail_turns_velocity: oag_title::pre_race::Sourced::chosen(true),
        pitch_fade: None,
    };

/// What a 2048 event's opponents read where `SP.xml` leaves a field empty:
/// `GameModeBase`'s constructor defaults (`FUN_812afd9e`): `m_skillScale`
/// `2.0` (`+0x1a8`), both AI skills `1.0` (`+0x1f4`/`+0x1f8`), and the level
/// `GameModeBase_Apply` (`0x812b0d52`) copies to `g_GameState+0xe0` from
/// `event+0x1a4`, `1`, a field no event authors. All four read live on
/// "2048 - Event 4", whose `SP.xml` row authors only the skill (`1`).
pub const EVENT_AI_DEFAULTS: oag_title::original_driver::EventAi =
    oag_title::original_driver::EventAi {
        skill_scale: 2.0,
        pad_tracking: 1.0,
        weapon_avoidance: 1.0,
        level: 1,
    };

/// The five native teams ([`NATIVE_TEAMS`]) and the twelve HD-derived ones ([`GUEST_TEAMS`]).
/// **`Feisar2048` and its four siblings share the identity of `Feisar` and
/// the rest** (maintainer, 2026-10-16): the same team under a 2048-era id
/// (`docs/architecture/persistence.md`).
pub const TEAM_IDENTITIES: oag_title::team::Roster = &[
    oag_title::team::team("AG_Systems2048", "ag_systems"),
    oag_title::team::team("Auricom2048", "auricom"),
    oag_title::team::team("Feisar2048", "feisar"),
    oag_title::team::team("Piranha2048", "piranha"),
    oag_title::team::team("Qirex2048", "qirex"),
    oag_title::team::team("AG_Systems", "ag_systems"),
    oag_title::team::team("Assegai", "assegai"),
    oag_title::team::team("Auricom", "auricom"),
    oag_title::team::team("EGX", "egx"),
    oag_title::team::team("Feisar", "feisar"),
    oag_title::team::team("Goteki", "goteki"),
    oag_title::team::team("Harimau", "harimau"),
    oag_title::team::team("Icaras", "icaras"),
    oag_title::team::team("Mirage", "mirage"),
    oag_title::team::team("Piranha", "piranha"),
    oag_title::team::team("Qirex", "qirex"),
    oag_title::team::team("Triakis", "triakis"),
];

#[cfg(test)]
mod event_ai_tests {
    #[test]
    fn the_driver_carries_the_constructors_event_defaults() {
        let ai = super::ORIGINAL_DRIVER
            .event_ai
            .expect("2048 events author AI");
        assert_eq!(
            (
                ai.skill_scale,
                ai.pad_tracking,
                ai.weapon_avoidance,
                ai.level
            ),
            (2.0, 1.0, 1.0, 1)
        );
    }
}

#[cfg(test)]
mod team_identity_tests {
    use oag_title::team::identity_of;

    #[test]
    fn the_2048_ids_share_their_base_teams_identity() {
        for (id, base) in [
            ("Feisar2048", "feisar"),
            ("Qirex2048", "qirex"),
            ("Piranha2048", "piranha"),
            ("AG_Systems2048", "ag_systems"),
            ("Auricom2048", "auricom"),
        ] {
            assert_eq!(identity_of(super::TEAM_IDENTITIES, id), base);
        }
    }
}

/// The start-of-race voice. A named mode (the race box, free play) plays `ready`, `HBEAT` and `go` from
/// the speech bank, a campaign event plays `321_NGP` and `Go_NGP` from `Weapons_NGP.bnk`: the
/// original picks on the mode id, read statically (confidence 80,
/// `docs/ghidra/functions/vita-2048-eu-v104/countdown-voice.md`). The 240 Hz tick is read from the
/// executable (85). **The 180 tick spacing and the thrust gate are Pulse's, lent: chosen, not
/// measured**, so `origin` is `Chosen`. Both banks resolve by hash, to the cue the name table's
/// `+0xc` field names (not its bucket), as the original's lookup returns it.
pub const COUNTDOWN_VOICE: &oag_title::CountdownVoice = &oag_title::CountdownVoice {
    eliminator_bank: r"Data\audio\sound\speech.bnk",
    zone_bank: ZONE_ANNOUNCER.bank,
    zone_streams: Some(LINE_STREAMS),
    origin: oag_title::Origin::Chosen,
    tick: oag_title::SequenceTick::Vita,
    hashed: true,
    event: Some(oag_title::CountdownEvent {
        bank: r"Data\audio\sound\Weapons_NGP.bnk",
        // `321_NGP` is cue 70: three groups of beeps on delays 125, 205 and 205 ticks, a centre voice
        // and a pair at 90 and 270 degrees (hard right on the pan law's rear edge, hard left).
        ready: oag_title::StartCue::Plays("321_NGP"),
        // `Go_NGP` is cue 68: one pair at 90 and 270 degrees keyed 100 ticks in.
        go: oag_title::StartCue::Plays("Go_NGP"),
    }),
    event_every_mode: false,
    beat: Some("HBEAT"),
};

/// 2048's grid hover: Omega's, which is HD's ([`oag_title::launch_hover::LaunchHover`]).
///
/// Inherited, not read on 2048's own Vita executable: 2048 and Omega share the `Backend/...`
/// source tree and Omega's craft update carries HD's grid clamp field for field.
pub const LAUNCH_HOVER: oag_title::launch_hover::LaunchHover =
    oag_title::launch_hover::LaunchHover {
        grid_cap: oag_title::pre_race::Sourced::chosen(3.03825),
        release_rate: oag_title::pre_race::Sourced::inherited(1.0, "Wipeout Omega Collection"),
        in_zone: oag_title::pre_race::Sourced::inherited(false, "Wipeout Omega Collection"),
    };

#[cfg(test)]
mod launch_hover_tests {
    /// 2048 holds its grid craft low through Omega's inherited law, and says whose it is.
    #[test]
    fn the_title_carries_omegas_grid_hover() {
        let hover = crate::TITLE.race.launch_hover.expect("2048's grid hover");
        assert_eq!(hover.grid_cap.value, 3.03825);
        assert_eq!(
            hover.release_rate.origin,
            oag_title::Origin::InheritedFrom("Wipeout Omega Collection")
        );
    }
}

/// The sun lens flare (`LensFlare_Construct` `0x8127db28`, `LensFlare_Draw` `0x8127ebde`):
/// the visible fraction of a primitive of size 120 at `camera + 2000 d`, smoothed per frame
/// (`docs/ghidra/functions/vita-2048-eu-v104/lens-flare.md`). The H ray flag is read; the five
/// keys Omega adds are not this executable's.
pub const SUN_FLARE: oag_title::sun_flare::SunFlare = oag_title::sun_flare::SunFlare {
    atlas: "/data/tex/lensflare/lensflarecomponents_256x256.gxt",
    rays: "/data/tex/lensflare/lensflarecomponents_rays.gxt",
    h_ray: "/data/tex/lensflare/lensflarecomponent_ray2.gxt",
    occlusion: oag_title::sun_flare::Occlusion::Query {
        distance: 2000.0,
        size: 120.0,
    },
    authored_scale: false,
    reads_h_ray: true,
    origin: oag_title::Origin::Measured,
};

/// 2048's Zone Battle: the same `DuelStats.xml` (byte-identical to HD's) and the same laws on the
/// same offsets, except that the player's boost stage wraps to 1 (`0x81181872`;
/// `docs/ghidra/functions/vita-2048-eu-v104/zone-battle-rules.md`). The handling file and the
/// barrier models are the HD-lineage ones 2048 ships under its own directories; that its loader
/// takes the `Zone Battle` file on mode `0xd` is inherited from HD (the three-way test reads the
/// same at `0x810bfd54`).
pub const ZONE_BATTLE: &oag_title::zone_battle::ZoneBattle = &oag_title::zone_battle::ZoneBattle {
    duel_stats: r"Data\XML\DuelStats.xml",
    handling: Some(oag_title::zone_handling::ZoneHandling {
        entry: oag_title::pre_race::Sourced::measured(
            r"Data\art\published\hdships\Zone Battle\handlingstats.xml",
        ),
        landing_rebound: DETONATOR_HANDLING.landing_rebound,
        rebound_jump_time: DETONATOR_HANDLING.rebound_jump_time,
    }),
    barrier_models: [
        r"Data\Weapons\LightBarrier_New.vex",
        r"Data\Weapons\LightBarrier_New_Shockwave.vex",
    ],
    stage_wrap_to: 1,
    hull_variant: "_n1",
    default_target: 30,
    target_slider: None,
    target_range: None,
};
