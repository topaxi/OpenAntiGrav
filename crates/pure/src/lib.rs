//! What Wipeout Pure ships.
//!
//! A title package in the sense of [ADR-0022], and the one that proves the seam
//! is real rather than decorative: if `oag-assets` can open Pure's disc through
//! the same mechanism it opens Pulse's, with nothing but a different table, then
//! title is a data axis.
//!
//! # Deliberately thin
//!
//! This carries only what [`pure-status.md`] measured. In particular it does
//! **not** restate Pure's `.vex` class ids: those are keyed off each file's own
//! version word inside `oag-formats`, because a class-id table is a property of
//! a format version rather than of a release - which the Pulse disc's own
//! version-4 `Data\Defaults\Skycube.vex` settles.
//!
//! Nothing about Pure's collision classes or its HUD is here, because none of
//! it is recovered. An empty module is the honest record of that; a plausible
//! guess would not be.
//!
//! Its **music** is the one axis that has since been recovered, and by
//! measurement rather than by analogy: [`MUSIC`] carries a front-end path read
//! out of `BOOT.BIN` and a soundtrack the disc's own plugin definition
//! declares. Its **sound banks** are located but not decoded -
//! `Data\Sound\frontend.bnk`, `hud.bnk` and `generaltrack.bnk` are named in the
//! same strings dump and present on both pressings - so they are recorded in
//! `docs/formats/pure-status.md` and deliberately absent here: a constant
//! nothing can read is a constant nothing can be wrong about, but it is also
//! not a recovery.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
//! [`pure-status.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/pure-status.md

use oag_assets::{Archives, Result};
use oag_title::{ArchiveCandidates, ForeignSerial, Platform, Title};

/// The cloud draw, read off the original's GE list on Sol 2: the atlas, its cells, the
/// blend state and each sprite's rotation rate, added 30 times a second
/// (`docs/ghidra/functions/psp-pure-usa/clouds.md`). No Zone circuit authors a cloud, so
/// `draws_in_zone` is never reached.
pub const CLOUDS: oag_title::clouds::CloudLook = oag_title::clouds::CloudLook {
    texture: "Data\\Tex\\Cloud\\Wipeout_Clouds_D_128x64x4.mip",
    atlas_rows: 2,
    cells: [(0, 4), (4, 2), (6, 2), (0, 1)],
    depth_fade: None,
    linear_vertex_colour: false,
    erases_glow_mask: false,
    draws_in_zone: true,
    draws_per_tick: 0.5,
};

