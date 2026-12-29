//! What Wipeout HD / Fury ships.
//!
//! A title package in the sense of [ADR-0022], and the third one. Pure proved
//! the title axis was real on a disc shaped exactly like Pulse's; **HD is the
//! one that is shaped differently** - a PS3 BD-ROM, seven [PSARC](psarc)
//! archives instead of two WADs, big-endian payloads, and geometry that has
//! left the `.vex` entirely. What survives that is the interesting part, and it
//! is most of the table: HD's circuits are `.vex` trees carrying `WO Track`
//! splines, its collision soup and pads read with the same parsers, and its
//! `handlingstats.xml` parses with Pulse's schema unchanged.
//!
//! # What is measured, and where
//!
//! - [`hd-status.md`] - the format layer: archives, `.vex`, spline, collision,
//!   pads, visibility, handling. This is the page every path constant below
//!   comes off.
//! - [`hd-frontend.md`] - the front end: `skin.xml`'s layout globals and the
//!   boot chain it was watched taking. See [`frontend`] for what that does and
//!   does not license.
//!
//! # Deliberately absent
//!
//! Nothing here describes how an HD file decodes. Byte order is read from each
//! file's own magic inside `oag-formats` (`VEXX` against `XXEV`, `dtOW` against
//! `WOtd`), never from the console it came off, which is why this crate needs no
//! `ByteOrder` constant and why `oag_vex::track::parse` takes no argument.
//!
//! Nothing here names a `.rcsmodel` beyond what the disc's own files name, and
//! a table of paths into a format nothing reads would be a list of names rather
//! than a measurement. **Two of the three formats this paragraph used to cover
//! have since earned their exceptions, and each earned it the same way** - by
//! being named in the disc's own data rather than composed here:
//!
//! - **`.bik`** is read ([`bik.md`]) and played.
//!   `frontend::names::STUDIO_LOGO_MOVIE` is here because HD's own `Studio Logo`
//!   screen names it and the boot draws it. The other 35 stay out: the front-end
//!   XML does not name them, so listing them would be this crate inventing an
//!   index the disc does not author.
//! - **`.gtf`** is read ([`gtf.md`]), and [`hud::TEXTURES`] names the twelve
//!   textures the HUD layouts sample - ten of them `.gtf`. Those are not a list
//!   this crate composed either: they are read off the eighteen layouts, and all
//!   twelve resolve to a shipped entry under the extension rule
//!   [`oag_assets::Archives::read_texture`] applies. No texture path outside the HUD's own set is
//!   named.
//!
//! [`bik.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/bik.md
//! [`gtf.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/gtf.md
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
//! [`hd-status.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/hd-status.md
//! [`hd-frontend.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/hd-frontend.md
//! [psarc]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/psarc.md

use oag_assets::{Archives, Result};
use oag_title::{ArchiveCandidates, ForeignSerial, Platform, Title};

pub mod campaign;
pub mod cross_play;
pub mod effects;
mod emitter_ranges;
pub mod endrace;
pub mod frontend;
pub mod hud;
pub mod loading;
pub mod loyalty;
pub mod main_menu;
pub mod pause_menu;
pub mod pickups;
pub mod pre_race;
pub mod prompts;
pub mod psn;
pub mod race;
pub mod shockwave;
pub mod zone_battle;

/// The cloud draw, read on HD/Fury: the 512x512 `Wipeout_Clouds_C` atlas of
/// 4x4 cells, `cloudshader`'s `TEX; MUL COL0`, and a fade over depth 10 to 80
/// (`docs/ghidra/functions/psp-pulse-usa/clouds.md`, "HD/Fury").
pub const CLOUDS: oag_title::clouds::CloudLook = oag_title::clouds::CloudLook {
    texture: "Data\\Tex\\Cloud\\Wipeout_Clouds_C.gtf",
    atlas_rows: 4,
    cells: [(0, 4), (4, 6), (10, 6), (0, 1)],
    depth_fade: Some(oag_title::clouds::DepthFade {
        near: 10.0,
        span: 70.0,
    }),
    linear_vertex_colour: true,
    // `PartRender`'s blend 3, alpha `(ZERO, ONE_MINUS_SRC_ALPHA)`.
    erases_glow_mask: true,
    draws_in_zone: false,
    draws_per_tick: 1.0,
};

