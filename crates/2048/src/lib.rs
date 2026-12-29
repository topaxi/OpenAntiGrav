//! What Wipeout 2048 ships.
//!
//! A title package in the sense of [ADR-0022], and the fourth. It is shaped
//! like none of the other three: not a disc at all but a **decrypted `.pkg`
//! extracted to a directory**, whose bulk is one PSARC with 18,430 entries
//! under `PSP2/data.psarc`.
//!
//! # Deliberately thin, and thinner than `oag-pure`
//!
//! This carries what was measured off `PCSF00007` (the EU release) and nothing
//! else. The scope it was written for is "load a craft and a circuit and
//! spawn", so several axes are honestly empty rather than filled from Wipeout
//! HD by analogy - which would be easy and wrong, because 2048 ships HD's
//! files under HD's names and *changed the containers underneath them*. See
//! `docs/formats/2048-status.md`.
//!
//! - [`Title::front_end`] is `Some` since [ADR-0054]: this build's boot
//!   chain, language plugins and touch-icon layout are read - see
//!   [`frontend`]. Its `menu` axis stays `None`, on evidence rather than a
//!   gap: 2048 authors no `FEGlobals`/`<Menu>`/`<HorizMenu>` vocabulary
//!   anywhere, a touch-icon grid over a persistent scene instead
//!   ([`oag_title::FrontEnd::touch`]).
//! - [`Title::loading`] is kind 4 of the executable's `LoadingScreen` class: the launched
//!   event's card behind a `Blue2048` percentage box and a seven-triangle meter ([`loading`]);
//!   the HD feature screen (kind 7) it also carries is started by no call site. See
//!   `docs/formats/2048-loading.md`. [`Title::music`] is `Some` since 2026-09-25:
//!   `data/audio/sound/frontend.bnk` holds the front end's effects under
//!   hashed names ([`race::FRONT_END_SOUNDS`]) and no music; the front end's
//!   music is a standalone RIFF-wrapped ATRAC9 file, `FEMusic/frontend_stereo.at9`,
//!   named the same way Pulse's and HD's front-end tracks are - see
//!   [`names::FRONT_END_MUSIC`] and `docs/formats/2048-frontend.md`.
//! - [`Title::exhaust`] and [`Title::flare`] are read since 2026-10-05, on HD's
//!   model: 2048 ships `data/ribboneffects/EngineTrail_BlueRed_triangle.vex`
//!   and a per-team `EngineFlare.vex`, each with a psp2 `.rcsmodel` sibling
//!   that decodes. The executable names the same three literals HD's does
//!   (`data/RibbonEffects/enginetrail_bluered_triangle.vex`,
//!   `%s\engineflare.vex`, `data/Tex/EngineFlare/Engine_Flare_Rich.gxt`) and
//!   all 72 flare trees hang the same `EF_Main`/`EF_Boost` groups. See
//!   `docs/formats/2048-status.md`.
//! - [`hud::ART`] carries an empty always-on set on the same terms: which
//!   widgets a race actually shows needs a running frame this title has no
//!   capture harness for. The reticle axis (`sights`) and the played skin the
//!   layouts read from are both measured now, off this title's own composed
//!   data and two decompiled race-manager constructors respectively - see
//!   `docs/formats/2048-hud.md`.
//!
//! # The asset tree is Wipeout HD's, and the ship directory is not
//!
//! `.rcsmodel`/`.rcsmaterial`/`.pob`/`.pvs`/`.bnk` - HD's whole extension
//! family is here, and all fourteen HD teams ship verbatim. What moved is
//! *where*: [`race::SHIP_DIR`] is `Data\art\published\hdships`, not the
//! `Data\Ships` Pulse, Pure and HD all spell. That disagreement is what made
//! [`oag_title::RaceDefaults::ship_dir`] an axis.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
//! [ADR-0054]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0054-a-touch-front-end-is-a-second-axis-not-a-menuskin-variant.md

use oag_assets::{Archives, Result};
use oag_title::{ArchiveCandidates, Platform, Title};

pub mod campaign;
pub mod cross_play;
mod emblems;
pub mod frontend;
pub mod hud;
pub mod loading;
pub mod main_menu;
pub mod options_hub;
pub mod pause_menu;
pub mod prompts;
pub mod race;
mod shockwave;
pub mod tips;
pub mod weapons;

pub use emblems::{ship_class_icon, team_logo};

/// Wipeout 2048, as the asset layer needs to know it.
pub const TITLE: &Title = &Title {
    cross_play: Some(&cross_play::CROSS_PLAY),
    ..*NATIVE
};