/// Wipeout Pure, as the asset layer needs to know it.
pub const TITLE: &Title = &Title {
    name: "Wipeout Pure",
    released: &[(Platform::Psp, 2005, 9)],
    archives: ArchiveCandidates {
        patch: &[],
        data: DATA_CANDIDATES,
        fe: FE_CANDIDATES,
        // Both PSP titles ship exactly two archives anything reads. See
        // `ArchiveCandidates::extra` for the release that does not.
        extra: &[],
        add_ons: &[],
        base_only: None,
    },
    other_serials: &[],
    online_by_default: true,
    network_tournament: false,
    mounts_pure_dlc: true,
    pressing_circuits: &pressings::CIRCUITS,
    race_pipelines: oag_title::recorded_pipelines!(include_str!("race_pipelines.tsv")),
    foreign_serials: FOREIGN_SERIALS,
    front_end: Some(FRONT_END),
    hud: hud::LAYOUTS,
    hud_art: hud::ART,
    hud_ps2: None,
    eliminator: oag_title::pre_race::Sourced::inherited(
        oag_title::eliminator::EliminatorRule::Kills,
        "Wipeout Pulse",
    ),
    // No flip in this executable: no `FE_FLIP`, no flip tunable, no `5 pi`.
    eliminator_flip: oag_title::pre_race::Sourced::measured(None),
    // No score Eliminator: never read.
    score_pace: oag_title::pre_race::Sourced::chosen(
        oag_title::eliminator::ScorePaceTerms::WITH_REPULSER_AND_SHURIKEN,
    ),
    eliminator_fury: None,
    teams: race::TEAM_IDENTITIES,
    loyalty: Some(oag_title::loyalty::LoyaltyEarning {
        law: oag_title::loyalty::LoyaltyLaw::Pulse,
        origin: oag_title::Origin::InheritedFrom("Wipeout Pulse"),
        banked_by_endrace: false,
    }),
    race: race::DEFAULTS,
    // The same literal Pulse's executable carries, and Pure's disc answers it
    // - measured, not assumed: a Pure race reports `64x64 .mip, 4 mip
    // level(s)` for it exactly as Pulse does.
    exhaust: &oag_title::exhaust::Exhaust::Named(r"Data\Tex\engineFlare\Engine_noise.mip"),
    // The same sprite Pulse names, and found under the same name on Pure's
    // disc - see `oag_pulse`'s note for the literal it was read from.
    wingtip: None,
    weapon_pad_sets: None,
    pickup_roster: None,
    weapon_pad_glow: &oag_title::weapon_pad::WeaponPadGlow::Authored,
    // Pure's flare is the older law, `effects::LOOKS.lens_flare`.
    sun_flare: None,
    weapon_lights: None,
    flare: &oag_title::flare::Flare::Sprite(r"Data\Tex\EngineFlare\grabbedEngineFlare128x64x8.mip"),
    // Measured: the six glyphs of `FX300ANG.fnt` - see `prompts`.
    prompts: prompts::PROMPTS,
    profile: oag_title::profile::Profile::NAME_AND_TAG,
    photo: oag_title::photo::Strings::NONE,
    photo_shot: None,
    // Pure's own recovery is unread; Pulse's law.
    reset_enables: oag_title::recovery::ResetEnables::inherited("Wipeout Pulse"),
    reset_clocks: oag_title::recovery::CircuitClocks::everywhere(
        oag_title::pre_race::Sourced::inherited(
            oag_title::recovery::ResetClocks::PULSE,
            "Wipeout Pulse",
        ),
    ),
    destroyed: oag_title::pre_race::Sourced::measured(oag_title::destroyed::DestroyedCraft::PURE),
    contact_cues: oag_title::contact_cue::ContactCues::Rearmed,
    floor_contact_sparks: false,
    // Pure's effects law is unread; Pulse's commit helper squares the group volume.
    effects_volume_law: oag_title::pre_race::Sourced::inherited(
        oag_title::group_volume::GroupVolumeLaw::Squared,
        "Pulse",
    ),
    speech_volume_law: oag_title::pre_race::Sourced::inherited(
        oag_title::group_volume::GroupVolumeLaw::Squared,
        "Pulse",
    ),
    // Group 2 takes the SFX fraction and the flyby fade (`docs/gameplay/race-intro.md`, "The Speech group").
    speech_follows_effects: oag_title::pre_race::Sourced::inherited(true, "Pulse"),
    // Measured lower than Pulse in the same race, so a smaller trim than Pulse's
    // (`docs/ghidra/functions/psp-pulse-usa/audio-levels.md`, "Master trim").
    master_trim_db: oag_title::pre_race::Sourced::chosen(-3.0),
    rear_occlusion: None,
    plugin_definition: names::GAME_PLUGIN_DEFINITION,
    track_plugin_definition: None,
    pack_string_table: Some("stringtable.xml"),
    loading: Some(&loading::LOADING),
    music: Some(MUSIC),
    launcher_card: None,
    cursor: include_str!("../../../assets/cursors/pure.svg"),
    // Every craft authors a shadow hull (`docs/rendering/shadows.md`, "Pure's craft"). A
    // circuit's own hulls are `Looks::circuit_shadow_hulls`.
    original_shadows: oag_title::shadow::OriginalShadows::Built,
    // Nothing draws it: a Pure craft casts its hull and takes no map.
    hull_shade: oag_title::shadow::HullShade::RoadMaskTimesSelf,
    occlusion_clear: oag_title::shadow::OcclusionClear::BLACK,
    occlusion_box: oag_title::shadow::OcclusionBox::Square,
    // Sinucit's rain and Sebenco Climb's snow play through `circuit_weather`
    // (`docs/rendering/pure-weather.md`). The WEATHER setting row and a track module's
    // `set-weather` stay off until the enhanced weather has been looked at on Pure.
    weather: oag_title::weather::Weather::Unplayed,
    // Sol 2 and Citta Nuova V author `cloudGroup` nodes; the draw is measured
    // (`docs/ghidra/functions/psp-pure-usa/clouds.md`).
    clouds: Some(CLOUDS),
    // `original` draws Vineta K's caustic pass (`docs/rendering/water.md`, "Pure"); `off` does not.
    water: oag_title::water::Water {
        original_differs: true,
        enhanced: race::WATER_CIRCUITS,
        underwater_fog: Some(race::UNDERWATER_FOG),
        culled_seas: race::CULLED_SEAS,
    },
    // No motors on a PSP (`docs/gameplay/rumble.md`, "Provenance per title").
    rumble: oag_title::rumble::Rumble::Absent,
    width_throttle: None,
    // Inherited by lineage, `docs/ui/attract-demo.md`.
    cross_play: None,
    demo: oag_title::demo::Demo {
        // `Demo_Definition.xml` is shared verbatim by both discs (`docs/ui/attract-demo.md`).
        screen: match oag_title::demo::Demo::PULSE.screen {
            Some(screen) => Some(oag_title::pre_race::Sourced::inherited(
                screen.value,
                "Pulse",
            )),
            None => None,
        },
        ..oag_title::demo::Demo::inheriting(
            "Pulse",
            oag_title::pre_race::Sourced::chosen(oag_title::demo::Exit::AnyInput),
        )
    },
    // **One table, all lower case, and no Eliminator variant.**
    // `Data\XML\weaponstats.xml` at `0x08a445a0` in `/psp-pure-usa/BOOT.BIN`,
    // three strings before the `"WeaponStats"` and `"Weapon"` element names the
    // parser matches. Pure ships no `WeaponStats_Elimination.xml` under any
    // spelling - see `oag_title::weapons::Weapons::elimination`.
    weapons: &oag_title::weapons::Weapons {
        race: r"Data\XML\weaponstats.xml",
        elimination: None,
        gift_cannon_table: None,
        detonator: None,
        ai: Some(r"Data\XML\WeaponAIstats.xml"),
        // Pulse's law, inherited: Pure's own drain is unread.
        leach_drain: oag_title::weapons::LeachDrain::PerTick,
        blast_push: oag_title::pre_race::Sourced::inherited(
            oag_title::weapons::BlastPush::Posted,
            "Wipeout Pulse",
        ),
        // `Bomb_ApplyHit` (`0x0884f420`) skips the craft that laid it
        // (`psp-pulse-usa/missile.md`, "Who a hit damages").
        bomb_reach: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::BombReach::AllButLayer,
        ),
        // Pure ships no LeachBeam, so this is never read; the value matches the other titles.
        leach_beams: oag_title::pre_race::Sourced::chosen(8),
        weapon_shields: oag_title::pre_race::Sourced::inherited(
            oag_title::weapons::WeaponShields::NONE,
            "Wipeout Pulse",
        ),
        // The gate is Pulse's law, inherited: Pure's own is unread (`psp-pure-usa/quake.md`).
        // The eye stays level, **chosen, not measured**: the maintainer, 2026-10-26, "in Pure this
        // does not exist" - the original Pure's road does not lift under a Quake, so its cockpit
        // eye has nothing to ride. Pure's camera path is unread.
        quake_hit: oag_title::weapons::QuakeHit::WaveHeightEyeLevel {
            origin: oag_title::Origin::InheritedFrom("Wipeout Pulse"),
            eye_origin: oag_title::Origin::Chosen,
        },
        cannon_absorb_by_magazine: oag_title::pre_race::Sourced::chosen(false),
        // A measured absence, static only, confidence 70: nothing on Pure's absorb side reads
        // the running byte and nothing stores zero to the timer (`psp-pure-usa/autopilot.md`,
        // "No cancel and no hold").
        autopilot_absorb_cancels: oag_title::pre_race::Sourced::measured(false),
        // Pulse's law, inherited: Pure's pad grant is unread.
        autopilot_pad_grants: oag_title::pre_race::Sourced::inherited(false, "Wipeout Pulse"),
        pads_stamp_in_eliminator: oag_title::pre_race::Sourced::inherited(true, "Wipeout Pulse"),
        // `Rocket_Init`, `Plasma_Launch` and `Missile_Init` store the launch matrix's up row, the
        // craft's, not a located track record (`psp-pure-usa/floor-follow.md`).
        launch_normal_is_track_up: oag_title::pre_race::Sourced::measured(false),
        // The Missile's arms, inherited: Pure's `Missile_Update` is unread. The Rocket and the
        // Plasma take `floor_arms_ride_launch_normal`.
        floor_arms_steer_to_ride_point: oag_title::pre_race::Sourced::inherited(
            true,
            "Wipeout Pulse",
        ),
        // Read and measured live on PPSSPP (`psp-pure-usa/floor-follow.md`).
        floor_arms_ride_launch_normal: oag_title::pre_race::Sourced::measured(true),
        // Measured live: a bolt flies 187.5 units/s until its first ride, then 250
        // (`psp-pure-usa/floor-follow.md`).
        plasma_release_at_display_scale: oag_title::pre_race::Sourced::measured(true),
        // Measured live: 208.3 units/s until the first ride, then 277.8
        // (`psp-pure-usa/floor-follow.md`).
        rocket_launch_at_display_scale: oag_title::pre_race::Sourced::measured(true),
        // Pulse's raycast, gate and box; a box hit runs no arm (`psp-pure-usa/own-craft-box.md`).
        own_craft_box_hides_track: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::OwnCraftBox::Holds,
        ),
        // Pulse's, inherited: Pure's `Missile_Update` probes the same `12.0` (`0x0885d380`) and
        // Pure ships no Shuriken. Pure's Rocket and Plasma probe through their own arm (`floor_arms_ride_launch_normal`),
        // which does not read these.
        surface_probe_lengths: oag_title::pre_race::Sourced::inherited(
            oag_title::weapons::ProbeLengths::PULSE,
            "Wipeout Pulse",
        ),
        // Pulse's, inherited. Pure's Rocket flies its own arm (`floor_arms_ride_launch_normal`).
        rocket_open_air: oag_title::pre_race::Sourced::inherited(
            oag_title::weapons::RocketOpenAir::Falls,
            "Wipeout Pulse",
        ),
        // Pure's own update falls along world down (`psp-pure-usa/floor-follow.md`).
        plasma_fall: oag_title::pre_race::Sourced::measured(oag_title::weapons::PlasmaFall::WorldY),
        // Read off Pure's `Missile_Update` and its pool's update
        // (`vita-2048-eu-v104/missile-endings.md`, "Pure").
        missile_endings: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::MissileEndings::PURE,
        ),
        // Measured: Pure's decision code equals Pulse's law (`psp-pure-usa/weapon-ai-fire.md`).
        opponent_fire: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::OpponentFire::PULSE,
        ),
        // Its table authors no pair.
        hit_shakes_from_table: oag_title::pre_race::Sourced::inherited(false, "Pulse"),
        leach_hit_shakes: oag_title::pre_race::Sourced::inherited(true, "Pulse"),
        cannon_release_zeroes_clock: oag_title::pre_race::Sourced::inherited(false, "Pulse"),
    },
    // **Pure's own names, read off `BOOT.BIN` (2026-10-08), not Pulse's.**
    // Every Pulse literal this table used to carry (`Pulse_Mine.vex`,
    // `Pulse_Bomb.vex`, `pulse_muzzleflash.vex`, `pulse_plasma_*.vex`) is absent
    // from Pure's `Data.wad` by hash, so those draws silently fell back to a
    // billboard. Pure's loaders: `Rocket.vex` at `0x08a48a14` (`0x0885ed34`),
    // `Mine.vex` at `0x08a48830` (`0x0885bc28`), `Bomb.vex` at `0x08a48430`
    // (`0x08857fc8`); every one is present on the USA pressing. See
    // `docs/ghidra/functions/psp-pure-usa/weapons-gfx.md`.
    weapon_models: &oag_title::weapons::WeaponModels {
        rocket: Some(r"Data\Weapons\Rocket.vex"),
        mine: Some(r"Data\Weapons\Mine.vex"),
        bomb: Some(r"Data\Weapons\Bomb.vex"),
        // Pure hands out no Cannon (no `Cannon` string in the executable).
        cannon: None,
        plasma_ball: None,
        plasma_blast_pulse: Some(oag_title::weapons::PulsePlasmaBlast {
            halo: r"Data\Weapons\plasma_halo.vex",
            hemisphere2: r"Data\Weapons\plasma_hemisphere_noglow.vex",
            hemisphere1: r"Data\Weapons\plasma_hemisphere.vex",
            // `PlasmaBlast_Construct` (`0x0885b2a0`) and `PlasmaBlast_Update` (`0x0885ae9c`),
            // confidence 85 for the tables and 88 for the life; the targets are the read `15, 8,
            // 7.8` divided by `PULSE_MODEL_UNIT` (`0.025`), which carries over only if Pure's
            // three models share Pulse's extents (`docs/ghidra/functions/psp-pure-usa/plasma.md`).
            law: oag_title::weapons::PlasmaBlastLaw {
                tint: [(0.2, 0.5), (0.3, 1.0), (0.0, 1.0)],
                ease_targets: [600.0, 320.0, 312.0],
                ease_rates: [0.1, 0.07, 0.07],
                life: 2.0,
                halo_hide_at: None,
                hemisphere_drop: 3.5,
                origin: oag_title::Origin::Measured,
            },
        }),
        plasma_blast_hd: None,
        // `DisruptorExplo_Construct` loads it and `DisruptorExplo_Update` eases it
        // (`docs/ghidra/functions/psp-pure-usa/weapon-effects.md`, "Disruptor", confidence 80).
        disruptor_halo: Some(oag_title::weapons::DisruptorHalo {
            model: r"Data\Weapons\electric_halo2.vex",
            target: 16.0,
            rate: 0.05,
            life: 1.0,
            origin: oag_title::Origin::Measured,
        }),
        // `DisruptorFx_Construct` (`0x08859b78`) loads the model; its update (`0x0885a010`) runs
        // the ease. Both read live on the player's craft
        // (`docs/ghidra/functions/psp-pure-usa/weapon-effects.md`, "Disruptor").
        disruptor_craft: Some(oag_title::weapons::DisruptorCraftFx {
            model: r"Data\Weapons\disruptor_effect.vex",
            target: 1.0,
            rate: 0.1,
            retire_below: 0.05,
            origin: oag_title::Origin::Measured,
        }),
        // Pure's Bomb has no fuse, but it does detonate when a craft enters
        // its `trigger_radius` (`BombPool_Detonate`, `0x0884f214`), which
        // builds this pair (`0x08858710`: the same two models, the same
        // `2.0 -> 4.0` / `0.0 -> 12.0` eases and rates, update `0x08858ad0`
        // with the `0.1 s` gate, `1.55 s` hide and `4.0 s` retire). The one
        // difference read: Pure's update never stamps the shockwave's fading
        // alpha.
        bomb_blast_pulse: Some(oag_title::weapons::PulseBombBlast {
            hemisphere: r"Data\Weapons\explosion_hemisphere.vex",
            shockwave: r"Data\Weapons\Bomb_Shockwave.vex",
            shockwave_fades: false,
        }),
        bomb_blast_hd: None,
        missile_blast_hd: None,
        mine_halo: None,
        repulser_field: None,
        // Pure ships no magstrip and no magfloor effect: its executable has no
        // `visual_effects` or `MagEffect` string and no `Mag Floor Collision`
        // class (docs/ghidra/functions/psp-pure-usa/magfloor-absent.md).
        mag_floor: None,
        magstrip_wake: None,
        magstrip_pob: false,
        rocket_trail: None,
        missile_trail: None,
        leach_strip: None,
        leachbeam_ball: None,
        missile_head: None,
        cockpit_shield: None,
        shuriken: None,
        // No Cannon on Pure, so no Cannon draw.
        cannon_look: None,
        // Pure's BOOT.BIN names `staticglow` (grep, both pressings).
        ghost_static: Some(oag_title::weapons::GhostStatic {
            entry: r"Data\Tex\staticglow.mip",
            origin: oag_title::Origin::Measured,
        }),
        // Pure's BOOT.BIN names `noisematt.mip` (grep, both pressings), and a second,
        // `noisemattvr.mip`, that Pulse's main executable does not. Its `Ship_Damage`
        // is unread, so the arm and the draw are Pulse's.
        cockpit_hit: Some(oag_title::weapons::CockpitHit {
            entry: r"Data\Tex\noisematt.mip",
            origin: oag_title::Origin::InheritedFrom("Wipeout Pulse"),
        }),
    },
    effects: effects::EFFECTS,
    looks: effects::LOOKS,
    // Pure's campaign is a list, not a grid: `oag_tables::pure_campaign` reads
    // its `Definition.xml` and each circuit's `stats.xml`
    // (`docs/formats/pure-campaign.md`).
    main_menu: main_menu::MAIN_MENU,
    pause_menu: Some(pause_menu::PAUSE_MENU),
    // Pure keys its strings by their English wording, and its disc has no retry question
    // (`docs/ui/save-notice.md`).
    save_words: &oag_title::save_words::SaveWords::NONE,
    save_icon: &oag_title::save_icon::SaveIcon {
        art: save_icon::ART,
        menu: oag_title::save_icon::Spot::PSP,
        race: oag_title::save_icon::Spot::PSP,
        pulse: oag_title::save_icon::Pulse::PSP,
        ps2: None,
    },
    campaign: &oag_title::Campaign {
        dialect: oag_title::CampaignDialect::Pure,
        definition_entry: None,
        list_entry: Some(campaign::DEFINITION_ENTRY),
        flow: Some(oag_title::FlowFiles {
            skin: names::FRONTEND_ROOT,
            selection: names::RACE_BOX_DEFINITION,
            row_pitch: campaign::CHAIN_ROW_PITCH,
        }),
        classes_at_start: Some(campaign::CLASS_GATE),
        main_row: Some(campaign::MAIN_ROW),
        silent_locked_grid: false,
        circuit_unlocks: false,
        loyalty_unlocks: false,
        model_unlocks: None,
        models_all_open: false,
        craft_unlocks: None,
        // Pure authors no `Grid` or loyalty `<Unlock>`; its 17 rows are
        // `MedalCount`, `Track` + `medal` and `Tournament` + `class` + `medal`,
        // which the list campaign evaluates itself.
        unlocks_origin: oag_title::Origin::Measured,
        events_file_at_race_end: false,
        selection_strings: false,
        screen_archive: None,
        grid_archive: None,
        fury_card_gain: None,
        grid_card_pose: None,
        selection_card_scale: None,
        medal_tier_rows: None,
        // Pulse's law, inherited: Pure's Zone cells count up.
        counting_modes: &["Zone", "Elimination"],
        frontend_glow: None,
        origin: oag_title::Origin::Measured,
        custom_campaigns: false,
        event_track_dir: None,
    },
    pressings: Some(frontend::PRESSINGS),
    pre_race: None,
    video_screens: None,
    // Each advert model is drawn through its own `Camera` into a small target the circuit's
    // `billboardN` quads sample, as on Pulse
    // (`docs/ghidra/functions/psp-pulse-usa/billboards.md`, "Pure (PSP): the same pass").
    adverts: Some(&oag_title::adverts::Adverts {
        // Measured on Pure: the target, both planes, wrap, V negated on the quads and the
        // unlit card passes.
        target: (128, 128),
        near: 1.2,
        far: 2017.7,
        flip_v: true,
        wrap: true,
        adverts_unlit: true,
        // The target is 5-6-5 on Pure; its dithering is not reproduced
        // (`docs/ghidra/functions/psp-pure-usa/billboards.md`, "The card target").
        colour_pool: oag_title::adverts::ColourPool::Seeded,
        card_store: oag_title::adverts::CardStore::R5G6B5Gamma,
        zone_shares_one_texture: false,
        detonator_shares_one_texture: false,
        zone_equaliser_bars: false,
        // No Pure circuit names a slot 8 (`docs/rendering/start-gantry.md`, "Wipeout Pure: no
        // track-side gantry at all"), so there is no gantry to draw as a card.
        gantry_card: false,
        card_unlit: true,
        countdown_assembly_ticks: None,
        gantry_boards: None,
        mode_gantries: &[],
        gantry_states: &[],
        origin: oag_title::Origin::Measured,
    }),
};