/// Wipeout HD / Fury, as the asset layer needs to know it.
pub const TITLE: &Title = &Title {
    name: "Wipeout HD",
    released: &[(Platform::Ps3, 2008, 9)],
    archives: ArchiveCandidates {
        patch: PATCH_CANDIDATES,
        data: DATA_CANDIDATES,
        fe: FE_CANDIDATES,
        extra: EXTRA_CANDIDATES,
        add_ons: &[],
        base_only: None,
    },
    other_serials: &[],
    online_by_default: true,
    network_tournament: true,
    mounts_pure_dlc: false,
    pressing_circuits: &[],
    race_pipelines: oag_title::recorded_pipelines!(include_str!("race_pipelines.tsv")),
    foreign_serials: FOREIGN_SERIALS,
    // **A watched order since 2026-09-05.** See `frontend::BOOT`'s provenance
    // and ADR-0025. This field held `None` until the type could carry the
    // difference between a declared order and a measured one, then held a
    // declared one; three cold boots on RPCS3 closed that out.
    front_end: Some(frontend::FRONT_END),
    hud: hud::LAYOUTS,
    hud_art: hud::ART,
    hud_ps2: None,
    // `docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`.
    eliminator: oag_title::pre_race::Sourced::measured(
        oag_title::eliminator::EliminatorRule::Score(oag_title::eliminator::ScoreRule {
            popups: Some(oag_title::eliminator::PopupStyle::HD),
            ..oag_title::eliminator::ScoreRule::fury(oag_title::eliminator::ScoreTarget::Slider(
                r"Data\Plugins\Frontend\Gui\racebox_definition.xml",
            ))
        }),
    ),
    // `docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`: `5 pi` rad/s, read live.
    eliminator_flip: oag_title::pre_race::Sourced::measured(Some(
        oag_title::eliminator::FlipRule::FURY,
    )),
    // Tuned on this title's own Eliminator roster, which has no Repulser or Shuriken
    // (`docs/gameplay/race-modes.md`, "The pace of a score Eliminator").
    score_pace: oag_title::pre_race::Sourced::chosen(pickups::SCORE_PACE),
    eliminator_fury: None,
    teams: race::TEAM_IDENTITIES,
    loyalty: Some(oag_title::loyalty::LoyaltyEarning {
        law: oag_title::loyalty::LoyaltyLaw::Hd,
        origin: oag_title::Origin::Measured,
        banked_by_endrace: true,
    }),
    race: race::DEFAULTS,
    // **HD authors its ribbon rather than naming a texture.** The template is
    // one triangle; its material names the colour texture, the noise texture
    // and the blend factors, so this one path supplies all three. See
    // `docs/rendering/trail-ribbon.md`.
    // **The `bluered` one, because that is the one the shipped executable
    // names.** `Data/RibbonEffects/enginetrail_bluered_triangle.vex` is a
    // literal at `0x007a2d70` in `EBOOT.elf`, in `TrailEffectManager`'s own
    // TOC block; the plain `enginetrail_triangle` beside it in `DATA02` is
    // named nowhere in the executable and is the pre-Fury build's. See
    // `docs/rendering/trail-ribbon.md`.
    //
    // **This path is on the Fury disc's `DATA06` only.** `Exhaust::Authored`
    // carries one path, so a base-HD pressing without that archive would report
    // the entry as missing and fall back to a procedural glow rather than
    // silently drawing the dead `enginetrail_triangle` beside it - which is the
    // right way round, and is a loud failure this project has never seen
    // because Fury is the only HD image it has.
    exhaust: &oag_title::exhaust::Exhaust::Authored {
        model: "/data/ribboneffects/enginetrail_bluered_triangle.rcsmodel",
        law: oag_title::exhaust::RibbonLaw::HD,
    },
    // **HD authors its flare too, and per team.** It carries none of Pulse's
    // `grabbedEngineFlare` sprite; every one of its fourteen craft ships an
    // `engineflare.vex`/`.rcsmodel` pair of 961-2141 triangles instead, split
    // into an always-on `EF_Main` group and an `EF_Boost` one. See
    // `docs/rendering/trail-ribbon.md`, "HD's flare is a model, not a sprite".
    // **HD overwrites the material's authored `W_Cycle` colour every frame.**
    // `WeaponPad_UpdateRefreshTimer` (`0x002e02b8`) keeps a per-pad cycle in
    // the pad object and the fragment program's inline constant reads it:
    // `{1.166, 0.033, 0, 1}` and `{1.656, 0.041, 0, 1}` on two pads of
    // `01_vineta_k`, whose material authors cyan. Every number below is read
    // out of the executable (`docs/rendering/pads.md`, "The red is a cycle").
    wingtip: Some(&oag_title::wingtip::Wingtip::hd_lineage(
        "/data/tex/smoke_trails_frame1_alpha.gtf",
        oag_title::Origin::Measured,
    )),
    weapon_pad_sets: None,
    pickup_roster: Some(oag_title::pre_race::Sourced::measured(pickups::ROSTER)),
    weapon_pad_glow: &oag_title::weapon_pad::WeaponPadGlow::Cycle(oag_title::weapon_pad::Cycle {
        // The 6 keyframes at `0x008c26a0`, 12 bytes each.
        keyframes: &[
            [512.0, 16.0, 0.0],
            [256.0, 0.0, 0.0],
            [64.0, 0.0, 0.0],
            [512.0, 16.0, 0.0],
            [256.0, 0.0, 0.0],
            [64.0, 0.0, 0.0],
        ],
        // `DAT_008b4324`.
        keys_per_second: 3.0,
        // `DAT_008b4330`, the multiplier vector's three lanes.
        scale: 1.0 / 255.0,
        // The vector at `0x00aec2c0` the constructor's static init writes,
        // read live on RPCS3 as well.
        cooling: [0.025, 0.0, 0.01],
    }),
    // HD ships `LensFlare.cpp` too; its law is unread here
    // (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`, "Lineage").
    sun_flare: None,
    weapon_lights: None,
    flare: &oag_title::flare::Flare::PerTeam(&oag_title::flare::Authored {
        stem: "engineflare",
        always: "EF_Main",
        boost: "EF_Boost",
        main_spikes: &["ef_Spikes1Shape", "ef_Spikes2Shape", "ef_Spikes3Shape"],
        main_spikes_alt: &["ef_SpikesShape1", "ef_SpikesShape2", "ef_SpikesShape3"],
        boost_spikes: &["ef_SpikesLeftShape", "ef_SpikesRightShape"],
        boost_shapes: &[
            "ef_BoostLeftShape",
            "ef_BoostRightShape",
            "ef_DiamondsShape",
        ],
        flame: oag_title::flare::FlameLaw::HD,
        native: None,
        // The literal at `0x0079bdd8` in `EBOOT.elf`.
        sprite: "/data/tex/engineflare/engine_flare_rich.gtf",
        sprite_law: oag_title::flare::SpriteLaw::Falloff,
        // Measured live: 40 records, all `(40, 10, 4) * (1 + 10 * blend)` on the Fury
        // skin, `D` = `Radius` +- 0.1 (`docs/ghidra/functions/ps3-hdfury-eu/renderer.md`).
        // HD has no 2048-era craft and no mag-strip branch; whether it calms its jitter
        // by `1 - blend` is unread, so it does not.
        engine_light: Some(&oag_title::flare::EngineLightLaw {
            classic: oag_title::flare::Tint::HD_CLASSIC,
            fury: oag_title::flare::Tint::HD_FURY,
            era_2048: None,
            mag_strip: None,
            wander: oag_title::flare::Wander {
                position: 0.1,
                range: 0.1,
                calmed_by_boost: false,
            },
            player_only: false,
            draw_cap: None,
        }),
        front_faces_only: true,
    }),
    // **The same file the soundtrack is declared in**, because on this title the
    // front-end plugin *is* the game plugin - it carries the `PI_Team` and
    // `PI_Track` nodes beside the `PI_Music` ones. See
    // [`names::FRONT_END_PLUGIN_DEFINITION`].
    // Measured: `PS_BUTTONS.fnt`'s three face-button glyphs - see `prompts`.
    prompts: prompts::PROMPTS,
    profile: oag_title::profile::Profile::NAME_ONLY,
    photo: oag_title::photo::Strings::HD,
    photo_shot: Some(oag_title::photo::Accumulation::HD),
    // HD's own recovery is unread; Pulse's law.
    reset_enables: oag_title::recovery::ResetEnables::inherited("Wipeout Pulse"),
    reset_clocks: oag_title::recovery::CircuitClocks::everywhere(
        oag_title::pre_race::Sourced::measured(oag_title::recovery::ResetClocks::PULSE),
    ),
    destroyed: oag_title::pre_race::Sourced::measured(oag_title::destroyed::DestroyedCraft::HD),
    contact_cues: oag_title::contact_cue::ContactCues::Impulse(
        oag_title::pre_race::Sourced::measured(HD_IMPULSE_LAW),
    ),
    floor_contact_sparks: false,
    // HD's authored mix owns the buses.
    effects_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_follows_effects: oag_title::pre_race::Sourced::chosen(false),
    master_trim_db: oag_title::pre_race::Sourced::chosen(0.0),
    rear_occlusion: Some(oag_title::pre_race::Sourced::measured("Stereo")),
    plugin_definition: names::FRONT_END_PLUGIN_DEFINITION,
    track_plugin_definition: None,
    pack_string_table: None,
    loading: Some(&loading::LOADING),
    music: Some(MUSIC),
    launcher_card: None,
    cursor: include_str!("../../../assets/cursors/hd.svg"),
    // Built 2026-09-04: the craft render into a coverage map the track samples.
    original_shadows: oag_title::shadow::OriginalShadows::Built,
    hull_shade: oag_title::shadow::HullShade::RoadMaskTimesSelf,
    occlusion_clear: oag_title::shadow::OcclusionClear {
        white_tracks: &[
            "17_Track", "18_Track", "23_Track", "24_Track", "07_Track", "15_Track",
        ],
        white_in_zone: true,
    },
    occlusion_box: oag_title::shadow::OcclusionBox::Square,
    weather: oag_title::weather::Weather::Unplayed,
    clouds: Some(CLOUDS),
    // The sea's taps are drawn under `original` (`docs/rendering/water.md`).
    water: oag_title::water::Water {
        original_differs: true,
        enhanced: &[],
        underwater_fog: None,
        culled_seas: &[],
    },
    // Measured, confidence 84: any non-zero small byte is full on (`docs/gameplay/rumble.md`).
    rumble: oag_title::rumble::Rumble::Patterns(
        oag_title::rumble::SmallMotor::OnOff,
        oag_title::rumble::Triggers::Hd,
    ),
    // `Render_FinishFrame`'s controller, confidence 88 for the two inputs and 90 for the step
    // (`docs/ghidra/functions/ps3-hdfury-eu/scene-width-throttle.md`, "The law"): level 0 to 31,
    // width `1 - level / 96` of 1920, narrower above 16111 us or a late flip, wider at 15555 us
    // or less.
    width_throttle: Some(oag_title::pre_race::Sourced::measured(
        oag_title::width_throttle::Law {
            max_level: 31,
            width_notches: 96,
            narrow_above_us: 16_111,
            widen_up_to_us: 15_555,
            frame_hz: 60,
        },
    )),
    // `demo_definition.xml` authors the any-press exit and no timer: the durations are Pulse's. `docs/ui/attract-demo.md`.
    cross_play: Some(&cross_play::CROSS_PLAY),
    demo: oag_title::demo::Demo::inheriting(
        "Pulse",
        oag_title::pre_race::Sourced::measured(oag_title::demo::Exit::AnyInput),
    ),
    // **Pulse's two names, and HD answers them.** `Data\XML\WeaponStats_Race.xml`
    // resolves in `DATA00.PSARC` through the same path normalisation every other
    // HD entry goes through, and parses with thirteen weapons and four pickup
    // tables - so this is measured rather than inherited. The Eliminator variant
    // resolves and decodes too (`hd_weapons_ground_truth.rs`), and an HD
    // Eliminator race reads it.
    weapons: &oag_title::weapons::Weapons {
        race: r"Data\XML\WeaponStats_Race.xml",
        elimination: Some(r"Data\XML\WeaponStats_Elimination.xml"),
        gift_cannon_table: None,
        detonator: Some(r"Data\XML\WeaponStats_Detonator.xml"),
        // `Data\XML\WeaponAIstats.xml` is in `DATA00.PSARC` (searched
        // 2026-10-03) and carries Pulse's thirteen element names (with its
        // own values) plus an `AllWeapons` row and an `EliminatorAIStats` row,
        // both consumed by `opponent_fire`; `DATA02`'s base-game copy has
        // neither.
        ai: Some(r"Data\XML\WeaponAIstats.xml"),
        // Read off HD's own EBOOT: one transfer per ball trip.
        leach_drain: oag_title::weapons::LeachDrain::PerTrip,
        // Read off HD's own EBOOT: every blast posts into the slot's `+0x110` and the craft's
        // drain pushes along its side axis with the 0.5 s stun
        // (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`, "The push").
        blast_push: oag_title::pre_race::Sourced::measured(oag_title::weapons::BlastPush::Posted),
        // `BombManager_ApplyHit` (`0x0012e598`): `ps3-hdfury-eu/detonator-bomb.md`.
        bomb_reach: oag_title::pre_race::Sourced::measured(oag_title::weapons::BombReach::Everyone),
        // **Chosen, not measured**: HD measures one (`LeachBeamManager_Fire`, `weapon-instance-limits.md`);
        // it takes 2048's and Omega's eight as an intended divergence (maintainer, 2026-10-31).
        leach_beams: oag_title::pre_race::Sourced::chosen(8),
        // `Autopilot_Fire`, `Autopilot_Update` and `LeachBeamManager_Update` write no Shield timer:
        // `ps3-hdfury-eu/shield.md`.
        weapon_shields: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::WeaponShields::NONE,
        ),
        // Read off HD's executable and matched live: `ps3-hdfury-eu/quake.md`, "The lift's law" and
        // "Where the wave stands".
        quake_hit: oag_title::weapons::QuakeHit::WaveRise {
            origin: oag_title::Origin::Measured,
        },
        cannon_absorb_by_magazine: oag_title::pre_race::Sourced::chosen(false),
        // Read statically off HD's own `Ship_UpdatePickup_q` (`0x000e9160`), confidence 80:
        // `ps3-hdfury-eu/autopilot.md`, "Absorb cancels it here too".
        autopilot_absorb_cancels: oag_title::pre_race::Sourced::measured(true),
        // Pulse's law, inherited: HD's pad grant is unread.
        autopilot_pad_grants: oag_title::pre_race::Sourced::inherited(false, "Wipeout Pulse"),
        // Run on RPCS3: no stamp in five Eliminator runs, `0.75` in a Single Race on the same
        // instrument (`docs/gameplay/pickups.md`, "Eliminator and the pads, per title"). Fury is
        // the same disc and file.
        pads_stamp_in_eliminator: oag_title::pre_race::Sourced::measured(false),
        // Read statically off HD's `Rocket_Init` (`0x00124d90`) and its siblings, confidence 86:
        // `ps3-hdfury-eu/projectile-launch-normal.md`.
        launch_normal_is_track_up: oag_title::pre_race::Sourced::measured(true),
        // The Plasma's and Rockets' floor arm turns the velocity parallel to the floor, measured
        // live on Moa Therma's bank (`ps3-hdfury-eu/plasma.md`, "On Moa Therma's bank").
        floor_arms_steer_to_ride_point: oag_title::pre_race::Sourced::measured(false),
        // The parallel turn follows each floor, measured live on Moa Therma's bank
        // (`ps3-hdfury-eu/plasma.md`, "On Moa Therma's bank").
        floor_arms_ride_launch_normal: oag_title::pre_race::Sourced::measured(false),
        // Read statically off `Plasma_Launch` (`0x0011f810`) and measured live on RPCS3:
        // `ps3-hdfury-eu/plasma.md`, "Measured live".
        plasma_release_at_display_scale: oag_title::pre_race::Sourced::measured(false),
        // The fire path orthonormalises the launch matrix, and live the rockets hold the
        // class speed (`ps3-hdfury-eu/plasma.md`, "The Rocket's launch scale").
        rocket_launch_at_display_scale: oag_title::pre_race::Sourced::measured(false),
        // Measured live on RPCS3: the box answers `0x7f` through Pulse's transposed gate
        // (`ps3-hdfury-eu/own-craft-box.md`, "Measured live").
        own_craft_box_hides_track: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::OwnCraftBox::Falls,
        ),
        // Measured live on RPCS3: Rocket, Missile and Plasma `6.0`
        // (`ps3-hdfury-eu/own-craft-box.md`, "Measured live"). The Shuriken's `12.0` is a static
        // read of an update that never runs (`ps3-hdfury-eu/open-air-arms.md`).
        surface_probe_lengths: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::ProbeLengths::HD,
        ),
        // Measured live on RPCS3: no fall on `0x7f` (`ps3-hdfury-eu/own-craft-box.md`).
        rocket_open_air: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::RocketOpenAir::TurnsAlongNormal,
        ),
        // Read statically off `Plasma_Update` (`0x0011fc88`):
        // `ps3-hdfury-eu/projectile-floor-arms.md`.
        plasma_fall: oag_title::pre_race::Sourced::measured(oag_title::weapons::PlasmaFall::WorldY),
        // Its own `Missile_Update` (`0x0011d288`) and pool update (`0x00143580`):
        // `vita-2048-eu-v104/missile-endings.md`, "Pulse, HD and Omega".
        missile_endings: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::MissileEndings::HD,
        ),
        opponent_fire: oag_title::pre_race::Sourced::measured(oag_title::weapons::OpponentFire::HD),
        // Its tables author no pair.
        hit_shakes_from_table: oag_title::pre_race::Sourced::inherited(false, "Pulse"),
        // `Ship_ApplyDamage` `0x000e7b44` steps over kind 7.
        leach_hit_shakes: oag_title::pre_race::Sourced::measured(false),
        cannon_release_zeroes_clock: oag_title::pre_race::Sourced::measured(true),
    },
    weapon_models: race::WEAPON_MODELS,
    effects: effects::EFFECTS,
    looks: effects::LOOKS,
    // Measured: `docs/ui/campaign-screens.md`'s HD section. The
    // `Campaign Selection` ids are in `DATA06`'s entries copy alone.
    main_menu: main_menu::MAIN_MENU,
    pause_menu: Some(pause_menu::PAUSE_MENU),
    save_words: &oag_title::save_words::SaveWords::HD_LINEAGE,
    save_icon: &oag_title::save_icon::SaveIcon {
        art: oag_title::save_icon::SaveArt::HD_CELLS,
        menu: oag_title::save_icon::Spot::CORNER,
        race: oag_title::save_icon::Spot::under(100),
        pulse: oag_title::save_icon::Pulse::VITA,
        ps2: None,
    },
    campaign: &oag_title::Campaign {
        dialect: oag_title::CampaignDialect::Hd,
        definition_entry: Some(campaign::DEFINITION_ENTRY),
        list_entry: None,
        flow: None,
        classes_at_start: None,
        main_row: None,
        silent_locked_grid: true,
        circuit_unlocks: false,
        loyalty_unlocks: false,
        model_unlocks: Some(campaign::DEFINITION_ENTRY),
        models_all_open: false,
        craft_unlocks: None,
        // The `PI_TeamModel` rows are read (`model_unlocks`); the circuit and team rows are not.
        unlocks_origin: oag_title::Origin::Chosen,
        events_file_at_race_end: false,
        selection_strings: true,
        screen_archive: Some(campaign::SELECTION_SCREEN_ARCHIVE),
        grid_archive: Some(campaign::GRID_ARCHIVE),
        fury_card_gain: None,
        grid_card_pose: None,
        selection_card_scale: None,
        medal_tier_rows: None,
        // `PI_Cell_EvaluateMedalForValue` (`0x001e1028`) flips modes 6 and 14 only; Elimination is a place.
        counting_modes: &["Zone", "Detonator"],
        frontend_glow: None,
        origin: oag_title::Origin::Measured,
        custom_campaigns: true,
        event_track_dir: None,
    },
    pressings: None,
    pre_race: Some(&pre_race::PRE_RACE),
    video_screens: None,
    adverts: Some(&oag_title::adverts::Adverts {
        // Read off RPCS3 (2026-10-06): the target object at the slot's
        // `+0xf0` holds 0x200 x 0x100, and the projection matrices of all
        // eight slots fit `x = 1 / tan(fov / 2)`, `y = aspect * x`, near 0.5
        // exactly. The far plane only fits a range (5400 to 5700: the two
        // clip terms are within one float step of each other there), so 5500
        // is a value inside it, and a flat card does not depend on it. See
        // `docs/ghidra/functions/ps3-hdfury-eu/billboards.md`.
        target: (512, 256),
        near: 0.5,
        far: 5500.0,
        // `Billboard_CreateFromColour_q`'s pool order is not read on HD.
        colour_pool: oag_title::adverts::ColourPool::None,
        flip_v: false,
        wrap: true,
        zone_shares_one_texture: true,
        detonator_shares_one_texture: true,
        zone_equaliser_bars: true,
        gantry_card: true,
        adverts_unlit: true,
        card_store: oag_title::adverts::CardStore::R5G6B5Linear,
        card_unlit: true,
        // The countdown's entry zeroes the slot 8 node whatever the mode
        // (`gantry-clock.md`, "The circuit's own board").
        countdown_assembly_ticks: Some(180),
        gantry_boards: None,
        // Detonator's board is the one copy `DATA00` ships, Omega's mode-`0xe` name
        // (`docs/ghidra/functions/ps4-omega-eu/billboards.md`). Both boards' clocks are
        // zeroed on entering the 3.0 s countdown, so frame 0 is 180 ticks before the
        // release (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`, "What zeroes
        // it in the countdown").
        gantry_states: &[
            oag_title::adverts::BoardStates {
                board: "321Go_StartFinish.vex",
                states: &[
                    oag_title::adverts::BoardState {
                        from: 0.0,
                        hold: 0.0,
                    },
                    oag_title::adverts::BoardState {
                        from: 1.0,
                        hold: 1.0,
                    },
                    oag_title::adverts::BoardState {
                        from: 1.8,
                        hold: 1.8,
                    },
                    oag_title::adverts::BoardState {
                        from: 2.7,
                        hold: 2.7,
                    },
                    oag_title::adverts::BoardState {
                        from: 3.02,
                        hold: 3.9,
                    },
                    oag_title::adverts::BoardState {
                        from: 6.0,
                        hold: 8.5,
                    },
                    oag_title::adverts::BoardState {
                        from: 9.5,
                        hold: 9.9,
                    },
                    oag_title::adverts::BoardState {
                        from: 12.35,
                        hold: 12.8,
                    },
                ],
            },
            oag_title::adverts::BoardStates {
                board: "321Go_Zone.vex",
                states: oag_title::adverts::MODE_BOARD_STATES,
            },
            oag_title::adverts::BoardStates {
                board: "321Go_HD_Zone_Battle.vex",
                states: oag_title::adverts::MODE_BOARD_STATES,
            },
            oag_title::adverts::BoardStates {
                board: "321go_hd_detonator.vex",
                states: oag_title::adverts::MODE_BOARD_STATES,
            },
        ],
        mode_gantries: &[
            oag_title::adverts::ModeGantry {
                mode: oag_title::adverts::GantryMode::Zone,
                entry: "/Data/Billboards/HD_Adverts/321Go/321Go_Zone.vex",
                assembly_ticks: 180,
                race_windows: true,
            },
            // Zone Battle's update runs `RaceManager_Update`
            // (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`,
            // `SPZoneBattle_Update`), so its board is windowed like the others'; the
            // asset's own keys put the first chevron 139 to 145 ticks before the
            // release, as captured (`docs/rendering/start-gantry.md`, "Wipeout HD: the
            // Zone Battle board"). Only `DATA00` ships it.
            oag_title::adverts::ModeGantry {
                mode: oag_title::adverts::GantryMode::ZoneBattle,
                entry: "/Data/Billboards/HD_Adverts/321Go/321Go_HD_Zone_Battle.vex",
                assembly_ticks: 180,
                race_windows: true,
            },
            oag_title::adverts::ModeGantry {
                mode: oag_title::adverts::GantryMode::Detonator,
                entry: "/Data/Billboards/HD_Adverts/321Go/321go_hd_detonator.vex",
                assembly_ticks: 180,
                race_windows: true,
            },
        ],
        origin: oag_title::Origin::Measured,
    }),
};

