//! What an HD race loads before it has opened anything: the default circuit and
//! team.
//!
//! The counterpart of `oag_pulse::race` and `oag_pure::race`, and the shortest
//! of the three, because the interesting result is how little needed saying.
//!
//! # Pulse's entry-name spellings resolve here unchanged
//!
//! A PSARC stores real paths where a WAD stores a name hash, so the two look
//! incompatible. They are not, because
//! [`oag_assets::psarc::Archive`](oag_assets::psarc) folds separators, case and
//! a leading `/` before it looks a path up. So
//! `oag_tables::handling::entry_name("assegai")` produces
//! `Data\Ships\assegai\handlingstats.xml`, which normalises to
//! `data/ships/assegai/handlingstats.xml`, which is what the manifest stores -
//! and `handling::GLOBAL_ENTRY`'s `Data\XML\HandlingStats.xml` reaches
//! `/data/xml/handlingstats.xml` the same way.
//!
//! That is why there is no `handling_stats` helper here and no HD-specific
//! spelling of one. Adding it would be a second copy of a string that already
//! works.
//!
//! **The circuit is the one thing that could not carry over**, and not because
//! of the container: HD calls Talon's Junction `talons_junction` where Pulse
//! calls the same circuit `16_Track`. A name, not a path shape.

/// The two things a race needs before it has opened anything.
pub const DEFAULTS: &oag_title::RaceDefaults = &oag_title::RaceDefaults {
    track: DEFAULT_TRACK,
    team: DEFAULT_TEAM,
    // The directory three of the four titles spell identically; Wipeout 2048 is
    // the one that does not. See `oag_title::RaceDefaults::ship_dir`.
    ship_dir: oag_title::race::SHIP_DIR,
    ship_hull: "Ship",
    // The same directory: this title keeps a team's tuning beside its models.
    handling_dir: oag_title::race::SHIP_DIR,
    effect_dir: oag_title::race::EFFECT_DIR,
    effect_dir_by_circuit: &[],
    hull_by_track_type: &[],
    circuit_kinds: &["Race"],
    circuit_lineages: &[],
    // `true`: unverified, see `ZONE_TRACKS`'s own docs and
    // `oag_title::ZoneCircuit::Separate`'s - a play-based lead says ordinary
    // HD/Fury circuits belong in the Zone picker too, not just these four.
    zone: oag_title::ZoneCircuit::Separate(ZONE_TRACKS, true),
    zone_craft: ZONE_CRAFT,
    // Not measured: HD's `Team Selection` was not read in Zone, so Pulse's rule.
    zone_team_step: oag_title::ZoneTeamStep::Offered,
    // **Not a claim HD has no boost plume** - HD ships `EF_Boost`, a subtree
    // inside `engineflare.vex` rather than a standalone `.vex`, so there is
    // no per-team stem to name here at all. It loads and draws through
    // `livery::flare::per_team`/`authored_flare`, which this field neither
    // reaches nor gates - see `docs/rendering/trail-ribbon.md`.
    boost: None,
    sounds: SOUND_BANKS,
    zone_announcer: Some(ZONE_ANNOUNCER),
    eliminator_skin: None,
    // The cues and triggers are measured (`ready`, `HBEAT`, `go`); the 180 tick spacing is Pulse's,
    // inherited: see `COUNTDOWN_VOICE`.
    countdown_voice: Some(COUNTDOWN_VOICE),
    // Zone's race manager clears the HUD's draw gate (`hud+0x115`) on the grid and sets it in
    // the released phase; read in the executable and on RPCS3 (`hud-start-gate.md`).
    // The HUD keeps drawing while looking back, swapped to its look-back layer
    // (`oag_hud::reverse_view`; `docs/ghidra/functions/psp-pulse-usa/look-back.md`, "Other titles").
    look_back_hides_hud: oag_title::pre_race::Sourced::measured(false),
    // No rise and the chase rigs' speed term
    // (`docs/ghidra/functions/psp-pulse-usa/look-back.md`, "The rig's per-title terms").
    look_back_rig: oag_title::look_back::LookBackRig {
        rise: oag_title::pre_race::Sourced::measured(0.0),
        speed_widen: oag_title::pre_race::Sourced::measured(true),
    },
    hud_waits_for_go: oag_title::pre_race::Sourced::measured(&["zone"]),
    // Read in the craft update and measured on three RPCS3 boots (2026-10-08): the hover target is
    // clamped low through the flyby and countdown and released after the green light. See
    // `docs/ghidra/functions/ps3-hdfury-eu/hover-target.md`.
    launch_hover: Some(&LAUNCH_HOVER),
    hover_rig: Some(&HOVER_RIG),
    zone_hover_rig: Some(&ZONE_HOVER_RIG),
    zone_handling: Some(&ZONE_HANDLING),
    craft_laws: Some(&CRAFT_LAWS),
    hull_shake: Some(oag_title::pre_race::Sourced::measured(
        oag_title::hull_shake::HullShake::HD,
    )),
    autopilot_engine: oag_title::autopilot_engine::MEASURED,
    opponent_autopilot: oag_title::opponent_autopilot::BY_CLASS_AND_DIFFICULTY,
    // HD's own driver, Pulse's with five gated branches, flown in the
    // campaign: read off the executable and its thrust law reproduced on 83
    // live samples, `docs/ghidra/functions/ps3-hdfury-eu/ai-controls.md`.
    original_opponent: true,
    original_driver: Some(&ORIGINAL_DRIVER),
    ambient_skill_from_circuit: oag_title::Rule::UNREAD,
    zone_class_announcer: Some(ZONE_CLASS_ANNOUNCER),
    // One title-wide table over an ordinary circuit, the DLC3 table on the
    // four Zone circuits: `Environment_LoadRaceScene`'s own split. See
    // `ZONE_CIRCUIT_PALETTE`.
    zone_palette: Some(oag_title::ZonePalette::TitleWide {
        entry: ZONE_PALETTE,
        zone_circuits: ZONE_TRACKS,
        zone_circuit_entry: ZONE_CIRCUIT_PALETTE,
    }),
    // Recovered 2026-08-31, and the writer of `craftArray[n]->+0x640` with it.
    // See `ZONE_STAGES`.
    zone_stages: Some(ZONE_STAGES),
    // Read off `Environment_UpdateStageBlend` and reproduced live - see
    // `ZONE_TRANSITION`.
    zone_transition: Some(ZONE_TRANSITION),
    zone_frame: Some(ZONE_FRAME),
    zoom_ring: Some(&ZOOM_RING),
    borrows_zoom_ring: false,
    // `FE_GHOST`, the `GhostOption` list on the Time Trial and Speed Lap pause screens
    // (`crate::pause_menu`), is the ghost ship's visibility; HD authors no other of the three.
    game_options: oag_title::race::GameOptions {
        ship_visible: true,
        auto_load: false,
        multiplayer_tags: false,
    },
    zone_stage_textures: Some(ZONE_STAGE_TEXTURES),
    zone_fallback: None,
    zone_sky: Some(ZONE_SKY),
    detonator: Some(DETONATOR),
    team_variants: Some(&TEAM_VARIANTS),
    guest_roster: None,
    // HD/Fury's own reskins are `team_variants`' own measured shape - a
    // second directory, not a second file inside one - so there is nothing
    // for this third axis to add. See `oag_title::race::HullVariant`.
    hull_variants: None,
    // Four, the same shape Pulse has and for the same reason. HD's global
    // `handlingstats.xml` authors five `<GlobalClass>` rungs with `VECTOR`
    // first - identical to both Pulse pressings - and **no HD team file
    // carries a `<Class name="VECTOR">`** either. So on the one title whose
    // ladder was supposed to begin at Vector, the per-team shape is Pulse's
    // exactly. See `docs/formats/handling-stats.md`.
    // Chosen, not measured: the definition of "fresh" is this project's. See
    // `FRESH_PROFILE_VARIANT`.
    fresh_team: None,
    fresh_variant: Some(oag_title::race::FreshVariant {
        variant: FRESH_PROFILE_VARIANT,
        origin: oag_title::Origin::Chosen,
    }),
    speed_classes: Some(oag_title::SpeedClasses {
        names: oag_title::SpeedClasses::PULSE_LADDER,
        union_only: &[],
    }),
};