/// Where Pure keeps its music.
///
/// **Both halves come off the disc itself**, and neither is Pulse's shape.
///
/// The front-end path is a literal in `BOOT.BIN`, sitting between
/// `c:/Work/Wipeout/Code/System/Sound/MusicManager.cpp` and the sound-bank
/// names that follow it. Pulse expands a `frontend%d.at3` template there; Pure
/// names one file and has no such template, and none of Pulse's eight
/// expansions hashes to an entry on either Pure pressing.
///
/// The soundtrack tracks are `music.at3` inside the directory each `PI_Music`
/// node of [`names::GAME_PLUGIN_DEFINITION`] declares - `MusicManager.cpp`'s
/// other two strings, `%s\%s` and `music.at3`, joined. All **nineteen**
/// resolve to real entries on both `pure-psp-usa.chd` and `pure-psp-eu.chd`.
/// Confidence **90**: the path template and the declaration are each read off
/// the disc and every expansion hits, but nothing has been watched running
/// under an emulator. See `docs/formats/pure-status.md`.
pub const MUSIC: &oag_title::Music = &oag_title::Music {
    front_end: Some(names::FRONT_END_MUSIC),
    tracks: Some(oag_title::DeclaredTracks {
        declared_in: names::GAME_PLUGIN_DEFINITION,
        file: names::MUSIC_TRACK_FILE,
    }),
    state_tracks: None,
    now_playing: Some(NOW_PLAYING),
    // Pure's music player is unread for this; it runs Pulse's rule (the same engine, and Pulse's
    // is read). Chosen by inheritance, not measured.
    spectrum_extension: None,
    race_song_start: oag_title::pre_race::Sourced::inherited(
        oag_title::race_song::RaceSongStart::AtGo,
        "Wipeout Pulse",
    ),
};