/// HD's collision and grind cue law: the floors, steps, re-arms and volumes
/// `Ship_UpdateCollisionCues` (`0x000d8bd0`) reads
/// (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "`Ship_UpdateCollisionCues`").
pub const HD_IMPULSE_LAW: oag_title::contact_cue::ImpulseLaw = oag_title::contact_cue::ImpulseLaw {
    // The original compares `acosf(|dot|) < 0.7` rad. `acos` is decreasing, so that is
    // `|dot| > cos(0.7)`, and `cos(0.7) = 0.7648421872844885`.
    nose_on_dot: 0.764_842_2,
    hit_floor: 3.0,
    hit_floor_side: 18.0,
    hit_medium: 25.0,
    hit_large: 50.0,
    hit_wait: 6,
    // The TOC float `0x3d124925`.
    hit_volume_per_impulse: 1.0 / 28.0,
    hit_volume_base: 0.2,
    grind_floor: 0.5,
    grind_medium: 4.0,
    grind_large: 8.0,
    grind_wait: 1,
    grind_volume_per_impulse: 0.125,
    grind_volume_base: 0.25,
    grind_played: true,
};

/// Where Wipeout HD keeps its music.
///
/// **Both halves are read off the disc**, and neither is a PSP title's shape.
/// The paths are literals and templates in the decrypted `EBOOT.elf`, sitting
/// together a few bytes before `MusicManager.cpp`:
///
/// ```text
/// 793858  %s\%s_stereo%s
/// 793868  music
/// 793870  .mp3
/// 793878  %s\%s_surround%s
/// 793890  Data\Music\FEMusic\frontend%d_stereo_fury.mp3
/// 7938c0  Data\Music\FEMusic\frontend%d_surr_fury.mp3
/// 7938f0  Data\Music\FEMusic\frontend%d_stereo.mp3
/// 793920  Data\Music\FEMusic\frontend%d_surround.mp3
/// ```
///
/// A soundtrack track is therefore the `PI_Music` location joined with `music`,
/// `_stereo` and `.mp3` - and all **fifteen** the front-end plugin declares
/// resolve to real entries. The front end has four candidates rather than one;
/// see [`names::FRONT_END_MUSIC_VARIANTS`] for which axis is unread.
///
/// Confidence **88**: the templates and the declarations are each read off the
/// disc and every expansion hits, but nothing has been watched running under an
/// emulator - so which of the four the original picks has not been observed.
/// The front end is wired now (see [`frontend::BOOT`] and ADR-0025), which
/// changes what is *reachable* and not what has been *watched*: the boot walks
/// an order read out of the disc's XML, so a run of this build picking a cut is
/// this build's behaviour rather than evidence about a PS3's.
pub const MUSIC: &oag_title::Music = &oag_title::Music {
    front_end: Some(names::FRONT_END_MUSIC),
    tracks: Some(oag_title::DeclaredTracks {
        declared_in: names::FRONT_END_PLUGIN_DEFINITION,
        file: names::MUSIC_TRACK_FILE,
    }),
    state_tracks: None,
    now_playing: Some(NOW_PLAYING),
    // `RaceManager_UpdateCountdown` ends in `MusicManager_ClearHold`, and the authored mix's
    // `PreRace` and `Countdown` rows have music at 0.0: the song sounds from the release
    // (`docs/ghidra/functions/ps3-hdfury-eu/now-playing.md`, "When the song starts").
    spectrum_extension: None,
    race_song_start: oag_title::pre_race::Sourced::measured(
        oag_title::race_song::RaceSongStart::AtGo,
    ),
};