/// [`TITLE`] without its cross-play half, which is built on it ([`cross_play::RULES`]).
const NATIVE: &Title = &Title {
    name: "Wipeout 2048",
    released: &[(Platform::Vita, 2012, 2)],
    archives: ArchiveCandidates {
        patch: PATCH_CANDIDATES,
        data: DATA_CANDIDATES,
        // **No companion archive.** The base package ships exactly one PSARC
        // and everything a race reads is in it; the two DLC packages are
        // [`EXTRA_CANDIDATES`], which is the role they fit.
        fe: &[],
        extra: EXTRA_CANDIDATES,
        add_ons: ADD_ONS,
        base_only: None,
    },
    // **Empty, and not a hole.** A foreign serial is how one title's archive
    // names are told apart from another's, and nothing else in this lineage
    // ships a `PSP2/data.psarc` for these names to collide with. A directory
    // source never reaches the serial check at all - it is read off a disc's
    // `UMD_DATA.BIN`/`SYSTEM.CNF`, and this source is neither.
    other_serials: &["PCSF-00110", "PCSA-00043", "PCSC-90003"],
    online_by_default: true,
    network_tournament: false,
    mounts_pure_dlc: false,
    pressing_circuits: &[],
    race_pipelines: oag_title::recorded_pipelines!(include_str!("race_pipelines.tsv")),
    foreign_serials: &[],
    // See `frontend::FRONT_END`'s own doc: real and read, `menu: None` on
    // evidence rather than a gap.
    front_end: Some(frontend::FRONT_END),
    hud: hud::LAYOUTS,
    hud_art: hud::ART,
    hud_ps2: None,
    // HD's awards, read in this title's own executable
    // (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "Other titles"). There is no
    // Racebox slider; 200 is what the Elimination manager's constructor writes as its target.
    eliminator: oag_title::pre_race::Sourced::measured(
        oag_title::eliminator::EliminatorRule::Score(oag_title::eliminator::ScoreRule {
            damage: 0.1,
            kill: 20.0,
            lap: 5.0,
            death: 5.0,
            target: oag_title::eliminator::ScoreTarget::Fixed(200),
            // The same raise, read in this title's own executable
            // (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "The popup").
            popups: Some(oag_title::eliminator::PopupStyle::LINEAGE_2048),
        }),
    ),
    // Read in this title's own executable: `pi` over the craft's `<Misc eliminator_flip_time>`,
    // `0.2` where the file authors none
    // (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`, "Per title").
    eliminator_flip: oag_title::pre_race::Sourced::measured(Some(
        oag_title::eliminator::FlipRule { seconds: 0.2 },
    )),
    // HD's terms, tuned on HD's roster, which this title takes below
    // (`docs/gameplay/race-modes.md`, "The pace of a score Eliminator").
    score_pace: oag_title::pre_race::Sourced::inherited(oag_hd::pickups::SCORE_PACE, "Wipeout HD"),
    eliminator_fury: None,
    teams: race::TEAM_IDENTITIES,
    loyalty: Some(oag_title::loyalty::LoyaltyEarning {
        law: oag_title::loyalty::LoyaltyLaw::Hd,
        origin: oag_title::Origin::InheritedFrom("Wipeout Omega Collection"),
        banked_by_endrace: false,
    }),
    race: race::DEFAULTS,
    // **`bluered`, because the shipped executable names it** - the literal
    // `data/RibbonEffects/enginetrail_bluered_triangle.vex` - exactly as on HD.
    // The `.rcsmodel` beside it is the 2048 container; the loader reads it
    // through `oag_rcs::rcsmodel::psp2` and takes HD's blend pair for the
    // same-named material (inherited, not measured on 2048).
    exhaust: &oag_title::exhaust::Exhaust::Authored {
        model: "/data/ribboneffects/enginetrail_bluered_triangle.rcsmodel",
        law: oag_title::exhaust::RibbonLaw::ERA_2048,
    },
    // **Per team, on HD's shape**: `EngineFlare.vex` beside each hull and the
    // two groups its tree hangs, `EF_Main` and `EF_Boost`, read off every
    // shipped file. The sprite literal is the executable's own.
    // HD's class and numbers, read in this title's own executable, pushed at its 30 Hz.
    wingtip: Some(
        &oag_title::wingtip::Wingtip::hd_lineage(
            "/data/tex/smoke_trails_frame1_alpha.gxt",
            oag_title::Origin::Measured,
        )
        .updated_at(30.0),
    ),
    // HD's, by lineage: this title's own draw is unread
    // (`docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md`, "Cross-title").
    // Read in this title's own executable (`docs/gameplay/pickups.md`, "2048's pad sets").
    weapon_pad_sets: Some(oag_title::pre_race::Sourced::measured(
        oag_title::weapon_pad::WeaponPadSets::LINEAGE,
    )),
    pickup_roster: Some(oag_title::pre_race::Sourced::inherited(
        oag_hd::pickups::ROSTER,
        "Wipeout HD",
    )),
    // Read in this title's own executable (`docs/rendering/pads.md`, "2048 and Omega").
    weapon_pad_glow: &oag_title::weapon_pad::WeaponPadGlow::ByClass(
        oag_title::weapon_pad::ClassCycles::LINEAGE,
    ),
    sun_flare: Some(&race::SUN_FLARE),
    weapon_lights: Some(weapons::WEAPON_LIGHTS),
    flare: &oag_title::flare::Flare::PerTeam(&oag_title::flare::Authored {
        stem: "engineflare",
        always: "EF_Main",
        boost: "EF_Boost",
        main_spikes: &["ef_Spikes1Shape", "ef_Spikes2Shape", "ef_Spikes3Shape"],
        // The executable binds `main_spikes` only; a file spelling these draws at the hull's
        // scale. The bound shapes' scale and flicker are inherited from HD, not read on Vita
        // (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The spike shapes").
        main_spikes_alt: &["ef_SpikesShape1", "ef_SpikesShape2", "ef_SpikesShape3"],
        boost_spikes: &["ef_SpikesLeftShape", "ef_SpikesRightShape"],
        boost_shapes: &[],
        flame: oag_title::flare::FlameLaw::ERA_2048,
        native: Some(oag_title::flare::NativeCraft {
            roster_dir: race::SHIP_DIR,
            wake: true,
            ribbon: false,
        }),
        sprite: "/data/tex/engineflare/engine_flare_rich.gxt",
        // `EngineFlare_DrawSprite`, `0x81271e94`; one tuning file for every craft.
        sprite_law: oag_title::flare::SpriteLaw::Window {
            tuning: "/data/art/published/ships/shipeffectstweaks.txt",
            // Read and measured (`engine-flare.md`, "The start delay"). The native
            // `Ships` craft have it and the HD-derived ones do not: measured on one grid of
            // each, craft or campaign not separated (confidence 60).
            start_delay: Some(oag_title::flare::StartDelay {
                updates_per_second: 30.0,
                one_in: 60,
                span_seconds: 3.8,
                go_seconds: 5.1,
                roster_dir: race::SHIP_DIR,
            }),
            // `FUN_812116d8` and `EngineFlare_Update` (`engine-flare.md`, "In the race").
            reference_half_fov_deg: 32.5,
            jitter_low: -1.0,
        },
        // `EngineFlare_SubmitVertexLight`, `0x812726d6`
        // (`docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`, confidence 82), the same
        // branches and constants as Omega's. The native `Ships\` roster is the 2048 era; the
        // HD-derived `hdships\` one is HD's. The wander is **inherited from Omega**: 2048's
        // ranges were not read.
        engine_light: Some(&oag_title::flare::EngineLightLaw {
            classic: oag_title::flare::Tint::HD_CLASSIC,
            fury: oag_title::flare::Tint::HD_FURY,
            era_2048: Some(oag_title::flare::Era2048 {
                tint: oag_title::flare::Tint::ERA_2048,
                roster_dir: race::SHIP_DIR,
            }),
            mag_strip: Some(oag_title::flare::MagStrip {
                colour: [1.5, 0.1, 3.0],
                gain_scale: 0.2,
                gate: oag_title::flare::StripGate::EveryCircuit,
            }),
            wander: oag_title::flare::Wander {
                position: 0.2,
                range: 1.0,
                calmed_by_boost: true,
            },
            // Every ship submits: the original's candidate list at the Empire Climb grid holds
            // all eight ships' lights (`docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`,
            // "The candidate list read live"); `0x81174cb0` only picks which state is compared.
            player_only: false,
            // `FUN_810373d4` keeps the first six candidates whose sphere overlaps a draw's bound
            // (engine-light.md, "The per-draw selection measured in a scratch build", 85).
            draw_cap: Some(oag_title::flare::DrawCap {
                count: 6,
                overlap: oag_title::flare::LightOverlap::SphereAgainstBox,
            }),
        }),
        // **Off, unmeasured**: HD's single-sided flare shapes (`Authored::front_faces_only`)
        // are checked against this title's file, not assumed - no Vita capture reads it.
        front_faces_only: false,
    }),
    // No prompt glyph of this title's has been read; the disc's own draw unchanged.
    prompts: prompts::PROMPTS,
    profile: oag_title::profile::Profile::NEITHER,
    photo: oag_title::photo::Strings::NONE,
    photo_shot: Some(oag_title::photo::Accumulation::WIPEOUT_2048),
    // Which triggers 2048 has besides its clocks is unread; HD's, which runs Pulse's.
    reset_enables: oag_title::recovery::ResetEnables::inherited("Wipeout HD"),
    reset_clocks: oag_title::recovery::CircuitClocks {
        clocks: oag_title::pre_race::Sourced::measured(oag_title::recovery::ResetClocks::OWN_2048),
        by_circuit: &[(
            PACK_CIRCUITS,
            oag_title::pre_race::Sourced::measured(oag_title::recovery::ResetClocks::HD_EVENTS),
        )],
    },
    // The `Ship_SetState` twin runs HD's cases 4 to 6 with the same timers
    // (`docs/ghidra/functions/ps3-hdfury-eu/ship-destroy.md`, the 2048 and Omega columns).
    // The destroy camera is mode 9 (`DestroyedCraft::camera`, `destroy-camera.md` rows W1 to W8).
    destroyed: oag_title::pre_race::Sourced::inherited(
        oag_title::destroyed::DestroyedCraft::HD_VITA,
        "Wipeout HD",
    ),
    // `FUN_811c5c3a` is HD's `Ship_UpdateCollisionCues` term for term
    // (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "Lineage").
    contact_cues: oag_title::contact_cue::ContactCues::Impulse(
        oag_title::pre_race::Sourced::measured(race::contact_cues::IMPULSE_LAW),
    ),
    floor_contact_sparks: false,
    // 2048's authored mix owns the buses.
    effects_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_follows_effects: oag_title::pre_race::Sourced::chosen(false),
    // None: with its cues composed as the Vita composes them, a race reads within 1 dB of HD's
    // loudness untrimmed (`docs/ghidra/functions/psp-pulse-usa/audio-levels.md`, "Master trim").
    master_trim_db: oag_title::pre_race::Sourced::chosen(0.0),
    rear_occlusion: None,
    plugin_definition: names::TEAM_PLUGIN_DEFINITION,
    track_plugin_definition: Some(names::TRACK_PLUGIN_DEFINITION),
    pack_string_table: None,
    loading: Some(&loading::LOADING),
    music: Some(MUSIC),
    // Invented like the other four - and 2048 is the one title where that
    // is worth a second look: its `data/FE/Images/cursor.gxt` turned out to
    // be a 32x16 mark, the same shape as HD's strip underline `cursor.gtf`,
    // not a pointer, and whether PS TV mode draws one at all is unread.
    launcher_card: None,
    cursor: include_str!("../../../assets/cursors/2048.svg"),
    // The road's sun-occlusion atlas under each craft, read by the hull (`hull_shade` below;
    // `docs/rendering/shadows.md`, "2048's and Omega's `original`").
    original_shadows: oag_title::shadow::OriginalShadows::Built,
    // The hull takes the road's sun-occlusion map alone, no self shadow (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`).
    hull_shade: oag_title::shadow::HullShade::RoadMask,
    occlusion_clear: oag_title::shadow::OcclusionClear {
        white_tracks: &[
            "17_Track", "18_Track", "23_Track", "24_Track", "07_Track", "15_Track",
        ],
        white_in_zone: true,
    },
    occlusion_box: oag_title::shadow::OcclusionBox::CraftCube,
    weather: oag_title::weather::Weather::Unplayed,
    clouds: None,
    water: oag_title::water::Water {
        // `fc15_effects_vscroll_water` draws its scrolled normal map and sun highlight under
        // `original` (`oag_mesh::mesh::rcs::psp2::water`); under `off` it is the flat colour.
        original_differs: true,
        enhanced: &[],
        underwater_fog: None,
        culled_seas: &[],
    },
    // Ships the 69 files and reads none (`docs/gameplay/rumble.md`).
    rumble: oag_title::rumble::Rumble::Absent,
    // 2048 registers HD's debug option but its controller is unread (`scene-width-throttle.md`).
    width_throttle: None,
    // Inherited by lineage, but the disc authors the timeouts and the circuit: `DemoConfig.xml`,
    // read at boot over these (`docs/ui/attract-demo.md`).
    cross_play: None,
    demo: oag_title::demo::Demo {
        config: Some("Data/xml/DemoConfig.xml"),
        ..oag_title::demo::Demo::inheriting(
            "HD",
            oag_title::pre_race::Sourced::inherited(oag_title::demo::Exit::AnyInput, "HD"),
        )
    },
    // **2048's own tables, beside the HD-derived ones.** The archive carries
    // five `weaponstats*` documents: HD's three (`_Race`, `_Elimination`,
    // `_Detonator`) and two suffixed `_2048`. The suffixed pair is this
    // title's, by the only evidence available - the suffix. Both decode with all
    // 13 weapons (`docs/formats/weapon-stats.md`).
    weapons: &oag_title::weapons::Weapons {
        race: r"Data\XML\weaponstats_Race_2048.xml",
        elimination: Some(r"Data\XML\weaponstats_Elimination_2048.xml"),
        gift_cannon_table: None,
        detonator: Some(r"Data\XML\weaponstats_Detonator.xml"),
        // `WeaponAIStats.xml` and `WeaponAIStats2048.xml` both ship and are
        // byte-identical (searched 2026-10-03); the suffixed one follows the
        // two tables above. Opponents run Pulse's fire law on it: **inherited
        // from Pulse, unmeasured on 2048**.
        ai: Some(r"Data\XML\WeaponAIStats2048.xml"),
        // HD's law, inherited through Omega: 2048's own drain is unread.
        leach_drain: oag_title::weapons::LeachDrain::PerTrip,
        // HD's posted law is not inherited: with it `sol_ground_truth`'s Ace field leaves a craft
        // with no flying lap. 2048's own poster and drain are unread (`rocket-craft-blast.md`,
        // "The other titles").
        blast_push: oag_title::pre_race::Sourced::chosen(oag_title::weapons::BlastPush::Immediate),
        // `0x811db7f6`: `vita-2048-eu-v104/missile-endings.md`, "A craft hit: who pays".
        bomb_reach: oag_title::pre_race::Sourced::measured(oag_title::weapons::BombReach::Everyone),
        // Measured: eight entries in `LeachBeamManager_Update`'s pool (`weapon-instance-limits.md`).
        leach_beams: oag_title::pre_race::Sourced::measured(8),
        // Its own events': `vita-2048-eu-v104/shield.md`, "Raised by an Autopilot or a Leech Beam".
        weapon_shields: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::WeaponShields::RAISED,
        ),
        // HD's law, read off this title's own executable (`ps3-hdfury-eu/quake.md`, "2048 and
        // Omega"): the craft rides the wave on its drawn hull and cameras over the lifted road.
        quake_hit: oag_title::weapons::QuakeHit::WaveRise {
            origin: oag_title::Origin::Measured,
        },
        cannon_absorb_by_magazine: oag_title::pre_race::Sourced::measured(true),
        // `Craft_AbsorbHeldWeapon` (`0x812d0000`) stores zero at the timer:
        // `vita-2048-eu-v104/shield.md`.
        autopilot_absorb_cancels: oag_title::pre_race::Sourced::measured(true),
        // HD's law, inherited: 2048's own pad grant is unread.
        autopilot_pad_grants: oag_title::pre_race::Sourced::inherited(false, "Wipeout HD"),
        // Read in `WeaponPads_TestCraft`: the Eliminator family skips the stamp
        // (`docs/gameplay/pickups.md`, "Eliminator and the pads, per title").
        pads_stamp_in_eliminator: oag_title::pre_race::Sourced::measured(false),
        // Read statically off this title's own `Plasma_Init`, confidence 75; its Rocket, Missile
        // and Shuriken inits are not located and take HD's (`ps3-hdfury-eu/projectile-launch-normal.md`).
        launch_normal_is_track_up: oag_title::pre_race::Sourced::measured(true),
        // This title's own Rocket, Plasma and Missile updates read the parallel turn
        // (`ps3-hdfury-eu/projectile-floor-arms.md`, "Omega and 2048").
        floor_arms_steer_to_ride_point: oag_title::pre_race::Sourced::measured(false),
        // Its own Rocket and Plasma updates adopt each floor's normal (same page).
        floor_arms_ride_launch_normal: oag_title::pre_race::Sourced::measured(false),
        // HD's law, inherited through Omega: 2048's `Plasma_Launch` caller is unread.
        plasma_release_at_display_scale: oag_title::pre_race::Sourced::inherited(
            false,
            "Wipeout HD",
        ),
        // HD's, inherited through Omega: 2048's `Rocket_Init` caller is unread.
        rocket_launch_at_display_scale: oag_title::pre_race::Sourced::inherited(
            false,
            "Wipeout HD",
        ),
        // The projectile query walks track meshes only (`vita-2048-eu-v104/own-craft-box.md`).
        own_craft_box_hides_track: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::OwnCraftBox::Absent,
        ),
        // This title's own Rocket, Plasma and Missile updates probe `6.0`
        // (`ps3-hdfury-eu/projectile-floor-arms.md`, "Omega and 2048"). The Shuriken's `12.0`
        // is HD's: this title builds no Shuriken.
        surface_probe_lengths: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::ProbeLengths::HD,
        ),
        // This title's own `Rocket_Update` does nothing on open air and turns parallel (same
        // page).
        rocket_open_air: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::RocketOpenAir::TurnsAlongNormal,
        ),
        // This title's own `Plasma_Update` (`0x811fc650`):
        // `ps3-hdfury-eu/projectile-floor-arms.md`, "Omega and 2048".
        plasma_fall: oag_title::pre_race::Sourced::measured(oag_title::weapons::PlasmaFall::WorldY),
        // This title's own `Missile_Update` (`0x811f5ef6`) and its pool update (`0x811f981a`):
        // `vita-2048-eu-v104/missile-endings.md`.
        missile_endings: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::MissileEndings::VITA_2048,
        ),
        // Measured: 2048's `WeaponAi_DecideFireOrAbsorb` equals Omega's law
        // (`vita-2048-eu-v104/weapon-ai-fire.md`); what holds its Cannon's trigger was not read.
        opponent_fire: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::OpponentFire::VITA_2048,
        ),
        // `Ship_ApplyDamage` (`0x811c4414`) reads the pairs outside `GameMode_IsHdLineage`
        // (`vita-2048-eu-v104/camera-shake.md`), and steps over a LeachBeam.
        hit_shakes_from_table: oag_title::pre_race::Sourced::measured(true),
        leach_hit_shakes: oag_title::pre_race::Sourced::measured(false),
        cannon_release_zeroes_clock: oag_title::pre_race::Sourced::measured(true),
    },
    // Each weapon's own body, off 2048's own constructors and root: see [`weapons`].
    weapon_models: weapons::WEAPON_MODELS,
    // The four triggers a title answers for itself are unread on 2048, so none
    // draws (ADR-0058). The engine's own names are tried as Pulse's, by the
    // rule that an unmeasured title runs Pulse's. The shield tint likewise.
    effects: &EFFECTS,
    looks: &oag_title::Looks {
        // The launch boost: the title authors `<StartBoost>`; the grading law is HD's, which is
        // Pulse PSP's, unmeasured on 2048 and Omega alike (`docs/physics/launch-boost.md`).
        // Whichever of the two is measured first supplies the other.
        start_boost: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::InheritedFrom("Wipeout HD (itself Wipeout Pulse PSP's)"),
        },
        // The race composite and its exposure, read off the eboot and its
        // programs: `docs/ghidra/functions/vita-2048-eu-v104/exposure.md`.
        wo_composite: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        // The GXT loader gives every texture it loads trilinear filtering and a LOD bias of
        // -1.5, and a race binds them so (confidence 92):
        // `docs/ghidra/functions/vita-2048-eu-v104/gxt-loader.md`, "In a race".
        material_lod_bias: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        every_texture_lod_bias: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        // State bit 4 (back-face culling) of the material word, **inherited from HD**: the
        // Vita header's `+0x12` word is HD's, 22,483 of 22,994 materials carry the bit
        // (`docs/ghidra/functions/ps3-hdfury-eu/chunk-cull.md`, "2048 / Omega"). The cull
        // bit and the depth-write bit 2 are honoured (`Model::honour_cull`,
        // `Model::honour_depth_write`); no 2048 draw list reads the rest.
        material_render_state: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::InheritedFrom("Wipeout HD"),
        },
        // The refraction target the tunnel glass samples is drawn ahead of the main view:
        // 2048 (`docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`).
        screen_space_target: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        // Its refraction job draws no sky under the water plane (`refraction-pass.md`, "The
        // job that draws it").
        glass_sky_only_above_water: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        // The dome's fragment program multiplies `albedo^2` by `SkyBrightness`
        // (`SkyCube.rcsmaterial` #1: `mul.f16 pa0.xyz, pa0.xyz, sa0.xxx`).
        sky_brightness: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        // `Ship_SelectWreckModel` twin, called in `Ship_SetState` case 4
        // (`ship-destroy.md`, row 1); every ship directory ships its own `shipwreck.vex`.
        hull_wreck: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::InheritedFrom("Wipeout HD"),
        },
        // `docs/ghidra/functions/vita-2048-eu-v104/shield.md`: Omega's shield law, halves decoded.
        // Ours: the original has no 3D TV mode. HD 02.51's race pair carried over by the chase
        // camera's distance (`docs/rendering/stereo.md`, "2048 and Omega"). No front-end pair:
        // this front end draws no 3D backdrop and no craft picker.
        stereo: Some(oag_title::StereoLaw {
            race: oag_title::EyeBase {
                a: 0.1156,
                b: 0.5625,
            },
            backdrop: None,
            craft: None,
            movies: &[],
            page_change: None,
            origin: oag_title::Origin::Chosen,
        }),
        // Its own executable builds the anchor the Mine and Bomb are laid at, 6.5 hull units
        // behind the craft node (`docs/ghidra/functions/vita-2048-eu-v104/quake-wave.md`,
        // "Where the Mine and Bomb are laid").
        laid_from_rear: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        ..oag_title::Looks::unread(oag_title::ShieldPalettes {
            ps2: oag_title::ShieldPalette::Omega,
            elsewhere: oag_title::ShieldPalette::Omega,
            origin: oag_title::Origin::Measured,
        })
    },
    // No campaign layout read (2048's campaign is its own event map): the
    // load path that reaches this falls through to Pulse's reader and refuses.
    main_menu: main_menu::MAIN_MENU,
    pause_menu: Some(pause_menu::PAUSE_MENU),
    save_words: &oag_title::save_words::SaveWords::HD_LINEAGE,
    save_icon: &oag_title::save_icon::SaveIcon {
        art: oag_title::save_icon::SaveArt::Picture("data/FE/NewImages/ICON_SAVE.gxt"),
        menu: oag_title::save_icon::Spot::CORNER,
        race: oag_title::save_icon::Spot::CORNER,
        pulse: oag_title::save_icon::Pulse::VITA,
        ps2: None,
    },
    campaign: &oag_title::Campaign {
        dialect: oag_title::CampaignDialect::Pulse,
        definition_entry: None,
        list_entry: None,
        flow: None,
        classes_at_start: None,
        main_row: None,
        silent_locked_grid: false,
        circuit_unlocks: false,
        loyalty_unlocks: false,
        model_unlocks: None,
        models_all_open: false,
        craft_unlocks: Some(oag_title::CraftUnlocks {
            entry: campaign::SP_XML,
            teams: &race::NATIVE_TEAMS,
            liveries: &campaign::craft::LIVERIES,
            presentation: &campaign::craft::PRESENTATION,
        }),
        // Circuits and loyalty: not wired, not measured absent.
        unlocks_origin: oag_title::Origin::Chosen,
        events_file_at_race_end: true,
        selection_strings: false,
        screen_archive: None,
        grid_archive: None,
        fury_card_gain: None,
        grid_card_pose: None,
        selection_card_scale: None,
        medal_tier_rows: None,
        // Unmeasured here: inherits HD's through Omega, which re-ships 2048's cells.
        counting_modes: &["Zone", "Detonator"],
        frontend_glow: None,
        origin: oag_title::Origin::InheritedFrom("Wipeout Pulse"),
        custom_campaigns: false,
        event_track_dir: Some(r"Data\art\published\environments"),
    },
    pressings: None,
    pre_race: None,
    // `FUN_8102f41c` opens one of the two, by Zone (`docs/formats/2048-status.md`, "Video screens").
    video_screens: Some(&oag_title::video_screens::VideoScreens {
        movie: r"Data\Videos\bb2048.mp4",
        zone_movie: r"Data\Videos\bb2048Zone8.mp4",
        columns: 3,
        rows: 4,
        // `Environment_Load`'s test for a native circuit.
        zone_circuit_dirs: &[r"art\source\environments", r"art\published\environments"],
    }),
    adverts: Some(&oag_title::adverts::Adverts {
        // HD's pass, inherited: the same engine draws a slot's model through its own camera
        // into a target the track's `billboard8` quad samples (`ps4-omega-eu/billboards.md`
        // for Omega; 2048 ships the same circuits and boards). The target and planes are
        // HD's RPCS3 reads, not re-measured on this title's own hardware.
        target: (512, 256),
        near: 0.5,
        far: 5500.0,
        colour_pool: oag_title::adverts::ColourPool::None,
        flip_v: false,
        wrap: true,
        zone_shares_one_texture: true,
        detonator_shares_one_texture: false,
        zone_equaliser_bars: false,
        gantry_card: true,
        adverts_unlit: true,
        card_store: oag_title::adverts::CardStore::R5G6B5Linear,
        card_unlit: true,
        // `321Go_2048.vex` counts down by moving nodes. Its phase is measured on the original 2048 (`docs/rendering/start-gantry.md`, "2048's original
        // countdown").
        // Any other board
        // (`321Go_StartFinish.vex`) plays HD's clock on the UV keys its `.vex`
        // authors (`docs/ghidra/functions/ps4-omega-eu/billboards.md`, "The UV keys").
        // This title's countdown entry zeroes the board's time 3.0 s before the release
        // (`docs/ghidra/functions/vita-2048-eu-v104/gantry-clock.md`).
        countdown_assembly_ticks: Some(180),
        gantry_boards: Some(&[oag_title::adverts::GantryBoard {
            entry: "/Data/Billboards/HD_Adverts/321Go/321Go_2048.vex",
            assembly_ticks: 180,
        }]),
        // Each mode's board is this title's own substitution (`TrackStartup_Read`,
        // `docs/ghidra/functions/vita-2048-eu-v104/track-startup-sound-bank.md`). Its frame 0 is 180 ticks
        // before the release and
        // HD's lap windows hold it from there, both read off this title's own
        // countdown entry and race manager (`docs/ghidra/functions/vita-2048-eu-v104/gantry-clock.md`).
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
                        from: 3.4,
                        hold: 5.8,
                    },
                    oag_title::adverts::BoardState {
                        from: 6.0,
                        hold: 8.0,
                    },
                    oag_title::adverts::BoardState {
                        from: 9.5,
                        hold: 9.6,
                    },
                    oag_title::adverts::BoardState {
                        from: 12.35,
                        hold: 12.8,
                    },
                ],
            },
            oag_title::adverts::BoardStates {
                board: "321Go_2048.vex",
                states: &[
                    oag_title::adverts::BoardState {
                        from: 0.0,
                        hold: 0.0,
                    },
                    oag_title::adverts::BoardState {
                        from: 0.7,
                        hold: 0.7,
                    },
                    oag_title::adverts::BoardState {
                        from: 1.7,
                        hold: 1.7,
                    },
                    oag_title::adverts::BoardState {
                        from: 2.7,
                        hold: 2.7,
                    },
                    oag_title::adverts::BoardState {
                        from: 3.33,
                        hold: 3.9,
                    },
                    oag_title::adverts::BoardState {
                        from: 6.0,
                        hold: 9.0,
                    },
                    oag_title::adverts::BoardState {
                        from: 9.5,
                        hold: 9.6,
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
            oag_title::adverts::ModeGantry {
                mode: oag_title::adverts::GantryMode::Combat,
                entry: "/Data/Billboards/HD_Adverts/321Go/321Go_2048_Combat.vex",
                assembly_ticks: 180,
                race_windows: true,
            },
        ],
        origin: oag_title::Origin::InheritedFrom("Wipeout HD"),
    }),
};