/// The race screen's song display: two plain lines, the artist over the song, at the left of the
/// foot of the frame. The disc authors the widgets (`InGameArtistText` and `InGameTrackText` of
/// the `InGame` screen in `InGame_Definition.xml`; a third, `InGameLabelText`, never shows), the
/// names are Pure's own `PI_Music` nodes. They fade in at 5 of 255 an update of the original's 30
/// a second, hold 5.0 s (150 updates) and fade out; each track the music manager starts shows it again.
/// Layout and strings are read off the disc, the timing off the executable
/// (`docs/ghidra/functions/psp-pure-usa/now-playing.md`).
pub const NOW_PLAYING: oag_title::now_playing::NowPlaying = oag_title::now_playing::NowPlaying {
    names: oag_title::DeclaredTracks {
        declared_in: names::GAME_PLUGIN_DEFINITION,
        file: names::MUSIC_TRACK_FILE,
    },
    layout: r"Data\Plugins\PI001\GUI\InGame_Definition.xml",
    show: oag_title::now_playing::Show::Lines {
        widgets: &["InGameArtistText", "InGameTrackText"],
        hold_updates: 150,
    },
    title_key: None,
    separator: " - ",
    fade_step: 5,
    scroll_step: 0,
    ticks_per_update: 2,
    origin: oag_title::effects::Origin::Measured,
};