/// The race screen's now-playing marquee: `item InGameMusicDisplay` in the front end's
/// `ingame_definition.xml`, the strings `"%.256s - %.256s"` of the `PI_Music` node's `Artist` and
/// name, and the timing `0x0005c638` runs per update (fade 5 of 255, scroll `1.0`, the bar's
/// alpha climbing by `int(authored / 256 * 5)`), read off `EBOOT.elf`:
/// `docs/ghidra/functions/ps3-hdfury-eu/now-playing.md`, the same law as Pulse's.
pub const NOW_PLAYING: oag_title::now_playing::NowPlaying = oag_title::now_playing::NowPlaying {
    names: oag_title::DeclaredTracks {
        declared_in: names::FRONT_END_PLUGIN_DEFINITION,
        file: names::MUSIC_TRACK_FILE,
    },
    layout: r"Data\Plugins\frontend\gui\ingame_definition.xml",
    show: oag_title::now_playing::Show::Marquee {
        item: "InGameMusicDisplay",
        bar: "InGameMusicBG",
        text: "InGameMusicText",
    },
    title_key: None,
    separator: " - ",
    fade_step: 5,
    scroll_step: 1,
    ticks_per_update: 1,
    origin: oag_title::effects::Origin::Measured,
};

/// The seven archives a Wipeout HD / Fury disc ships, under `PS3_GAME/USRDIR/`.
///
/// **They do not split by kind, and that is the fact the [`extra`
/// role](oag_title::ArchiveCandidates::extra) exists for.** `data/environments`
/// and `data/ships` each appear in four of the seven; measured on
/// `hdfury-ps3-eu-dec.iso`:
///
/// | Archive | Entries | What is in it |
/// | --- | ---: | --- |
/// | `DATA00.PSARC` | 3,157 | 8 circuits including Talon's Junction, the Zone tracks, Detonator |
/// | `DATA01.PSARC` | 53 | sound and music, and nothing else |
/// | `DATA02.PSARC` | 5,486 | the 8 numbered circuits, `data/xml/handlingstats.xml`, 10 teams |
/// | `DATA03.PSARC` | 1,163 | Auricom, Harimau, Icaras and Mirage - and no circuit at all |
/// | `DATA04.PSARC` | 54 | the Asian fonts and the trophy models |
/// | `DATA05.PSARC` | 151 | front end and plugins |
/// | `DATA06.PSARC` | 1,600 | 24 `_c1`/`_n1` team variants |
///
/// The row that settles the design is `DATA03`: four of the twelve base teams
/// are in an archive that carries neither the circuits nor the other eight, so
/// mounting a bulk archive and a companion - which is all Pulse and Pure ever
/// needed - would silently lose a third of the roster.
pub mod archives {
    /// Talon's Junction's archive, and the one this project has read end to end.
    pub const DATA00: &str = "PS3_GAME/USRDIR/DATA00.PSARC";
    /// Sound and music only.
    pub const DATA01: &str = "PS3_GAME/USRDIR/DATA01.PSARC";
    /// The largest, and where the global handling file lives.
    pub const DATA02: &str = "PS3_GAME/USRDIR/DATA02.PSARC";
    /// Four teams, no circuits.
    pub const DATA03: &str = "PS3_GAME/USRDIR/DATA03.PSARC";
    /// Asian fonts and trophy models.
    pub const DATA04: &str = "PS3_GAME/USRDIR/DATA04.PSARC";
    /// Front end and plugins.
    pub const DATA05: &str = "PS3_GAME/USRDIR/DATA05.PSARC";
    /// The Fury and campaign team variants.
    pub const DATA06: &str = "PS3_GAME/USRDIR/DATA06.PSARC";