/// The twelve teams a Wipeout HD/Fury race can pick, spelled the way
/// `Data\Plugins\PI001\Definition.xml`'s own `PI_Team` locations do -
/// confirmed against the manifest, case-folded the same way
/// [`DEFAULT_TEAM`]'s own lowercase spelling is.
pub const TEAMS: [&str; 12] = [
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

/// Every one of [`TEAMS`] ships three directories, not one - confirmed
/// against the manifest for all twelve:
/// the HD Fury variant check. The unsuffixed one is
/// the classic HD hull; `_c1` and `_n1` are Fury's two reskins - "the
/// concept skin" and "the nitro one" respectively, in the words
/// `race/load.rs`'s own `hd_trail_red` already used for the flag that reads
/// these exact suffixes to decide a craft's trail colour.
///
/// **Not `detonator`** - a thirteenth directory beside these thirty-six,
/// and Detonator mode's own craft rather than a variant of any of the
/// twelve; excluded from [`TEAMS`] and from this table both.
pub const TEAM_VARIANTS: oag_title::TeamVariants = oag_title::TeamVariants {
    teams: &TEAMS,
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
    // Static read of the executable, confidence 55; see
    // `docs/ghidra/functions/ps3-hdfury-eu/opponent-handling.md`.
    opponents_match_player_variant: true,
};

/// The model row Ship Select opens on for a profile that has never chosen
/// one - the `_c1` directory, the `concept1` model.
///
/// **Measured on RPCS3, 2026-09-29, confidence 90**: with `savedata` empty
/// (the first-boot dialogs `EpilepsyWarning` and `FirstPlay` answered), both
/// the Fury campaign's `Team Selection` and Racebox's open on the third
/// `HexSelection` row with `Feisar` reading `080`/`085`/`*`/`080`, which is
/// `concept1`'s `8/8.5/10/8` and not `normal`'s `7/8/10/8`. Two routes, one
/// boot each, on top of the earlier fresh-profile frame. **What is not
/// measured**: a profile that already holds a save opened on `normal` on the
/// same disc, so the original remembers something - what, and where, is
/// unread - and the classic hull cannot be the default everywhere.
/// `oag_game::settings::Race::opening_variant` applies this to a profile
/// that has not picked a model yet, which is **chosen, not measured** as the
/// definition of "fresh" here.
pub const FRESH_PROFILE_VARIANT: &str = "_c1";

/// Wipeout HD/Fury's zone-number to speed-class ladder, read out of the
/// executable.
///
/// # The evidence
///
/// Full working, addresses and a reproduce script in
/// [zone-speed-class-table.md]. In short: `g_ZoneSpeedClassTable`
/// (`0x00860d44`) is fourteen 8-byte records of
/// `{ u32 zoneThreshold, u32 stringIdPointer }` with the thresholds strictly
/// descending to zero, and `Hud_UpdateZoneSpeedClass` (`0x00049718`) walks it
/// from the top and stops at the first record the zone counter has reached.
/// The record count is a literal `14` in the instruction stream
/// (`ZoneSpeedClassTable_Count`, `0x00083490`), so where the run ends is read
/// rather than inferred, and the fourteen string pointers are the only
/// references to those ids anywhere in the image.
///
/// The names below are **string-table ids**, resolved through the language
/// plugin the same way an `idstring` caption is - `MSC_SVENOM` is `SUB-VENOM`,
/// `Venom` is `VENOM`, `IG_HUD_MACH1` is `MACH 1`. That is the same convention
/// [`oag_2048::race::ZONE_STAGES`] uses for its own `MX_CLASS` family.
///
/// # Why it was found, and what it closed on the way
///
/// The search was for the *HUD*: a Zone race names the current speed class
/// beside the zone number, and nothing here could say which class a zone runs
/// at. The walker turned out to end with `stw r3, 0x640(r29)` where `r3` is
/// `14 - i` - **the writer of the per-craft stage field
/// `Environment_UpdateStageBlend` reads**, which
/// `docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md` had
/// recorded as unfound and which was the one thing between this port and a Zone
/// race whose colour grade escalates. So HD has the same architecture 2048 does
/// and for the same reason: **the HUD widget drives the grade**.
///
/// `14 - i` lands on `zonemode.effectsettings`' own fifteen rungs exactly -
/// record 13 (`MSC_SVENOM`) on `1 Sub Venom`, record 0 (`IG_HUD_SUPSON`) on
/// `14 Supersonic`, and all twelve between - which is fourteen independent
/// agreements between a table in `.data` and a table in an asset file.
///
/// # Confidence 88, and three checks come from the running game
///
/// The compared value is a float, so the instruction stream alone does not say
/// what it counts. Three observations of the original pin it, on different rows:
/// a Zone frame the maintainer supplied reads `SUB-VENOM` at zone 1 (record
/// 13's band is `[0, 2)`), and the maintainer's own play names **zone 2 as
/// already Venom, explicitly as the exception to "not every zone is a speed
/// class bump"** - record 12's band is the single zone `2`. A second frame, at
/// zone 8, reads `SUB-RAPIER` on the current row and `RAPIER` four rows down on
/// zone `12`, which is record 9's `[7, 12)` band and record 8's threshold
/// exactly. A one-zone band in the middle of a table whose others run 2 to 15
/// wide is not something a wrong reading lands on, and a five-zone band with its
/// upper boundary named is a check the table was written before anyone had.
///
/// # It is not 2048's table
///
/// [`oag_2048::race::ZONE_STAGES`] is seventeen records with a sentinel and
/// bands of `0`-`1`, `2`-`8`, `9`-`16`, then every five. This is fourteen
/// records, no sentinel, and bands of `0`-`1`, `2`, `3`-`4`, `5`-`6`, `7`-`11`,
/// widening to fifteen at the top. Same character, different numbers; neither
/// is a copy of the other.
///
/// [zone-speed-class-table.md]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/ghidra/functions/ps3-hdfury-eu/zone-speed-class-table.md
/// [`oag_2048::race::ZONE_STAGES`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/2048/src/race.rs
pub const ZONE_STAGES: &oag_title::ZoneStages = &oag_title::ZoneStages {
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

/// How a Zone stage change sweeps the world on this title: a sphere out of the
/// local craft, and a colour weight beside it.
///
/// **Every number is the executable's own**, none authored on the disc and
/// none chosen here. `Environment_UpdateStageBlend` (`0x003da540`) writes
/// `radius = 0.1f` on the commit and copies the start speed from the entry's
/// `+0x0c`; the `.data` image initialises that field to `0.5f` and the
/// acceleration at `+0x14` to `0.1f` (the two developer-only schema keys
/// `Transition start speed` and `Transition acceleration` would overwrite
/// them and no shipped file authors either); the cap is the literal `20000.0f`
/// at TOC slot `0x008b7c24`, and the weight step the literal `0.01f` at
/// `0x008b7c28`. Read at instruction level (confidence 85) and then matched
/// live on RPCS3 at two frame counts and frame to frame (94) - see
/// [zone-effectsettings-loader.md], passes thirty and thirty-one.
///
/// The one thing not measured is the radius's *unit* against this port's own
/// world: the shader compares it to a world-space distance from the craft,
/// and whether the `.rcsmodel` geometry this port draws is in the same units
/// is unverified. It is handed over unscaled.
///
/// [zone-effectsettings-loader.md]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md
pub const ZONE_TRANSITION: &oag_title::ZoneTransition = &oag_title::ZoneTransition {
    start_radius: 0.1,
    start_speed: 0.5,
    acceleration: 0.1,
    radius_cap: 20_000.0,
    weight: oag_title::ZoneWeight::PerFrame(0.01),
    pulse: None,
};

/// What HD/Fury does to a Zone race's frame, whatever the circuit authors.
///
/// `Scene_PrepareFrame`'s Zone arm (`0x003ad8f0`..`0x003ad980`, and `0x003aec34` for the
/// Zone mode id) clears the byte that gates every chunk's lightmap and baked-vertex light
/// sources (`0x003ad8fc`) and copies the bloom values out of the table at `0x008c2ae0` into
/// the settings block, every frame; the ordinary arm writes `Bloom feedback` back to `0.0`
/// (`0x003abb0c`). Read at instruction level and then live on RPCS3 in a Zone race on
/// Vineta K, where the block held every one of them in place of the circuit's own `6.709`
/// boost and `0.5` sizes (confidence 92). `docs/ghidra/functions/ps3-hdfury-eu/zone-frame.md`.
pub const ZONE_FRAME: &oag_title::ZoneFrame = &oag_title::ZoneFrame {
    lit_by_stage_alone: true,
    frame_contribution: 0.5,
    frame_exponent: 0.1,
    alpha_contribution: 1.0,
    adaption_boost: 5.0,
    vertical_size: 1.0,
    horizontal_size: 1.0,
    feedback: -0.4,
    // `Environment_UpdateStageBlend` stores the blended `Track.Base Colour Highlight`
    // times `2.0` (`0x007b1f50`) to the settings block's `+0x510`, `.w` forced to
    // `2 * 0.5`, at `0x003db260`: the hull programs' `iblScalePower`. Live on RPCS3 at two
    // stages of two files (`docs/ghidra/functions/ps3-hdfury-eu/zone-hull-light.md`).
    hull_probe_tint_scale: Some(2.0),
    detonator_arm: true,
    track_fog: true,
    // `viewProj`'s depth column against its `w` column gives `z = k * w - 2 f n / (f - n)`
    // with `k = (f + n) / (f - n)`: near 0.5417, far 5501 on every one of 14 circuit pairs
    // (four digits), near 0.4773 to 0.4805 on the three Detonator pairs
    // (`docs/ghidra/functions/ps3-hdfury-eu/zone-shader.md`, "The glow's depth factor").
    glow_window_near: 0.5417,
    detonator_glow_window_near: 0.479,
    // `Environment_LoadStageTextures` ORs gamma nibble 7 into the strip's address word
    // (`0x003d6dc8`, confidence 75).
    glow_vis_srgb: true,
};

/// HD/Fury's boost and damage zoom-streak ring, `FunkLayerZoom`.
///
/// **Not a motion blur**: a pass an event switches on, a speed pad or a Turbo for
/// about 1.2 s (`E`) or damage for 0.6 s (`P`), and it does not run on speed alone.
/// Every number is one of two kinds, named per field in
/// `docs/ghidra/functions/ps3-hdfury-eu/funklayer-zoom.md`:
///
/// - **Read off the executable and then seen live.** `FunkLayer_RunBloomChain`
///   (`0x003b4690`) builds the history draw's alpha as `10 * F[0] * E` capped at
///   `0.95` (`F[0] = 0.025`, the constants at `0x008b7518` and `0x008b74e8`), crops
///   its sample by `0.05 * E` (the field `+0x18`, written as `0.05 * E` and read
///   live on Talon's Junction and Metropia), and the boost pulse is
///   `EngineFlare_TriggerZoomGlow`/`_UpdateZoomGlow`'s own law, read at 2 ms
///   steps on RPCS3 against the formula.
/// - **Read live from the ring's CPU mesh**: 24 quads, radii `0.62` and `1.5`,
///   tap pulls `0.15` and `0.95`, the damage tint `(1 - 0.9 P, 1 - 0.08 P, 1)`
///   (checked at `P` = 0.34 and 0.82).
///
/// The one-update lag between the pulse and what a captured frame shows is the
/// original's CPU/GPU pipelining and is not modelled.
pub const ZOOM_RING: oag_title::ZoomRing = oag_title::ZoomRing {
    history_weight: 0.25,
    history_weight_cap: 0.95,
    history_crop: 0.05,
    inner_radius: 0.62,
    outer_radius: 1.5,
    segments: 24,
    tap_pull: [0.15, 0.95],
    boost: oag_title::zoom::BoostPulse {
        start: 0.8,
        fall_rate: 8.0 / 7.0,
        slope: 1.25,
        offset: 0.075,
        gain: 5.0,
        decay_per_update: 0.035,
    },
    damage: oag_title::zoom::DamagePulse {
        tint: [0.9, 0.08],
        decay_per_second: 1.666_7,
    },
    jitter: oag_title::zoom::SizeJitter {
        retain: 0.75,
        step: 0.000_2,
        range: 100,
    },
};

/// The cubemap a Zone race draws in place of the circuit's own `sky.gtf`.
///
/// **A file swap, read out of the loader's control flow rather than inferred
/// from the look.** The per-race environment loader (`0x003f3fb0`) tests one
/// byte and takes one of two branches: `Data/Tex/ZoneSky.gtf` by its own name,
/// or the `sky.gtf` beside the circuit under a path it builds. Both branches
/// call the same loader, store the handle into the same slot and fall into the
/// same sampler-state patch, so nothing downstream distinguishes them - the
/// picture is the only thing that changes. Confidence 84, capped there because
/// the reading is static; full evidence in
/// `docs/ghidra/functions/ps3-hdfury-eu/zone-sky.md`.
///
/// **It is a 64x64 cubemap where `01_vineta_k`'s is 2048x2048** - 12,288 bytes
/// of DXT1 against 12,582,912, 1,024 times fewer texels a face - which is the
/// measured form of the maintainer's own observation that a Zone race's sky
/// reads as solid colours or gradients. It
/// is not itself flat: five of its six faces carry hundreds of distinct
/// colours, in the cyan-teal the Zone palette works in.
///
/// **The four Zone arenas' own `sky.gtf` are dead art under this rule.** The
/// branch is either/or, so `zone_1`..`zone_4/sky.gtf` are never what a Zone
/// race shows - which is worth knowing before anyone reaches for them.
pub const ZONE_SKY: &str = "/data/tex/zonesky.gtf";

/// The two fifteen-entry per-stage texture sets a Zone race indexes.
///
/// **Located from the executable's own control flow, not by a name sweep.**
/// `Environment_LoadStageTextures` (`0x003d6dc8`) loads all thirty from a
/// fully-unrolled filename table and stores the handles into two adjacent
/// fifteen-entry arrays; `Scene_PrepareFrame` indexes the first of them for
/// the `zoneTexInner`/`zoneTexOuter` shader parameters, and seven other
/// publishers index the second for the same two. Confidence 82 on the join -
/// `docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md`.
///
/// Fifteen of each, matching [`ZONE_PALETTE`]'s own fifteen stages. The
/// entries are lower-case on this disc, which is what
/// `oag_assets::Archives::read_name` folds anyway.
pub const ZONE_STAGE_TEXTURES: &oag_title::ZoneStageTextures = &oag_title::ZoneStageTextures {
    general: "/data/tex/zonemode",
    track: "/data/tex/zonemodetrack",
    extension: ".gtf",
    stages: 15,
    digits: 1,
    track_single_level: oag_title::Rule::UNREAD,
};

/// `Ship_UpdateDetonatorHullParams`'s reset (`0x00107f20`) stores `1.3` and `1.6` (`0x008a9840`,
/// `0x008a9844`) as the two channels' rates. The craft update maps the EMP's charge to `v` through
/// `0x002a3718` from `0.2` (the constant `0x008a8db4`, TOC `-0x4724`) at the ready count to `1`.
pub const DETONATOR_HULL_CHARGE: oag_title::DetonatorHullCharge = oag_title::DetonatorHullCharge {
    rates: [1.3, 1.6],
    ready_level: 0.2,
};

/// HD's Detonator cannon gauge: `Detonator_UpdateHud` (`0x00067120`) passes the clip, or
/// `trunc((1 - lockout / lockout_total) * 15)` while a reload locks the cannon, to `0x0029d578`,
/// which writes `count / 15` (`0x3d888889`) and blue `(0, 0.1, 1)` or red `(1, 0, 0)`; the hull's bind
/// (`0x0029d458`) leaves a full red gauge, and the update runs while the craft is faster than `10`
/// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-ammo-gauge.md`).
pub const DETONATOR_AMMO_GAUGE: oag_title::DetonatorAmmoGauge = oag_title::DetonatorAmmoGauge {
    rounds: 15.0,
    ready: [0.0, 0.1, 1.0],
    locked: [1.0, 0.0, 0.0],
    bind: ([1.0, 0.0, 0.0], 1.0),
    speed_gate: 10.0,
};

/// Wipeout HD/Fury's Detonator: its grade table, its DLC3 revision on the four Zone
/// circuits, its two fifteen-entry texture sets (`DATA00.PSARC`) and its `0.7` camera.
///
/// `Environment_LoadStageTextures` passes `g_detonator_mode_texture_names` (`0x007b26c8`)
/// instead of Zone's on mode `14`, and its track set `g_detonator_mode_track_texture_names`
/// (`0x007b28b8`) beside it; `Environment_LoadRaceScene` splits the Detonator tables on the
/// same four circuits as Zone's (`docs/formats/effectsettings.md`, "Which HD table a race
/// loads"). The camera scale is `camera.md`'s. Its gate byte `0x009384e1` is unread and taken
/// clear: set, `Environment_UpdateStageBlend` would skip the mode dispatch and never read
/// Detonator's stage counter at all.
pub const DETONATOR: &oag_title::Detonator = &oag_title::Detonator {
    palette: Some(oag_title::ZonePalette::TitleWide {
        entry: "/data/environments/detonatormode.effectsettings",
        zone_circuits: ZONE_TRACKS,
        zone_circuit_entry: "/data/environments/detonatormodedlc3.effectsettings",
    }),
    fallback_palette: None,
    fallback_stage_textures: None,
    stage_textures: Some(&oag_title::ZoneStageTextures {
        general: "/data/tex/detonatormode",
        track: "/data/tex/detonatormodetrack",
        extension: ".gtf",
        stages: 15,
        digits: 1,
        track_single_level: oag_title::Rule::UNREAD,
    }),
    cannon_lights: true,
    emp_light: true,
    emp_borrows_repulsor: false,
    ps2_hud: None,
    // `DetonatorMine_AnimateToMusic`'s `phase = 4.0 * age` (TOC `-0x2bcc`), read live
    // (`detonator-mine-draw.md`, "The spin").
    mine_spin: Some(4.0),
    ammo_gauge: Some(DETONATOR_AMMO_GAUGE),
    hull_charge: Some(DETONATOR_HULL_CHARGE),
    camera_scale: 0.7,
    // A live Detonator frame's hull world matrix in the push buffer, rows of length 0.630 (`0.7 * 0.9`).
    hull_scale: Some(0.63),
    layouts: Some(oag_title::DetonatorLayouts {
        pattern_file: r"Data\XML\DetonatorLayouts\PatternFile.xml",
        gameplay_values: r"Data\XML\DetonatorLayouts\GamePlayValues.xml",
        scoring: r"Data\XML\DetonatorScoring.xml",
    }),
    craft: Some(DETONATOR_CRAFT),
    handling: Some(DETONATOR_HANDLING),
    objects: Some(DETONATOR_OBJECTS),
    // `Craft_ApplySpeedPad`'s mode-14 arm and `Ship_TestWeaponPad` (`detonator-emp.md`, live on
    // RPCS3 for the speed pad, one live charge for the weapon pad).
    pads: oag_title::DetonatorPads {
        speed_pad_charges: oag_title::pre_race::Sourced::measured(true),
        weapon_pad_charges: oag_title::pre_race::Sourced::measured(true),
        replaces_circuit_pads: oag_title::pre_race::Sourced::measured(true),
        circuit_weapon_pad_key: None,
    },
    races_zone_circuit: false,
    // The two names are in `speech_det.bnk` (`DATA00`) and in no other speech bank on the disc;
    // which bank the mode opens is not read, the census places them.
    voices: Some(oag_title::DetonatorVoices {
        bank: "/data/sound/speech_det.bnk",
        ready: "EMPREADY",
        full: "EMPFULL",
    }),
    // `DetonatorHud_BindEmpWidgets` (`0x00082138`) binds it (`detonator-hud.md`, 65).
    binds_emp_ready: oag_title::pre_race::Sourced::measured(true),
    // `Detonator_UpdateHud` (`0x00067120`) compares the cell's thresholds against the score
    // (`detonator-hud.md`, 65).
    shows_medals: oag_title::pre_race::Sourced::measured(true),
    // `DetonatorScoring_Add*` -> `Hud_RaiseScoreFeedback` (`0x00083ba0`) (`detonator-hud.md`, 72).
    floats_score: oag_title::pre_race::Sourced::measured(Some(
        oag_title::eliminator::PopupStyle::HD,
    )),
};

/// HD's Detonator object models (`DetonatorMine_Construct` `0x0013a7d8`,
/// `DetonatorBomb_Construct` `0x00135328`, `WorldManager_Construct` `0x000b8590`;
/// `docs/ghidra/functions/ps3-hdfury-eu/detonator-hull.md`, 82; the pad 70).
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

/// The one Zone hull, in the picked team's livery: the ship loader's mode-6 case substitutes the
/// texture path `zoneship_zone` (`docs/ghidra/functions/ps3-hdfury-eu/zone-craft.md`).
pub const ZONE_CRAFT: oag_title::ZoneCraft = oag_title::ZoneCraft::OwnShipAt {
    root: oag_title::race::SHIP_DIR,
    ship: ZONE_SHIP,
    livery_key: "zoneship_zone",
};

/// HD's Detonator craft: one hull at `/data/ships/detonator/ship.vex` for every team, wearing the
/// team's `zoneship_<team>` livery, `zoneship_faisar` where the team authors none
/// (`Ship_ReloadModelForSkin`, mode `0xe`;
/// `docs/ghidra/functions/ps3-hdfury-eu/detonator-hull.md`, "The hull", 82; the livery 78).
pub const DETONATOR_CRAFT: oag_title::DetonatorCraft = oag_title::DetonatorCraft {
    hull: oag_title::ZoneCraft::OwnShipAt {
        root: r"Data\Ships",
        ship: "detonator",
        livery_key: "zoneship_zone",
    },
    livery_fallback: Some("zoneship_faisar"),
    engine_light: ZONE_CRAFT,
    own_hull: &[],
};

/// HD's Detonator handling: `Team_LoadHandlingStats` (`0x001e6ff8`) tests mode `0xe` before the
/// Zone mask, so a Detonator craft reads its own classless file, never Zone's
/// (`detonator-hull.md`, "The handling file", 82). The unauthored values are Zone's own, read
/// live, since both files author the same blocks ([`ZONE_HANDLING`]).
pub const DETONATOR_HANDLING: oag_title::zone_handling::ZoneHandling =
    oag_title::zone_handling::ZoneHandling {
        entry: oag_title::pre_race::Sourced::measured("/data/ships/detonator/handlingstats.xml"),
        landing_rebound: ZONE_HANDLING.landing_rebound,
        rebound_jump_time: ZONE_HANDLING.rebound_jump_time,
    };

/// Wipeout HD/Fury's Zone milestone announcer.
///
/// `Data\Sound\speech_zone.bnk` names fifteen numbered cues -
/// every five zones to 50, then every ten to 100 - a third ladder, not Pulse's
/// or Pure's re-read. It also carries a `ready`/`321_GO`/`go` countdown set and
/// the fourteen `MR_*` speed-class lines [`ZONE_CLASS_ANNOUNCER`] wires - see
/// `docs/formats/psp-audio.md#speech_zonebnk-names-the-zone-announcer-one-ladder-per-title`.
/// No call site has been read on this title's own executable, the same
/// standing [`oag_title::ZoneCraft`] and [`oag_title::ZoneCircuit`] already
/// have here.
pub const ZONE_ANNOUNCER: &oag_title::ZoneAnnouncer = &oag_title::ZoneAnnouncer {
    bank: r"Data\Sound\speech_zone.bnk",
    milestones: &[5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 70, 80, 90, 100],
    tick: oag_title::SequenceTick::Ps3,
};

/// Wipeout HD/Fury's Zone **speed-class** announcer - the voice line called
/// on a speed-class step, not a zone-count milestone - and the `light_wipe`
/// tone keyed with it. See [`oag_title::ZoneClassAnnouncer`] for the evidence.
pub const ZONE_CLASS_ANNOUNCER: &oag_title::ZoneClassAnnouncer = &oag_title::ZoneClassAnnouncer {
    bank: r"Data\Sound\speech_zone.bnk",
    classes: &[
        "MR_SVE", "MR_VEN", "MR_SFL", "MR_FLA", "MR_SRA", "MR_RAP", "MR_SPH", "MR_PHA", "MR_SUP",
        "MR_ZEN", "MR_SUZ", "MR_Z_SUB", "MR_Z_M1", "MR_Z_SUP",
    ],
    tick: oag_title::SequenceTick::Ps3,
    // The race's environment-bank slot (`*0x00b6cc50`), `env0_zone.bnk` in Zone.
    tone: Some(oag_title::ZoneClassTone {
        bank: r"Data\Sound\env0_zone.bnk",
        cue: "light_wipe",
        tick: oag_title::SequenceTick::Ps3,
    }),
};

/// Where each race cue lives, and the one title where two of them move.
///
/// Measured off the disc rather than assumed from Pulse: the seven PSARCs hold
/// 18 distinct `.bnk` names and **`hud.bnk` is not among them**. `SPEEDUPPAD`
/// is in `weapons.bnk` here, and the ship bank is `shiphd.bnk`.
///
/// Spelled `Data\Sound\...` even though a PSARC stores `/data/sound/...`,
/// because [`oag_assets::psarc`] folds case and separators - so one spelling
/// reaches every container in the lineage and no caller branches on the disc.
///
/// **`ship_zone` is `shiphd.bnk` because HD ships no separate Zone ship bank.**
/// Its Zone content is `env0_zone.bnk` and `speech_zone.bnk`, which are a
/// circuit and a voice-over; there is no `shiphd_zone.bnk` to point at, and
/// "the same bank" is the honest answer rather than a fallback.
///
/// **HD has no `~ENGINE`.** Its ship audio is a per-event set - `c_CShipWall`,
/// `c_CShipShip`, `c_GShipShip`, `c_ElecArcA`..`D`, `c_CrackLoopL/C/R` - which
/// is a different design and not a renamed cue, so no field here can supply it
/// and the loader reports the miss. See `docs/formats/psp-audio.md`.
pub const SOUND_BANKS: &oag_title::SoundBanks = &oag_title::SoundBanks {
    // HD's hardware gain is `K * cue^2 * waveform^2` (`oag_sound::hd_mix::PSP_UNITY`).
    cue_level_law: oag_title::pre_race::Sourced::measured(
        oag_title::group_volume::GroupVolumeLaw::Squared,
    ),
    hud: r"Data\Sound\weapons.bnk",
    ship: r"Data\Sound\shiphd.bnk",
    ship_zone: r"Data\Sound\shiphd.bnk",
    weapons: r"Data\Sound\weapons.bnk",
    speech: r"Data\Sound\speech.bnk",
    // `frontend.bnk` is the first bank `0x00301338` loads. The names and the
    // events that play them are `docs/ghidra/functions/ps3-hdfury-eu/menu-sounds.md`.
    frontend: Some(oag_title::FrontEndSounds {
        hashed: None,
        bank: r"Data\Sound\frontend.bnk",
        cues: oag_title::MenuCues {
            up: "navUp",
            down: "navDown",
            left: "navLeft",
            right: "navRight",
            step_left: "navLeft",
            step_right: "navRight",
            accept: oag_title::StyledCue {
                plain: "accept",
                fury: "accept_fury",
            },
            decline: oag_title::StyledCue {
                plain: "reject",
                fury: "reject_fury",
            },
            pause_accepts: true,
            touch: None,
        },
        // `speech_results.bnk` is the second boot bank; `EndRaceResults` (`0x0022e3d0`) and
        // `EndRacePhoto` (`0x0021ea10`) play it. `docs/ghidra/functions/ps3-hdfury-eu/endrace-voices.md`.
        results: Some(oag_title::ResultsVoices {
            bank: r"Data\Sound\speech_results.bnk",
            law: oag_title::ResultsLaw {
                tournament: oag_title::TournamentPlace::OnEntry,
                place_in_campaign: false,
                // HD's `EndRace Photo` plays the medal; this flow has no such screen, so the
                // first screen it shows does. Chosen, not measured.
                medal_screen: oag_title::MedalScreen::Results,
            },
        }),
        voices: None,
    }),
    // The banks a circuit's nodes spell besides their own, each named by the
    // executable: the sound manager's constructor loads `generaltrack`,
    // `voppler` and `speech_PreRaceChatter` (label `radios`) for the whole
    // session, and the race-bank table holds `crowd.bnk` beside `ShipHD.bnk`
    // (`docs/formats/hd-audio.md`). They sit in `Data\Sound\` with every other
    // HD bank, not in Pulse's or 2048's directory.
    track: oag_title::TrackBanks {
        shared: &[
            r"Data\Sound\generaltrack.bnk",
            r"Data\Sound\voppler.bnk",
            r"Data\Sound\crowd.bnk",
            r"Data\Sound\speech_preracechatter.bnk",
            r"Data\Sound\shiphd.bnk",
        ],
        circuit: oag_title::CircuitBanks::BesideTrack,
        origin: oag_title::Origin::Measured,
    },
    crossfade: None,
    wwise: None,
    vr: None,
    pad_refused: None,
    hashed_cues: None,
    hashed_contact_cues: None,
    leach_attach: oag_title::LeachAttachEmitter::OwnerCraft,
    emitter_ranges: None,
};

/// The ship directory a Zone race flies out of.
///
/// **Shaped like Pure's and not like Pulse's**, which is what gave
/// [`oag_title::ZoneCraft`] its third measurement and so its licence to exist:
/// Zone has a ship directory of its own, and the player's team choice does not
/// reach the hull.
///
/// This name was already on the disc's roster before anything wanted it -
/// `zone` is one of the four [`crate::names::MODE_SHIPS`], read off the manifest
/// beside `detonator`, `zone battle` and `test`, and that listing already
/// recorded the shape of the finding: **the mode ships author no `<Class>` block
/// at all** where every team file authors four.
/// `crates/assets/tests/hd_psarc_ground_truth.rs` asserts exactly that and names
/// `zone` as one of the two classless ones.
///
/// `/data/ships/zone/ship.vex` resolves and decodes - 29 meshes, 29,678
/// triangles through its `.rcsmodel` sibling, probed 2026-08-19. Confidence
/// **94** for the name. Game mode 6 (Zone) names `Data\Ships\Zone\Ship.vex` in
/// `Ship_ReloadModelForSkin` (`0x000dbdc8`) without reading the craft
/// (`docs/ghidra/functions/ps3-hdfury-eu/zone-craft.md`).
///
/// Spelled without a leading slash and capitalised the way Pulse spells a team,
/// because it goes through `oag_pulse::race::ships::entry_name` like every other
/// hull and a PSARC folds case and separators - see this module's own docs.
/// `Data\Ships\zone\Ship.vex` normalises onto `data/ships/zone/ship.vex`, which
/// is what the manifest stores.
pub const ZONE_SHIP: &str = "zone";

/// The per-stage colour grade a Zone race climbs on an ordinary circuit.
///
/// **Not per-circuit**: one file for every ordinary circuit, which is what makes
/// Zone usable on them at all - the arrangement
/// [`oag_title::ZoneCircuit::Separate`]'s own `also_race_circuits` flag
/// already asserts for this title. 21,160 bytes, fifteen stages named `Start`
/// through `Supersonic`, parsed by `oag_tables::effectsettings` and checked
/// against the disc in `effectsettings_ground_truth.rs`. The four Zone
/// circuits take [`ZONE_CIRCUIT_PALETTE`] instead.
pub const ZONE_PALETTE: &str = "/data/environments/zonemode.effectsettings";

/// The stage table a Zone race takes on one of the four [`ZONE_TRACKS`].
///
/// `Environment_LoadRaceScene` (`0x003f3fb0`) compares the race's track id
/// against `25_Track`..`28_Track` (the table at `0x008b8104`, a case-blind
/// compare at `0x0043e838`) and on a match loads
/// `Data/Environments/ZoneModeDLC3.effectSettings`, otherwise
/// `ZoneMode.effectSettings` (the path table at `0x008b8114`). Confidence 88:
/// read off the branch, and this table's stage 3 `Sun colour`
/// `1.143733 1.091405 1.906221` is the live `directionalLight0Colour` read on
/// RPCS3 in a `zone_1` race at `Sub Flash`, where the base table authors
/// `1 1 1`. Evidence: `docs/ghidra/functions/ps3-hdfury-eu/zone-palette-select.md`.
///
/// Its second half (the `Scene.*`/`Track.*` gradients and middle colours, the
/// EQ, aurora and Detonator colours) is parsed and reported; it carries 48 keys
/// a stage where the base file carries 23.
pub const ZONE_CIRCUIT_PALETTE: &str = "/data/environments/zonemodedlc3.effectsettings";

/// The circuit a Zone race loads when the caller names none.
///
/// **HD is shaped like Pure here, not like Pulse**: Zone runs on circuits of its
/// own rather than on a second `.vex` inside a race circuit's directory. Four of
/// them, and this build already knew their names without knowing what they were
/// for - `zone_1` through `zone_4` are four of the sixteen entries in
/// [`crate::names::ENVIRONMENTS`], which `crates/hd/tests/hd_title_ground_truth.rs`
/// re-derives from the manifest rather than trusting. Each holds a plain
/// `track.vex`, the same as every other environment on the disc.
///
/// `zone_1` for the reason [`DEFAULT_TRACK`] gives for Talon's Junction inverted:
/// there is no capture to match here, so the disc's own ordering answers.
///
/// **What is *not* claimed** is which of the four a player reaches first, or how
/// they are unlocked. Pure declares that in its plugin definition and HD's
/// track-selection XML has not been read - see [`crate::names::ENVIRONMENTS`],
/// which says the same about the sixteen. This is a name that resolves, nothing
/// more.
pub const DEFAULT_ZONE_TRACK: &str = "/data/environments/zone_1/track.vex";

/// The rest of [`DEFAULT_ZONE_TRACK`]'s siblings, on the same terms.
///
/// **The pairing is a measurement, not an assumption.** `DATA00`'s own
/// `PI_Track` order names `25_Track`..`28_Track` as HD's four Zone circuits -
/// `docs/formats/hd-frontend.md` records that much already - and reading
/// each one's `location` off the disc pairs them in file order:
/// `25_Track`/`Zone_1`, `26_Track`/`Zone_2`, `27_Track`/`Zone_3`,
/// `28_Track`/`Zone_4`, probed 2026-08-27 against
/// `hdfury-ps3-eu-dec.iso`. Each holds a plain `track.vex`, the same as
/// [`DEFAULT_ZONE_TRACK`]'s own.
///
/// **Not `type="Zone"` the way Pure declares its four.** All four of
/// `25_Track`..`28_Track` are `type="Race"`, carrying a separate
/// `zone="true"` flag instead - confirmed 2026-08-28 against
/// `Data\Plugins\frontend\definition.xml`: exactly four `zone="true"`
/// attributes appear in the file, out of 28 `PI_Track` entries total, and
/// they are these four and only these four. So a caller asking this title's
/// definition for `type="Zone"` entries the way it would ask Pure's gets
/// nothing back; [`oag_title::ZoneCircuit::menu_tracks`] asks by this list's
/// own names instead, which is shape-agnostic and works on both.
///
/// **Not generic "Zone" placeholders either.** Read against `DATA06`'s copy
/// of `entries.xml` - the one that names all 28 `PI_Track` ids, see
/// `oag_game::language::CircuitNames`'s own docs - `25_Track`..`28_Track`
/// resolve to four real, distinct track names: Pro Tozo, Mallavol, Corridon
/// 12 and Syncopia. None of the four ever appears with a `reversed="true"`
/// sibling, unlike every one of the other twelve HD/Fury circuits, which is
/// consistent with genuinely Zone-exclusive content rather than a
/// placeholder directory. Confirmed 2026-08-28.
pub const ZONE_TRACK_2: &str = "/data/environments/zone_2/track.vex";
/// See [`ZONE_TRACK_2`].
pub const ZONE_TRACK_3: &str = "/data/environments/zone_3/track.vex";
/// See [`ZONE_TRACK_2`].
pub const ZONE_TRACK_4: &str = "/data/environments/zone_4/track.vex";

/// Every Zone-exclusive circuit this title has, [`DEFAULT_ZONE_TRACK`] first.
///
/// What [`DEFAULTS`] hands [`oag_title::ZoneCircuit::Separate`]. A caller
/// naming one of these four directly gets it honoured in Zone mode; naming
/// anything else falls back to [`DEFAULT_ZONE_TRACK`] **only when it also
/// names none of HD's ordinary race circuits** - `DEFAULTS.zone` wires
/// `also_race_circuits: true`, so a menu naming Anulpha Pass or Moa Therma
/// (both ordinary, neither in this list) gets that circuit honoured too, on
/// a play-based lead rather than disc evidence. See
/// [`oag_title::ZoneCircuit::variant_of`] and [`oag_title::ZoneCircuit::Separate`]'s
/// own docs for what backs `also_race_circuits` and what does not yet.
pub const ZONE_TRACKS: &[&str] = &[DEFAULT_ZONE_TRACK, ZONE_TRACK_2, ZONE_TRACK_3, ZONE_TRACK_4];

/// The circuit a race loads when the caller names none.
///
/// **Talon's Junction, and the reason is that it is the same circuit as Pulse's
/// `16_Track` in the same world coordinates** - checked in
/// `crates/assets/tests/hd_psarc_ground_truth.rs`, which loads both and compares
/// their bounds and start positions. So an HD run and an existing Pulse capture
/// are directly comparable, which is worth more here than picking the disc's own
/// opening circuit would be.
///
/// It is also the circuit this project has read end to end on HD: 826 nodes, an
/// 862-point spline, 400 collision objects, 18 speedup and 9 weapon pads.
///
/// Spelled as the archive stores it, leading slash and all. Any spelling would
/// resolve - see this module's docs - and the stored one is the one a reader can
/// grep the manifest for.
pub const DEFAULT_TRACK: &str = "/data/environments/talons_junction/track.vex";

/// The team whose `handlingstats.xml` a race uses by default.
///
/// **Assegai, as on both PSP titles, and lowercase, as HD spells it.** Sharing
/// the default across all three titles is deliberate: every PPSSPP capture under
/// `data/traces/` was taken with Assegai, so a default that matched would leave
/// the three `--race` runs differing in one thing rather than two.
///
/// The claim about HD specifically is only that the disc carries the team:
/// `/data/ships/assegai/handlingstats.xml` is in `DATA02`, and it parses with
/// Pulse's schema. Nothing about Assegai is HD's own preference.
pub const DEFAULT_TEAM: &str = "assegai";

/// Where Wipeout HD/Fury keeps each weapon's own body model.
///
/// **Every entry is the executable's own string**, not a guess: `strings -a`
/// over `EBOOT.elf` names every one of these under `Data\Weapons\`, and each
/// resolves on `hdfury-ps3-eu-dec.iso` as a `.vex`/`.rcsmodel` pair (checked
/// against the full entry dump, `/data/weapons/<name>.vex` and
/// `/data/weapons/<name>.rcsmodel` both present, lowercase as every PSARC
/// entry is - see `docs/ghidra/functions/ps3-hdfury-eu/plasma.md`).
/// `mesh::rcs::build` is what a PS3 `.vex`'s external-geometry branch needs
/// for all of them - see `oag_raceplay::load::weapon_models`.
pub const WEAPON_MODELS: &oag_title::weapons::WeaponModels = &oag_title::weapons::WeaponModels {
    rocket: Some(r"Data\Weapons\hd_Rocket.vex"),
    mine: Some(r"Data\Weapons\HD_Mine.vex"),
    bomb: Some(r"Data\Weapons\HD_Bomb.vex"),
    // **On HD the name is the truth**: a flash at the craft's `cannon_flash`
    // locator for the round's first 0.1 s, not a body riding the round the
    // way Pulse's same-named file is - see `CANNON_LOOK` below.
    cannon: Some(r"Data\Weapons\hd_muzzleflash.vex"),
    // `PlasmaManager_Update` places this every tick the bolt is live or
    // charging - see `docs/ghidra/functions/ps3-hdfury-eu/plasma.md`.
    plasma_ball: Some(r"Data\Weapons\HD_plasma_ball.vex"),
    plasma_blast_pulse: None,
    disruptor_halo: None,
    disruptor_craft: None,
    // `WeaponExplosions_Start` (`0x00127cd0`) loads these three, in this
    // order, into `+0x54`/`+0x58`/`+0x5c` - see plasma.md's own "detonation"
    // section for the ease each one is scrubbed by.
    plasma_blast_hd: Some(oag_title::weapons::HdPlasmaBlast {
        ring: r"Data\Weapons\HD_plasma_ring.vex",
        sphere: r"Data\Weapons\HD_plasma_sphere.vex",
        halo: r"Data\Weapons\HD_plasma_halo.vex",
    }),
    bomb_blast_pulse: None,
    // `NormalBomb`'s blast object loads these four, the last eight times
    // over - `docs/ghidra/functions/ps3-hdfury-eu/weapons.md`, 2026-10-07.
    // `halo` is the armed bomb's own model, not the blast's; it is drawn while
    // the bomb is laid, not after it trips.
    bomb_blast_hd: Some(oag_title::weapons::HdBombBlast {
        sphere: r"Data\Weapons\HD_bomb_sphere.vex",
        sphere_white: r"Data\Weapons\HD_bomb_sphere_white.vex",
        bloom_ring: r"Data\Weapons\hd_bomb_sphere_bloomring.vex",
        shockwaves: r"Data\Weapons\hd_bomb_shockwaves.vex",
        halo: r"Data\Weapons\HD_bomb_halo.vex",
    }),
    // `MissileManager`'s explosion pool loads this (`0x00154cf0`); entered only
    // when a missile reaches a craft - `weapons.md`, 2026-10-07 (`hd-weapon-fx`).
    missile_blast_hd: Some(r"Data\Weapons\HD_missile_explosion.vex"),
    // Named, not wired - see `oag_raceplay::load::weapon_models`'s own doc
    // comment for what placing this would need and where reading it stopped.
    // HD hands the Repulser out, but its own field-model law is unread.
    repulser_field: None,
    // `EBOOT.elf` carries no `MagEffect` string at all.
    mag_floor: None,
    // `MagstripWake_Construct` (`0x0010a0c0`) and its two texture literals
    // (`0x007a0d38`, `0x007a0d70`); both files ship in `DATA02.PSARC`. See
    // `docs/ghidra/functions/ps3-hdfury-eu/magstrip-wake.md`. Omega's
    // `oag_omega::weapons::WEAPON_MODELS` names the same pair as `.gnf`.
    magstrip_wake: Some(oag_title::weapons::MagstripWake {
        atlas: r"Data\Tex\HD_electric_arc_8x8.gtf",
        contact: r"Data\Tex\HD_ElectricArc_Contact.gtf",
    }),
    magstrip_pob: false,
    // `RibbonEffects_LoadOpacityRamp` (`0x002c38a8`) names the ramp; the
    // texture is `hd_rockettrail.rcsmaterial`'s `Texture2`, the one its
    // program samples once the frame clock passes 3.3 s, which is all of a
    // race. See `docs/ghidra/functions/ps3-hdfury-eu/rocket-trail.md`. Omega
    // computes its own table instead.
    rocket_trail: Some(oag_title::weapons::RocketTrail {
        texture: "Data/RibbonEffects/textures/smoke_trails_frame2_alpha.gtf",
        opacity_ramp: oag_title::weapons::OpacityRampSource::Entry(
            "Data/RibbonEffects/textures/smoke_trails_opacity_ramp.tga",
        ),
    }),
    // The Missile's four `FatLine` elements: `Missile_Init_q` (`0x0011c5d0`)
    // takes two of `RibbonEffects` pool `+0x50` (the stub) and two of pool `+0x68`
    // (the helix), and `FatLine_PushChains` (`0x002ab9d0`) lays their nodes. The
    // numbers are the two static config blocks at `0x00920fd0` and `0x00921010`,
    // read from the ELF; the texture is the blocks' own `ThickLine_Red.gtf`. See
    // `docs/ghidra/functions/ps3-hdfury-eu/missile-ribbon.md`.
    missile_trail: Some(oag_title::weapons::MissileTrail {
        texture: "Data/Tex/ThickLine_Red.gtf",
        stub: oag_title::weapons::FatLineSpec {
            width: [0.5, 0.0],
            lifetime: 0.3,
            u_per_unit: 0.2,
            chains: 1,
            capacity: 50,
            phase_step: 0.0,
            radius: 0.0,
            ramp: false,
        },
        helix: oag_title::weapons::FatLineSpec {
            width: [0.08, 0.3],
            lifetime: 2.8,
            u_per_unit: 0.2,
            chains: 3,
            capacity: 350,
            phase_step: 0.06,
            radius: 0.6,
            ramp: true,
        },
        // The blocks' first vectors, written by `RibbonEffects_InitConfigColours`
        // (`wingtip-vortices.md`, "The colour"): the stub `(1, 0.2, 0)`, the helix
        // `(1, 0.2, 0.1)`.
        colours: [[1.0, 0.2, 0.0], [1.0, 0.2, 0.1]],
        // `RibbonEffects` pool `+0x5c`, config block `0x00921050` (read from the ELF,
        // `docs/ghidra/functions/ps3-hdfury-eu/missile-explosion.md`, "How a streak is
        // drawn"): width `2 (1 - t)`, node life 1.2 s, alpha `1 - t`. Twenty elements; the
        // explosion takes sixteen.
        blast_streak: Some(oag_title::weapons::BlastStreak {
            // The pool's own colour (`wingtip-vortices.md`, "The colour").
            colour: [1.0, 0.25, 0.1],
            texture: "Data/Tex/ThickLine_bighalo.gtf",
            line: oag_title::weapons::FatLineSpec {
                width: [0.0, 2.0],
                lifetime: 1.2,
                u_per_unit: 0.2,
                chains: 1,
                capacity: 350,
                phase_step: 0.06,
                radius: 0.6,
                ramp: false,
            },
            pool: 20,
            count: 16,
        }),
        head_orbit: None,
        leach_launch: None,
    }),
    // `leachbeam_triangle.rcsmodel`'s material names the glow and the noise;
    // the live draw binds a 128x128 on unit 0 and a 256x256 on unit 1. See
    // `docs/ghidra/functions/ps3-hdfury-eu/leach-beam-strips.md`, "hd-leach-draw".
    leach_strip: Some(oag_title::weapons::LeachStrip {
        glow: "Data/RibbonEffects/textures/hd_leechbeam_glow.gtf",
        noise: "Data/RibbonEffects/textures/hd_waketrail_clouds.gtf",
        alpha_gain: None,
    }),
    leachbeam_ball: Some(r"Data\Weapons\hd_leachbeam_ball_bloomring.vex"),
    // `Missile.cpp`'s constructor (`0x0011ccc8`) loads it twice, into the
    // object's `+0x1c0` and `+0x1c4`: the flying head, not the explosion.
    missile_head: Some(r"Data\Weapons\HD_missile_ball_bloomring.vex"),
    cockpit_shield: None,
    shuriken: None,
    cannon_look: Some(CANNON_LOOK),
    // No `staticglow` string in HD's EBOOT: it never binds a ghost static.
    ghost_static: None,
    // No `noisematt` string in HD's EBOOT: it never binds the cockpit hit static.
    cockpit_hit: None,
};

/// How HD draws a Cannon round, off `CannonBullet`'s own constructor, update
/// and draw - see `docs/ghidra/functions/ps3-hdfury-eu/cannon.md`.
///
/// - **Textures**: the constructor (`0x001322c8`) loads
///   `Data\Weapons\Textures\Cannon_bolt` and `..\Cannon_muzzle_flash`
///   (strings at `0x00784478`/`0x007844a0`, no extension - the PS3 texture
///   loader's own `.gtf`), which resolve on `DATA02` as
///   `/data/weapons/textures/cannon_bolt.gtf`/`cannon_muzzle_flash.gtf`.
///   Confidence 85.
/// - **Bolt**: half-width `0.25` (`0x008aa700`, read at the draw site,
///   `0x00132bac`) against Pulse's `0.35`, and the streak runs the **whole**
///   previous-to-current segment - the draw adds the full difference back
///   with no fraction, where Pulse leaves the near fifth uncovered.
///   Confidence 80.
/// - **Flash**: half-size rolled from `(0.25, 1.0)` every tick of the
///   `0.1` s window (`0x00132210`, bounds `0x008aa700` and a `lis 0x3f80`),
///   against Pulse's `(0.65, 1.3)`. Confidence 80.
/// - **Body**: `hd_muzzleflash` is not a round body on HD. The update
///   (`0x00131478`) re-places it at the craft's `cannon_flash` locator
///   while the round is under `0.1` s old, scaled by the same roll as the
///   flash quad and stretched along Z by a second roll from `(0.7, 1.3)`
///   (`0x008aa670`/`0x008aa6e0`), and hides it after. Confidence 80.
pub const CANNON_LOOK: oag_title::weapons::CannonLook = oag_title::weapons::CannonLook {
    bolt_texture: r"Data\Weapons\Textures\Cannon_bolt.gtf",
    flash_texture: r"Data\Weapons\Textures\Cannon_muzzle_flash.gtf",
    bolt_half_width: 0.25,
    bolt_near_fraction: 0.0,
    flash_size_range: (0.25, 1.0),
    body: oag_title::weapons::CannonBody::Muzzle {
        stretch_range: (0.7, 1.3),
    },
};

/// HD's grid hover: [`oag_title::launch_hover::LaunchHover`].
pub const LAUNCH_HOVER: oag_title::launch_hover::LaunchHover =
    oag_title::launch_hover::LaunchHover {
        // The mean of the original's `3.0 + rand8 * 0.0003`; the mean is chosen.
        grid_cap: oag_title::pre_race::Sourced::chosen(3.03825),
        release_rate: oag_title::pre_race::Sourced::measured(1.0),
        // `Craft_Update` branches past the grid clamp and the ramp on modes 6, 13 and 14
        // (`0x000f2390`-`0x000f23a8`); live, a mode-6 grid holds `entry+0x344 = 4.125` (the race
        // target) through flyby and countdown with the entry in state 0 (`hover-target.md`).
        in_zone: oag_title::pre_race::Sourced::measured(false),
    };

/// HD's hover probe set: [`oag_title::hover_rig::HoverRig`].
///
/// Four probes at `(+/-1.5, -1.125, +/-4.5)` (`craft+0xe0..0x110`, read live, and the same four
/// local offsets at `craft+0x1a0..0x1d0` the damper crosses), `0.15` of the load each
/// (`0x008a917c`), all four marched every frame by `Craft_IntegrateHull` (`0x000ef450`), each
/// spring along its hit normal and the normals summed times `0.25` by `Craft_HoverFourPoint`
/// (`0x000ede88`). Confidence 88: `docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md`.
/// HD's probe order (left-front, left-rear, right-front, right-rear in its own frame, whose
/// row 0 points left and row 2 forward) is kept, converted to this engine's frame.
pub const HOVER_RIG: oag_title::hover_rig::HoverRig = oag_title::hover_rig::HoverRig {
    probes: oag_title::pre_race::Sourced::measured(&[
        [-1.5, -1.125, -4.5],
        [-1.5, -1.125, 4.5],
        [1.5, -1.125, -4.5],
        [1.5, -1.125, 4.5],
    ]),
    spring_share: oag_title::pre_race::Sourced::measured(0.15),
    cast_every_probe: oag_title::pre_race::Sourced::measured(true),
    along_hit_normal: oag_title::pre_race::Sourced::measured(true),
    quarter_sum_normal: oag_title::pre_race::Sourced::measured(true),
    // `Craft_HoverFourPoint` escapes each probe under `1.0` in turn (`bl 0x000f5ca0` at
    // `0x000ee6ac`, then on to the next probe) off heights from the hull array it built before
    // the loop; live, the summed escape closes the position residual, under player input too
    // (131 escape rows, `hover-four-point.md`).
    sum_escapes: oag_title::pre_race::Sourced::measured(true),
    probe_escape: oag_title::pre_race::Sourced::measured(true),
    // `hit+0x28 == 1` gates the escape (`0x000ee628`), and `hit+0x28` is the march's mesh-shape
    // tag: `Collision_MarchSegment` writes `1` on its mesh path and nowhere else
    // (`0x00036bb4`), so a floor, a wall and a magstrip all pass it. Then `craft+0x2c0 != 1.0`
    // (`0x000ee63c`) and class `!= 2` (`0x000ee664`). Live under player input, 247 of 247 probe
    // hits read the tag `1` (`hover-four-point.md`).
    mag_floor_escape: oag_title::pre_race::Sourced::measured(
        oag_title::hover_rig::MagFloorEscape::BelowFullLock,
    ),
    four_corner_spring: oag_title::pre_race::Sourced::measured(false),
    plain_mean_normal: oag_title::pre_race::Sourced::measured(false),
    alignment_pitches: oag_title::pre_race::Sourced::measured(false),
    downforce_unscaled: oag_title::pre_race::Sourced::measured(false),
    snap: oag_title::pre_race::Sourced::measured(None),
    brakes_off: oag_title::pre_race::Sourced::measured(false),
};

/// HD's Zone handling: [`oag_title::zone_handling::ZoneHandling`].
///
/// `Team_LoadHandlingStats` (`0x001e6ff8`) reads `Data\Ships\Zone\handlingstats.xml` for the
/// team on the Zone modes' mask, and the file authors no `<Class>`. Live (RPCS3, a cold boot to
/// mode 6 on Vineta K): `craft+0x7c` is the team block plus `0xa0`, class 0, and holds the Zone
/// file's numbers (accelcap `20`, engine `900`/`0.3`/`500`, grip `16`, track gravity `100`,
/// sideshift `550`); class 1 is empty. The file has no `landing_rebound` or `rebound_jump_time`;
/// the Antigrav reader (`0x000c6550`) writes them to class `+0x08` and `+0x0c`, which read `0.0`
/// and `2.0` live, the values class 1's untouched block holds too. Confidence 90:
/// `docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md`.
pub const ZONE_HANDLING: oag_title::zone_handling::ZoneHandling =
    oag_title::zone_handling::ZoneHandling {
        entry: oag_title::pre_race::Sourced::measured("/data/ships/zone/handlingstats.xml"),
        landing_rebound: oag_title::pre_race::Sourced::measured(0.0),
        rebound_jump_time: oag_title::pre_race::Sourced::measured(2.0),
    };

/// HD's Zone hover: [`HOVER_RIG`] with the trailing ray on, and no brakes.
///
/// `Craft_UpdateHover` (`0x000f18b8`) calls `Craft_HoverFourPoint` with its second argument set
/// when the game mode's bit is in `0x206040` (6 Zone, 13 Zone Battle, 14 Detonator, 21) and the
/// debug byte is clear. That argument gates one thing, the trailing ray (`0x000ee510`-
/// `0x000ee614`): `10` units from the craft's centre `craft+0x240` along `-up` (`craft+0x200`),
/// and for `3 < d < 10`, `d = dot(pos - hit, hit.normal)`, `Body_Translate` by
/// `hit.normal * (3 - d) * 0.5` (`0.5` at `0x008a918c`), every frame, contact or none. Live, a
/// mode-6 race on Vineta K rests at a mean probe height of `2.04`-`2.08` against the racing rig's
/// `2.85` on the same `4.125` target: the centre held just above `3.0`, which is what a half-gap
/// pull every frame gives. `Craft_Update` (`0x000f1958`) skips `Craft_UpdateBrake` under the same
/// mask (`0x000f1e78`-`0x000f27e0`). Confidence 85:
/// `docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md`.
pub const ZONE_HOVER_RIG: oag_title::hover_rig::HoverRig = oag_title::hover_rig::HoverRig {
    snap: oag_title::pre_race::Sourced::measured(Some(0.5)),
    brakes_off: oag_title::pre_race::Sourced::measured(true),
    ..HOVER_RIG
};

/// HD's craft-body laws: [`oag_title::craft_laws::CraftLaws`].
///
/// - Inertia mass `1.0`: `Ship_Construct` loads the literal (`0x008a8b14`) and calls
///   `Body_SetMass(1.0)` (`0x000debac`) then `Body_SetBoxInertia(1.0, 12, 8, 12)` (`0x000debc8`)
///   where Pulse passes `0.9`; read live as `(17.333, 24, 17.333)` at `body+0x10`, and one
///   airbrake's yaw rate ran `0.900` of ours on every frame before. Confidence 92.
/// - Steering ramp clamped at its target (`Craft_UpdateSteering`, `0x000edc50`-`0x000edc68` and
///   `0x000edb9c`-`0x000edba4`); `craft+0x314` parks at 100 live where Pulse's cycles. Confidence 90.
///
/// Evidence: `docs/ghidra/functions/ps3-hdfury-eu/craft-inertia.md`.
/// Where HD's original opponent differs from Pulse's, each read off
/// `EBOOT.elf` (`docs/ghidra/functions/ps3-hdfury-eu/ai-controls.md`).
///
/// The thrust law these feed was reproduced live on 83 samples at two
/// difficulty levels; the finished, Eliminator and halved-lookahead branches
/// were not exercised by those samples and rest on the instructions.
pub const ORIGINAL_DRIVER: oag_title::original_driver::OriginalDriver =
    oag_title::original_driver::OriginalDriver {
        // `75.0` at `0x8a95c8`, the `racer+0x82` branch of `0x000fdf00`.
        finished_spread: oag_title::pre_race::Sourced::measured(75.0),
        // `AI_UpdateSpreadWander`'s first block, `0x000fdd40..0x000fdd98`.
        finished_wander_to_place: oag_title::pre_race::Sourced::measured(true),
        // Modes `8`/`0x14` skip the `WhenBehind` subtraction, `0x000fe384`.
        eliminator_drops_when_behind: oag_title::pre_race::Sourced::measured(true),
        // `AIManager_Update` increments `mgr+0xac`, then flags that racer.
        round_robin_pre_increment: oag_title::pre_race::Sourced::measured(true),
        halved_lookahead: &HALVED_LOOKAHEAD,
        // 2048's four additions (`oag_2048::race::ORIGINAL_DRIVER`) are not
        // HD's: `AI_UpdateCraft` flags only the round-robin racer, and the
        // ring fill's rates are literals of `0.001`. The planner's search
        // order and its preferred-lane rule were not compared on HD; HD flies
        // Pulse's, as before.
        every_tick: oag_title::pre_race::Sourced::measured(false),
        event_ring_rate: oag_title::pre_race::Sourced::measured(false),
        coin_ordered_search: oag_title::pre_race::Sourced::chosen(false),
        preferred_follows_choice: oag_title::pre_race::Sourced::chosen(false),
        // HD's campaign reads a cell's `stats.xml`, not an event.
        event_ai: None,
        tables: oag_title::original_driver::AiTables::PerClassFiles,
        // `Ai_SnapToLane` (`0x000ff9b0`) is Pulse's, velocity write included;
        // `Ai_ComputePitch` was read as Pulse's, no fade.
        rail_turns_velocity: oag_title::pre_race::Sourced::measured(true),
        pitch_fade: None,
    };

/// `Ai_Construct`'s two circuit flags and `AI_UpdateCraft`'s windows
/// (`0x000fee30`, `0x001030b4..0x00103554`); the window is lap distance,
/// measured as `racer+0x90` on RPCS3.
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

pub const CRAFT_LAWS: oag_title::craft_laws::CraftLaws = oag_title::craft_laws::CraftLaws {
    inertia_mass: oag_title::pre_race::Sourced::measured(1.0),
    steer_ramp_clamped: oag_title::pre_race::Sourced::measured(true),
    // `Craft_UpdatePitch` adds the team block's `+0x9c` in the air. Under player input with the
    // stick centred, the airborne pitch residual is `-0.002` to `-0.007` rad/s^2 with it and
    // `+0.224` to `+0.229` without (Feisar `-4`, Harimau `-4`); Assegai's `+4` flips the sign
    // (`-0.221` to `-0.231` without). `docs/physics/airborne-ground-truth.md`. Confidence 92.
    air_pitch_bias: oag_title::pre_race::Sourced::measured(true),
    // `Craft_UpdatePitch` (`0x000f0980`) calls the same alignment gate, seen closing live under a
    // held stick: the input drops at `0.8988` and below and returns at `0.9016` and above, and
    // the bias stays on (`docs/physics/airborne-ground-truth.md`). Confidence 90.
    pitch_gate: oag_title::pre_race::Sourced::measured(true),
    // HD's flag word `craft+0x264` numbers Pulse's bits from `0x20` up shifted right by four
    // (`docs/ghidra/functions/ps3-hdfury-eu/craft-flags.md`). Pulse's wrong-way kill `0x2000` is
    // HD's `0x200`: the engine still reads it, nothing in the image writes it, and nothing forces
    // the airbrakes. Live in an Eliminator (mode 8), a craft flipped with L1 and driven back down
    // the track under held throttle kept its engine and never set the bit. Confidence 90.
    eliminator_wrong_way_kill: oag_title::pre_race::Sourced::measured(false),
    // `Ship_UpdateSideshiftInput` (`0x000d9e18`) skips the gesture block while `craft+0x264 & 2`
    // (`0x000da04c`). Live on RPCS3: double taps of L1, R1, L2 and R2 through the countdown arm
    // no tap window and no shift; after GO, L2 and R2 set `0x80` and `0x100`
    // (`docs/ghidra/functions/ps3-hdfury-eu/craft-flags.md`). Confidence 95.
    sideshift_grid_gate: oag_title::pre_race::Sourced::measured(true),
    // HD's running Turbo is `craft+0x264 & 0x20` (`Ship_UpdateTurboFlag`, `0x000cf7a8`), read by
    // Pulse's three laws: the stun return's escape (`0x000efbc0`), the pad fade clock
    // `craft+0x320` held at `0` (`0x000efb84`, read by the pad force at `0x000eec48`), and the
    // turbo add with its d-pad Up lift. Live: the bit one frame behind the slot's, the clock at
    // `0` while it runs and `+dt` after (`docs/ghidra/functions/ps3-hdfury-eu/craft-flags.md`).
    // Confidence 92; the escape and the lift were read, not exercised.
    turbo_running_laws: oag_title::pre_race::Sourced::measured(true),
    // `Craft_Update` (`0x000f1958`) scales `flight_gravity` by the class table. Under player
    // input the airborne vy residual is `-0.02` to `+0.02` per frame on PHANTOM (scale `1.2`) and
    // `0.000` on Venom (`0.85`), against `+0.41` to `+0.51` and `-0.27` on the grounded term
    // (`docs/physics/airborne-ground-truth.md`). Confidence 92.
    class_gravity_on_flight: oag_title::pre_race::Sourced::measured(true),
    // `body+0x50` holds the tensor rotated into world axes, read live
    // (`docs/ghidra/functions/ps3-hdfury-eu/craft-inertia.md`).
    inertia_rotates: oag_title::pre_race::Sourced::measured(true),
    // `Craft_UpdateThrottle` doubles its output, `fadds f0,f12,f12` at `0x000efd5c` on the only
    // path to the force store. Under player input, the pose walk's median forward residual per
    // frame on Ubermall PHANTOM is `+0.03` airborne and grounded with it and `-0.37` and `-1.76`
    // without (`docs/ghidra/functions/ps3-hdfury-eu/craft-flags.md`). Confidence 95.
    engine_output_double: oag_title::pre_race::Sourced::measured(true),
    // `Craft_ApplyQuadraticDrag` (`0x000ed700`) loads Pulse's four coefficients in Pulse's order
    // (`0x008a9118..0x008a9124`), `-0.005` on contact. Under player input the pose walk's grounded
    // median forward residual is `+0.03` with it, `+1.54` with Pure's `-0.0025` and `-1.46` with
    // `-0.0075` (`docs/ghidra/functions/ps3-hdfury-eu/craft-flags.md`). Confidence 92.
    drag_ground: oag_title::pre_race::Sourced::measured(-0.005),
    // HD's own: `Craft_HoverFourPoint`'s epilogue reads `30` (`0x008a9198`, at `0x000ee6cc`) for
    // racing and Zone alike (`docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md`); the same
    // number as Pulse's racing law, read off HD's executable rather than inherited.
    bank_to_yaw: oag_title::pre_race::Sourced::measured(30.0),
    // HD's Zone (mask `0x206040`) runs the racing `Craft_HoverFourPoint` with its trailing ray
    // on, and the epilogue's `30` (`0x008a9198`, read at `0x000ee6cc`) is the same either way:
    // not Pulse's four-corner `50` (`docs/ghidra/functions/ps3-hdfury-eu/hover-four-point.md`).
    bank_to_yaw_zone: oag_title::pre_race::Sourced::measured(30.0),
    // `Body_ResolveContact` (`0x000f7770`) returns at `0x000f7880` when `vn > 0`: four live
    // calls with `vn` 2.6 to 10.4 left the velocity untouched
    // (`docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`). Confidence 88.
    wall_one_sided: oag_title::pre_race::Sourced::measured(true),
    // `Body_AddTorque(up * 5 * -clamp(dot(right, p), -20, 20))` after every resolved contact,
    // exact on 16 of 16 live hits (`docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`).
    // Confidence 85.
    wall_steer_away: oag_title::pre_race::Sourced::measured(true),
    // `cross(r, body+0x1a0)` with `+0x1a0` the negated body-local rate: implied denominators
    // match the geometry on 16 of 16 hits this way and miss on three with the textbook form
    // (`docs/ghidra/functions/ps3-hdfury-eu/wall-response.md`). Confidence 85.
    wall_point_rate_body_local: oag_title::pre_race::Sourced::measured(true),
    pending_impulse_on_side: oag_title::pre_race::Sourced::measured(true),
    // `Body_Integrate` (`0x000f6870`) ends its linear update with `v -= v * dt * body+0x4bc`
    // (`0x000f6fd8`-`0x000f6ff8`), and the body initialiser (`0x000f5878`) writes `0.01`
    // (`0x008a92f4`) there. Live under held throttle, one step of ours without it lands
    // `1.65e-4` to `1.77e-4` of the speed fast per frame at twenty speeds from 8 to 121 units/s,
    // `0.01 / 60`; with it the residual is under `2e-4` units/s
    // (`docs/ghidra/functions/ps3-hdfury-eu/body-damping.md`). Confidence 92.
    body_linear_damping: oag_title::pre_race::Sourced::measured(0.01),
    // The angular twin, `w -= w * dt * body+0x4b8` (`0x000f70f8`-`0x000f7118`), written by the
    // same store of the same `0.01`. Read, not isolated live: it is `0.2 %` of the craft's own
    // yaw damping (same page). Confidence 85.
    body_angular_damping: oag_title::pre_race::Sourced::measured(0.01),
    // No cage from the track header: HD's `CollisionCageFx` module (`0x0007bf40`-`0x0007d0f0`,
    // Pulse's literals) has no static caller, the track's `collisionCageEnabled` definition
    // attribute (`+0x1b7`, default `0`) is set by no HD definition, and on Chenghou Project, the
    // one circuit whose header sets Pulse's flag, the original's craft flies both jumps with no
    // cage push (`docs/ghidra/functions/ps3-hdfury-eu/collision-cage.md`). Confidence 85.
    cage_from_track_header: oag_title::pre_race::Sourced::measured(false),
    // Not read: the view matrix is Pulse's orthonormal look-at until measured.
    chase_view_sheared: oag_title::pre_race::Sourced::inherited(false, "Pulse"),
    // The original's Novice field started on each team's `easyshield`, read live off RPCS3
    // (`docs/formats/handling-stats.md`, "Which difficulty picks the shield slot").
    shield_by_skill: oag_title::pre_race::Sourced::measured(true),
    code_pitch: None,
    code_sideshift: None,
    code_start_boost: None,
    // `FUN_000eadb8` (`0x000eb5d4`-`0x000eb650`) runs Pulse's drawn-lean filter with the stick
    // term times the team block's `+0x18` (`<Tilt shipAmount>`), the follower at `+0x1c`
    // (`shipSpeed`) and the smooth at the literal `10.0`, composed into the hull's angle as
    // `lean * 0.5 + roll * 6.28` (`0x000ebb3c`). Live on RPCS3 under player input: settles at
    // `stick * 0.014 -/+ airbrake * 0.005`, frame fit RMS `0.002`
    // (`docs/ghidra/functions/ps3-hdfury-eu/ship-lean.md`). Confidence 90.
    tilt_steer_lean: Some(oag_title::pre_race::Sourced::measured(10.0)),
    tilt_camera_lean: Some(oag_title::pre_race::Sourced::measured(
        oag_title::craft_laws::TiltCameraLean {
            smooth_rate: 6.0,
            sideshift_offset: 0.5,
        },
    )),
};

/// HD/Fury's twelve teams ([`TEAMS`]) and the identity loyalty keeps each under: their own
/// case-folded spelling. `detonator` is a craft, not a team.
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
];

/// The start-of-race voice's banks: the Zone bank is the one the Zone announcer reads, Eliminator
/// reads the ordinary speech bank.
///
/// **The cues and their triggers are measured** (2026-10-19): `RaceManager_SetPhase` phase 1 queues
/// `ready` and plays `HBEAT`, `RaceManager_UpdateCountdown` queues `go` right after entering phase
/// 2, and a live cue-start log on RPCS3 shows exactly those three
/// (`docs/ghidra/functions/ps3-hdfury-eu/countdown-voice.md`). The 180 tick spacing and the thrust
/// gate are Pulse's, **inherited, not measured**, which is what `origin` says.
pub const COUNTDOWN_VOICE: &oag_title::CountdownVoice = &oag_title::CountdownVoice {
    eliminator_bank: r"Data\Sound\speech.bnk",
    zone_bank: ZONE_ANNOUNCER.bank,
    origin: oag_title::Origin::InheritedFrom("Wipeout Pulse"),
    tick: oag_title::SequenceTick::Ps3,
    hashed: false,
    event: None,
    event_every_mode: false,
    beat: Some("HBEAT"),
};

#[cfg(test)]
mod tests {
    use super::*;

    /// HD's rigid body damps both velocities at `0.01` a second, read off `Body_Integrate` and
    /// `Body_Init` and measured under held throttle.
    #[test]
    fn the_body_damping_is_hds_own_measured_law() {
        assert_eq!(
            CRAFT_LAWS.body_linear_damping,
            oag_title::pre_race::Sourced::measured(0.01)
        );
        assert_eq!(
            CRAFT_LAWS.body_angular_damping,
            oag_title::pre_race::Sourced::measured(0.01)
        );
    }

    /// HD's engine doubles its output, read off `Craft_UpdateThrottle` and measured under
    /// player input, not inherited from Pulse.
    #[test]
    fn the_engine_doubling_is_hds_own_measured_law() {
        assert_eq!(
            CRAFT_LAWS.engine_output_double,
            oag_title::pre_race::Sourced::measured(true)
        );
    }

    /// HD's grounded drag coefficient is `-0.005`, read off `Craft_ApplyQuadraticDrag` and
    /// measured under player input.
    #[test]
    fn the_grounded_drag_is_hds_own_measured_law() {
        assert_eq!(
            CRAFT_LAWS.drag_ground,
            oag_title::pre_race::Sourced::measured(-0.005)
        );
    }

    /// HD withholds the sideshift gestures on the grid, read and watched live.
    #[test]
    fn the_sideshift_grid_gate_is_hds_own_measured_law() {
        assert_eq!(
            CRAFT_LAWS.sideshift_grid_gate,
            oag_title::pre_race::Sourced::measured(true)
        );
    }

    /// HD's running Turbo escapes the stun return, holds the pad fade and adds the lift, read and
    /// watched live on HD's own flag bit.
    #[test]
    fn the_turbo_running_laws_are_hds_own_measured_laws() {
        assert_eq!(
            CRAFT_LAWS.turbo_running_laws,
            oag_title::pre_race::Sourced::measured(true)
        );
    }

    /// HD has no Eliminator wrong-way kill: the bit has no writer, and a flipped craft keeps its
    /// engine live.
    #[test]
    fn hd_has_no_eliminator_wrong_way_kill() {
        assert_eq!(
            CRAFT_LAWS.eliminator_wrong_way_kill,
            oag_title::pre_race::Sourced::measured(false)
        );
    }

    /// HD's Zone banks into a turn at its racing hover's `30`, read off the executable, not at
    /// Pulse's four-corner `50`.
    #[test]
    fn the_zone_bank_to_yaw_gain_is_hds_own_thirty() {
        assert_eq!(
            CRAFT_LAWS.bank_to_yaw_zone,
            oag_title::pre_race::Sourced::measured(30.0)
        );
    }

    /// **The two Zone tables cannot drift apart.**
    ///
    /// [`ZONE_STAGES`] is indexed by zone and [`crate::hud::ZONE_SPEED_CLASSES`]
    /// by rung, and both carry the same fourteen string ids because both were
    /// read off the same fourteen records. `oag_hud` reads the second and
    /// the colour grade the first, so a drift would put a class name on screen
    /// that disagrees with the palette the circuit is graded with.
    #[test]
    fn the_two_zone_tables_name_the_same_class_at_every_zone() {
        for zone in 0..=120u16 {
            let stage = ZONE_STAGES
                .stage_for(zone)
                .expect("a shipped table ends at 0");
            assert_eq!(
                crate::hud::ZONE_SPEED_CLASSES.id_for(stage),
                ZONE_STAGES.class_for(zone),
                "zone {zone} on rung {stage}"
            );
        }
    }

    /// The fourteen records, as the executable stores them: descending, no
    /// sentinel, ending at zero.
    #[test]
    fn the_ladder_is_the_fourteen_records_the_executable_holds() {
        assert_eq!(ZONE_STAGES.records.len(), 14);
        assert_eq!(ZONE_STAGES.records[0], (75, "IG_HUD_SUPSON"));
        assert_eq!(ZONE_STAGES.records[13], (0, "MSC_SVENOM"));
        for pair in ZONE_STAGES.records.windows(2) {
            assert!(pair[0].0 > pair[1].0, "{pair:?} is not descending");
        }
        // Fourteen distinct names: unlike 2048's, this table has no guard entry
        // sharing a name with its neighbour.
        let mut names: Vec<_> = ZONE_STAGES.records.iter().map(|r| r.1).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 14);
    }

    /// **The two rungs the running game pins.** The reference frame reads
    /// `SUB-VENOM` at zone 1, and the maintainer's play names zone 2 as already
    /// Venom - the one-zone band that rules out one rung per zone.
    #[test]
    fn the_bands_match_what_the_original_shows() {
        assert_eq!(ZONE_STAGES.class_for(0), Some("MSC_SVENOM"));
        assert_eq!(ZONE_STAGES.class_for(1), Some("MSC_SVENOM"));
        assert_eq!(ZONE_STAGES.class_for(2), Some("Venom"));
        assert_eq!(ZONE_STAGES.class_for(3), Some("MSC_SFLASH"));
        assert_eq!(ZONE_STAGES.stage_for(1), Some(1));
        assert_eq!(ZONE_STAGES.stage_for(2), Some(2));
        // `14 - i`, the executable's own arithmetic, tops out on the fifteenth
        // `.effectSettings` rung.
        assert_eq!(ZONE_STAGES.stage_for(75), Some(14));
        assert_eq!(ZONE_STAGES.stage_for(999), Some(14));
    }

    /// The next bump, which is what places the HUD's next-class bar.
    #[test]
    fn the_next_bump_is_the_threshold_above_the_current_band() {
        assert_eq!(ZONE_STAGES.next_zone(1), Some(2));
        assert_eq!(ZONE_STAGES.next_zone(2), Some(3));
        assert_eq!(ZONE_STAGES.next_zone(7), Some(12));
        // The top rung has nothing above it.
        assert_eq!(ZONE_STAGES.next_zone(75), None);
        assert_eq!(ZONE_STAGES.next_zone(999), None);
    }
}