/// Pure's front end: the layout its own `Skin.xml` authors and the boot chain a
/// cold boot was measured to walk.
///
/// A separate measurement from Pulse's in both halves - the two skins agree on
/// nothing they share and the two chains differ in length - which is the
/// evidence [`oag_title::FrontEnd`] exists on.
pub const FRONT_END: &oag_title::FrontEnd = &oag_title::FrontEnd {
    root: names::FRONTEND_ROOT,
    // **Not the same five ids Pulse uses - only French/German/Spanish/Italian
    // are.** The old list here was Pulse's USA set copied wholesale, on the
    // unchecked assumption that `PI012` is Pure's English the way it is
    // Pulse USA's. Read directly off both Pure pressings (`oag-wad cat` on
    // every `Data\Plugins\PI0NN\Definition.xml`), `PI012` on Pure carries no
    // `<Font>` block and no self-naming `<Entry ID="English">` at all - it is
    // a small, unlocalised American-spelling patch (its own comment: "US-
    // English ie English with different spellings"), the same shape as
    // `PI003`'s Japanese button-glyph patch. Pure's real English is `PI000`:
    // eight `<Font Language="English">` blocks naming exactly the files
    // `oag_game::language`'s role table already credits to "Pure" (
    // `FX300ANG.fnt`, `HUDFont.fnt`, `LTe50325.fnt`...), plus a self-naming
    // `<Entry ID="English" String="English">`. See
    // `docs/formats/pure-status.md#the-language-plugin-id-space-is-pures-own-not-pulses`.
    // Confidence 90.
    // The EU manifest's languages, which is also what an unlisted serial gets;
    // `language_manifests` carries each release's own list.
    language_plugins: &["PI000", "PI010", "PI008", "PI009", "PI011"],
    disc_strings: Some("pure"),
    language_manifests: LANGUAGE_MANIFESTS,
    assumed_release: None,
    manual_hidden_serials: &[],
    menu: Some(frontend::MENU_SKIN),
    menu_ps2: None,
    back_button_ps2: None,
    // Pure's `Input_ParseButtonName` returns the triangle's index for `backward` and `cancel`
    // (`docs/ghidra/functions/psp-pure-usa/input.md`); its footers draw the triangle beside `Back`.
    back_button_psp: Some(oag_title::prompts::Prompt::Triangle),
    // Pure authors the same `FEGlobals`/`<Menu>` vocabulary Pulse does, not
    // the touch-icon idiom - see ADR-0054.
    touch: None,
    boot: frontend::BOOT_PROFILE,
    // Pure authors a frame on `FE Screen` too - rule lines, scroll arrows, a
    // squiggle-text date strip - the same idiom as Pulse's and HD's, once
    // `oag_game::screen`'s widget collection recurses into
    // `<BackgroundController>` the way it does `<Viewport>`/`<Animation>`.
    // Neither of its two images names a `src` on either pressing.
    // `BackgroundTopRightImage` is filled by `hashes::MENU_TOPRIGHT_LOGO`
    // through `frontend::FALLBACK_IMAGES`, the same content-scan mechanism
    // `TitleFrame` uses. `BackgroundImage` - the full-screen backdrop - stays
    // unfilled: the same scan that found the other two checked every
    // `480x272`/`512x256`/`512x512`-shaped candidate against a real `Main
    // Menu` capture and none matched it, because the real capture's
    // background is genuinely flat white with no picture at all. See
    // `frontend::states::FE_SCREEN`'s own doc and
    // `docs/formats/pure-status.md`.
    menu_frame: Some(frontend::states::FE_SCREEN),
    bottom_up_gnf: &[],
    // The pack's own readme: "Due to dynamic CLUT, the HUD font textures in WipEout Pure are almost
    // impossible to replace reliably" (`docs/formats/ppsspp-texture-pack.md`, "The 2026 pack").
    runtime_palette_faces: true,
    legend_flow: None,
    // Pure's race box is a chain of screens (`Class Selection`, `League
    // Selection`, `Tournament Selection`, `Track Selection`,
    // `Team Selection`, ...) authored in one file, read 2026-09-10 - see
    // `docs/formats/race-setup.md`'s Pure section. Only `Track Selection`
    // and `Team Selection` map onto `oag_ui_screens::picker::Kind` and are wired as
    // pickers here, the same two screens Pulse's own race box authors;
    // `Class Selection`/`League Selection`/`Tournament Selection` are not -
    // this build's RACE page settles mode/class the way it already does on
    // Pulse.
    race_box: Some(names::RACE_BOX_DEFINITION),
    team_select: None,
    track_select: None,
    news: None,
    race_setup: None,
    list_screens: &[],
    page_headings: &[],
    track_label_overrides: &[],
    track_zone_labels: &[],
    card_track_aliases: &[],
    track_record_empty: "-",
    track_distance_authored: false,
    // Pure ships neither `FE\forward.vex` nor `ship_FE.vex`; both screens
    // preview with the stills the entry's own `screen.xml` authors.
    preview_meshes: false,
    ship_preview_hull: None,
    ship_preview_pose: None,
    ship_preview_fit: None,
    ship_control: None,
    circuit_models: &[],
    circuit_turntable: None,
    circuit_fly_by: None,
    // Pure ships no `EndRace_Definition.xml`: its end-of-race screens are the `Race End *`
    // chain under `EndRace BoxArea` in `InGame_Definition.xml` (`docs/formats/pure-campaign.md`,
    // "After a race").
    endrace_entry: Some(r"Data\Plugins\PI001\GUI\InGame_Definition.xml"),
    endrace_style: Some(oag_title::EndRaceStyle::measured(
        oag_title::EndRaceDialect::Pure,
    )),
    borrows_ps2_split_screens: false,
    model_lighting: None,
    hex_selected_fill: None,
    team_hex_ring_peak: None,
};

pub mod campaign;
pub mod effects;
mod emitter_ranges;
pub mod frontend;
pub mod hud;
pub mod loading;
pub mod main_menu;
pub mod pause_menu;
mod pressings;
pub mod prompts;
pub mod race;
pub mod save_icon;

/// Name hashes for `Data.wad` entries whose names are not recovered.
///
/// A WAD directory stores only the hash of each name, so an entry nobody has
/// named is still perfectly addressable. Recording the hash is what keeps such
/// an entry usable without inventing a name for it - which the naming rules in
/// `CLAUDE.md` forbid below 50 confidence. Mirrors `oag_pulse::hashes`, which
/// this module's own doc comment there explains at more length.
pub mod hashes {
    /// `Title Screen->TitleFrame`'s own wordmark texture **on the USA
    /// pressing**: orange "wipEout" over a white-outlined "pure", `512x128`,
    /// 8bpp indexed.
    ///
    /// **`TitleFrame` names no `src` in `Skin.xml` at all** - `<?This is the
    /// Title screen backdrop?> <Image name="TitleFrame" StartEnabled="false">
    /// <Values width="480" x="0" y="76" height="128" TxtrWidth="480"
    /// TxtrHeight="128">`. **The runtime mechanism is now read, not just
    /// content-matched**: `Screen_ConstructTitleScreen`
    /// (`docs/ghidra/functions/psp-pure-eu/title-screen.md`) finds the
    /// `TitleFrame` element by path and loads a texture by a literal,
    /// **region-suffixed** name it builds at runtime by concatenating
    /// `Data\FE\Images\FMV_last_frame` with a per-pressing suffix baked into
    /// that pressing's own executable: `_EU`, `_US` or `_JAP`. A breakpoint
    /// on that function fires on a real `pure-psp-eu.chd` boot under
    /// PPSSPP, confirming the call is live rather than dead code.
    ///
    /// **This constant is the USA pressing's own value**, `Data.wad` entry
    /// 537 (`Data\FE\Images\FMV_last_frame_US.mip`, hashed with
    /// [`oag_formats::wad::hash_name`]) - confirmed against a live PPSSPP
    /// capture of `pure-psp-usa.chd`'s `Title Screen`: orange "wipEout" over a
    /// white-outlined "pure". See [`TITLE_LOGO_EU`] for the EU pressing's own,
    /// **different**, value - the two are not interchangeable, and using this
    /// one unconditionally is the bug `oag_pure::frontend::title_frame_src`
    /// exists to fix.
    ///
    /// **`TxtrWidth="480"` against a `512`-wide physical texture is a
    /// corroborating measurement, not a coincidence.** PSP textures are
    /// commonly padded to a power of two; the widget's own declared sample
    /// width crops the rightmost 32 columns, which are opaque white and carry
    /// no ink - trimming the decoded picture to its own opaque content lands a
    /// `335x80` box entirely inside the `480`-wide crop, with room to spare on
    /// both sides. Applies equally to the EU value.
    ///
    /// Confidence **95**: the literal name is read directly out of the USA
    /// executable, its hash lands exactly on this pre-existing content-scan
    /// find, the construction call is confirmed live under a real emulator,
    /// and the resulting picture matches a real captured frame of this exact
    /// pressing. See `docs/formats/pure-status.md`'s "The Title screen
    /// wordmark" section.
    pub const TITLE_LOGO: u32 = 0x3af1_8d90;

    /// `Title Screen->TitleFrame`'s own wordmark texture **on the EU
    /// pressing**: blue "wipEout" over orange "pure" - a different colourway
    /// from [`TITLE_LOGO`]'s USA one, `512x128`, 8bpp indexed, `Data.wad`
    /// entry 535 (`Data\FE\Images\FMV_last_frame_EU.mip`).
    ///
    /// Same mechanism, same confidence basis and the same **95** as
    /// [`TITLE_LOGO`] - see that constant's own doc comment for the full
    /// chain. Confirmed against a live PPSSPP capture of `pure-psp-eu.chd`'s
    /// `Title Screen`, breakpointed at the construction call: blue "wipEout"
    /// over orange "pure", not the USA pressing's orange-over-white.
    ///
    /// A third region variant exists on the disc but is not wired anywhere -
    /// `Data.wad` entry 536 (`3f313472`, byte-identical in content to this
    /// one), whose hash matches `Data\FE\Images\FMV_last_frame_JAP.mip`. No
    /// disc this project has names a Japanese-region SKU, so which pressing's
    /// executable actually names that suffix is unread.
    pub const TITLE_LOGO_EU: u32 = 0xb667_7aab;