    /// All seven, in disc order.
    ///
    /// For a survey that has to look everywhere rather than through
    /// `oag_assets::Archives`' precedence - which archive an entry comes out of
    /// is a question of its own here, since the same path ships in more than one
    /// of these. See `docs/formats/hd-hud.md`.
    pub const ALL: &[&str] = &[DATA00, DATA01, DATA02, DATA03, DATA04, DATA05, DATA06];
}

/// Paths inside the archives.
///
/// **A PSARC stores its paths in full and in the clear**, which is the one
/// structural way this container is easier than the [WAD](oag_formats::wad) it
/// replaces: nothing here was recovered by hashing a candidate and hoping, the
/// way every name in `oag_pulse::names` had to be. They were read off the
/// manifest.
///
/// The paths are stored lowercase with a leading `/`, and
/// `oag_assets::psarc::Archive` folds separators and case - so
/// `oag_tables::handling::entry_name`'s `Data\Ships\<team>\handlingstats.xml`
/// resolves here unchanged. That is why the race path needed no HD-specific
/// spelling of a handling file, and it is worth knowing before adding one.
pub mod names {
    /// The front-end plugin's own definition, which declares the roster, the
    /// circuits and the soundtrack.
    ///
    /// HD's counterpart of the PSP titles' `Data\Plugins\PI001\Definition.xml`,
    /// under a name rather than a number, and carrying the same schema: one
    /// `PI_Team` node per team, one `PI_Track` per circuit and one `PI_Music`
    /// per soundtrack track, under the same attribute names. See
    /// [`crate::MUSIC`] and [`oag_title::Title::plugin_definition`].
    ///
    /// **This file ships five times and the copies disagree**, which is the
    /// [`oag_title::ArchiveCandidates::extra`] overlap biting something that is
    /// actually read. Measured on `hdfury-ps3-eu-dec.iso`:
    ///
    /// | Archive | Bytes | `PI_Team` | `PI_Track` | `PI_Music` |
    /// | --- | ---: | ---: | ---: | ---: |
    /// | `DATA00` | 36,996 | 12 | 28 | 15 |
    /// | `DATA02` | 11,133 | 8 | 8 | 9 |
    /// | `DATA03` | 17,667 | 12 | 16 | 9 |
    /// | `DATA05` | 19,355 | 12 | 16 | 9 |
    /// | `DATA06` | 32,764 | 12 | 16 | 9 |
    ///
    /// `oag_assets::Archives` serves `DATA00`'s, which is the fullest of the
    /// five - twelve teams, and the fifteen `PI_Music` nodes [`crate::MUSIC`]
    /// already reports every expansion of as resolving. That the precedence
    /// lands on the fullest copy is a **fact about this ordering**, not a
    /// measurement of which one a PS3 loads; `DATA02`'s eight-team copy is
    /// presumably the base game's, from before Fury added four. Which one the
    /// original reads is unresolved, on the same terms as `skin.xml`'s six.
    ///
    /// Confidence **85**: every copy is read off the disc and every team it
    /// declares resolves to a `ship.vex`, a `ship.rcsmodel`, a `locators.vex`
    /// and a `handlingstats.xml`, but nothing has been watched running.
    ///
    /// # The names of what it declares are in a *different* archive
    ///
    /// The asymmetry is the recovered fact and it is easy to walk into: the
    /// circuit **list** comes from `DATA00`'s copy of this file, and the only
    /// string table that names all 28 of them is `DATA06`'s `entries.xml` -
    /// `DATA00` ships none at all, and the other four copies stop at 24 keys,
    /// lacking exactly the four Zone circuits. Taking the list and the names
    /// from whichever archive precedence happens to serve puts a confident
    /// wrong name on eight circuits. See `oag_game::language::CircuitNames` and
    /// `docs/formats/hd-frontend.md`.
    pub const FRONT_END_PLUGIN_DEFINITION: &str = r"Data\Plugins\frontend\definition.xml";