/// The effects Wipeout 2048 plays: the engine's own names, tried as Pulse's, minus
/// the ones **Wipeout 2048 never authors**.
///
/// `WO_PLASMA_FLASH`, `WO_SHIP_ENGINEFLARE`, `WO_LEACHBEAM_ENERGY`,
/// `WO_BLUE_WELDER`, `WO_RAIN`, `WO_RAIN_LENS` and `WO_SNOW` are in no archive
/// of this title (every `.pob` of `data.psarc`, both `data1`/`data2` patch archives and both DLC packs, both regions listed, 2026-10-06) and no string of
/// its executable names them (`grep -a` over the v1.04 and base `eboot.elf`: 0 hits each, against 2
/// for `WO_ROCKET_FLARE`). They are Pulse's, so each loads as a report line
/// and nothing else; leaving them out is the title's own effect set, not a
/// hidden absence. See `docs/formats/pob.md`, "Effects Pulse names that
/// Wipeout 2048 never authors".
const EFFECTS: oag_title::Effects = {
    use oag_title::{Burst, EffectSpec, Origin, ParticlePool, Trigger, engine_effects};
    let mut effects = oag_title::Effects::engine(oag_title::Origin::InheritedFrom("Wipeout Pulse"))
        // The original never spawns its own `WO_TRAIL_HITSHIP`
        // (`docs/ghidra/functions/vita-2048-eu-v104/trail-hits.md`).
        .trail_hits_never_fired()
        .without(Trigger::PlasmaBlast)
        .without(Trigger::EngineFlare)
        .without(Trigger::LeachbeamEnergy)
        // Both call sites ask for an HD-lineage mode first (`0x8120ada0`, `0x8120af60`).
        .without(Trigger::PlasmaLightningCollapse)
        // The absorb burst is Wipeout HD's measured law (`Trigger::ShieldAbsorb` in
        // `oag_hd::effects`), taken by inheritance: this title ships HD's `absorb` locators on
        // every hull and authors the effect file, and its trigger site is unread here
        // (`docs/gameplay/weapon-lineage.md`).
        // The Detonator cannon round's wall death: this title's own `PulseBullet` update spawns
        // it on the last wall only, in HD's frame (`FUN_8120058c`).
        .with(
            Trigger::DetonatorCannonSparks,
            EffectSpec::new(
                engine_effects::DETONATOR_CANNON_SPARKS_EFFECT,
                Origin::Measured,
            ),
        )
        // Detonator's explosions: this title's mine explode (`FUN_811e6ebc`) and bomb explode
        // (`FUN_811e4ee0`) spawn HD's three names
        // (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mine.md`, "2048 and Omega explode them").
        .with(
            Trigger::DetonatorMineExploDead,
            EffectSpec::new(
                engine_effects::DETONATOR_MINE_EXPLO_DEAD_EFFECT,
                Origin::Measured,
            ),
        )
        .with(
            Trigger::DetonatorMineExplo,
            EffectSpec::new(
                engine_effects::DETONATOR_MINE_EXPLO_EFFECT,
                Origin::Measured,
            ),
        )
        .with(
            Trigger::DetonatorBombExplo,
            EffectSpec::new(
                engine_effects::DETONATOR_BOMB_EXPLO_EFFECT,
                Origin::Measured,
            ),
        )
        // The EMP's wave: `FUN_811e841c` spawns it on the front, `EMP1` by pointer, as HD's launch does
        // (`docs/ghidra/functions/ps3-hdfury-eu/detonator-emp.md`, "2048 and Omega draw it").
        .with(
            Trigger::DetonatorEmp,
            EffectSpec::new(engine_effects::DETONATOR_EMP_EFFECT, Origin::Measured),
        )
        // One per round fired, outside the HD-lineage modes (`0x811dda50`;
        // `docs/ghidra/functions/vita-2048-eu-v104/cannon-casings.md`).
        .with(
            Trigger::CannonCasing,
            EffectSpec::new(engine_effects::CANNON_CASING_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::CannonSuperCasing,
            EffectSpec::new(engine_effects::CANNON_SUPER_CASING_EFFECT, Origin::Measured),
        )
        // Built per ship by `NativeShip_Init` (`0x812c847a`), switched by `0x812ca96e`
        // (`docs/ghidra/functions/vita-2048-eu-v104/surface-trails.md`).
        .with(
            Trigger::WaterTail,
            EffectSpec::new(engine_effects::WATER_TAIL_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::ShieldAbsorb,
            EffectSpec::new(
                engine_effects::ABSORB_EFFECT,
                Origin::InheritedFrom("Wipeout HD"),
            )
            .with_burst(Burst::HD),
        )
        .with(
            Trigger::WeaponSpark,
            EffectSpec::new(engine_effects::WEAPON_SPARK_EFFECT, Origin::Measured),
        )
        // What a weapon hit leaves on a craft, HD's laws in this executable (`0x81271a50`,
        // `0x81271e06`), and the Bomb's own effects; `bomb-and-hit-effects.md`.
        .with(
            Trigger::LeachHitSpark,
            EffectSpec::new(engine_effects::LEACHBEAM_HIT_SPARK_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::DamageMild,
            EffectSpec::new(engine_effects::DAMAGE_MILD_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::DamageModerate,
            EffectSpec::new(engine_effects::DAMAGE_MODERATE_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::DamageCritical,
            EffectSpec::new(engine_effects::DAMAGE_CRITICAL_EFFECT, Origin::Measured),
        )
        // `FUN_811fcb40`, the Plasma init, and `Plasma_Launch` (`0x811fcda6`) raise both, in every mode;
        // `docs/formats/pob.md`, "The Plasma's charging and launch on 2048 and Omega".
        .with(
            Trigger::PlasmaCharging,
            EffectSpec::new(engine_effects::PLASMA_CHARGING_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::PlasmaLaunch,
            EffectSpec::new(engine_effects::PLASMA_LAUNCH_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::BombRays,
            EffectSpec::new(engine_effects::BOMB_RAYS_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::BombGlow,
            EffectSpec::new(engine_effects::BOMB_HALO_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::BombGlowFast,
            EffectSpec::new(engine_effects::BOMB_HALO_FAST_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::MineGlow,
            EffectSpec::new(engine_effects::MINE_HALO_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::MineGlowFast,
            EffectSpec::new(engine_effects::MINE_HALO_FAST_EFFECT, Origin::Measured),
        )
        // The LeachBeam's balls are an effect here, not HD's model (`leach-balls.md`).
        .with(
            Trigger::LeachbeamBall,
            EffectSpec::new(engine_effects::LEACHBEAM_BALL_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::LeachbeamLaunch,
            EffectSpec::new(engine_effects::LEACHBEAM_LAUNCH_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::LeachbeamHitTarget,
            EffectSpec::new(
                engine_effects::LEACHBEAM_HIT_TARGET_EFFECT,
                Origin::Measured,
            ),
        )
        .with(
            Trigger::LeachbeamBreak,
            EffectSpec::new(engine_effects::LEACHBEAM_BREAK_EFFECT, Origin::Measured),
        )
        // `Ship_PlayDestroyExplosion` names `WO_SHIP_EXPLOSION` on entering state 4, and
        // `ShipDamageFx_Update`'s death branch the plume on state 5; the twins name both
        // (`ship-destroy.md`, rows 2 and 10). Pulse's two per-locator wreck effects are not
        // named, so they stay unset.
        .with(
            Trigger::WreckExplosion,
            EffectSpec::new(
                engine_effects::EXPLOSION_EFFECT,
                Origin::InheritedFrom("Wipeout HD"),
            ),
        )
        .with(
            Trigger::ZoneWreckExplosion,
            EffectSpec::new(engine_effects::ZONE_EXPLOSION_EFFECT, Origin::Measured),
        )
        .with(
            Trigger::WreckPlume,
            EffectSpec::new(
                engine_effects::DEATH_PLUME_EFFECT,
                Origin::InheritedFrom("Wipeout HD"),
            ),
        );
    // Their class-6 streaks draw as HD's view-space bar, as HD's list does. The collision
    // sparks, the Plasma's collapse and the Rocket's flare follow HD's by lineage: their streak
    // emitters match HD's in every field the bar reads (`docs/formats/pob.md`, "The 2048 and
    // Omega check"). The bar is `Particle_PushBarBatch` (`0x8128db48`), which serves every emitter
    // of render mode 5; the two hits' effects are read against frames
    // (`docs/ghidra/functions/vita-2048-eu-v104/particle-bars.md`).
    effects.far_bars = &[
        engine_effects::TRAIL_HITSHIP_EFFECT,
        engine_effects::TRAIL_HITSHIP_RED_EFFECT,
        engine_effects::DETONATOR_CANNON_SPARKS_EFFECT,
        engine_effects::DETONATOR_EMP_EFFECT,
        engine_effects::COLLISION_SPARK_EFFECT,
        engine_effects::NO_DAMAGE_COLLISION_SPARK_EFFECT,
        engine_effects::ROCKET_FLARE_EFFECT,
        engine_effects::BOMB_RAYS_EFFECT,
        engine_effects::DAMAGE_MODERATE_EFFECT,
        engine_effects::DAMAGE_CRITICAL_EFFECT,
        engine_effects::MISSILE_EXPLO_EFFECT,
        engine_effects::DAMAGE_MILD_EFFECT,
        engine_effects::CRAFT_BLAST_EFFECT,
        engine_effects::TRACK_BLAST_EFFECT,
    ];
    // The camera-facing rows of `0x811f75fe`, each times `0x811f7742`'s constant (same page, "The
    // Missile's frame").
    effects.spawn_frames = &[(engine_effects::MISSILE_EXPLO_EFFECT, 0.25)];
    // The collision sparks' class-7 `bits`, same section.
    effects.capped_bars = &[
        engine_effects::COLLISION_SPARK_EFFECT,
        engine_effects::NO_DAMAGE_COLLISION_SPARK_EFFECT,
    ];
    // The EMP's wave spreads by the extent law over the road: this title's sweep feeds the
    // edges' distance over `100` into the instance, as HD's does. Its `SPARKS` author no speed
    // and move by their noise force alone. Both lists are HD's, paired against HD only. The
    // Bomb's ring and rays stand on the ring and shell their files author, as on HD, and its
    // two halos and the Mine's, whose emitters are the same shell, with them. The Missile's and
    // Rocket's hits and the damage effect spawn on their shells as read live (`particle-bars.md`).
    effects.extents = &[
        engine_effects::DETONATOR_EMP_EFFECT,
        engine_effects::BOMB_SMOKERING_EFFECT,
        engine_effects::BOMB_RAYS_EFFECT,
        engine_effects::BOMB_HALO_EFFECT,
        engine_effects::BOMB_HALO_FAST_EFFECT,
        engine_effects::MINE_HALO_EFFECT,
        engine_effects::MINE_HALO_FAST_EFFECT,
        engine_effects::MISSILE_EXPLO_EFFECT,
        engine_effects::DAMAGE_MILD_EFFECT,
        engine_effects::CRAFT_BLAST_EFFECT,
        engine_effects::TRACK_BLAST_EFFECT,
    ];
    effects.turbulence = &[engine_effects::DETONATOR_EMP_EFFECT];
    effects.scenery = &[oag_title::engine_effects::MODESTO_STEAM_EFFECT];
    // `Particle_PushQuadBatch` (`0x8128e100`) and the particle init (`0x812aa6ac`);
    // `docs/ghidra/functions/vita-2048-eu-v104/particle-near-law.md`, "The roll and the aspect".
    effects.rolled_quads = Some(Origin::Measured);
    // The emitter's frame and the size step (`0x812a80e6`): `particle-bars.md`.
    effects.half_rate_particles = Some(Origin::Measured);
    effects.stepped_size = Some(Origin::Measured);
    // `SpriteBatcher_Flush`'s `kColourScale` (`0x8128aa8c`):
    // `docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md`.
    effects.particle_program = Some(oag_title::particle_program::ParticleProgram {
        mode3_gain: 2.0,
        origin: Origin::Measured,
    });
    // The emitter update (`0x812a7edc`, its job twin `0x812ac2b4`):
    // `docs/ghidra/functions/vita-2048-eu-v104/particle-flipbooks.md`.
    effects.flipbooks = Some(Origin::Measured);
    // `Particle_PushQuadBatch` and its twin
    // (`docs/ghidra/functions/vita-2048-eu-v104/particle-near-law.md`).
    // Each template's cap is its own record's `+0x8c8`
    // (`docs/ghidra/functions/vita-2048-eu-v104/particle-near-law.md`, "Sprite templates").
    // The Rocket craft blast's templates follow HD's measurement
    // (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`, "The other titles"); the
    // templates played are 2048's own file's (`BANG_GLOW` in `particles2048`).
    effects.near_law = Some(
        oag_title::NearLaw::one_to_four(Origin::Measured)
            .with_authored_template_caps(Origin::Measured),
    );
    // The Plasma's head, wind-up and release templates are its files' own too
    // (`docs/formats/pob.md`, "An HD template names its sprite at `+0x87c`").
    effects.templates = &[
        engine_effects::CRAFT_BLAST_EFFECT,
        engine_effects::PLASMA_FLARE_EFFECT,
        engine_effects::PLASMA_CHARGING_EFFECT,
        engine_effects::PLASMA_LAUNCH_EFFECT,
    ];
    // `FUN_811fd212`, the end of a Plasma (`docs/formats/pob.md`, "How a Plasma's effects end").
    effects.ends_whole = &[
        engine_effects::PLASMA_FLARE_EFFECT,
        engine_effects::PLASMA_CHARGING_EFFECT,
    ];
    // The Rocket's craft-hit spawn, `0x81206928` (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`).
    effects.craft_blast_carry = Some(Origin::Measured);
    // `Plasma_Init` (`0x811fcb40`) spawns the head and the wind-up effect with no scale write, by
    // pointer (`docs/formats/pob.md`, "The Plasma's charging and launch on 2048 and Omega").
    effects.plasma_head_unscaled = Some(Origin::Measured);
    // `Plasma_Launch` (`0x811fcda6`), the branch of 2048's own events: flag 0, then
    // `Psys_SetInheritedVelocity`. The add-on campaigns ride the node as HD does.
    effects.plasma_launch_carried = Some(Origin::Measured);
    // 2048's `Ship_PlayDestroyExplosion` (`0x811bc2bc`), the same write as HD's (`docs/formats/pob.md`,
    // "The blast carries the wreck's velocity").
    effects.wreck_blast_carry = Some(oag_title::WreckBlastCarry {
        factor: 2.0,
        origin: Origin::Measured,
    });
    // `bomb-and-hit-effects.md`, "The Bomb": the drop at `0x811da942`, the swap at `0x811fb4b8`,
    // the rows at `0x815200dc`.
    effects.bomb_effects = Some(oag_title::BombEffects {
        ring_drop: 2.75,
        fast_glow_after: 18.0,
        glow_frame: 0.9,
        origin: Origin::Measured,
    });
    // `Mine_Update` (`0x811f329a`), the bound at `0x815200a4`.
    effects.mine_glow = Some(oag_title::MineGlow {
        fast_under: 1.0,
        origin: Origin::Measured,
    });
    effects.shockwaves = Some(&shockwave::SHOCKWAVES);
    // The mine explode's recolour, HD's packing word for word (`FUN_811e6ebc`);
    // `docs/ghidra/functions/ps3-hdfury-eu/detonator-mine.md`, "2048 and Omega explode them".
    effects.mine_blast_recolour = Some(Origin::Measured);
    // `ParticleManager_Construct` (`0x812a60a0`): 256 blocks of 32, shared by every effect, and
    // a particle with no block is not emitted
    // (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`, "The other titles").
    effects.particle_pool = Some(ParticlePool {
        particles: 256 * 32,
        origin: Origin::Measured,
    });
    effects
};

/// 2048's music: the front end's loop and the eleven race tracks.
///
/// The soundtrack is declared in [`names::MUSIC_PLUGIN_DEFINITION`], eleven
/// `PI_Music` nodes whose `location` is a directory holding
/// [`names::MUSIC_TRACK_FILE`] (read 2026-10-05, `data/audio/music/01` to
/// `11`). Each track carries an `.fft` sidecar beside it; the front end's is read
/// through [`oag_title::Music::spectrum_extension`].
///
/// [`oag_title::Music::front_end`] is [`names::FRONT_END_MUSIC`] - see that
/// constant's own doc for the evidence and for why it names a standalone
/// file rather than a `frontend.bnk` cue.
pub const MUSIC: &oag_title::Music = &oag_title::Music {
    front_end: Some(names::FRONT_END_MUSIC),
    tracks: Some(oag_title::DeclaredTracks {
        declared_in: names::MUSIC_PLUGIN_DEFINITION,
        file: names::MUSIC_TRACK_FILE,
    }),
    state_tracks: None,
    now_playing: Some(NOW_PLAYING),
    // 2048's music player is unread for this; it runs HD's rule through Omega, per the
    // lineage rule for an unmeasured 2048 law. Inherited, not measured.
    spectrum_extension: Some("fft"),
    race_song_start: oag_title::pre_race::Sourced::inherited(
        oag_title::race_song::RaceSongStart::AtGo,
        "Wipeout HD",
    ),
};

/// The race screen's now-playing marquee. **Borrowed from HD through Omega, chosen not
/// measured**: 2048's executable still looks the item up, but no layout file of the base
/// package or the 1.04 patch holds it (`docs/formats/now-playing.md`), so the original shows no
/// song. The layout is this project's own file in the fallback layer, HD's item halved to the
/// Vita's grid; the names are 2048's own `PI_Music` nodes.
pub const NOW_PLAYING: oag_title::now_playing::NowPlaying = oag_title::now_playing::NowPlaying {
    names: oag_title::DeclaredTracks {
        declared_in: names::MUSIC_PLUGIN_DEFINITION,
        file: names::MUSIC_TRACK_FILE,
    },
    layout: r"Data\XML\NowPlaying_2048.xml",
    show: oag_title::now_playing::Show::Marquee {
        item: "InGameMusicDisplay",
        bar: "InGameMusicBG",
        text: "InGameMusicText",
    },
    // The nodes are named `01`..`11`; `MT_01` in the language table is "Artist\nTitle".
    title_key: Some("MT_{}"),
    separator: " - ",
    fade_step: 5,
    scroll_step: 1,
    ticks_per_update: 1,
    origin: oag_title::effects::Origin::InheritedFrom("Wipeout HD"),
};

/// Paths inside the packages.
pub mod names {
    /// The plugin definition this build reads the roster from.
    ///
    /// **2048 splits into three files where every other title ships one**, and
    /// that is the recovered shape rather than a choice: `Data\Plugins\teams\`,
    /// `Data\Plugins\tracks\` and `Data\Plugins\music\` each hold their own
    /// `Definition.xml`, against the single `Data\Plugins\PI001\Definition.xml`
    /// (both PSP titles) or `Data\Plugins\frontend\definition.xml` (HD) that
    /// carries `PI_Team`, `PI_Track` and `PI_Music` nodes together.
    ///
    /// [`oag_title::Title::plugin_definition`] holds one name, so this holds
    /// the teams one - the roster is what a race needs before it can fly
    /// anything. The circuit list is [`oag_title::Title::track_plugin_definition`],
    /// [`TRACK_PLUGIN_DEFINITION`] below; the soundtrack list is
    /// [`MUSIC_PLUGIN_DEFINITION`] below, reached through [`crate::MUSIC`]'s
    /// `tracks`, see `docs/formats/2048-status.md`.
    pub const TEAM_PLUGIN_DEFINITION: &str = r"Data\Plugins\teams\Definition.xml";

    /// The circuits plugin - [`oag_title::Title::track_plugin_definition`],
    /// read where [`oag_title::Title::plugin_definition`] cannot reach it.
    pub const TRACK_PLUGIN_DEFINITION: &str = r"Data\Plugins\tracks\Definition.xml";

    /// The circuit list the two downloadable packages each carry: HD's own
    /// twenty-eight `PI_Track` block, with `hdfury`, `reversed` and `zone`
    /// flags. The base package ships a smaller copy at the same path, so this is
    /// read out of the package itself - see [`oag_title::AddOn`].
    pub const DLC_TRACK_DEFINITION: &str = r"Data\art\published\DLC1\plugins\tracks\Definition.xml";

    /// The list of `PI_Grid` files: Wipeout HD's own sixteen, `grid_00` to
    /// `grid_07` tagged `Campaign="HD"` and `grid_08` to `grid_15` `"Fury"`,
    /// shipped in the base package and revised by `data2.psarc`.
    pub const GRIDS_DEFINITION: &str = r"Data\Plugins\grids\Definition.xml";

    /// The soundtrack plugin, on the same terms as [`TRACK_PLUGIN_DEFINITION`].
    pub const MUSIC_PLUGIN_DEFINITION: &str = r"Data\Plugins\music\Definition.xml";

    /// The file a `PI_Music` location holds: RIFF-wrapped ATRAC9, stereo.
    /// Where Pure's is `music.at3` and HD's `music_stereo.mp3`.
    pub const MUSIC_TRACK_FILE: &str = "music_stereo.at9";

    /// The music the front end loops under its menus.
    ///
    /// **A standalone file, not a `frontend.bnk` cue** - the bank this
    /// thread's own Next Step originally pointed at is a version-5 bank whose
    /// name table is keyed by FNV-1 hashes, not the 16-byte names
    /// `oag_formats::sblk::Bank::sound_names` walks (it returns empty for it;
    /// `Bank::cue_named` resolves a name by hash, which was found later). The
    /// base package's
    /// `PSP2/data.psarc` instead carries
    /// `data/audio/music/FEMusic/frontend_stereo.at9` - RIFF-wrapped ATRAC9,
    /// 48000 Hz stereo, a 302-second `fact` chunk - beside a second,
    /// distinctly-named `data/audio/music/FEDemoMusic/frontend_stereo.at9`
    /// for the attract-mode demo screen. The `FEMusic` folder and `frontend`
    /// stem are exactly the shape Pulse's `Data\Music\FEMusic\frontend1.at3`
    /// and HD's `Data\Music\FEMusic\frontend1_stereo.mp3` already use, so the
    /// match is a naming-convention read across three titles rather than a
    /// guess picked by listening - **confidence 70**: unambiguous by
    /// placement and naming, not confirmed against a decompile the way
    /// Pulse's own template expansion is (see `oag_pulse`'s
    /// `FRONT_END_MUSIC`), because no `SoundManager`-equivalent construction
    /// site has been traced in 2048's executable yet. Read 2026-09-25; see
    /// `docs/formats/2048-frontend.md`.
    pub const FRONT_END_MUSIC: &str = r"Data\Audio\Music\FEMusic\frontend_stereo.at9";
}

/// The 1.04 patch's two archives, mounted over the base package.
///
/// **What is measured.** The shipped v1.04 executable opens `data.psarc`, then
/// `data1.psarc`, then `data2.psarc`, then the two DLC packs, every one at the
/// same `app0:PSP2/` mount point (`FileSystem_Fios_Mount`, see
/// `docs/ghidra/functions/vita-2048-eu-v104/archive-mount.md`; the base v1.00
/// executable names `data.psarc` alone). On Vita3K (which runs the game's own
/// `libfios2`) a copy of `Data/plugins/frontend/NEWGUI/Definition.xml`, a path
/// all three archives carry with three different contents, was corrupted in one
/// archive at a time: corrupting the base's changes nothing, corrupting
/// `data1.psarc`'s or `data2.psarc`'s stops the game at the first logo. So the
/// patch is served over the base.
///
/// **What is chosen, not measured:** `data2` ahead of `data1`. Both patch
/// copies were read by the test above, so the experiment does not say which
/// one wins a collision; `data2` is listed first because it was mounted last
/// (a later mount shadowing an earlier one is the rule that makes any patch do
/// anything) and its copies are the larger, later revisions on every one of the
/// three-way paths measured (`definition.xml` 30,227 / 31,974 / 34,908 bytes).
///
/// A patch archive replaces 1,810 distinct paths, 1,370 of them in the base:
/// 1,156 materials, 435 ship files and the tables.
const PATCH_CANDIDATES: &[(&str, Platform)] = &[
    ("PSP2/data2.psarc", Platform::Vita),
    ("PSP2/data1.psarc", Platform::Vita),
];

/// The bulk archive: the base package's one PSARC.
///
/// Named by its tail rather than its whole path, the way every candidate is,
/// so a caller may point at `.../PCSF00007`, at `.../PCSF00007/base` or
/// straight at `.../base/PSP2` and get the same answer.
const DATA_CANDIDATES: &[(&str, Platform)] = &[("PSP2/data.psarc", Platform::Vita)];

/// The two downloadable packages, mounted behind the base one.
///
/// `dlc1.psarc` carries five Wipeout HD circuits and `dlc2.psarc` eight more
/// plus the four Zone ones - `docs/formats/track.md` traced all twelve back to
/// HD's own splines, reshipped verbatim. **None of this build's Zone axis
/// reads the Zone four**: [`race::DEFAULTS`] plays Zone on whichever circuit
/// the player picked, base or DLC alike, so mounting these two packages is
/// only ever about the race circuits they add, never about a Zone-specific
/// one.
///
/// **A circuit both a package and the base ship is served from the package**
/// (`oag_title::AddOn::shadows_base`, [`PACK_CIRCUITS`]): `Vineta_K`, `Anulpha_Pass`,
/// `Chenghou_Project` and `Moa_Therma` are in `data.psarc` as well as in `dlc1.psarc`, with
/// different model, lightmap and collision bytes. The other paths both ship (the sound banks
/// and the circuit list) still resolve from the base.
const EXTRA_CANDIDATES: &[(&str, Platform)] = &[
    ("PSP2/dlc1.psarc", Platform::Vita),
    ("PSP2/dlc2.psarc", Platform::Vita),
];

/// Where both packages keep their circuits. A package is mounted after the base and the
/// update at one FIOS mount point, so its copy answers
/// (`docs/ghidra/functions/vita-2048-eu-v104/archive-mount.md`); the update archives stay
/// searched ahead of it, the order between those two being unmeasured.
const PACK_CIRCUITS: &str = "data/art/published/dlc1/environments/";

/// What each of the two packages says about itself.
///
/// **Both ship the same circuit list** (`dlc1.psarc` and `dlc2.psarc` hold one
/// byte-identical `Definition.xml`, twenty-eight `PI_Track`s, the reversed
/// ones as `_R` entries), so owning either declares all twenty-eight and
/// `oag_game`'s catalogue drops the ones whose geometry is in the package
/// the player does not own. `data.psarc` carries a sixteen-circuit forward-only
/// skeleton of the same entry, which the search order serves by name; this
/// reads the package's own. The `Campaign=` values are the `PI_Grid` tiers the
/// two packages open: every circuit the `HD` grids race is in `dlc1.psarc` or
/// the base, every one the `Fury` grids race is in `dlc2.psarc`
/// (`docs/formats/2048-dlc.md`).
/// The atlas the HD and Fury maps' labels index
/// (`docs/ghidra/functions/vita-2048-eu-v104/frontend-campaign-map.md`): the
/// one the executable loads when either page is shown.
const DLC_LABEL_ATLAS: &str = r"Data\FE\NewImages\canvasTextureHD.gxt";

/// The nine `<CanvasLabel>`s the HD page shows, in the order the executable's
/// table at `0x8151eb44` lists them
/// (`docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
/// "The downloadable campaigns' labels").
const HD_LABELS: &[&str] = &[
    "UpliftLabel",
    "WarpedLabel",
    "FrenzyLabel",
    "VertigoLabel",
    "HeadRushLabel",
    "SpeedFreakLabel",
    "DropzoneLabel",
    "MeltdownLabel",
    "HDCampaignTitle",
];

/// The Fury page's nine, from the table at `0x8151eb1c`.
const FURY_LABELS: &[&str] = &[
    "BlitzedLabel",
    "ImpactLabel",
    "VoltageLabel",
    "TurbulenceLabel",
    "VortexLabel",
    "CorruptionLabel",
    "NukedLabel",
    "AftermathLabel",
    "FuryCampaignTitle",
];

/// The downloadable campaigns' node paint, shared by both: the crops the tier painter
/// picks by mode (`0x817326bc` and on, written by `0x81072a32`), ring fill 4
/// (`0x810f817c`) and the badge strip's HD Feisar emblems.
const TIER_MAP: oag_title::canvas_shape::TierMap = oag_title::canvas_shape::TierMap {
    glyphs: [
        [0x3ed4_999a, 0],
        [0x3f42_e000, 0x3d24_0000],
        [0x3f01_e666, 0],
        [0x3f31_2000, 0x3da4_0000],
        [0x3f31_199a, 0],
        [0x3f19_8000, 0],
        [0x3f54_a000, 0],
        [0x3f54_a000, 0x3da4_0000],
    ],
    ring: 4,
    medals: [
        [
            [0x3ded_0000, 0x3ee0_c000],
            [0x3ea5_4000, 0x3ecc_0000],
            [0x3f07_c000, 0x3ee0_c000],
        ],
        [
            [0, 0x3ef4_c000],
            [0x3e6c_8000, 0x3ef4_c000],
            [0x3ed4_8000, 0x3ef4_c000],
        ],
        [
            [0x3cc0_0000, 0x3eb7_c000],
            [0x3e54_8000, 0x3eb7_c000],
            [0x3ee0_8000, 0x3eb7_c000],
        ],
    ],
    emblems: [
        r"Data\FE\NewImages\Team_Logos\Icon_Team_HD_Feisar.gtf",
        r"Data\FE\NewImages\Team_Logos\Icon_Ship_HD.gtf",
    ],
};

/// HD's two tables, which an HD or Fury event reads (`SpArcade` and `SPElimination` pick index 0
/// and 1: `docs/ghidra/functions/vita-2048-eu-v104/camera-shake.md`, "Which table").
const HD_WEAPON_TABLES: oag_title::race::WeaponTables = oag_title::race::WeaponTables {
    race: oag_hd::TITLE.weapons.race,
    elimination: oag_hd::TITLE.weapons.elimination,
};

const ADD_ONS: &[oag_title::AddOn] = &[
    oag_title::AddOn {
        network_modes: &[],
        archive: "dlc1.psarc",
        shadows_base: PACK_CIRCUITS,
        tracks: names::DLC_TRACK_DEFINITION,
        grids: names::GRIDS_DEFINITION,
        campaign: "HD",
        tile: "FE_RC_HD",
        default_team: "Feisar",
        default_difficulty: oag_tables::race_campaign::Difficulty::Easy,
        hud: hud::HD_CAMPAIGN,
        free_lap_turbo: true,
        weapon_tables: Some(HD_WEAPON_TABLES),
        arms_every_weapon_pad: true,
        sounds: &race::lineage::SOUNDS,
        nodes: campaign::tier::NODES,
        tier_map: TIER_MAP,
        label_atlas: DLC_LABEL_ATLAS,
        labels: HD_LABELS,
    },
    oag_title::AddOn {
        network_modes: &["eliminator"],
        archive: "dlc2.psarc",
        shadows_base: PACK_CIRCUITS,
        tracks: names::DLC_TRACK_DEFINITION,
        grids: names::GRIDS_DEFINITION,
        campaign: "Fury",
        tile: "FE_RC_FURY",
        default_team: "Feisar",
        default_difficulty: oag_tables::race_campaign::Difficulty::Easy,
        hud: hud::HD_CAMPAIGN,
        free_lap_turbo: true,
        weapon_tables: Some(HD_WEAPON_TABLES),
        arms_every_weapon_pad: true,
        sounds: &race::lineage::SOUNDS,
        nodes: campaign::tier::NODES,
        tier_map: TIER_MAP,
        label_atlas: DLC_LABEL_ATLAS,
        labels: FURY_LABELS,
    },
];

/// Opens whichever packages `source` carries, as Wipeout 2048.
///
/// # Errors
///
/// Propagates [`Archives::open`].
pub fn open(source: &str) -> Result<Archives> {
    Archives::open(source, TITLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_2048s_opponent_fire_law_is_measured_not_inherited() {
        let fire = TITLE.weapons.opponent_fire;
        assert_eq!(fire.origin, oag_title::Origin::Measured);
        assert_eq!(fire.value, oag_title::weapons::OpponentFire::VITA_2048);
        assert!(fire.value.cannon_held_by_decision);
        assert!(TITLE.weapons.cannon_release_zeroes_clock.value);
    }

    /// 2048's circuits give every craft its own eight seconds, the packs' HD ones HD's four
    /// (`docs/gameplay/leaving-the-track.md`, "The circuit decides"); a mixed room runs HD's.
    #[test]
    fn the_circuit_decides_when_a_craft_is_put_back() {
        use oag_title::recovery::ResetClocks;
        for own in [
            TITLE.race.track,
            r"Data\art\published\environments\sol\track.vex",
        ] {
            assert_eq!(TITLE.reset_clocks.on(own), ResetClocks::OWN_2048, "{own}");
        }
        assert_eq!(TITLE.reset_clocks.on("foreign:x"), ResetClocks::OWN_2048);
        let (_, hd) = cross_play::CROSS_PLAY.circuits[0];
        assert_eq!(TITLE.reset_clocks.on(hd), ResetClocks::HD_EVENTS, "{hd}");
        assert_eq!(
            cross_play::RULES.reset_clocks.on(hd),
            oag_hd::TITLE.reset_clocks.on(oag_hd::TITLE.race.track)
        );
    }

    /// Its own events' weapons raise the Shield; the HD and Fury packs' only end one
    /// (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "Raised by an Autopilot or a Leech
    /// Beam").
    #[test]
    fn the_2048s_own_events_raise_the_shield_and_the_add_ons_do_not() {
        use oag_title::weapons::WeaponShields;
        assert_eq!(
            TITLE.weapon_shields(TITLE.race.track, None),
            WeaponShields::RAISED
        );
        assert!(!TITLE.archives.add_ons.is_empty());
        for add_on in TITLE.archives.add_ons {
            assert_eq!(
                TITLE.weapon_shields(TITLE.race.track, Some(add_on.campaign)),
                WeaponShields::ENDED
            );
        }
    }

    /// Its own sea (`fc15_effects_vscroll_water`) draws a scrolled normal map under `original`,
    /// so the WATER row is shown; it offers no `enhanced`.
    #[test]
    fn the_2048s_own_water_differs_from_off() {
        assert!(TITLE.water.original_differs);
        assert!(!TITLE.water.offers_enhanced());
    }

    /// The GXT loader's -1.5 on the circuit's materials and on every other texture a race
    /// binds, measured (`docs/ghidra/functions/vita-2048-eu-v104/gxt-loader.md`).
    #[test]
    fn the_2048s_loader_biases_every_texture_it_loads() {
        for rule in [
            TITLE.looks.material_lod_bias,
            TITLE.looks.every_texture_lod_bias,
        ] {
            assert!(rule.applies_everywhere());
            assert_eq!(rule.origin, oag_title::Origin::Measured);
        }
        assert_eq!(TITLE.looks.material_lod_levels(), -1.5);
        assert_eq!(TITLE.looks.every_texture_lod_levels(), -1.5);
    }

    #[test]
    fn the_2048_culls_by_the_material_state_bit_as_hd_does() {
        assert!(TITLE.looks.material_render_state.applies_everywhere());
        assert_eq!(
            TITLE.looks.material_render_state.origin,
            oag_title::Origin::InheritedFrom("Wipeout HD")
        );
    }

    /// The destroyed-craft sequence is HD's `Ship_SetState` twin (`ship-destroy.md`, the 2048 and
    /// Omega columns): `shipwreck.vex` at the blast, `WO_SHIP_EXPLOSION` and the death plume, and
    /// none of Pulse's two per-locator wreck effects.
    #[test]
    fn the_2048s_destroyed_craft_runs_hds_sequence() {
        use oag_title::Trigger;
        use oag_title::destroyed::DestroyedCraft;
        assert_eq!(TITLE.destroyed.value, DestroyedCraft::HD_VITA);
        assert!(TITLE.looks.hull_wreck.applies_everywhere());
        assert!(TITLE.effect_on(Trigger::WreckExplosion).is_some());
        assert!(TITLE.effect_on(Trigger::WreckPlume).is_some());
        assert!(TITLE.effect_on(Trigger::WreckNode).is_none());
        assert!(TITLE.effect_on(Trigger::WreckSparks).is_none());
    }
}