    /// `FE Screen->BackgroundTopRightImage`'s own texture: the "ワイプアウト"
    /// katakana wordmark beside the swoosh/arrow logo, `256x32`, 8bpp indexed.
    ///
    /// **Names no `src` either** - `<Image name="BackgroundTopRightImage">
    /// <Values x="252" y="3" width="256" height="32" U="0" V="0"
    /// TxtrWidth="256" TxtrHeight="32">`, nested in the same
    /// `<BackgroundController>` as `TITLE_LOGO`'s sibling gap,
    /// `BackgroundImage`.
    ///
    /// **The runtime mechanism is now read.** Unlike `TitleFrame`,
    /// `BackgroundTopRightImage`'s texture is not a literal baked into the
    /// executable: `BackgroundController_UpdateImages`
    /// (`docs/ghidra/functions/psp-pure-eu/title-screen.md`) resolves it every
    /// frame through a declared `FEGlobals->BackgroundTopRightTexture` global,
    /// the same indirection `FrameLineColor`/`TitleColor` already go through
    /// for colours - just carrying a WAD path string instead of an ARGB one.
    /// `Data\Skins\Default\Skin.xml` declares it as
    /// `Data\Skins\Default\Images\default_texture.mip`, which hashes to
    /// exactly this constant.
    ///
    /// This constant is kept only as the evidence trail for that hash; the
    /// front end itself now resolves the global directly (see
    /// [`crate::frontend::FALLBACK_IMAGES`]) rather than hard-coding it,
    /// since the value is re-derivable from the skin's own declared string
    /// and hand-transcribing a re-derivable value is exactly what
    /// `CLAUDE.md`'s "never invent what the assets already author" section
    /// warns against.
    ///
    /// **Entry 27 of `Data.wad`, `Data.wad`-only** - not in `FE.wad` or
    /// `FEData.wad`, checked by hash across all three. `9,232` bytes matches
    /// `256*32 + 256*4` palette `+ 16` header exactly, with no padding to
    /// account for - `256x32` is already a power of two on both axes, unlike
    /// `TitleFrame`'s `512`-wide crop of a `480`-wide widget.
    ///
    /// Byte-identical on both pressings (`pure-psp-usa.chd` and
    /// `pure-psp-eu.chd`), at the same hash - consistent with the same global
    /// declaration on both, since `Data\Skins\Default\Skin.xml` is identical
    /// on both pressings. Confidence **95**: an exact visual match to a real
    /// captured frame, agreement across both pressings, and now the exact
    /// declared global and its literal value read directly.
    pub const MENU_TOPRIGHT_LOGO: u32 = 0x7ba7_8aca;
}

/// The archives a PSP Pure disc ships, relative to the image root.
///
/// **Three, not four.** `Data.wad`, `FE.wad` and `FEData.wad` are all present
/// under `PSP_GAME/USRDIR/`; Pure has no `BEData.wad`. All 1,229 entries across
/// the three decode to their declared size, so the container itself is
/// unchanged from Pulse's - it is the payloads' class numbering that differs.
pub mod archives {
    /// Front-end fonts and shared images.
    pub const FE: &str = "PSP_GAME/USRDIR/FE.wad";
    /// Per-ship and per-track front-end screens.
    pub const FEDATA: &str = "PSP_GAME/USRDIR/FEData.wad";
    /// Everything else: tracks, ships, handling, plugins.
    pub const DATA: &str = "PSP_GAME/USRDIR/Data.wad";
}

/// Entry names inside `Data.wad`.
///
/// The WAD name hash carries over from Pulse with no salt or seed change, so a
/// Pulse-shaped path hits Pure's directory when Pure really has that entry.
/// These are the ones confirmed present.
pub mod names {
    /// The front-end root: every boot screen, the `FEGlobals` variables, and
    /// the `LoadXML` list that pulls in the rest of the menus.
    ///
    /// **The same path Pulse uses, and written out here rather than borrowed.**
    /// Both PSP titles keep their front end in the numbered plugin `PI001`, and
    /// on a two-title corpus that made one constant in `oag-pulse` the obvious
    /// home for it. Wipeout HD names its plugins instead, so the path became a
    /// per-title axis ([`oag_title::FrontEnd::root`]) and every title now states
    /// its own - including the two that agree, since "these two happen to
    /// match" is a measurement worth being able to see rather than an
    /// arrangement to depend on.
    pub const FRONTEND_ROOT: &str = r"Data\Plugins\PI001\GUI\Skin.xml";

    /// The race box's own definition: `Class Selection`, `League Selection`,
    /// `Tournament Selection`, `Track Selection`, `Zone Track Selection` and
    /// `Team Selection`, all in one file.
    ///
    /// **The same relative path Pulse's own race box uses**, read directly off
    /// `pure-psp-eu.chd` (`Data\Plugins\PI001\GUI\Skin.xml`'s own `LoadXML`
    /// list names it, not a localised entry) - confirmed 2026-09-10, not
    /// assumed from the name matching. See `docs/formats/race-setup.md`'s
    /// "Pure differs in shape, not only in value" section for what the file
    /// holds and [`oag_title::FrontEnd::race_box`] for why the path lives here
    /// rather than being found through the full `LoadXML` list at boot.
    pub const RACE_BOX_DEFINITION: &str = r"Data\Plugins\PI001\GUI\Selection_Definition.xml";

    /// The game plugin's own definition.
    ///
    /// Carries Pure's `PI_Music` declarations as well as its circuits and
    /// teams: one node per soundtrack track, each naming the directory the
    /// track lives in. See [`crate::MUSIC`].
    pub const GAME_PLUGIN_DEFINITION: &str = r"Data\Plugins\PI001\Definition.xml";

    /// The music the front end loops under its menus.
    ///
    /// A literal in `BOOT.BIN`, not a template - see [`crate::MUSIC`]. Present
    /// on both pressings.
    pub const FRONT_END_MUSIC: &str = r"Data\Music\frontend.at3";

    /// The file a `PI_Music` location holds, joined onto that location to
    /// address one soundtrack track. See [`crate::MUSIC`].
    pub const MUSIC_TRACK_FILE: &str = "music.at3";

    /// One team's `handlingstats.xml`.
    ///
    /// **Eleven** ship directories carry one to Pulse's eight, and ten of the
    /// eleven author **five** speed classes to Pulse's four. The eleventh,
    /// `Zone_01`, authors no `<Class>` block at all.
    ///
    /// The roster is still not a constant here, deliberately: it is declared by
    /// `Data\Plugins\PI001\Definition.xml` on the disc itself, so a caller that
    /// reads it gets the list the player's own pressing ships rather than one
    /// this crate remembered. `crates/pure/tests/handling_schema_ground_truth.rs`
    /// does exactly that.
    #[must_use]
    pub fn handling_stats(team: &str) -> String {
        format!(r"Data\Ships\{team}\handlingstats.xml")
    }