    /// The file a `PI_Music` location holds, joined onto that location to
    /// address one soundtrack track.
    ///
    /// The executable's `%s\%s_stereo%s` with its last two `%s` filled in from
    /// the `music` and `.mp3` strings beside it. **Stereo rather than
    /// surround**: the mixer is stereo, and `_surround` is the same recording
    /// in more channels rather than a different one - unlike the front end's
    /// four, which are not all the same music. See [`crate::MUSIC`].
    pub const MUSIC_TRACK_FILE: &str = "music_stereo.mp3";

    /// The music the front end loops under its menus.
    ///
    /// **One of four, and picking it unconditionally is a known limitation**
    /// rather than a measurement - the same shape as
    /// `oag_pure::names::INTRO_MOVIE_CUTS`. See
    /// [`FRONT_END_MUSIC_VARIANTS`].
    pub const FRONT_END_MUSIC: &str = r"Data\Music\FEMusic\frontend1_stereo.mp3";

    /// Every front-end music the disc carries, by the axis that selects it.
    ///
    /// **Two axes, and only one of them is understood.** Stereo against
    /// surround is a channel count, and the mixer settles it. Base against Fury
    /// is *not* a re-encode: `frontend1_stereo.mp3` is 4,097,664 bytes and
    /// `frontend1_stereo_fury.mp3` is 1,057,536, so they are **different pieces
    /// of music** and choosing between them is choosing what the player hears.
    /// What the original selects on has not been read.
    ///
    /// `%d` is 1 in all four: the executable's template takes a number and only
    /// `frontend1` exists on the disc, so the numbering starts at one and stops
    /// there - unlike Pulse, which ships eight.
    pub const FRONT_END_MUSIC_VARIANTS: &[(&str, &str)] = &[
        ("base stereo", r"Data\Music\FEMusic\frontend1_stereo.mp3"),
        (
            "base surround",
            r"Data\Music\FEMusic\frontend1_surround.mp3",
        ),
        (
            "fury stereo",
            r"Data\Music\FEMusic\frontend1_stereo_fury.mp3",
        ),
        (
            "fury surround",
            r"Data\Music\FEMusic\frontend1_surr_fury.mp3",
        ),
    ];

