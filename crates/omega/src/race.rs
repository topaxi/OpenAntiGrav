//! Where a race looks for its craft and circuit, and which of that is measured.
//!
//! **A race starts on this title's own data**, given archives that were
//! extracted whole - see `docs/formats/omega-status.md`'s "Racing". Nothing
//! here is machinery of its own; every reader was already in the workspace and
//! Omega needed a change to the *shape* it accepts, not a new format:
//!
//! - the circuit is a version-6 little-endian `track.vex` whose `WO Track` node
//!   [`oag_vex::track`] reads unmodified (`tech_de_ra`: 2 paths, 2 junctions,
//!   835 points, and `encoded_len` equals the payload's length to the byte);
//! - its collision is a `track_col.col` in 2048's container with a 19-byte
//!   k-d node in place of 24 ([`oag_vex::kdcol::NodeLayout::Packed`]);
//! - its geometry is a `track.final.rcsmodel` (the `.final` infix is Omega's;
//!   `oag_mesh::mesh::rcs::siblings::Spelling::Cooked`) in 2048's `.rcsmodel`
//!   container with 64-bit pointers, whose materials name `.gnf` textures;
//! - a craft is `hdships\<team>\Ship.vex` beside `ship.rcsmodel` and
//!   `handlingstats.xml`, the same three files 2048's HD-derived roster has.
//!
//! **What this module still does not know**, and fills with an honest
//! "unmeasured" (`None`, or a variant that names no path) rather than a
//! guess: Zone mode, the boost plume, the speed classes, and the announcer.
//! Racing is not *complete* on this title - see the report in
//! `omega-status.md` for what is drawn and what is not.

/// The HD-derived ship directory, lowercase, confirmed by direct listing on
/// `data00.psarc` (`Data/art/published/hdships/ag_systems/...`). 2048's own
/// scheme for its HD-derived roster, not HD's `Data\Ships`.
pub const SHIP_DIR: &str = r"Data\art\published\hdships";

/// The directory under [`SHIP_DIR`] Zone mode's one hull sits in.
pub const ZONE_SHIP: &str = "Zone";

/// Race defaults: two chosen entries, the directories, and unmeasured
/// placeholders where nothing has been read.
pub const DEFAULTS: &oag_title::RaceDefaults = &oag_title::RaceDefaults {
    // **Chosen, not measured.** `tech_de_ra` is a real circuit whose `WO Track`
    // reads, whose collision decodes and whose geometry draws (all measured);
    // that it is *this* title's default is not - no menu order or track
    // plugin definition was read to say which circuit is "first". It was
    // picked because it is the value this constant already held, and
    // `--track` names any other of the 22.
    track: r"Data\environments\tech_de_ra\track.vex",
    // **Chosen, not measured.** `ag_systems` is a real team whose `Ship.vex`,
    // `ship.rcsmodel` and `handlingstats.xml` all read (the last as team "AG
    // Systems", class `venom`); which team this title defaults to is not
    // something any table read here says. (An earlier revision of this
    // comment recorded "no `.rcsmodel`/handling file located" - that was a
    // listing of an extraction with most entries missing from its manifest,
    // see `omega-status.md`.)
    team: "ag_systems",
    // **2048's ship-directory scheme, not HD's `Data\Ships\<Team>\`** -
    // confirmed by direct listing: Omega's HD-derived roster lives at
    // `Data\art\published\hdships\<Team>\`, lowercase ids, the same
    // directory 2048's own `oag_title::race::SHIP_DIR` names for its
    // HD-derived craft (`crates/2048/src/lib.rs`'s module doc, "The asset
    // tree is Wipeout HD's, and the ship directory is not"). New finding for
    // Omega, not carried from `omega-frontend.md`, which never opened this
    // tree. **Not [`oag_title::race::SHIP_DIR`]** - that constant is
    // `Data\Ships`, the path Pulse/Pure/HD share and Omega does not.
    ship_dir: SHIP_DIR,
    ship_hull: "Ship",
    // **Measured.** `hdships\ag_systems\handlingstats.xml` is there and
    // `oag_tables::handling` reads it unmodified, so the handling file sits
    // beside the hull, as it does for every title but 2048's native roster.
    handling_dir: SHIP_DIR,
    // **Omega ships `Data/particles` (the HD-era set) and `Data/particles2048`
    // and picks one at runtime** - `Data/Particles/%s` when the u32 at
    // `0x01f99bc0` is 1, `Data/Particles2048/%s` otherwise
    // (`docs/ghidra/functions/ps4-omega-eu/particle-paths.md`, measured). That
    // flag is set by a launch-argument handler and by the level-select routine
    // from a per-entry byte at `+0x24d`; **which circuit sets it was not
    // read.** **Chosen, not measured:** `environments2048\*` circuits take
    // the 2048 set and the HD-heritage `environments\*` ones (and Zone) the
    // `Data\particles` set, which is the era each circuit's own directory
    // already names.
    effect_dir: r"Data\particles",
    effect_dir_by_circuit: &[(ENVIRONMENTS_2048, r"Data\particles2048")],
    hull_by_track_type: &[],
    circuit_kinds: &["Race"],
    circuit_lineages: LINEAGES,
    class_rules: CLASS_RULES,
    class_names: CLASS_NAMES,
    // **Zero-fabrication placeholder, not a finding.** `SameCircuit` is the
    // one `ZoneCircuit` variant that names no path at all - 2048's own shape,
    // picked here only because it requires inventing nothing. Omega's Zone
    // mode has not been read; this is not a claim that it works like 2048's.
    zone: oag_title::ZoneCircuit::SameCircuit,
    // `hdships\Zone\Ship.vex` for every HD-era craft in Zone mode: the ship-model
    // loader's mode-6 case (`FUN_01301ba0`, confidence 80,
    // `docs/ghidra/functions/ps4-omega-eu/zone-craft.md`) names it without
    // reading the craft. The player's pick selects a livery on it.
    zone_craft: ZONE_CRAFT,
    // Not measured: Omega's `Team Selection` (HD's) was not read in Zone, so Pulse's rule.
    zone_team_step: oag_title::ZoneTeamStep::Offered,
    // Not searched for: `None` is silence, not a finding.
    boost: None,
    sounds: SOUND_BANKS,
    zone_announcer: None,
    eliminator_skin: None,
    opponent_paint: None,
    player_skins: None,
    // Omega's own start events, Pulse's spacing lent; the `Go` cue event also times the song's
    // start (`now_playing_ground_truth`).
    countdown_voice: Some(COUNTDOWN_VOICE),
    // Read in Omega's own Zone update (`0x012b3400`): `hud+0x189` cleared in phases 0 and 1,
    // set in phase 2 (`docs/ghidra/functions/ps3-hdfury-eu/hud-start-gate.md`, "Omega and 2048").
    // The HUD keeps drawing while looking back, swapped to its look-back layer
    // (`oag_hud::reverse_view`; `docs/ghidra/functions/psp-pulse-usa/look-back.md`, "Other titles").
    look_back_hides_hud: oag_title::pre_race::Sourced::measured(false),
    // No rise, the chase rigs' speed term, the own flame and burst hidden
    // (`docs/ghidra/functions/psp-pulse-usa/look-back.md`, "The rig's per-title terms").
    look_back_rig: oag_title::look_back::LookBackRig {
        hides_absorb: oag_title::pre_race::Sourced::inherited(true, "HD"),
        ..oag_title::look_back::LookBackRig::HD_FAMILY
    },
    hud_waits_for_go: oag_title::pre_race::Sourced::measured(&["zone"]),
    // The same grid clamp as HD's, read in Omega's own craft update; see `LAUNCH_HOVER`.
    launch_hover: Some(&LAUNCH_HOVER),
    hover_rig: Some(&HOVER_RIG),
    zone_hover_rig: Some(&ZONE_HOVER_RIG),
    later_collider_wins_tie: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    // The blend's sixth is `0x3e2aaaab` (`docs/ghidra/functions/ps4-omega-eu/grid-layout.md`).
    exact_record_scale: true,
    grid_drop: Some(oag_title::race::GridDrop {
        rise: 2.0,
        reach: 20.0,
        clearance: Some(2.2),
    }),
    free_lap_turbo: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    // Unread: whether this title's Zone reads a Zone file, and which (`hover-four-point.md`).
    zone_handling: None,
    craft_laws: Some(&CRAFT_LAWS),
    // Omega carries HD's engine; its ship update was not located, so HD's shake is inherited.
    hull_shake: Some(oag_title::pre_race::Sourced::inherited(
        oag_title::hull_shake::HullShake::HD,
        "Wipeout HD",
    )),
    autopilot_engine: oag_title::autopilot_engine::MEASURED,
    opponent_autopilot: oag_title::opponent_autopilot::BY_CLASS_AND_DIFFICULTY,
    original_opponent: true,
    original_driver: Some(&ORIGINAL_DRIVER),
    ambient_skill_from_circuit: oag_title::Rule::UNREAD,
    zone_class_announcer: None,
    zone_palette: None,
    zone_stages: None,
    zone_transition: None,
    zone_frame: None,
    zoom_ring: None,
    borrows_zoom_ring: false,
    // `FE_GHOST`, the list on the Time Trial and Speed Lap pause screens (`crate::pause_menu`), is
    // the ghost ship's visibility, as on HD; no other of the three options is authored here.
    game_options: oag_title::race::GameOptions {
        ship_visible: true,
        auto_load: false,
        multiplayer_tags: false,
    },
    zone_stage_textures: None,
    zone_fallback: Some(ZONE_FALLBACK),
    zone_sky: None,
    // The same stage law as HD's and 2048's (`FUN_012a0fc0`), graded the way Zone is: the loader
    // fork is the circuit path's, not the mode's (`FUN_0162a390`), so HD-lineage circuits take
    // HD/Fury's Detonator pair and its `detonatorModeTrack<n>.gnf`, and the `Environments2048`
    // ones, whose primary-branch table is unwired, stay held back
    // (`docs/ghidra/functions/ps3-hdfury-eu/detonator-look.md`, "Cross-title"). The camera scale
    // is HD's, **inherited from HD**: Omega's craft constructor was not read for it.
    pad_donor: Some(r"Data\environments2048\altima\track.vex"),
    zone_battle: Some(ZONE_BATTLE),
    detonator: Some(&oag_title::Detonator {
        own_circuits_under: Some(LINEAGES[0].prefix),
        palette: None,
        fallback_palette: Some(oag_title::ZonePalette::TitleWide {
            entry: "Data/zoneenvironmenthdfury/DetonatorModeHDFury.effectSettings",
            zone_circuits: HD_ZONE_CIRCUITS,
            zone_circuit_entry: "Data/zoneenvironmenthdfury/DetonatorModeHDFuryDLC3.effectSettings",
        }),
        // Omega ships no `detonatorMode<n>` set either: the general slot binds the flat white.
        fallback_stage_textures: Some(&oag_title::ZoneStageTextures {
            general: "",
            track: "Data/tex/detonatorModeTrack",
            extension: ".gnf",
            stages: 15,
            digits: 1,
            track_single_level: oag_title::Rule::UNREAD,
        }),
        stage_textures: None,
        cannon_lights: false,
        // `0x0133c150`, the EMP vtable's slot 5.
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
        // Both pad arms are read (`detonator-emp.md`, "2048 and Omega").
        pads: oag_title::DetonatorPads {
            speed_pad_charges: oag_title::pre_race::Sourced::measured(true),
            weapon_pad_charges: oag_title::pre_race::Sourced::measured(true),
            replaces_circuit_pads: oag_title::pre_race::Sourced::measured(true),
            circuit_weapon_pad_key: None,
        },
        races_zone_circuit: false,
        // Omega plays Wwise events in place of named cues; the EMP's are not located.
        voices: None,
        // The executable names no `EmpReady` string, so its binder probably never binds the
        // lamp its layout authors (`detonator-hud.md`, "Omega: checked, applies", 60).
        binds_emp_ready: oag_title::pre_race::Sourced::measured(false),
        // Its `Detonator_HUD.xml` authors the same three medals at the same values as HD's, and
        // its Detonator HUD binder is HD's lineage; the executable's `DetonatorGoldMedal`
        // strings are one site where HD's are two, so the binder itself is unread (`detonator-hud.md`).
        shows_medals: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
        medal_rig: oag_title::pre_race::Sourced::chosen(None),
        // Its layout authors the same sixteen widgets as HD's; its caller of them is not
        // located (`detonator-hud.md`, "The floating score").
        floats_score: oag_title::pre_race::Sourced::chosen(None),
    }),
    team_variants: Some(&TEAM_VARIANTS),
    guest_roster: Some(&ERA_2048_ROSTER),
    hull_variants: None,
    fresh_team: None,
    fresh_variant: None,
    speed_classes: None,
};