    /// The boot movie the `IntroMovie1` widget on `Intro Screen` plays.
    ///
    /// The widget's `src` is `Data\Movies\IntroMovieP1`, `localised="true"` -
    /// `oag_game::screen::Movie::entry_name` appends `_US.PMF` for a localised
    /// source with no extension of its own, per its own doc comment. Hashing
    /// that gives `3d2c85f8`, a real entry in `pure-psp-usa.chd`'s `Data.wad` -
    /// but that is not independent confirmation, since a wrong guess can still
    /// land on a real entry by accident. **Checked properly**: extracted and
    /// decoded (`ffmpeg` on the cached `.ivf`), frames 150 and 230 read
    /// "SONY COMPUTER ENTERTAINMENT AMERICA" and "A STUDIO LIVERPOOL GAME" -
    /// this is `oag_pulse`'s own `DEVPUB_REEL` (`hash:b1ba72c3` is the EU cut,
    /// `hash:3d2c85f8` the American one both share), not new content. Pure's
    /// disc genuinely opens on this reel; Pulse ships the identical asset
    /// (`oag_pulse::DEVPUB_REEL`'s own doc comment already says the two discs
    /// carry it byte-identically) but no longer plays it at boot.
    ///
    /// **It plays on `Developer Publisher Screen`**, the step straight after the
    /// picker - inherited from the parent `Intro Screen` that declares the widget.
    /// Confirmed by matching captured frames against the decoded video: frame 144
    /// is the "PRESENTS" card and frame 231 the "A STUDIO LIVERPOOL GAME" card,
    /// each within resampling noise. See
    /// [`crate::frontend::states::DEVELOPER_PUBLISHER`].
    ///
    /// **This name is one of four** - see [`INTRO_MOVIE_CUTS`] for the other
    /// three. Picking this one unconditionally was a known bug (a European
    /// pressing shown the American card); the fix is [`intro_movie`], which
    /// [`oag_game::boot::load_shell`] calls with
    /// [`crate::frontend::localised_movie_region`] of the source's own serial.
    /// `Movie_ParseAttributes` (`docs/ghidra/functions/psp-pure-eu/
    /// movie-localised-suffix.md`) settles that each pressing bakes exactly
    /// one such suffix into its own executable, the same shape of fix
    /// `TitleFrame`'s wordmark already needed.
    pub const INTRO_MOVIE: &str = r"Data\Movies\IntroMovieP1_US.PMF";