    /// The second front-end track, which nothing here plays.
    ///
    /// A literal in the executable rather than a template, and named for the
    /// ship-selection screen it presumably belongs to - but
    /// [`oag_title::Music`] carries **one** front-end track, so this is
    /// recorded and left alone. Its trigger is unread, which is the part that
    /// would have to be recovered first and which wiring the front end did not
    /// supply: no screen in any of the six skins names this file.
    pub const SHIP_SELECT_MUSIC: &str = r"Data\Music\FEMusic\FEship.mp3";

    /// One circuit's `.vex`, by its environment directory.
    ///
    /// The directory names are the disc's own and are **not** Pulse's: HD ships
    /// `talons_junction` where Pulse ships `16_Track` for the same circuit in
    /// the same world coordinates, alongside eight numbered ones
    /// (`01_vineta_k`, `02_track`, ...) that keep the older scheme.
    #[must_use]
    pub fn track(environment: &str) -> String {
        format!("/data/environments/{environment}/track.vex")
    }

    /// Every environment directory holding a `track.vex`, in archive order.
    ///
    /// **Sixteen, read off the manifest**, not a menu order and not a claim
    /// about what a player can select: four are Zone circuits and the disc's own
    /// track-selection XML has not been read. See
    /// `crates/hd/tests/hd_title_ground_truth.rs`, which re-derives this
    /// list from the disc rather than trusting it.
    pub const ENVIRONMENTS: &[&str] = &[
        "amphiseum",
        "modesto_heights",
        "talons_junction",
        "tech_de_ra",
        "zone_1",
        "zone_2",
        "zone_3",
        "zone_4",
        "01_vineta_k",
        "02_track",
        "03_track",
        "04_chenghou_project",
        "05_ubermall",
        "10_sebenco_climb",
        "12_sol_2",
        "15_anulpha_pass",
    ];