/// HD's names, as every other Omega weapon body (`crate::weapons`); the pad path is a data
/// field there, so HD's is **inherited**. The ring names HD's entry: the material's GCN program
/// reads as HD's (`docs/ghidra/functions/ps4-omega-eu/detonator-hull.md`, "The visualiser").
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

/// The HD-era roster's Zone craft, and where a Detonator race's engine light is read.
pub const ZONE_CRAFT: oag_title::ZoneCraft = oag_title::ZoneCraft::OwnShipAt {
    root: SHIP_DIR,
    ship: ZONE_SHIP,
    livery_key: "zoneship_team",
};

/// Omega's Detonator craft: `hdships\Detonator\Ship.vex` for every team, its livery key
/// `zoneship_team` (its Zone key too; `docs/ghidra/functions/ps4-omega-eu/detonator-hull.md`).
/// No livery literal is known for a team that authors none.
pub const DETONATOR_CRAFT: oag_title::DetonatorCraft = oag_title::DetonatorCraft {
    hull: oag_title::ZoneCraft::OwnShipAt {
        root: SHIP_DIR,
        ship: "Detonator",
        livery_key: "zoneship_team",
    },
    livery_fallback: None,
    engine_light: ZONE_CRAFT,
    own_hull: &[],
};

/// Omega's Detonator handling: v1.07 `0x014af2a0` tests mode `0xe` first and the file is
/// byte-identical to HD's, so its unauthored values are **inherited from HD**.
pub const DETONATOR_HANDLING: oag_title::zone_handling::ZoneHandling =
    oag_title::zone_handling::ZoneHandling {
        entry: oag_title::pre_race::Sourced::measured(
            r"Data\art\published\hdships\Detonator\handlingstats.xml",
        ),
        landing_rebound: oag_title::pre_race::Sourced::inherited(0.0, "Wipeout HD"),
        rebound_jump_time: oag_title::pre_race::Sourced::inherited(2.0, "Wipeout HD"),
    };

/// The 2048 circuits are raced in 2048's D to A+ classes, as 2048 names them; the HD and Fury
/// circuits (`Data\Environments\`) keep HD's names.
pub const CLASS_NAMES: &[oag_title::race::ClassNames] = &[oag_title::race::ClassNames {
    circuits: r"Data\environments2048\",
    names: oag_title::race::ClassNames::WIPEOUT_2048,
}];

/// Sol, the 2048 circuit, is raced in A and A+ alone: Track Select and the Tournament's list
/// compare the circuit's name with `sol` under a mode of 2048's that is not Zone (v1.07
/// `0x015b1fc2`, `0x015b4112`, `0x015b51cc`) and refuse the classes 0 to 2. No other circuit is
/// named so, and Omega's own campaign races Sol below A, which the rule does not touch
/// (`docs/ghidra/functions/ps4-omega-eu/track-selection.md`, confidence 92).
pub const CLASS_RULES: &[oag_title::race::ClassRule] = &[oag_title::race::ClassRule {
    circuit: r"Data\environments2048\sol",
    refused: &["VENOM", "FLASH", "RAPIER"],
    modes: &[
        "time_trial",
        "speed_lap",
        "single_race",
        "eliminator",
        "tournament",
    ],
    hint: "SolHint",
    row_reason: "",
}];

/// Where Omega keeps 2048's circuits: the directory is what tells one from HD's.
pub const ENVIRONMENTS_2048: &str = r"Data\environments2048\";