    /// [`INTRO_MOVIE_CUTS`]'s entry for `region` (`"EU"`/`"US"`/`"JAP"`/`"KO"`),
    /// falling back to the `"EU"` cut for a region this table does not carry -
    /// this project's own convention, and the same fallback
    /// [`crate::frontend::title_frame_src`] and
    /// [`crate::frontend::localised_movie_region`] both take.
    ///
    /// # Panics
    ///
    /// Never in practice: [`INTRO_MOVIE_CUTS`] always carries an `"EU"` row.
    #[must_use]
    pub fn intro_movie(region: &str) -> &'static str {
        cut(INTRO_MOVIE_CUTS, region)
    }

    /// The same lookup as [`intro_movie`], over [`FMV_INTRO_MOVIE_CUTS`].
    #[must_use]
    pub fn fmv_intro_movie(region: &str) -> &'static str {
        cut(FMV_INTRO_MOVIE_CUTS, region)
    }

    fn cut(cuts: &[(&str, &'static str)], region: &str) -> &'static str {
        cuts.iter()
            .find(|(code, _)| *code == region)
            .or_else(|| cuts.iter().find(|(code, _)| *code == "EU"))
            .map(|(_, name)| *name)
            .expect("both cut tables carry an EU row")
    }

    /// Every regional cut of the dev/pub reel, by the name that resolves it.
    ///
    /// **All four are on both Pure pressings** (the Korean one only on the EU
    /// disc), and all three of the cuts Pulse ships are here too - the reel is a
    /// shared asset across both titles, played by Pure and carried unused by
    /// Pulse. Each name was recovered by hashing the `_<REGION>` suffix pattern
    /// and confirming the entry exists, then cross-validated against the matching
    /// [`FMV_INTRO_MOVIE_CUTS`] set.
    ///
    /// This is what `localised="true"` selects between. The suffix the original
    /// picks for a given pressing has **not** been read out of any binary; that
    /// the EU disc carries an `_EU` cut whose frame 144 reads "EUROPE" is the
    /// evidence that it picks one at all.
    pub const INTRO_MOVIE_CUTS: &[(&str, &str)] = &[
        ("EU", r"Data\Movies\IntroMovieP1_EU.PMF"),
        ("US", r"Data\Movies\IntroMovieP1_US.PMF"),
        ("JAP", r"Data\Movies\IntroMovieP1_JAP.PMF"),
        ("KO", r"Data\Movies\IntroMovieP1_KO.PMF"),
    ];

    /// The same four cuts of the second boot movie, on the same evidence.
    pub const FMV_INTRO_MOVIE_CUTS: &[(&str, &str)] = &[
        ("EU", r"Data\Movies\WoFMVNew_EU.PMF"),
        ("US", r"Data\Movies\WoFMVNew_US.PMF"),
        ("JAP", r"Data\Movies\WoFMVNew_JAP.PMF"),
        ("KO", r"Data\Movies\WoFMVNew_KO.PMF"),
    ];

    /// The second boot movie, played by the `FMV Intro` screen state.
    ///
    /// The widget's `src` is `Data\Movies\WoFMVNew`, also `localised="true"`,
    /// declared as a sibling of `IntroMovie1` on `Intro Screen` rather than
    /// owned by `FMV Intro` itself - `FMV Intro` carries no widgets of its own,
    /// just a placeholder `Item` and a `Redirect` to `Title Screen`. Confirmed
    /// present the same way as [`INTRO_MOVIE`] (`oag-wad hash` -> `03fff874`).
    ///
    /// **Not wired to playback yet.** `oag_game::frontend` reaches this state
    /// and lets a button leave it, but does not yet decode or draw the movie -
    /// that needs its own decoded-frame slot the way the intro and the menu
    /// backdrop each have one (`crate::frontend::Video`, `Session::feed` /
    /// `Session::backdrop` in `oag_game::main`), which is real, separate work.
    pub const FMV_INTRO_MOVIE: &str = r"Data\Movies\WoFMVNew_US.PMF";
}

/// The bulk archive's candidates. Pure is PSP-only.
const DATA_CANDIDATES: &[(&str, Platform)] = &[(archives::DATA, Platform::Psp)];

/// The companion archive's candidates.
const FE_CANDIDATES: &[(&str, Platform)] = &[(archives::FE, Platform::Psp)];

/// Serials positively identified as a Studio Liverpool title other than Pure.
///
/// The mirror of `oag_pulse`'s list, and one-directional in the same way: it
/// rules a source *out*, never in. Pulse's verified serials are here because
/// Pulse ships `Data.wad` and `FE.wad` under the identical names Pure does,
/// so name matching alone would open one as if it were the other. `UCES-00465`
/// is Pulse's EU/Australia PSP pressing, the same one `oag_pulse::FOREIGN_SERIALS`
/// had to grow when Pure's own EU disc (`UCES-00001`) turned up missing from
/// *that* list - the two are added in the same change here so the pair does
/// not drift apart again.
const FOREIGN_SERIALS: &[ForeignSerial] = &[
    ForeignSerial {
        serial: "UCUS-98712",
        title: "Wipeout Pulse",
    },
    ForeignSerial {
        serial: "UCES-00465",
        title: "Wipeout Pulse",
    },
    ForeignSerial {
        serial: "SCES-54748",
        title: "Wipeout Pulse",
    },
];

/// Opens whichever archives `source` carries, as Wipeout Pure.
///
/// # Errors
///
/// Propagates [`Archives::open`].
pub fn open(source: &str) -> Result<Archives> {
    Archives::open(source, TITLE)
}

/// [`open`], with `packs` mounted behind the disc - see
/// [`Archives::open_with_packs`] for the search order and why the disc wins a
/// collision. The mount itself is title-agnostic (see
/// [ADR-0021](../../../docs/architecture/adr/0021-region-independent-dlc.md)),
/// so this is the same call `oag_pulse::open_with_packs` makes, against this
/// title's own [`TITLE`] - what makes it Pure's is that `packs` came from
/// Pure's own DLC, supplied already decrypted (`docs/formats/dlc-pack.md#pures-packs-are-encrypted`).
///
/// # Errors
///
/// Propagates [`Archives::open_with_packs`].
pub fn open_with_packs(source: &str, packs: Vec<oag_assets::dlc::Pack>) -> Result<Archives> {
    Archives::open_with_packs(source, TITLE, packs)
}

/// Each Pure release's offered languages, read out of its own `BOOT.BIN`'s
/// plugin manifest: a null-terminated pointer table at file offset `0x2abd98`
/// (USA) and `0x2a5558` (EU), walked in order. Both discs carry the same nine
/// plugins; the executables load different subsets.
///
/// USA loads `PI000 PI010 PI008 PI012 PI001 PI004`: English, Spanish, French -
/// the three languages the USA picker was observed to offer, in the order it
/// offered them - then `PI012` (a US-spelling overlay on `PI000`, no `<Font>`,
/// not a language: it is the release's `overlays`, applied over the chosen
/// language's strings), the skin and the billboards. EU loads
/// `PI000 PI010 PI008 PI009 PI011 PI001 PI004`: those three plus German and
/// Italian. Neither manifest names `PI003` or `PI005`, so the Japanese plugin
/// is never loaded on either pressing. Confidence 85: the tables are read
/// directly; that picker order *is* manifest order rests on the USA and EU
/// pickers' observed orders matching it.
pub const LANGUAGE_MANIFESTS: &[oag_title::LanguageManifest] = &[
    oag_title::LanguageManifest {
        serial: "UCUS-98612",
        plugins: &["PI000", "PI010", "PI008"],
        overlays: &["PI012"],
        evidence: "pure-psp-usa BOOT.BIN plugin manifest, PI012 is an overlay, not a language",
    },
    oag_title::LanguageManifest {
        serial: "UCES-00001",
        plugins: &["PI000", "PI010", "PI008", "PI009", "PI011"],
        overlays: &[],
        evidence: "pure-psp-eu BOOT.BIN plugin manifest",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pures_opponent_fire_law_is_measured_not_inherited() {
        let fire = TITLE.weapons.opponent_fire;
        assert_eq!(fire.origin, oag_title::Origin::Measured);
        assert_eq!(fire.value, oag_title::weapons::OpponentFire::PULSE);
        assert!(!fire.value.cannon_held_by_decision);
        assert!(!TITLE.weapons.cannon_release_zeroes_clock.value);
    }

    /// The deny-list rules out, never in - the same asymmetry `oag_pulse`'s has.
    #[test]
    fn pulses_serials_are_ruled_out_and_pures_own_get_no_verdict() {
        assert_eq!(TITLE.foreign_title("UCUS-98712"), Some("Wipeout Pulse"));
        assert_eq!(TITLE.foreign_title("UCES-00465"), Some("Wipeout Pulse"));
        assert_eq!(TITLE.foreign_title("SCES-54748"), Some("Wipeout Pulse"));
        assert_eq!(TITLE.foreign_title("UCUS-98612"), None);
        assert_eq!(TITLE.foreign_title("UCES-00001"), None);
    }

    /// Pure and Pulse rule *each other* out, which is what stops name matching
    /// opening one as the other.
    #[test]
    fn the_two_titles_are_mutually_exclusive() {
        assert!(TITLE.foreign_title("UCUS-98712").is_some());
        assert!(oag_pulse::TITLE.foreign_title("UCUS-98612").is_some());
    }

    /// The maintainer's rule (2026-10-26): Pure's cockpit eye does not rise under a
    /// Quake while Pulse's does. Pure keeps the hit gate it inherits from Pulse; only
    /// the eye is held level, and it says that is chosen.
    #[test]
    fn pures_quake_holds_the_cockpit_eye_level_while_pulses_still_rises() {
        use oag_title::Origin;
        use oag_title::weapons::QuakeHit;

        assert!(!TITLE.weapons.quake_hit.lifts_cockpit_eye());
        assert!(oag_pulse::TITLE.weapons.quake_hit.lifts_cockpit_eye());
        let QuakeHit::WaveHeightEyeLevel { origin, eye_origin } = TITLE.weapons.quake_hit else {
            panic!("Pure's Quake law is the level-eye variant");
        };
        assert_eq!(origin, Origin::InheritedFrom("Wipeout Pulse"));
        assert_eq!(eye_origin, Origin::Chosen);
    }

    /// Pure's destroyed craft is its own read (`psp-pure-usa/ship-destroy.md`): the wreck swap and
    /// its node effects are measured, the gaseous flash replaces Pulse's shockwave ring, and both
    /// titles hide the wreck from the big blast on.
    #[test]
    fn pures_destroyed_craft_is_measured_and_throws_the_gaseous_flash() {
        use oag_title::Origin;
        use oag_title::destroyed::{DestroyedCraft, DestroyedSound};

        assert_eq!(TITLE.destroyed.value, DestroyedCraft::PURE);
        assert_eq!(TITLE.destroyed.origin, Origin::Measured);
        assert_eq!(TITLE.destroyed.value.sound, DestroyedSound::BlowupAndBlasts);
        assert_eq!(
            TITLE.destroyed.value.gaseous_flash,
            Some(r"Data\Weapons\explosion_gaseous.vex")
        );
        assert!(TITLE.destroyed.value.wreck_hidden_at_blast);
        assert!(oag_pulse::TITLE.destroyed.value.wreck_hidden_at_blast);
        assert_eq!(oag_pulse::TITLE.destroyed.value.gaseous_flash, None);
        assert_eq!(TITLE.looks.hull_wreck.origin, Origin::Measured);
        for trigger in [
            oag_title::Trigger::WreckNode,
            oag_title::Trigger::WreckSparks,
        ] {
            assert_eq!(
                TITLE.effect_on(trigger).map(|spec| spec.origin),
                Some(Origin::Measured),
                "{trigger:?}"
            );
        }
        assert!(
            TITLE
                .effect_on(oag_title::Trigger::WreckExplosion)
                .is_none()
        );
    }

    /// Pure has no Autopilot cancel while Pulse does: its executable has no absorb-side reader of
    /// the running byte (static, `psp-pure-usa/autopilot.md`). The pad gate is Pulse's, inherited.
    #[test]
    fn pure_has_no_autopilot_cancel_while_pulse_has_one() {
        use oag_title::Origin;

        assert!(!TITLE.weapons.autopilot_absorb_cancels.value);
        assert_eq!(
            TITLE.weapons.autopilot_absorb_cancels.origin,
            Origin::Measured
        );
        assert!(oag_pulse::TITLE.weapons.autopilot_absorb_cancels.value);
        assert!(!TITLE.weapons.autopilot_pad_grants.value);
        assert_eq!(
            TITLE.weapons.autopilot_pad_grants.origin,
            Origin::InheritedFrom("Wipeout Pulse")
        );
    }

    /// A pressing's row carries the very cut its region names, so the table the
    /// boot code reads and the lookups it replaced cannot drift. Covers EU, USA,
    /// no serial and a serial nobody measured (JP, say).
    #[test]
    fn the_pressings_table_matches_the_per_region_cut_lookups() {
        let table = TITLE.pressings.expect("Pure carries its pressings");
        for serial in [
            Some("UCES-00001"),
            Some("UCUS-98612"),
            None,
            Some("UCJP-00001"),
        ] {
            let row = table.of(serial);
            assert_eq!(row.movie_region, frontend::localised_movie_region(serial));
            assert_eq!(row.title_frame, frontend::title_frame_src(serial));
            assert_eq!(row.intro_movie, names::intro_movie(row.movie_region));
            assert_eq!(
                row.fmv_intro_movie,
                names::fmv_intro_movie(row.movie_region)
            );
        }
        assert_eq!(table.of(Some("UCUS-98612")).movie_region, "US");
        assert_eq!(table.of(None).movie_region, "EU");
        assert_eq!(table.of(Some("UCJP-00001")).movie_region, "EU");
    }
}