    /// The twelve base teams, by the directory under `/data/ships/`.
    ///
    /// **Lowercase, where Pulse's are capitalised** - the only thing that
    /// changed about a team id. Twenty-four further directories carry a `_c1` or
    /// `_n1` suffix, two per team, and four more are mode ships rather than
    /// teams; see [`MODE_SHIPS`].
    ///
    /// Read off the manifest. Which of them a player can fly is the disc's
    /// front-end XML's business and is not read here.
    pub const TEAMS: &[&str] = &[
        "ag_systems",
        "assegai",
        "auricom",
        "egx",
        "feisar",
        "goteki",
        "harimau",
        "icaras",
        "mirage",
        "piranha",
        "qirex",
        "triakis",
    ];

    /// The four ship directories that are not teams.
    ///
    /// `detonator` and `zone` are the mode ships, and **they author no
    /// `<Class>` block at all** where every team file authors four - measured in
    /// `crates/assets/tests/hd_psarc_ground_truth.rs`. `test` is a development
    /// leftover that parses like a team.
    ///
    /// **`zone battle` has a space in it**, which is the disc's and not a
    /// transcription slip - it is the only ship directory on any of the three
    /// titles that does, and it is why a roster mined with a `[a-z0-9_]`
    /// pattern comes back one short. Left exactly as stored, because a
    /// normaliser here would stop it matching the manifest.
    pub const MODE_SHIPS: &[&str] = &["detonator", "zone", "zone battle", "test"];
}

/// The bulk archive's candidates.
///
/// **Matched by tail, `USRDIR/DATAnn.PSARC`**, so one list reads the disc
/// (`PS3_GAME/USRDIR/...`) and a PSN install (`USRDIR/data0n.psarc`, lowercase,
/// no `PS3_GAME` level) alike; the match is case-insensitive. The disc's `DATA00`
/// carries the default circuit and comes first, so the disc resolves exactly as it
/// did. **A PSN download has no `DATA00`**: it ships four archives, `data01` to
/// `data04`, and the fallback is `DATA03`, chosen so that its
/// `frontend/definition.xml` (12 teams, 16 circuits) is served ahead of
/// `DATA02`'s older 8-team copy. See `docs/formats/hd-psn.md`.
const DATA_CANDIDATES: &[(&str, Platform)] = &[
    ("USRDIR/DATA00.PSARC", Platform::Ps3),
    ("USRDIR/DATA03.PSARC", Platform::Ps3),
];

/// The companion archive's candidates.
///
/// `DATA02`, the largest, chosen for this role because it carries the global
/// `handlingstats.xml` and ten of the twelve teams - so a source that somehow
/// mounted only two archives would still race. The other five are
/// [`EXTRA_CANDIDATES`] and all of them mount.
const FE_CANDIDATES: &[(&str, Platform)] = &[("USRDIR/DATA02.PSARC", Platform::Ps3)];

/// Sony's update chain, on neither pressing's base: `data07` from 02.10 and
/// `data08` from 02.30 on. Listed `data08` first, ahead of every base archive.
///
/// Read off 02.51's loader: everything but `data00`, `data07` and `data08` in
/// sorted order, then `data00` and `data07`, then `data08` alone, later loads
/// winning. So `data08` beats `data07` and both beat `DATA00`.
/// `docs/ghidra/functions/ps3-hdfury-eu/update-0251.md`, "Archive load order".
const PATCH_CANDIDATES: &[(&str, Platform)] = &[
    ("USRDIR/DATA08.PSARC", Platform::Ps3),
    ("USRDIR/DATA07.PSARC", Platform::Ps3),
];

/// The remaining archives, all mounted.
///
/// `DATA03` is here for the disc and is also [`DATA_CANDIDATES`]' fallback for a
/// PSN install; the asset layer drops an archive already mounted in another role,
/// so neither source mounts it twice.
const EXTRA_CANDIDATES: &[(&str, Platform)] = &[
    ("USRDIR/DATA01.PSARC", Platform::Ps3),
    ("USRDIR/DATA03.PSARC", Platform::Ps3),
    ("USRDIR/DATA04.PSARC", Platform::Ps3),
    ("USRDIR/DATA05.PSARC", Platform::Ps3),
    ("USRDIR/DATA06.PSARC", Platform::Ps3),
];

/// Serials positively identified as a Studio Liverpool title other than HD.
///
/// The same one-directional rule the other two title packages carry: this rules
/// a source *out*, never in, so an uncatalogued HD pressing still finds its
/// archives by name. See [`ForeignSerial`].
///
/// **HD needs this less than the PSP pair do and it is here anyway.** Pure and
/// Pulse ship `Data.wad` and `FE.wad` under identical names, which is what
/// makes name matching alone unsafe between them; no PSP or PS2 disc carries a
/// `DATA00.PSARC`, so nothing could currently be confused for HD. That will stop
/// being true the moment a fourth title package opens a PS3 or PSN release, and
/// a deny-list that is written when it is needed is a deny-list written under
/// pressure.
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
    ForeignSerial {
        serial: "UCUS-98612",
        title: "Wipeout Pure",
    },
    ForeignSerial {
        serial: "UCES-00001",
        title: "Wipeout Pure",
    },
];

/// Opens whichever archives `source` carries, as Wipeout HD.
///
/// # Errors
///
/// Propagates [`Archives::open`].
pub fn open(source: &str) -> Result<Archives> {
    Archives::open(source, TITLE).map(psn::settle)
}

/// As [`open`], with the update folder among `updates` that belongs to `source`
/// mounted over a disc. A PSN install carries its updates in place and [`open`]
/// finds them there.
///
/// # Errors
///
/// As [`open`].
pub fn open_updated(source: &str, updates: &[oag_assets::UpdateFolder]) -> Result<Archives> {
    Archives::open_updated(source, TITLE, updates).map(psn::settle)
}

/// Which HD [`Title`] `archives` is: [`TITLE`] when the bulk archive is
/// `DATA00`; otherwise the PSN download, [`psn::PSN_UPDATED`] when it holds both
/// selection screen files and [`psn::PSN`] when not.
///
/// `DATA00` is the archive Fury's circuits live in, and the only one the disc's
/// own bulk role resolves to first; a source that fell through to the second
/// candidate is the PSN download.
#[must_use]
pub fn title_of(archives: &Archives) -> &'static Title {
    if archives
        .layout
        .data
        .to_ascii_uppercase()
        .ends_with("DATA00.PSARC")
    {
        TITLE
    } else if psn::is_updated(archives) {
        psn::PSN_UPDATED
    } else {
        psn::PSN
    }
}

#[cfg(test)]
mod tests;