/// The 2048-era circuits (`Data\Environments2048\`) are raced under 2048's rules: its HUD set,
/// its layout grid and its Race Box lap counts.
///
/// The lap counts are the executable's own table by class word, D to A+ (v1.07 `0x018a3b90`,
/// read by the race setup `0x0158dae0`, `docs/formats/omega-status.md`, "Laps."): the Race Box
/// authors no count (`racebox.xml`'s `m_numOfLaps` is `0` for every 2048-mode entry). The HUD is
/// 2048's, laid out on the Vita's 960x544 grid and scaled to 1920x1080. **Chosen, not
/// measured**: that the circuit's directory stands in for the Race Box's `GAME MODE`.
pub const LINEAGES: &[oag_title::race::CircuitLineage] = &[oag_title::race::CircuitLineage {
    prefix: ENVIRONMENTS_2048,
    layouts: crate::hud::LAYOUTS_2048,
    art: crate::hud::ART_2048,
    grid: Some(oag_title::Platform::Vita),
    laps_by_class: Some([3, 4, 4, 5, 6]),
    // As on the Vita: `docs/ghidra/functions/vita-2048-eu-v104/free-lap-turbo.md`, "Omega".
    free_lap_turbo: false,
    // `0x16 < mode` in the box-against-mesh test (v1.07 `0x01260d20`), which every race of the
    // `GAME MODE` these circuits belong to passes.
    shares_hull_contacts: true,
    // The 2048 ship's `+0x6981`, set through every countdown read
    // (`docs/ghidra/functions/ps4-omega-eu/grid-hold.md`, "The whole pose").
    grid_holds_whole_pose: true,
    // The 2048 ship's update adds `10.0 * dt` (v1.07 `0x017b2124`) where the HD ship's adds
    // `4.0 * dt`: `docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`, "The
    // damage-off recovery", confidence 95.
    damage_off_recovery: Some(oag_title::craft_laws::DamageOffRecovery {
        per_second: 10.0,
        floor: 20.0,
    }),
    // `GameMode_RaceManager` picks the fourth table (v1.07 `0x015d2b01`) and the Eliminators the
    // fifth (`0x015dd81c`): `docs/ghidra/functions/ps4-omega-eu/weapon-tables.md`, confidence 92.
    weapon_tables: Some(oag_title::race::WeaponTables {
        race: r"Data\XML\WeaponStats_Race_2048.xml",
        elimination: Some(r"Data\XML\WeaponStats_Elimination_2048.xml"),
    }),
    // As on the Vita, behind the same mode test (v1.07 `0x013a2cd0`):
    // `docs/ghidra/functions/ps4-omega-eu/shield.md`.
    weapon_shields: Some(oag_title::weapons::WeaponShields::RAISED),
}];

/// The twelve HD-era teams that ship a model per Fury variant, spelled as
/// `Data\plugins\teams\Definition.xml`'s own `PI_Team` locations are. **Not**
/// `Tigron` and `Tigron_x`: their `PI_TeamModel`s all name one directory
/// (`hdships\Tigron_x`, `hdships\Tigron`), and neither ships a `_c1` or `_n1`
/// beside it. **Duplicated from `oag_hd::race::TEAMS`**, not borrowed (a
/// title reads its lineage parent's data only where its own files confirm it is the same, so
/// far the HUD's always-on list, ADR-0090); the ground truth checks every combined id
/// against Omega's own archive.
pub const HD_ERA_TEAMS: [&str; 12] = [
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

/// [`oag_title::RaceDefaults::team_variants`] for Omega's HD-era roster: the
/// three directories each of [`HD_ERA_TEAMS`] ships under `hdships`, joined as
/// HD's are (`Feisar`, `Feisar_c1`, `Feisar_n1`). **Measured**: the teams
/// definition authors a `PI_TeamModel` for each - `normal` at `hdships\<Team>`,
/// `concept1` at `<Team>_c1` and `nitro` at `<Team>_n1` - and the labels are
/// those models' own `name` attributes. The same shape as HD's table, and the
/// same three directories, checked for every team.
///
/// **The AI flies the player's variant**, read off the picture only: a
/// `FEISAR_C1` race on the original fields `_c1` hulls
/// (`docs/gameplay/2048-grid-field.md`); Omega's `Ship_Construct` was not read.
///
/// **What is not measured on Omega**: which model a fresh profile opens on
/// ([`oag_title::RaceDefaults::fresh_variant`] is `None`: the classic hull).
pub const TEAM_VARIANTS: oag_title::TeamVariants = oag_title::TeamVariants {
    teams: &HD_ERA_TEAMS,
    variants: &[
        oag_title::TeamVariant {
            suffix: "",
            label: "Normal",
        },
        oag_title::TeamVariant {
            suffix: "_c1",
            label: "Concept",
        },
        oag_title::TeamVariant {
            suffix: "_n1",
            label: "Nitro",
        },
    ],
    join: oag_title::VariantJoin::Suffix,
    opponents_match_player_variant: true,
};

/// Where Omega keeps the models of its **2048-era** craft: 2048's own tree,
/// `Data\art\published\ships\<Team>2048\<n>\`, which is not [`SHIP_DIR`].
///
/// Omega's `Data\plugins\teams\Definition.xml` declares each team's own
/// directory as its `PI_Team` `location` - the five `*2048` teams point here
/// and the fourteen HD-era ones at [`SHIP_DIR`] (read by
/// `crates/raceplay/tests/omega_2048_era_craft_ground_truth.rs` on every run), and
/// the ship-model loader's non-special-mode case builds `%s\ship.vex` off the
/// craft entry's own directory (`Ship_LoadModelSet`, `0x01301ba0`, confidence
/// 75, `docs/ghidra/functions/ps4-omega-eu/zone-craft.md`).
pub const ERA_2048_SHIP_DIR: &str = r"Data\art\published\ships";

/// Where those craft's **tuning** sits, one tree away from the models, as on
/// 2048 itself: `Data\handlingstats\<Team>2048\<n>\handlingstats.xml` for
/// all twenty. **Measured**: the teams definition authors it per craft as
/// `handlingstatslocation="Data\HandlingStats\feisar2048\3"` beside the
/// craft's `modellocation`. Which of the two reads the loader makes of it was
/// not decompiled (`Ship_LoadModelSet` reads only the model directory).
pub const ERA_2048_HANDLING_DIR: &str = r"Data\handlingstats";

/// 2048's four craft per team, joined as a numbered subdirectory
/// (`Feisar2048\3`), labelled by their `PI_TeamModel`'s own authored `name`
/// (`combat`, `agility`, `speed`, `prototype`, which is also what 2048's own
/// definition calls them; 2048's own table says `fighter` for the first, after
/// its string id). **Duplicated from `oag_2048::race::TEAM_VARIANTS`**,
/// not borrowed: a title package does not depend on another, and the test
/// checks every combined id against Omega's own archive.
pub const ERA_2048_VARIANTS: oag_title::TeamVariants = oag_title::TeamVariants {
    teams: &[
        "AG_Systems2048",
        "Auricom2048",
        "Feisar2048",
        "Piranha2048",
        "Qirex2048",
    ],
    variants: &[
        oag_title::TeamVariant {
            suffix: "1",
            label: "combat",
        },
        oag_title::TeamVariant {
            suffix: "2",
            label: "agility",
        },
        oag_title::TeamVariant {
            suffix: "3",
            label: "speed",
        },
        oag_title::TeamVariant {
            suffix: "4",
            label: "prototype",
        },
    ],
    join: oag_title::VariantJoin::Subdirectory,
    opponents_match_player_variant: false,
};

/// [`oag_title::RaceDefaults::guest_roster`] for Omega: its five 2048-era
/// teams, whose directory and tuning tree are not the HD-era ones. Not a
/// reshipped *copy* in the HD sense - these are Omega's own re-textured
/// (`.gnf`) versions of 2048's craft - so [`oag_title::GuestRoster::reships`]
/// names the title they come from.
pub const ERA_2048_ROSTER: oag_title::GuestRoster = oag_title::GuestRoster {
    dir: ERA_2048_SHIP_DIR,
    handling_dir: Some(ERA_2048_HANDLING_DIR),
    variants: &ERA_2048_VARIANTS,
    // 2048's own rule, read here too: `0x015c1bd0` forces livery 4 on slot 0 where the game
    // mode's kind is Zone (`docs/ghidra/functions/ps4-omega-eu/zone-craft.md`).
    zone_craft: oag_title::ZoneCraft::PlayerShip {
        livery_key: "textures_1",
        livery: "textures_4",
    },
    reships: "Wipeout 2048",
    alongside_label: Some("Wipeout 2048 (Omega)"),
    offer: oag_title::GuestOffer::Always,
    // Unread: these are Omega's own re-textured copies of 2048's five craft, and
    // their `handlingstats.xml` ladder has not been listed.
    speed_classes: None,
    // 2048's split, which Omega's own Race Box frames agree with: a 2048-era
    // pick fields 2048-era hulls, an HD-era pick HD-era ones. Read off the
    // picture only, no memory read (`docs/gameplay/2048-grid-field.md`).
    grid_split: Some(oag_title::GridSplit {
        numbered_craft: &["1", "2", "3"],
        prototype_craft: None,
        origin: oag_title::Origin::InheritedFrom("Wipeout 2048"),
    }),
    origin: oag_title::Origin::Measured,
};

/// Sound banks, confirmed present by name in `data00.psarc`'s listing -
/// **not** copied from [`oag_hd::race::SOUND_BANKS`], whose paths
/// (`Data\Sound\...`) do not exist on Omega at all. Omega's own tree is
/// `Data\audio\sound\...`, lowercase, a different directory this project has
/// not seen before. `hud` reuses the same bank `weapons` does, on the same
/// unverified assumption HD's own table makes for the same reason - no
/// separate `hud.bnk`-named file was found.
pub const SOUND_BANKS: &oag_title::SoundBanks = &oag_title::SoundBanks {
    // Omega's cues are Wwise events; only its stub SCREAM banks could read this.
    group_mix: None,
    cue_level_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Squared,
    ),
    hud: r"Data\audio\sound\weapons.bnk",
    ship: r"Data\audio\sound\shipHD.bnk",
    ship_zone: r"Data\audio\sound\shipHD.bnk",
    weapons: r"Data\audio\sound\weapons.bnk",
    speech: r"Data\audio\sound\speech.bnk",
    frontend: None,
    // Wwise banks (`BKHD`), which `oag_formats::sblk` does not read, so
    // nothing resolves yet. The directory is the thread's archive census
    // (`env12_techdera.bnk` and `env9_talonsjunction.bnk` read under
    // `Data\audio\sound\`, not beside the track): set so that the load report
    // names the real cause, a format the reader does not know, and not a
    // missing file. `shared` stays empty: which file carries `env_tec` and
    // `techder` is unread. `docs/formats/2048-audio.md`.
    track: oag_title::TrackBanks {
        shared: &[],
        circuit: oag_title::CircuitBanks::Directories(&[r"Data\audio\sound"]),
        origin: oag_title::Origin::Measured,
    },
    crossfade: None,
    wwise: Some(&WWISE_CUES),
    vr: None,
    hashed_cues: None,
    hashed_contact_cues: None,
    air_brake: false,
    autopilot_list_tick: None,
    pause_holds_loops: false,
    pad_refused: Some(oag_title::PadRefusedCue::Wwise {
        bank: r"Data\audio\sound\English(US)\Weapons_NGP.bnk",
        event: "NGP_DenyWeapon__Weapons_NGP",
    }),
    weapon_copies: None,
    streamed_speech: None,
    leach_attach: oag_title::LeachAttachEmitter::BeamMidpoint,
    emitter_ranges: None,
};

/// The bank slot `Weapons_NGP` (patch `DAT_021aaa4c`).
const WEAPONS: &str = "Weapons_NGP";
/// The bank slot `Speech_NGP` (patch `DAT_021aaa50`).
const SPEECH: &str = "Speech_NGP";
/// Slot 0, `Ship_NGP`, which `SoundManager_Construct` loads without a global.
const SHIP: &str = "Ship_NGP";

const fn posts(cue: &'static str, slot: &'static str) -> oag_title::WwiseCue {
    oag_title::WwiseCue::Posts { cue, slot }
}

const NEVER_POSTED: oag_title::WwiseCue = oag_title::WwiseCue::Unplayed {
    why: "the bank keeps a legacy event of this name, but the executable holds no such cue string and posts none",
};

/// Omega's race cues as the 1.07 executable posts them: each launcher, impact
/// and pickup queues a cue string on its emitter's group with a bank slot
/// (`SoundGroup_PlayCue`, inlined), and the post names the event
/// `<cue>[_PC]__<slot>`. The cue each row names is the string stored at the
/// request's `+0x68` in the function the evidence page lists, its slot the
/// global read beside it; every posted event is in the bank's own listing.
/// `docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`.
pub const WWISE_CUES: oag_title::WwiseCues = oag_title::WwiseCues {
    banks: &[
        oag_title::WwiseBank {
            slot: WEAPONS,
            entries: &[r"Data\audio\sound\English(US)\Weapons_NGP.bnk"],
        },
        oag_title::WwiseBank {
            slot: SHIP,
            entries: &[r"Data\audio\sound\Ship_NGP.bnk"],
        },
        oag_title::WwiseBank {
            slot: SPEECH,
            entries: &[
                r"Data\audio\sound\English(US)\Speech_NGP.bnk",
                r"Data\audio\sound\English(US)\frontend.bnk",
            ],
        },
    ],
    cues: &[
        ("SPEEDUPPAD", posts("Pad_General", WEAPONS)),
        (
            "SPEEDUPPAD_PROTO",
            oag_title::WwiseCue::Unplayed {
                why: "posted by the executable, but `Ship_NGP.bnk`'s event has no action",
            },
        ),
        ("MESSAGE", posts("MESSAGE", WEAPONS)),
        ("WRONGWAY", posts("WrongWay_NGP", WEAPONS)),
        ("TURBO", posts("NGP_Turbo", WEAPONS)),
        ("ABSORB", posts("NGP_Absorb", WEAPONS)),
        ("shieldactive", posts("shieldactive", SPEECH)),
        ("autopilot_eng", posts("autopilot_eng", SPEECH)),
        ("disengaging", posts("disengaging", SPEECH)),
        ("MINELAUNCH", posts("MINELAUNCH", WEAPONS)),
        ("PLASMA", posts("NGP_Plasma", WEAPONS)),
        ("PLASMAHITWALL", posts("NGP_PlasmaHitWall", WEAPONS)),
        ("PLASMAHITSHIP", posts("NGP_PlasmaHitShip", WEAPONS)),
        ("ROCKET", posts("ROCKET", WEAPONS)),
        ("ROCKEXPLWALL", posts("ROCKEXPLWALL", WEAPONS)),
        ("ROCKEXPLSHIP", posts("ROCKEXPLSHIP", WEAPONS)),
        ("MISSILE", posts("NGP_MissileFire", WEAPONS)),
        ("MISSILEEXPWALL", posts("MISSILEEXPWALL", WEAPONS)),
        ("CANNON", posts("NGP_Cannonfire", WEAPONS)),
        ("NGP_CannonHeavy", posts("NGP_CannonHeavy", WEAPONS)),
        ("CANNONEXPLWALL", posts("CANNONEXPLWALL", WEAPONS)),
        ("CANNONEXPLSHIP", posts("CANNONEXPLSHIP", WEAPONS)),
        ("QUAKELAUNCH", posts("QUAKELAUNCH", WEAPONS)),
        ("QUAKEHIT", posts("QUAKEHIT", WEAPONS)),
        ("LEACH", posts("NGP_LEACH", WEAPONS)),
        ("LEACHFAIL", posts("NGP_LEACHFAIL", WEAPONS)),
        ("LEACHENERGY", posts("NGP_LEACHENERGY", WEAPONS)),
        ("SHURIKEN", posts("SHURIKEN", WEAPONS)),
        ("REPULSOR", posts("REPULSOR", WEAPONS)),
        (
            ".COLLISIONS",
            oag_title::WwiseCue::Unplayed {
                why: "posted as `_COLLISIONS_1` or `_COLLSHIELD` on the ship slot with a kept handle (`0x0130b100`); the choice and the loop flags are unread",
            },
        ),
        // The Missile pool's own endings (`0x013543b0`) post the Rocket's two names: a craft hit
        // `ROCKEXPLSHIP`, the clock and the wall past the last glance `ROCKEXPLWALL`
        // (`vita-2048-eu-v104/missile-endings.md`, "Pulse, HD and Omega").
        ("MISSILEEXPSHIP", posts("ROCKEXPLSHIP", WEAPONS)),
        ("SHURIKENEXPL", posts("ROCKEXPLWALL", WEAPONS)),
        ("SHURIKENHIT", NEVER_POSTED),
        ("REPULSORHIT", NEVER_POSTED),
        (
            "~ENGINE",
            oag_title::WwiseCue::Unplayed {
                why: "the engine is a set of `~Ship<class>_<band>` cues (`LowAcc_%d`, `HighDec_G_%d`, ...) picked by team and acceleration band and steered by `CONTROLLERID_*` game parameters (`0x0130b8c0`); none of it is read",
            },
        ),
        // Held: the executable keeps the post's playing id and stops it with no
        // fade on release (`docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`,
        // "Held loops").
        ("~SHIELD", posts("_SHIELD", WEAPONS)),
        ("~AUTOPILOT", posts("_AUTOPILOT", WEAPONS)),
        ("~BLOWUP", posts("_NGP_ShipDeath", WEAPONS)),
        ("~ROCKLOCK", posts("_NGP_MissileLock", WEAPONS)),
        ("~PLASMATVL", posts("_NGP_Plasmatvl", WEAPONS)),
        ("~ROCKETTVL", posts("_ROCKETTVL", WEAPONS)),
        ("~MISSILETVL", posts("_NGP_MissileTravel", WEAPONS)),
        ("~QUAKETRAVEL", posts("_QUAKETRAVEL", WEAPONS)),
        ("~LEACHATTACH", posts("_NGP_LEACHATTACH", WEAPONS)),
        ("~SHURIKENTRAVEL", posts("_SHURIKENTRAVEL", WEAPONS)),
        ("~magstrip01", posts("_magstrip01", SHIP)),
    ],
    // `SoundManager_Construct` posts `Set_State__GAME_VR__No` when the headset
    // flag is clear (patch `0x017849bd`) and `SoundManager_Update` again on each
    // change of it: `docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`, "The
    // `GAME_VR` state".
    states: &[oag_title::WwiseState {
        group: "GAME_VR",
        value: "No",
    }],
    // A ship's sound groups switch `VoiceReg__TeamName` to its team (patch
    // `0x01338ba5`..`0x01338eb9`, `strcmp` on the team name, then `SetSwitch`
    // with group 3) by posting `Set_Switch__VoiceReg__TeamName__<value>`; the
    // value is the case that event sets, which for AG Systems the bank spells
    // `Team_AG_Systems`: `docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`,
    // "The `TeamName` switch".
    // `FUN_01288e10` posts `Set_State__MODE__<name>` on its mode switch
    // (patch), and each of those events of `frontend.bnk` sets `Game_MODE`:
    // single race posts `ArcadeRace`, which sets `SingleRace`. Head to head
    // has no case of its own and takes single race's: chosen, not measured.
    // `docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`, "The `Game_MODE`
    // state".
    mode_switch: Some(oag_title::WwiseKeyedSwitch {
        group: "Game_MODE",
        values: &[
            ("single_race", "SingleRace"),
            ("head_to_head", "SingleRace"),
            ("time_trial", "TimeTrial"),
            ("speed_lap", "SpeedLap"),
            ("zone", "Zone"),
            ("eliminator", "Eliminator"),
            ("detonator", "Detonator"),
            ("tournament", "Tournament"),
        ],
    }),
    team_switch: Some(oag_title::WwiseKeyedSwitch {
        group: "VoiceReg__TeamName",
        values: &[
            ("Feisar", "Team_Feisar"),
            ("Feisar2048", "Team_Feisar"),
            ("Qirex", "Team_Qirex"),
            ("Qirex2048", "Team_Qirex"),
            ("Piranha", "Team_Piranha"),
            ("Piranha2048", "Team_Piranha"),
            ("Auricom", "Team_Auricom"),
            ("Auricom2048", "Team_Auricom"),
            ("AG_Systems", "Team_AG_Systems"),
            ("AG_Systems2048", "Team_AG_Systems"),
            ("Goteki_45", "Team_Goteki45"),
            // This port's id for the team the executable names `Goteki_45`.
            ("Goteki", "Team_Goteki45"),
            ("EGX", "Team_EGX"),
            ("Assegai", "Team_Assegai"),
            ("Harimau", "Team_Harimau"),
            ("Mirage", "Team_Mirage"),
            ("Icaras", "Team_Icaras"),
            ("VanUber", "Team_VanUber"),
            ("Tigron", "Team_Tigron"),
            ("Tigron_x", "Team_Tigron"),
            ("Triakis", "Team_Triakis"),
        ],
    }),
    // The language's directory, then the shared one, as the IO layer opens a
    // bank (`docs/formats/wwise.md`, "Event names and the stub banks").
    media_dirs: &[r"Data\audio\sound\English(US)\", r"Data\audio\sound\"],
};

/// Where Omega's original opponent differs from Pulse's, read off the base
/// package's `eboot.bin` with no capture behind it (shadPS4 has no memory
/// readout here): `docs/ghidra/functions/ps4-omega-eu/ai-controls.md`.
///
/// These are the laws of an **HD-lineage** mode, the only one this project's
/// Omega campaign launches: a `CellMode_Definition.xml` grid cell's `Mode`
/// maps through the table at `0x019267c0` to a named id below `0x17` (`Race`
/// is `3`, `Elimination` `8`), and `AiManager_AddDriver` (`0x012c80c0`) stores
/// `mode < 0x17` as the driver's lineage byte. HD's driver with HD's four
/// branches and windows, duplicated from `oag_hd::race::ORIGINAL_DRIVER`
/// rather than borrowed (a title package depends on no other), plus one law of
/// Omega's own: the lane search's coin, which Omega draws and reads whatever
/// the lineage and HD has no trace of. 2048's three lineage-gated laws are off
/// here; a 2048-lineage event would turn them on, and none launches.
pub const ORIGINAL_DRIVER: oag_title::original_driver::OriginalDriver =
    oag_title::original_driver::OriginalDriver {
        // `75.0` on the finished branch of `AI_ComputeOpponentThrust` (`0x012c5650`).
        finished_spread: oag_title::pre_race::Sourced::measured(75.0),
        // The thrust law's inlined wander: a finished racer's slot, start and
        // end become `8 - place` (`racer+0x988`).
        finished_wander_to_place: oag_title::pre_race::Sourced::measured(true),
        // Modes `8`/`0x14` skip the `WhenBehind` subtraction.
        eliminator_drops_when_behind: oag_title::pre_race::Sourced::measured(true),
        // `AIManager_Update` (`0x012c6570`) increments `mgr+0x148`, wraps it
        // after `7`, then flags that racer.
        round_robin_pre_increment: oag_title::pre_race::Sourced::measured(true),
        halved_lookahead: &HALVED_LOOKAHEAD,
        // `AI_UpdateCraft` (`0x012c0480`) sets the turn flag every tick only
        // when the lineage byte is clear.
        every_tick: oag_title::pre_race::Sourced::measured(false),
        // `AiManager_AddDriver` stores the ring rate `0.001` under an HD-lineage mode.
        event_ring_rate: oag_title::pre_race::Sourced::measured(false),
        // `AiManager_AddDriver` draws the coin (`rand() % 2`, `driver+0xd0`)
        // and `AI_UpdateCraft` reads it in the search and redraws it one call
        // in 200, neither under the lineage byte.
        coin_ordered_search: oag_title::pre_race::Sourced::measured(true),
        // Gated on the lineage byte clear (`AI_UpdateCraft`, after the search).
        preferred_follows_choice: oag_title::pre_race::Sourced::measured(false),
        // An HD campaign cell reads its skill off the circuit's `stats.xml`.
        event_ai: None,
        tables: oag_title::original_driver::AiTables::PerClassFiles,
        // Omega carries HD's driver; Pulse's rail and
        // pitch, as before: neither was compared for Pure's two differences.
        rail_turns_velocity: oag_title::pre_race::Sourced::chosen(true),
        pitch_fade: None,
    };

/// `AiManager_AddDriver`'s two circuit flags (`strcmp` with `05_Track`, class
/// `3` Phantom by the class table at `0x01926620`; `20_Track`) and
/// `AI_UpdateCraft`'s windows on the lap distance `racer+0x90`, HD's numbers.
/// Omega's `Data\Plugins\tracks\Definition.xml` makes `05_Track` Ubermall
/// forward and `20_Track` Amphiseum reversed, as HD's does.
const HALVED_LOOKAHEAD: [oag_title::original_driver::HalvedLookahead; 2] = [
    oag_title::original_driver::HalvedLookahead {
        track: "05_Track",
        class: Some("Phantom"),
        window: (250.0, 4600.0),
    },
    oag_title::original_driver::HalvedLookahead {
        track: "20_Track",
        class: None,
        window: (400.0, 5400.0),
    },
];

/// Omega's nineteen `PI_Team`: the twelve HD-era ones ([`HD_ERA_TEAMS`]), the five 2048-era ones
/// under their 2048 ids, and the two Tigrons. The `*2048` ids share the identity of their base
/// team and `Tigron_x` is `Tigron` (maintainer, 2026-10-16).
pub const TEAM_IDENTITIES: oag_title::team::Roster = &[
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
    oag_title::team::team("AG_Systems2048", "ag_systems"),
    oag_title::team::team("Auricom2048", "auricom"),
    oag_title::team::team("Feisar2048", "feisar"),
    oag_title::team::team("Piranha2048", "piranha"),
    oag_title::team::team("Qirex2048", "qirex"),
    oag_title::team::team("Tigron", "tigron"),
    oag_title::team::team("Tigron_x", "tigron"),
];

/// The craft-body laws. The box mass, the wall point rate and the shield slot are read in this
/// title's executable (`docs/ghidra/functions/ps4-omega-eu/craft-laws.md`); the steering ramp is
/// Pulse's; the rest is HD's, inherited (Omega and 2048 take HD's laws where unmeasured).
pub const CRAFT_LAWS: oag_title::craft_laws::CraftLaws = oag_title::craft_laws::CraftLaws {
    // Both ship constructors store the folded mass-`1.0` tensor `(17.333, 24, 17.333)`
    // (`0x0130affe`, `0x0130f666`).
    inertia_mass: oag_title::pre_race::Sourced::measured(1.0),
    // The ramp at `craft+0x638` stops at the stick's value on every arm (`0x013421ab` to
    // `0x013422c5`), as HD's does (`docs/physics/omega-handling-ground-truth.md`).
    steer_ramp_clamped: oag_title::pre_race::Sourced::measured(true),
    // This, the pitch gate, the gravity term, the doubling and the drag are HD's, read in Omega's
    // `Craft_Update` and stepped live to `0.0001` units/s
    // (`docs/physics/omega-handling-ground-truth.md`, "One step from every frame").
    air_pitch_bias: oag_title::pre_race::Sourced::measured(true),
    pitch_gate: oag_title::pre_race::Sourced::measured(true),
    // HD has none (`docs/ghidra/functions/ps3-hdfury-eu/craft-flags.md`); Omega's flag word is
    // not located.
    eliminator_wrong_way_kill: oag_title::pre_race::Sourced::inherited(false, "Wipeout HD"),
    sideshift_grid_gate: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    turbo_running_laws: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
    class_gravity_on_flight: oag_title::pre_race::Sourced::measured(true),
    // Not HD's: the stored rate is the momentum through a tensor diagonal in the world's axes.
    inertia_rotates: oag_title::pre_race::Sourced::measured(false),
    engine_output_double: oag_title::pre_race::Sourced::measured(true),
    drag_ground: oag_title::pre_race::Sourced::measured(-0.005),
    // `Craft_HoverFourPoint` (v1.07 `0x01344e30`), which Zone flies too, ends at the downforce:
    // HD's bank-to-yaw epilogue is gone, and a banked craft reads no such torque live
    // (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "What is Omega's own").
    bank_to_yaw: oag_title::pre_race::Sourced::measured(0.0),
    // The HD ship's update: `max(shield + 4 * dt, 20)` (v1.07 `0x01305997`), confidence 95. The
    // 2048 ship's is `10`, in `LINEAGES`.
    damage_off_recovery: oag_title::pre_race::Sourced::measured(
        oag_title::craft_laws::DamageOffRecovery {
            per_second: 4.0,
            floor: 20.0,
        },
    ),
    bank_to_yaw_zone: oag_title::pre_race::Sourced::measured(0.0),
    // `Body_ResolveContact` (`0x0131fe60`): the separating gate, the `5 * clamp(.., -20, 20)`
    // yaw torque and the unrotated body-local rate, all three as HD's.
    wall_one_sided: oag_title::pre_race::Sourced::measured(true),
    wall_steer_away: oag_title::pre_race::Sourced::measured(true),
    // With the rate along the rows, the impulse the original stores (`body+0x240`) is `-1.8 vn / D`
    // to four decimals on 103 wall contacts.
    wall_point_rate_body_local: oag_title::pre_race::Sourced::measured(true),
    // The ship's weapon update keeps the push's length and lays it on the body's left row
    // (`body+0x10`, v1.07 `0x01322370`), for both of its ship classes.
    pending_impulse_on_side: oag_title::pre_race::Sourced::measured(true),
    // Omega's own: its integrator (`FUN_013463f0`) takes `v * dt * body+0x4b0` off the velocity
    // at `0x013467d9` and reads `body+0x4ac` for the angular twin, and its body constructors
    // store a packed `0.01, 0.01` at `+0x4ac` (`0x012e529b`, `0x01331a26`, `0x0133680e`). Both
    // words read `0.01` live (`docs/ghidra/functions/ps3-hdfury-eu/body-damping.md`).
    body_linear_damping: oag_title::pre_race::Sourced::measured(0.01),
    body_angular_damping: oag_title::pre_race::Sourced::measured(0.01),
    // The step function (`0x013463f0`) holds the integrator inline, one pass over each body
    // (`0x01346490`-`0x01346d73`) at the whole splatted `dt`, as HD's; live, a body moves by its opening velocity alone.
    integrator_steps: oag_title::pre_race::Sourced::measured(1),
    update: UPDATE_LAWS,
    cage_from_track_header: oag_title::pre_race::Sourced::inherited(false, "Wipeout HD"),
    // Not read: the view matrix is Pulse's orthonormal look-at until measured.
    chase_view_sheared: oag_title::pre_race::Sourced::inherited(false, "Pulse"),
    // `Ship_SetShield` (`0x012f3360`) clamps to `stats + 0x98 + skill * 4`
    // (`docs/formats/handling-stats.md`, "Which difficulty picks the shield slot").
    shield_by_skill: oag_title::pre_race::Sourced::measured(true),
    code_pitch: None,
    code_sideshift: None,
    code_start_boost: None,
    // `FUN_01328480` runs HD's two lean filters on the four `<Tilt>` gains
    // (`docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`, "The engine's update").
    tilt_steer_lean: Some(oag_title::pre_race::Sourced::measured(10.0)),
    cockpit_lean_tilt: Some(oag_title::pre_race::Sourced::measured(0.5)),
    tilt_camera_lean: Some(oag_title::pre_race::Sourced::measured(
        oag_title::craft_laws::TiltCameraLean {
            smooth_rate: 6.0,
            sideshift_offset: 0.5,
        },
    )),
};

/// The four circuits whose HD/Fury table is its `DLC3` revision.
const HD_ZONE_CIRCUITS: &[&str] = &[
    r"Data\environments\zone_1\track.vex",
    r"Data\environments\zone_2\track.vex",
    r"Data\environments\zone_3\track.vex",
    r"Data\environments\zone_4\track.vex",
];

/// What a Zone race takes on an HD-lineage circuit, which ships no table of its own: HD/Fury's
/// title-wide one (`Data/zoneenvironmenthdfury`, the `DLC3` revision on the four `zone_N`) and its
/// two fifteen-entry texture sets as `.gnf`, the same shape as 2048's
/// (`oag_2048::race::ZONE_FALLBACK` on the other title). The stage ladder is HD's fourteen
/// records, **measured on Omega**: its Zone HUD walker carries the same thresholds and writes
/// `14 - i` as the stage (`docs/ghidra/functions/ps4-omega-eu/zone-speed-class-ladder.md`).
///
/// The ten `Data\Environments2048` circuits are held back: each ships its own `ZoneMode2048`
/// table and a `trackZone.rcsmodel` whose flat `Zone_ColourN` look this build does not draw
/// (`oag_raceplay::load`'s Zone-model gate passes a PS4 one over), so a grade without it would
/// tint a circuit the original draws another way.
pub const ZONE_FALLBACK: &oag_title::ZoneFallback = &oag_title::ZoneFallback {
    palette: oag_title::ZonePalette::TitleWide {
        entry: "Data/zoneenvironmenthdfury/ZoneModeHDFury.effectSettings",
        zone_circuits: HD_ZONE_CIRCUITS,
        zone_circuit_entry: "Data/zoneenvironmenthdfury/ZoneModeHDFuryDLC3.effectSettings",
    },
    stage_textures: &oag_title::ZoneStageTextures {
        // Omega ships no `zoneMode<n>` set, only `zoneModeTrack<n>.gnf` (15 files).
        general: "",
        track: "Data/tex/zoneModeTrack",
        extension: ".gnf",
        stages: 15,
        digits: 1,
        track_single_level: oag_title::Rule::UNREAD,
    },
    stages: &oag_title::ZoneStages {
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
    },
    transition: None,
    own_model_under: Some(r"Data\Environments2048"),
    stage_sky: true,
    detonator_shares_billboards: true,
    composite: None,
};

#[cfg(test)]
mod effect_dir_tests {
    #[test]
    fn a_2048_circuit_plays_the_2048_set_and_every_other_the_hd_era_one() {
        assert_eq!(
            super::DEFAULTS.effect_dir_for(r"Data\environments2048\tower\track.vex"),
            r"Data\particles2048"
        );
        for circuit in [
            super::DEFAULTS.track,
            r"Data\environments\zone_1\track.vex",
            r"Data\environments\01_vineta_k\track.vex",
        ] {
            assert_eq!(super::DEFAULTS.effect_dir_for(circuit), r"Data\particles");
        }
    }

    /// The executable's mode test splits the two families as the circuits do
    /// (`docs/ghidra/functions/ps4-omega-eu/shield.md`).
    #[test]
    fn only_a_2048_circuits_weapons_raise_the_shield() {
        use oag_title::weapons::WeaponShields;
        let on = |circuit| crate::TITLE.weapon_shields(circuit, None);
        assert_eq!(
            on(r"Data\environments2048\tower\track.vex"),
            WeaponShields::RAISED
        );
        for circuit in [
            super::DEFAULTS.track,
            r"Data\environments\01_vineta_k\track.vex",
        ] {
            assert_eq!(on(circuit), WeaponShields::ENDED);
        }
    }
}

#[cfg(test)]
mod team_identity_tests {
    use oag_title::team::identity_of;

    #[test]
    fn the_2048_ids_and_the_tigrons_share_identities() {
        let of = |id| identity_of(super::TEAM_IDENTITIES, id);
        assert_eq!(of("Feisar2048"), of("Feisar"));
        assert_eq!(of("AG_Systems2048"), "ag_systems");
        assert_eq!(of("Tigron_x"), of("Tigron"));
    }

    /// Every team a race can field switches `VoiceReg__TeamName`, under the
    /// roster's id or its lower-case directory name, and the 2048 ids take
    /// their base team's case.
    #[test]
    fn every_team_has_a_team_name_switch_value() {
        let switch = super::WWISE_CUES
            .team_switch
            .expect("Omega switches on the team");
        for team in super::TEAM_IDENTITIES {
            assert!(switch.value(team.id).is_some(), "{}", team.id);
            assert!(
                switch.value(&team.id.to_ascii_lowercase()).is_some(),
                "{}",
                team.id
            );
        }
        assert_eq!(switch.value("ag_systems"), Some("Team_AG_Systems"));
        assert_eq!(switch.value("Qirex2048"), switch.value("Qirex"));
        assert_eq!(switch.value("Fantom"), None);
    }
}

/// The start of every race but the demo: the Wwise events `_321_NGP__Weapons_NGP` and
/// `Go_NGP__Weapons_NGP`, the name the executable posts for its cues `_321_NGP` and `Go_NGP` on the
/// speech manager's (non-player) group, out of the bank its `Weapons_NGP` slot loads
/// (`docs/ghidra/functions/ps4-omega-eu/wwise-sound.md`, "The countdown, end to end"). The spacing of
/// the two is Pulse's, lent: chosen, not measured. The named-mode banks are unused (no mode plays a
/// named pair).
pub const COUNTDOWN_VOICE: &oag_title::CountdownVoice = &oag_title::CountdownVoice {
    eliminator_bank: r"Data\audio\sound\speech.bnk",
    zone_bank: r"Data\audio\sound\speech.bnk",
    zone_streams: None,
    origin: oag_title::Origin::Chosen,
    tick: oag_title::SequenceTick::Unknown,
    hashed: false,
    event: Some(oag_title::CountdownEvent {
        bank: r"Data\audio\sound\English(US)\Weapons_NGP.bnk",
        ready: oag_title::StartCue::Plays("_321_NGP__Weapons_NGP"),
        go: oag_title::StartCue::Plays("Go_NGP__Weapons_NGP"),
    }),
    event_every_mode: true,
    beat: None,
};

/// Omega's grid hover: [`oag_title::launch_hover::LaunchHover`].
///
/// Omega's craft update (`FUN_01316960`, the object `+0x654` target, `+0x658` clamp, `+0x65c`
/// countdown, `+0x2c4` bit 1 the grid state) is HD's `Craft_Update` field for field, shifted by
/// `0x310`: in the grid state it copies the clamp into the target (`0x01316e13`-`0x01316e23`), re-rolls
/// the clamp to `3.0 + rand8 * 0.0003` and the countdown to `rand8 * 0.002` (`0x01316e3d`-`0x01316ea1`),
/// and once raced it adds `dt` to the clamp every frame (`0x01316df3`). Read statically in
/// `docs/ghidra/functions/ps4-omega-eu/hover-target.md`.
pub const LAUNCH_HOVER: oag_title::launch_hover::LaunchHover =
    oag_title::launch_hover::LaunchHover {
        // The mean of `3.0 + rand8 * 0.0003`; the mean is chosen, as on HD.
        grid_cap: oag_title::pre_race::Sourced::chosen(3.03825),
        // `+= dt` once the grid state ends: one unit a second, read off the instruction.
        release_rate: oag_title::pre_race::Sourced::measured(1.0),
        // HD skips both on Zone modes; whether Omega's craft update does is not read.
        in_zone: oag_title::pre_race::Sourced::inherited(false, "Wipeout HD"),
    };

/// What Omega's craft update and integrator do their own way, each seen in the zero residual of
/// ours stepped from every frame of the running original
/// (`docs/physics/omega-handling-ground-truth.md`).
pub const UPDATE_LAWS: oag_title::craft_laws::UpdateLaws = oag_title::craft_laws::UpdateLaws {
    // `Craft_Update` (v1.07 `0x0133fff0`): `5 * right.y` about the forward axis at `0x013437c7`,
    // the bias' `up.y > 0.9` at `0x013423d0`, the airbrake force cut against the travel at
    // `0x01341db0` and the brake's cleared `y` at `0x01341983`
    // (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "What is Omega's own").
    air_roll_level: oag_title::pre_race::Sourced::measured(5.0),
    air_bias_needs_upright: oag_title::pre_race::Sourced::measured(true),
    airbrake_never_pushes: oag_title::pre_race::Sourced::measured(true),
    brakes_level: oag_title::pre_race::Sourced::measured(true),
    // The integrator (v1.07 `0x013463f0`) stores the turned rows at `0x01346628`-`0x01346710` and
    // reads the local force through them at `0x0134679d`.
    local_forces_after_turn: oag_title::pre_race::Sourced::measured(true),
    // `-v` in place of `-2 v/|v|` where `|v| <= 2` (`0x01343955`).
    rolling_resistance_fades: oag_title::pre_race::Sourced::measured(true),
    // `body+0x210` is a body-axis momentum the integrator adds to in place, and `body+0x1b0` is
    // read off it through the world-axis inverse tensor (`0x01346878`-`0x01346a66`).
    momentum_rides_body: oag_title::pre_race::Sourced::measured(true),
    // Skipped unless `craft+0x628 == 0` (`0x013439fc`).
    vertical_damping_needs_air: oag_title::pre_race::Sourced::measured(true),
    // The probes' pass before the bodies (`0x01344410`) ends with it. Live, its run counter
    // (`craft+0x330`) counts on the very steps a craft fell or drove through its reach.
    opening_clip_slows: oag_title::pre_race::Sourced::measured(true),
    // `Body_ResolveContact` (`0x013496b0`) has no surface test, and the pair table gives a craft
    // on a floor class `1.0` (`0x01347e18`).
    floor_restitution: oag_title::pre_race::Sourced::measured(Some(1.0)),
    // The grip branch tests the slowdown (`craft+0x660`) before the stun (`craft+0x5fc`), and only
    // the stun's own arm counts it down (`0x01343677`).
    stun_waits_for_slowdown: oag_title::pre_race::Sourced::measured(true),
    // The box-against-mesh test (v1.07 `0x01260b90`) keeps one triangle a point and measures from
    // where the probe met it (`docs/ghidra/functions/ps4-omega-eu/box-mesh-contacts.md`).
    hull_touches_nearest: oag_title::pre_race::Sourced::measured(true),
    // The same function's pair table under the four Zone modes (`0x8181` on the mode less 6).
    zone_wall_friction: oag_title::pre_race::Sourced::measured(Some(0.025)),
    // `Physics_StepWorld`'s pair pass (v1.07 `0x01348e30` to `0x013496ac`): `e` is the global
    // `shipShipCofR` (`0x019a77c0`, the class pair's restitution at `0x01347e18`), the impulse is
    // handed to the body at the contact point, and `craft+0x78` (the team's `immovability`)
    // weights it (`docs/ghidra/functions/ps4-omega-eu/craft-pair-contact.md`).
    pair_restitution_from_file: oag_title::pre_race::Sourced::measured(true),
    pair_spins: oag_title::pre_race::Sourced::measured(true),
    pair_immovability: oag_title::pre_race::Sourced::measured(true),
    // Not read: whether its broadphase lists a pair once, as 2048's does.
    pair_from_both_sides: oag_title::pre_race::Sourced::inherited(false, "Wipeout 2048"),
    // The ship update's grid state calls `0x01328780` after the physics
    // (`docs/ghidra/functions/ps4-omega-eu/grid-hold.md`).
    grid_holds: oag_title::pre_race::Sourced::measured(true),
};

/// Omega's hover probes, `Craft_HoverFourPoint` at v1.07 `0x01344e30`: Wipeout HD's four, term for
/// term (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`, "What is Omega's own").
pub const HOVER_RIG: oag_title::hover_rig::HoverRig = oag_title::hover_rig::HoverRig {
    // `(+/-2, -1.5, +/-6)` times the global `0.75`, stored by the craft's constructor
    // (`0x01345bb2`).
    probes: oag_title::pre_race::Sourced::measured(&[
        [-1.5, -1.125, -4.5],
        [-1.5, -1.125, 4.5],
        [1.5, -1.125, -4.5],
        [1.5, -1.125, 4.5],
    ]),
    // Folded into the load factor: `0.1125 * grounded + 0.0375` is `0.15 * (0.75 g + 0.25)`.
    spring_share: oag_title::pre_race::Sourced::measured(0.15),
    cast_every_probe: oag_title::pre_race::Sourced::measured(true),
    along_hit_normal: oag_title::pre_race::Sourced::measured(true),
    quarter_sum_normal: oag_title::pre_race::Sourced::measured(true),
    // Each probe under `1.0` moves `body+0x40` in turn, off hull points placed before the loop.
    sum_escapes: oag_title::pre_race::Sourced::measured(true),
    probe_escape: oag_title::pre_race::Sourced::measured(true),
    // `craft+0x5e4 != 1.0` at `0x01344f72`; no mesh tag is tested.
    mag_floor_escape: oag_title::pre_race::Sourced::measured(
        oag_title::hover_rig::MagFloorEscape::BelowFullLock,
    ),
    four_corner_spring: oag_title::pre_race::Sourced::measured(false),
    plain_mean_normal: oag_title::pre_race::Sourced::measured(false),
    alignment_pitches: oag_title::pre_race::Sourced::measured(false),
    downforce_unscaled: oag_title::pre_race::Sourced::measured(false),
    snap: oag_title::pre_race::Sourced::measured(None),
    brakes_off: oag_title::pre_race::Sourced::measured(false),
    // `craft+0x61c == 0` gives the rebound `1.0` (`0x01344e30`'s head) and picks the roll's `-5`
    // out of the pair at `0x0186e8f0`.
    grid_damped: oag_title::pre_race::Sourced::measured(true),
};

/// The same probes with the trailing ray on and the brakes off, in the modes `0x8181` names less 6
/// (Zone, Zone Battle, Detonator): `0x01342f12` and `0x01341781`. Read, not flown live. The
/// ray's own pitch torque is not ported (`docs/ghidra/functions/ps4-omega-eu/craft-update.md`).
pub const ZONE_HOVER_RIG: oag_title::hover_rig::HoverRig = oag_title::hover_rig::HoverRig {
    snap: oag_title::pre_race::Sourced::measured(Some(0.5)),
    brakes_off: oag_title::pre_race::Sourced::measured(true),
    ..HOVER_RIG
};

/// The sun lens flare (`FUN_0161d3f0`'s three blocks): the scene's depth in a 0.75 degree cone
/// round the sun, weighted by `SunMask.gnf` and reduced to one term
/// (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`, "Occlusion on Omega"). The five keys
/// Omega adds are read; the H ray keys are authored and never read.
pub const SUN_FLARE: oag_title::sun_flare::SunFlare = oag_title::sun_flare::SunFlare {
    atlas: "/data/tex/lensflare/lensflarecomponents_256x256.gnf",
    rays: "/data/tex/lensflare/lensflarecomponents_rays.gnf",
    h_ray: "/data/tex/lensflare/lensflarecomponent_ray2.gnf",
    occlusion: oag_title::sun_flare::Occlusion::Cone {
        mask: "/data/tex/sunmask.gnf",
        // `pi/2 - 1.5577063` (`0x017f7f80`).
        half_angle: 0.013_09,
        // The `Scale` program's `0x3fa7642a`.
        scale: 1.307_744_3,
        // Chosen, not measured: the empty-`Texture1` reading. The stale-`SunMask` one (1.0)
        // draws a flare on `subway-2048` where the original draws none; neither closes every
        // pair (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`, "Omega's scale on the pairs").
        stale: 0.0,
    },
    authored_scale: true,
    reads_h_ray: false,
    origin: oag_title::Origin::Measured,
};

/// Omega's Zone Battle, inherited from HD and 2048: `NitroRaceManager_ConstructTuning` names the
/// same `Data\XML\DuelStats.xml` and attributes (`zone-battle-rules.md`, "2048 and Omega"); the
/// handling file and the barrier models are the HD-lineage ones under `hdships` and `Weapons`.
/// The stage wrap is HD's, not read on Omega.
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
    stage_wrap_to: 0,
    hull_variant: "_n1",
    default_target: 30,
    // HD's Racebox, which Omega ships (`NitroTarget`, `default="30"`).
    target_slider: Some(r"Data\Plugins\Frontend\Gui\racebox_definition.xml"),
    target_range: None,
};
