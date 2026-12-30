//! What Wipeout: Omega Collection ships, on PS4.
//!
//! A title package in the sense of [ADR-0022], and the fifth. Its front end
//! is not a rewrite: [`docs/formats/omega-frontend.md`] found that
//! `Data\Plugins\Frontend\Gui\Skin.xml`'s `FEGlobals` block is bit-identical
//! to [Wipeout HD's own][hd-frontend.md], the boot chain is declared with the
//! same eight screens in the same order, and this project's existing
//! `oag_ui::screen::Screens` reader parses all three of Omega's own copies
//! (`skin.xml`, `mainmenu_definition.xml`, `cellmode_definition.xml`) with no
//! code change at all. This crate is mostly the plumbing that static reading
//! had nowhere to land: archive candidates, the boot profile, and Omega's own
//! re-derived [`frontend::MENU_SKIN`] numbers.
//!
//! # Deliberately thin, and racing is measured but not finished
//!
//! Like [`oag_2048`], this crate holds only what was actually measured.
//!
//! - **Nobody has watched an Omega boot yet**, so [`frontend::BOOT`]'s
//!   provenance is [`oag_title::Provenance::Declared`], not `Measured`, until
//!   one is watched the way [ADR-0025] asks for. shadPS4 runs Omega (frame
//!   captures, no memory readout), so the watch is possible.
//! - **A race starts** - real spline, collision, hull and circuit geometry, see
//!   [`race`]'s module doc and `docs/formats/omega-status.md` - but this crate
//!   is honest about what it has not read (Zone, boost, speed classes, the
//!   sound banks, the `.envsettings` lighting): those fields stay `None`.
//! - **Every archive must be extracted whole.** An earlier extraction of the
//!   package pair lost most of the bytes of most entries to a short read in
//!   the extraction tool; everything on this page's racing side was measured
//!   on the corrected one (`omega-status.md`, "An extraction bug, not this
//!   build's data").
//!
//! # The source is a directory pair
//!
//! Wipeout: Omega Collection ships as a base `.pkg` plus a day-one patch that
//! **replaces** the front end wholesale rather than supplementing it: the
//! patch's `data09.psarc` carries newer copies of `skin.xml` and the
//! definitions the base's `data00.psarc` already has. See [`archives`] for how
//! [`TITLE`] puts the patch first and falls back to the base alone.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
//! [ADR-0025]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0025-a-boot-chain-carries-its-provenance.md
//! [`docs/formats/omega-frontend.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/omega-frontend.md
//! [hd-frontend.md]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/hd-frontend.md
//! [`psarc.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/psarc.md

use oag_assets::{Archives, Result};
use oag_title::{ArchiveCandidates, Platform, Title};

pub mod campaign;
pub mod frontend;
pub mod hud;
pub mod loading;
pub mod main_menu;
pub mod pause_menu;
pub mod prompts;
pub mod race;
mod selection_cards;
mod shockwave;
pub mod weapons;

/// Wipeout: Omega Collection, as the asset layer needs to know it.
pub const TITLE: &Title = &Title {
    name: "Wipeout: Omega Collection",
    released: &[(Platform::Ps4, 2017, 6)],
    archives: ArchiveCandidates {
        patch: &[],
        data: DATA_CANDIDATES,
        // **No companion archive - the "bulk" slot already does the job a
        // companion would.** See [`archives`] for why `data09` sits there
        // instead of in `extra`.
        fe: &[],
        extra: EXTRA_CANDIDATES,
        add_ons: &[],
        base_only: Some(BASE_ONLY),
    },
    // **Empty, on 2048's own terms.** A foreign serial is how one title's
    // archive names are told apart from another's positively-identified disc
    // serial; a directory source never reaches that check at all (it has no
    // `UMD_DATA.BIN`/`SYSTEM.CNF`/`PS3_DISC.SFB` to read one off). Whether
    // Omega's own archive *names* could be confused with HD's or 2048's is a
    // different, checkable question - see `crates/omega/tests` for the
    // answer, run rather than argued.
    other_serials: &[],
    online_by_default: false,
    network_tournament: false,
    mounts_pure_dlc: false,
    pressing_circuits: &[],
    race_pipelines: oag_title::recorded_pipelines!(include_str!("race_pipelines.tsv")),
    foreign_serials: &[],
    front_end: Some(frontend::FRONT_END),
    hud: hud::LAYOUTS,
    hud_art: hud::ART,
    hud_ps2: None,
    // Read out of Omega's own damage, destroy and lap code, the same four numbers as HD's
    // (`docs/ghidra/functions/ps4-omega-eu/eliminator.md`). Its `racebox_definition.xml` authors
    // its own slider, 50 to 600 by 25.
    eliminator: oag_title::pre_race::Sourced::measured(
        oag_title::eliminator::EliminatorRule::Score(oag_title::eliminator::ScoreRule {
            damage: 0.1,
            kill: 20.0,
            lap: 5.0,
            death: 5.0,
            target: oag_title::eliminator::ScoreTarget::Slider(
                r"Data\Plugins\Frontend\Gui\racebox_definition.xml",
            ),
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
        origin: oag_title::Origin::Measured,
        banked_by_endrace: false,
    }),
    race: race::DEFAULTS,
    // **`bluered`, because the shipped executable names it** - the literal
    // `data/RibbonEffects/enginetrail_bluered_triangle.vex`, in the base
    // and the patch `eboot.bin` alike - exactly as on HD and 2048. The
    // `.rcsmodel` beside it is 2048's container (`data00.psarc`).
    exhaust: &oag_title::exhaust::Exhaust::Authored {
        model: "/data/ribboneffects/enginetrail_bluered_triangle.rcsmodel",
        law: oag_title::exhaust::RibbonLaw::OMEGA,
    },
    wingtip: Some(&oag_title::wingtip::Wingtip::hd_lineage(
        "/data/tex/smoke_trails_frame1_alpha.gnf",
        oag_title::Origin::Measured,
    )),
    // HD's, by lineage: this title's own draw is unread
    // (`docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md`, "Cross-title").
    // Read in this title's own executable (`docs/gameplay/pickups.md`, "2048's pad sets").
    weapon_pad_sets: Some(oag_title::pre_race::Sourced::measured(OMEGA_PAD_SETS)),
    pickup_roster: Some(oag_title::pre_race::Sourced::inherited(
        oag_hd::pickups::ROSTER,
        "Wipeout HD",
    )),
    // Read in this title's own executable (`docs/rendering/pads.md`, "2048 and Omega").
    weapon_pad_glow: &oag_title::weapon_pad::WeaponPadGlow::ByClass(
        oag_title::weapon_pad::ClassCycles::LINEAGE,
    ),
    // **Per team, on 2048's shape**: an `EngineFlare.vex` + `.rcsmodel`
    // beside each hull with `EF_Main`/`EF_Boost` groups. The sprite is the
    // executable's own literal `data/Tex/EngineFlare/Engine_Flare_Rich.gnf`.
    sun_flare: Some(&race::SUN_FLARE),
    weapon_lights: Some(weapons::WEAPON_LIGHTS),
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
        flame: oag_title::flare::FlameLaw::OMEGA,
        native: Some(oag_title::flare::NativeCraft {
            roster_dir: race::ERA_2048_SHIP_DIR,
            wake: false,
            // The executable skips it, and no picture of the original shows its absence yet
            // (`vita-2048-eu-v104/exhaust.md`, "The trail of a native craft").
            ribbon: true,
        }),
        sprite: "/data/tex/engineflare/engine_flare_rich.gnf",
        // HD's law: Omega's own draw is unread (`vita-2048-eu-v104/engine-flare.md`, "Cross-title").
        sprite_law: oag_title::flare::SpriteLaw::Falloff,
        // **Off, chosen, not measured**, as on 2048.
        // `EngineFlare_SubmitVertexLight`, `0x0173e350` on the 1.07 eboot
        // (`docs/ghidra/functions/ps4-omega-eu/engine-light.md`, confidence 85; the falloff
        // 60, read on 2048's program). The wander is 0.2 in position and 1.0 in range
        // (confidence 75).
        engine_light: Some(&oag_title::flare::EngineLightLaw {
            classic: oag_title::flare::Tint::HD_CLASSIC,
            fury: oag_title::flare::Tint::HD_FURY,
            era_2048: Some(oag_title::flare::Era2048 {
                tint: oag_title::flare::Tint::ERA_2048,
                roster_dir: race::ERA_2048_SHIP_DIR,
            }),
            mag_strip: Some(oag_title::flare::MagStrip {
                colour: [1.5, 0.1, 3.0],
                gain_scale: 0.2,
                gate: oag_title::flare::StripGate::LineageCircuit,
            }),
            wander: oag_title::flare::Wander {
                position: 0.2,
                range: 1.0,
                calmed_by_boost: true,
            },
            player_only: false,
            // `FUN_0165b890` keeps the first six records whose axis-aligned box overlaps the draw's
            // bounding sphere (ps4-omega-eu/engine-light.md, "The pick", 85).
            draw_cap: Some(oag_title::flare::DrawCap {
                count: 6,
                overlap: oag_title::flare::LightOverlap::BoxAgainstSphere,
            }),
        }),
        front_faces_only: false,
    }),
    // **Split into three files, like 2048's, not combined like HD's or
    // Pulse's/Pure's.** `data09.psarc` carries `data/plugins/teams/
    // Definition.xml`, `data/plugins/tracks/Definition.xml` and
    // `data/plugins/music/Definition.xml` as three separate documents -
    // confirmed by direct listing, not assumed from HD's single
    // `Data\Plugins\Frontend\Definition.xml`. `plugin_definition` names the
    // team one, the same reasoning `oag_2048::names::TEAM_PLUGIN_DEFINITION`
    // states: a race needs a roster before it needs a circuit list.
    // Measured: the six glyphs of `PS_BUTTONS.fnt` - see `prompts`.
    prompts: prompts::PROMPTS,
    profile: oag_title::profile::Profile::NEITHER,
    photo: oag_title::photo::Strings::HD,
    photo_shot: None,
    // Omega's own recovery is unread; HD's, which runs Pulse's.
    reset_enables: oag_title::recovery::ResetEnables::inherited("Wipeout HD"),
    reset_clocks: oag_title::recovery::CircuitClocks {
        clocks: oag_title::pre_race::Sourced::measured(oag_title::recovery::ResetClocks::HD_EVENTS),
        by_circuit: &[(
            race::ENVIRONMENTS_2048,
            oag_title::pre_race::Sourced::measured(oag_title::recovery::ResetClocks::OWN_2048),
        )],
    },
    // The `Ship_SetState` twin runs HD's cases 4 to 6 with the same timers
    // (`docs/ghidra/functions/ps3-hdfury-eu/ship-destroy.md`, the 2048 and Omega columns).
    // The destroy camera is mode 9 (`DestroyedCraft::camera`, `destroy-camera.md` rows W1 to W8).
    destroyed: oag_title::pre_race::Sourced::inherited(
        oag_title::destroyed::DestroyedCraft::HD_BLOWUP,
        "Wipeout HD",
    ),
    // Its executable carries HD's impulse law (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`,
    // "Lineage"); not switched on, because its race cues are a flat pick.
    contact_cues: oag_title::contact_cue::ContactCues::Rearmed,
    floor_contact_sparks: false,
    // Omega's authored mix owns the buses.
    effects_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_follows_effects: oag_title::pre_race::Sourced::chosen(false),
    master_trim_db: oag_title::pre_race::Sourced::chosen(0.0),
    rear_occlusion: None,
    plugin_definition: names::TEAM_PLUGIN_DEFINITION,
    track_plugin_definition: Some(names::TRACK_PLUGIN_DEFINITION),
    pack_string_table: None,
    // HD's screen re-spelt for `.gnf`, off the executable's own string run (`loading`).
    loading: Some(&loading::LOADING),
    music: Some(MUSIC),
    launcher_card: None,
    cursor: include_str!("../../../assets/cursors/omega.svg"),
    // The road's `S`, the cascaded map the circuit receives, is not built
    // (`docs/rendering/shadows.md`, "Omega's own `S`"); the hull's shade below is wired.
    original_shadows: oag_title::shadow::OriginalShadows::Unbuilt,
    // The circuit's pieces cast onto craft, so a hull is shaded by the circuit in its light
    // column and by itself (`docs/ghidra/functions/ps4-omega-eu/track-shadow.md`, "The
    // circuit's pieces cast onto craft"). The reach is the nearest craft's.
    hull_shade: oag_title::shadow::HullShade::CircuitAndSelf { reach: 755.0 },
    occlusion_clear: oag_title::shadow::OcclusionClear::BLACK,
    occlusion_box: oag_title::shadow::OcclusionBox::Square,
    weather: oag_title::weather::Weather::Unplayed,
    clouds: None,
    water: oag_title::water::Water {
        // The reflective seas of its 2048 circuits (`reflectplane_mid` and its siblings) draw
        // their two scrolled taps, highlight and reflection weight under `original`
        // (`oag_mesh::mesh::rcs::psp2::water`); under `off` they are the flat colour.
        original_differs: true,
        enhanced: &[],
        underwater_fog: None,
        culled_seas: &[],
    },
    // Measured, confidence 80: the small bytes are summed (`docs/gameplay/rumble.md`).
    rumble: oag_title::rumble::Rumble::Patterns(
        oag_title::rumble::SmallMotor::Sum,
        oag_title::rumble::Triggers::Omega,
    ),
    // HD's two thresholds are in neither `eboot.bin` (`scene-width-throttle.md`, "Omega").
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
    // The three an HD mode picks (v1.07 `0x012b6ac1`, `0x012befc1`, `0x012bb731`); a 2048 circuit's
    // pair is in `race::LINEAGES` (`docs/ghidra/functions/ps4-omega-eu/weapon-tables.md`).
    weapons: &oag_title::weapons::Weapons {
        race: r"Data\XML\WeaponStats_Race.xml",
        elimination: Some(r"Data\XML\WeaponStats_Elimination.xml"),
        gift_cannon_table: Some(r"Data\XML\WeaponStats_Race_2048.xml"),
        detonator: Some(r"Data\XML\WeaponStats_Detonator.xml"),
        // `data00.psarc` carries `weaponaistats.xml` and `WeaponAIStats2048.xml`
        // beside the weapon tables (searched 2026-10-03). The unsuffixed one,
        // for the reason the stats above are unsuffixed. Opponents run Pulse's
        // fire law on it: **inherited from Pulse, unmeasured on Omega**.
        ai: Some(r"Data\XML\WeaponAIstats.xml"),
        // HD's law, inherited: Omega's own executable is not checkable here.
        leach_drain: oag_title::weapons::LeachDrain::PerTrip,
        // Every blast posts HD's falloff into the slot's `+0x120`, and the ship's weapon update
        // (v1.07 `0x01322370`) drains it as HD does
        // (`docs/ghidra/functions/ps4-omega-eu/weapon-hits.md`, "The push").
        blast_push: oag_title::pre_race::Sourced::measured(oag_title::weapons::BlastPush::Posted),
        // `0x0132694b` onwards: `vita-2048-eu-v104/missile-endings.md`, "A craft hit: who pays".
        bomb_reach: oag_title::pre_race::Sourced::measured(oag_title::weapons::BombReach::Everyone),
        // Measured: eight entries in `LeachBeamManager_Update`'s pool (`weapon-instance-limits.md`).
        leach_beams: oag_title::pre_race::Sourced::measured(8),
        // The HD circuits'; the 2048 ones raise it ([`race::LINEAGES`]): `ps4-omega-eu/shield.md`.
        weapon_shields: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::WeaponShields::ENDED,
        ),
        // HD's law, read off this title's own executable (`ps3-hdfury-eu/quake.md`, "2048 and
        // Omega"): the craft rides the wave on its drawn hull and cameras over the lifted road.
        quake_hit: oag_title::weapons::QuakeHit::WaveRise {
            origin: oag_title::Origin::Measured,
        },
        cannon_absorb_by_magazine: oag_title::pre_race::Sourced::measured(true),
        // HD's law, inherited: Omega's own Autopilot update and cancel are unread.
        autopilot_absorb_cancels: oag_title::pre_race::Sourced::inherited(true, "Wipeout HD"),
        autopilot_pad_grants: oag_title::pre_race::Sourced::inherited(false, "Wipeout HD"),
        // Read in `WeaponPads_TestCraft`: the Eliminator family skips the stamp
        // (`docs/gameplay/pickups.md`, "Eliminator and the pads, per title").
        pads_stamp_in_eliminator: oag_title::pre_race::Sourced::measured(false),
        // Read statically off this title's own `Plasma_Init`, confidence 80; its Rocket, Missile
        // and Shuriken inits are not located and take HD's (`ps3-hdfury-eu/projectile-launch-normal.md`).
        launch_normal_is_track_up: oag_title::pre_race::Sourced::measured(true),
        // This title's own Rocket, Plasma and Missile updates read the parallel turn
        // (`ps3-hdfury-eu/projectile-floor-arms.md`, "Omega and 2048").
        floor_arms_steer_to_ride_point: oag_title::pre_race::Sourced::measured(false),
        // Its own Rocket and Plasma updates adopt each floor's normal (same page).
        floor_arms_ride_launch_normal: oag_title::pre_race::Sourced::measured(false),
        // HD's law, inherited: Omega's `Plasma_Launch` (`0x0135d5d0`) takes the node matrix as
        // HD's does; whether the walker orthonormalises it is unread (`ps4-omega-eu/plasma.md`).
        plasma_release_at_display_scale: oag_title::pre_race::Sourced::inherited(
            false,
            "Wipeout HD",
        ),
        // HD's, inherited: Omega's `Rocket_Init` caller is unread.
        rocket_launch_at_display_scale: oag_title::pre_race::Sourced::inherited(
            false,
            "Wipeout HD",
        ),
        // The projectile query walks track meshes only (`ps4-omega-eu/own-craft-box.md`).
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
        // This title's own `PlasmaManager_Update` (`0x0135e140`):
        // `ps4-omega-eu/plasma.md`.
        plasma_fall: oag_title::pre_race::Sourced::measured(oag_title::weapons::PlasmaFall::WorldY),
        // Its own `Missile_Update` (`0x01351930`) and pool update (`0x013543b0`):
        // `vita-2048-eu-v104/missile-endings.md`, "Pulse, HD and Omega".
        missile_endings: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::MissileEndings::VITA_2048,
        ),
        opponent_fire: oag_title::pre_race::Sourced::measured(
            oag_title::weapons::OpponentFire::OMEGA,
        ),
        hit_shakes_from_table: oag_title::pre_race::Sourced::measured(true),
        // `0x0131fab0` steps over kind 7 before it looks at the mode.
        leach_hit_shakes: oag_title::pre_race::Sourced::measured(false),
        cannon_release_zeroes_clock: oag_title::pre_race::Sourced::measured(true),
    },
    weapon_models: weapons::WEAPON_MODELS,
    // Omega's executable carries HD's weapon-spark, damage-smoke, absorb and bomb-ray
    // names (`docs/gameplay/weapon-lineage.md`, "2048 and Omega: the cross-check"),
    // but what raises each is unread, so those triggers draw nothing (ADR-0058: `None`
    // is the visible absence). The engine's own names are tried as Pulse's, by the
    // rule that an unmeasured title runs Pulse's, and the loader reports each
    // its disc lacks. `wo_composite` stays off: the
    // executable registers 2048's `wo_*` programs and binds none, running its
    // `Tonemap` chain instead (checked, differs: exposure.md, "Omega").
    effects: &EFFECTS,
    looks: &oag_title::Looks {
        // The launch boost: the title authors `<StartBoost>`; the grading law is HD's, which is
        // Pulse PSP's, unmeasured on 2048 and Omega alike (`docs/physics/launch-boost.md`).
        // Whichever of the two is measured first supplies the other.
        start_boost: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::InheritedFrom("Wipeout HD (itself Wipeout Pulse PSP's)"),
        },
        // State bit 4 (back-face culling) of the PS4 header's `+0x22` word, **inherited from
        // HD**: 4,751 of 4,918 to 13,568 of 13,722 materials per base archive carry it
        // (`docs/ghidra/functions/ps3-hdfury-eu/chunk-cull.md`, "2048 / Omega"). Only the cull
        // bit is honoured (`Model::honour_cull`).
        material_render_state: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::InheritedFrom("Wipeout HD"),
        },
        // The refraction target the tunnel glass samples is drawn ahead of the main view:
        // Omega (`docs/ghidra/functions/ps4-omega-eu/refraction-pass.md`).
        screen_space_target: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        // The texture unit decodes Omega's sRGB-typed circuit pictures with the sRGB curve
        // (`docs/rendering/hd-track-tone.md`, "Omega's texels decode with the sRGB curve").
        texels_srgb: oag_title::Rule {
            on: oag_title::Platforms::Any,
            origin: oag_title::Origin::Measured,
        },
        // The dome's pixel program is `SkyBrightness * texture` (`docs/formats/omega-status.md`,
        // "The sky dome's pixel program"), and the constant is the circuit's authored
        // `Lighting.Sky brightness`.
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
        // HD's shield law with the cockpit-floored target alpha; the colour is each team's own
        // `ShieldColour` (`docs/ghidra/functions/ps4-omega-eu/shield.md`).
        // Ours: the original has no 3D TV mode. HD 02.51's race pair carried over by the chase
        // camera's distance, and HD's front-end pair for the scene backdrop and the picker's
        // craft (`docs/rendering/stereo.md`, "2048 and Omega").
        stereo: Some(oag_title::StereoLaw {
            race: oag_title::EyeBase {
                a: 0.1154,
                b: 0.5625,
            },
            backdrop: Some(oag_title::EyeBase { a: 0.01, b: 0.2 }),
            craft: Some(oag_title::EyeBase { a: 0.01, b: 0.2 }),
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
    // HD's `PI001` front end carried forward (`docs/formats/omega-frontend.md`),
    // read through its own `load_omega`; its grids are read on their own for the model rows
    // (`model_unlocks`) only.
    main_menu: main_menu::MAIN_MENU,
    pause_menu: Some(pause_menu::PAUSE_MENU),
    save_words: &oag_title::save_words::SaveWords::HD_LINEAGE,
    save_icon: &oag_title::save_icon::SaveIcon {
        art: oag_title::save_icon::SaveArt::Picture("Data/fe/NewImages/ICON_SAVE.gnf"),
        menu: oag_title::save_icon::Spot { top: 8, right: 8 },
        race: oag_title::save_icon::Spot::under(76),
        pulse: oag_title::save_icon::Pulse::VITA,
        ps2: None,
    },
    campaign: &oag_title::Campaign {
        dialect: oag_title::CampaignDialect::Omega,
        definition_entry: None,
        list_entry: None,
        flow: None,
        classes_at_start: None,
        main_row: None,
        silent_locked_grid: true,
        circuit_unlocks: false,
        loyalty_unlocks: false,
        model_unlocks: Some(campaign::DEFINITION_ENTRY),
        models_all_open: false,
        // Same `SP.xml` rows and law as 2048, but no Select Team grid to lock
        // (`docs/ghidra/functions/vita-2048-eu-v104/campaign-unlocks.md`, "Which craft are open").
        craft_unlocks: None,
        // The `PI_TeamModel` rows are read (`model_unlocks`); the circuit and team rows are not.
        unlocks_origin: oag_title::Origin::Chosen,
        events_file_at_race_end: false,
        selection_strings: false,
        screen_archive: None,
        grid_archive: None,
        fury_card_gain: Some(1.0),
        // Measured off one shadPS4 `Grid Selection` frame (card edges x 816-1628, top
        // 151 to 224, bottom 675 to 702 of 1920 by 1080), chosen, not read: HD's
        // `Flyer_Item` pose is unread native code, and Omega's own is not found.
        grid_card_pose: Some(oag_title::campaign::CardPose {
            yaw: -0.25,
            offset: [29.0, 13.3, -129.0],
        }),
        selection_cards: Some(selection_cards::SELECTION_CARDS),
        // Bronze, silver, gold from the top of each block of the `.gnf`, read off its texels and
        // the shadPS4 `cell-select` frame (`docs/formats/omega-status.md`, "The medal atlas").
        medal_tier_rows: Some([2, 1, 0]),
        // HD's evaluator, same flip set (`docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`, "Omega").
        counting_modes: &["Zone", "Detonator"],
        frontend_glow: None,
        origin: oag_title::Origin::InheritedFrom("Wipeout HD"),
        custom_campaigns: true,
        event_track_dir: Some(r"Data\Environments2048"),
    },
    pressings: None,
    pre_race: None,
    video_screens: None,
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
        // `321Go_2048.vex` counts down by moving nodes. Its phase is inherited from 2048's (`docs/rendering/start-gantry.md`, "2048's original
        // countdown").
        // Any other board
        // (`321Go_StartFinish.vex`) plays HD's clock on the UV keys its `.vex`
        // authors (`docs/ghidra/functions/ps4-omega-eu/billboards.md`, "The UV keys").
        // This title's countdown entry zeroes the board's time 3.0 s before the release
        // (`docs/ghidra/functions/ps4-omega-eu/gantry-clock.md`).
        countdown_assembly_ticks: Some(180),
        gantry_boards: Some(&[oag_title::adverts::GantryBoard {
            entry: "/Data/Billboards/HD_Adverts/321Go/321Go_2048.vex",
            assembly_ticks: 180,
        }]),
        // Each mode's board is this title's own substitution (`TrackStartup_Load`,
        // `docs/ghidra/functions/ps4-omega-eu/billboards.md`). Its frame 0 is 180 ticks
        // before the release and
        // HD's lap windows hold it from there, both read off this title's own
        // countdown entry and race manager (`docs/ghidra/functions/ps4-omega-eu/gantry-clock.md`).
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
                        hold: 3.9,
                    },
                    oag_title::adverts::BoardState {
                        from: 6.0,
                        hold: 8.5,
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

/// The effects Omega plays: the engine's own names, tried as Pulse's, minus
/// the ones **Omega never authors**.
///
/// `WO_PLASMA_FLASH`, `WO_SHIP_ENGINEFLARE`, `WO_LEACHBEAM_ENERGY`,
/// `WO_BLUE_WELDER`, `WO_RAIN`, `WO_RAIN_LENS` and `WO_SNOW` are in no archive
/// of this title (every `.pob` of `data00.psarc` and the patch's `data05.psarc` listed, 2026-10-06) and no string of
/// its executable names them (`grep -a` over `eboot.bin`: 0 hits each, against 2
/// for `WO_ROCKET_FLARE`). They are Pulse's, so each loads as a report line
/// and nothing else; leaving them out is the title's own effect set, not a
/// hidden absence. See `docs/formats/pob.md`, "Effects Pulse names that
/// Omega never authors".
///
/// The magstrip triggers are left out too: Omega's `WO_MAGSTRIP_*` ships only under
/// `Data/particles2048/`, and nothing here fires them (`weapon_models` has no
/// `magstrip_pob`; the arc wake, HD's mechanism, is [`weapons::WEAPON_MODELS`]'s
/// `magstrip_wake`). Unread, not absent.
const EFFECTS: oag_title::Effects = {
    use oag_title::{Burst, EffectSpec, Origin, ParticlePool, Trigger, engine_effects};
    let mut effects = oag_title::Effects::engine(oag_title::Origin::InheritedFrom("Wipeout Pulse"))
        // The original never spawns its own `WO_TRAIL_HITSHIP`
        // (`docs/ghidra/functions/ps4-omega-eu/trail-hits.md`).
        .trail_hits_never_fired()
        .without(Trigger::PlasmaBlast)
        .without(Trigger::EngineFlare)
        .without(Trigger::LeachbeamEnergy)
        .without(Trigger::MagstripSparks)
        .without(Trigger::MagstripZone)
        // The absorb burst and the Cannon's craft-hit spark are Wipeout HD's measured laws
        // (`Trigger::ShieldAbsorb`, `Trigger::WeaponSpark` in `oag_hd::effects`), taken by
        // inheritance: this title ships HD's `absorb` locators and `Ship Collision Fx`
        // locators on every hull and authors both effect files, and its executable carries
        // the same strings. The trigger sites are unread here
        // (`docs/gameplay/weapon-lineage.md`).
        // The spray over water: 2048's switch, number for number, at `0x017b3d39`
        // (`docs/ghidra/functions/vita-2048-eu-v104/surface-trails.md`, "Omega").
        .with(
            Trigger::WaterTail,
            EffectSpec::new(engine_effects::WATER_TAIL_EFFECT, Origin::Measured),
        )
        // The Detonator cannon round's wall death: this title's own `PulseBullet` update spawns
        // it on the last wall only, in HD's frame (`FUN_013644c0`).
        .with(
            Trigger::DetonatorCannonSparks,
            EffectSpec::new(
                engine_effects::DETONATOR_CANNON_SPARKS_EFFECT,
                Origin::Measured,
            ),
        )
        // Detonator's explosions: this title's mine explode (`FUN_013632a0`) and bomb explode
        // (`FUN_0135cff0`) spawn HD's three names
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
        // The EMP's wave: `0x0133ec10` spawns it on the front, `EMP1` by pointer, as HD's launch does
        // (`docs/ghidra/functions/ps3-hdfury-eu/detonator-emp.md`, "2048 and Omega draw it").
        .with(
            Trigger::DetonatorEmp,
            EffectSpec::new(engine_effects::DETONATOR_EMP_EFFECT, Origin::Measured),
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
            EffectSpec::new(
                engine_effects::WEAPON_SPARK_EFFECT,
                Origin::InheritedFrom("Wipeout HD"),
            ),
        )
        // The LeachBeam's launch, hits and break: `0x0136a490` raises them in every mode
        // (`docs/ghidra/functions/vita-2048-eu-v104/leach-balls.md`, "Wired").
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
        // What a weapon hit leaves on a craft (`0x0173c810`, `0x01738650`), and the Bomb's rays,
        // half a second in below mode `0x17` (`0x01385830`);
        // `docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "Omega".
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
        // Its own `Plasma_Init` and `Plasma_Launch` raise both, in every mode;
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
    // Their class-6 streaks draw as HD's view-space bar, as HD's list does: this title's CPU
    // pusher builds render mode 5 as HD's job does
    // (`docs/ghidra/functions/ps4-omega-eu/trail-hits.md`), and the effects below are HD's,
    // compared emitter by emitter (`docs/formats/pob.md`, "The 2048 and Omega check").
    effects.far_bars = &[
        engine_effects::TRAIL_HITSHIP_EFFECT,
        engine_effects::TRAIL_HITSHIP_RED_EFFECT,
        engine_effects::DETONATOR_CANNON_SPARKS_EFFECT,
        engine_effects::DETONATOR_EMP_EFFECT,
        engine_effects::COLLISION_SPARK_EFFECT,
        engine_effects::NO_DAMAGE_COLLISION_SPARK_EFFECT,
        engine_effects::ABSORB_EFFECT,
        engine_effects::PLASMA_FLARE_EFFECT,
        engine_effects::PLASMA_CHARGING_EFFECT,
        engine_effects::PLASMA_LAUNCH_EFFECT,
        engine_effects::PLASMA_LIGHTNING_EXPAND_EFFECT,
        engine_effects::PLASMA_LIGHTNING_COLLAPSE_EFFECT,
        engine_effects::ROCKET_FLARE_EFFECT,
        engine_effects::TRACK_BLAST_EFFECT,
        // The Quake's wave (`Data\particles` only: the 2048 set has neither streak) and the
        // Mine's blast, HD's two, by lineage.
        engine_effects::QUAKE_EFFECT,
        engine_effects::MINE_EXPLO_EFFECT,
        // What a hit leaves on a craft and the Bomb's rays, the same way.
        engine_effects::LEACHBEAM_HIT_SPARK_EFFECT,
        engine_effects::DAMAGE_MODERATE_EFFECT,
        engine_effects::DAMAGE_CRITICAL_EFFECT,
        engine_effects::BOMB_RAYS_EFFECT,
    ];
    // `Psys_BakeChannels` (`0x016d6f40`) and `Psys_UpdateParticles` (`0x016ddf70`) are HD's
    // bake and step term for term, for both effect directories
    // (`docs/ghidra/functions/ps4-omega-eu/particle-channels.md`, "`Psys_UpdateParticles`").
    effects.stepped_size = Some(Origin::Measured);
    // The collision sparks' class-7 `bits`: the same pusher's mode 6, three quads on the mean
    // depth with a cap of `size * aspect` (same page). The Plasma wind-up's `sparks` are HD's
    // capped bar too, inherited.
    effects.capped_bars = &[
        engine_effects::COLLISION_SPARK_EFFECT,
        engine_effects::NO_DAMAGE_COLLISION_SPARK_EFFECT,
        engine_effects::PLASMA_CHARGING_EFFECT,
    ];
    // The EMP's wave spreads by the extent law over the road: this title's sweep feeds the
    // edges' distance over `100` into the instance, as HD's does. Its `SPARKS` author no speed
    // and move by their noise force alone. Both lists are HD's, paired against HD only. The
    // Bomb's rays start on the shell their file authors, as on HD.
    effects.extents = &[
        engine_effects::DETONATOR_EMP_EFFECT,
        engine_effects::BOMB_RAYS_EFFECT,
    ];
    effects.turbulence = &[engine_effects::DETONATOR_EMP_EFFECT];
    effects.scenery = &[oag_title::engine_effects::MODESTO_STEAM_EFFECT];
    // `Particle_PushQuadBatch` (`docs/ghidra/functions/ps3-hdfury-eu/particle-render.md`).
    // Each template's cap is its own record's `+0x8c8`, read off 2048's builder
    // (`docs/ghidra/functions/vita-2048-eu-v104/particle-near-law.md`, "Sprite templates").
    // The Rocket craft blast's templates follow HD's measurement
    // (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`, "The other titles"); the
    // templates played are Omega's own file's: `particles2048` authors two, `particles` none.
    effects.near_law = Some(
        oag_title::NearLaw::one_to_four(Origin::Measured)
            .with_authored_template_caps(Origin::InheritedFrom("WipEout 2048")),
    );
    effects.templates = &[engine_effects::CRAFT_BLAST_EFFECT];
    // The Rocket's craft-hit spawn, `0x0139a6b0` (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`).
    effects.craft_blast_carry = Some(Origin::Measured);
    // The Plasma's init (`0x0138ab50`) spawns the head and the wind-up effect with no scale write,
    // by pointer (`docs/formats/pob.md`, "The Plasma's charging and launch on 2048 and Omega").
    effects.plasma_head_unscaled = Some(Origin::Measured);
    // `PlasmaManager_Update` (1.07 `0x0138c640`; `docs/formats/pob.md`, "How a Plasma's effects end").
    effects.ends_whole = &[
        engine_effects::PLASMA_FLARE_EFFECT,
        engine_effects::PLASMA_CHARGING_EFFECT,
    ];
    // Omega's `Ship_PlayDestroyExplosion` (`0x012f7a60`), the same write as HD's (`docs/formats/pob.md`,
    // "The blast carries the wreck's velocity").
    effects.wreck_blast_carry = Some(oag_title::WreckBlastCarry {
        factor: 2.0,
        origin: Origin::Measured,
    });
    // The mine explode's recolour, HD's packing word for word (`FUN_013632a0`);
    // `docs/ghidra/functions/ps3-hdfury-eu/detonator-mine.md`, "2048 and Omega explode them".
    effects.mine_blast_recolour = Some(Origin::Measured);
    // `0x016d3bf0`: 256 blocks of 32, shared by every effect, and a particle with no block is
    // not emitted (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`, "The other titles").
    effects.particle_pool = Some(ParticlePool {
        particles: 256 * 32,
        origin: Origin::Measured,
    });
    effects.ripples = Some(&shockwave::RIPPLES);
    effects
};

/// Omega's music: no standalone files, a playlist in plugin XML and the audio
/// picked by Wwise state.
///
/// Every name below is hashed by `oag_formats::wwise::name_hash` and matches
/// an id in `Music.bnk` (checked against the bank's own `Music.txt` listing,
/// which names the events, state groups and states). **Race flow, measured in
/// the bank:** `Game_FLOW` `Gameplay` then `Gameplay_FLOW` `Race` select the
/// music switch's race branch. **Front end, the same way:** `Game_FLOW`
/// `Menus` selects the front end's own loop. Which of these the original sets
/// at which moment was not watched; the states' own names are the evidence.
pub const MUSIC: &oag_title::Music = &oag_title::Music {
    front_end: None,
    tracks: None,
    state_tracks: Some(oag_title::StateTracks {
        declared_in: names::MUSIC_PLUGIN_DEFINITION,
        bank: names::MUSIC_BANK,
        media_dir: names::MEDIA_DIR,
        track_group: "Music_Track",
        set_track_event: "Set_Music_Track_{}__frontend",
        play_event: "Play_External_Music",
        none_state: "None",
        race_flow: &[("Game_FLOW", "Gameplay"), ("Gameplay_FLOW", "Race")],
        front_end_flow: &[("Game_FLOW", "Menus")],
    }),
    now_playing: Some(NOW_PLAYING),
    // Omega's executable has not been read for this; it runs HD's rule (its front end and race
    // flow are HD's). Inherited, not measured.
    spectrum_extension: None,
    race_song_start: oag_title::pre_race::Sourced::inherited(
        oag_title::race_song::RaceSongStart::AtGo,
        "Wipeout HD",
    ),
};

/// The race screen's now-playing marquee: the `item InGameMusicDisplay` Omega's `data00.psarc`
/// ships in `ingame_definition.xml` is HD's, byte for byte but for a `reset` on its viewport.
/// **Behaviour inherited from HD**: Omega's executable has not been read for the display, so
/// HD's measured fade and scroll stand in, per the 2048/Omega lineage rule. The names are the
/// `PI_Music` nodes of the music plugin ([`names::MUSIC_PLUGIN_DEFINITION`]); a song is
/// addressed by Wwise state, so `names.file` is unused.
pub const NOW_PLAYING: oag_title::now_playing::NowPlaying = oag_title::now_playing::NowPlaying {
    names: oag_title::DeclaredTracks {
        declared_in: names::MUSIC_PLUGIN_DEFINITION,
        file: "",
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
    origin: oag_title::effects::Origin::InheritedFrom("Wipeout HD"),
};

/// Paths inside the packages.
pub mod names {
    /// The music bank, inside the patch's `data08.psarc`.
    pub const MUSIC_BANK: &str = "data/audio/sound/Music.bnk";
    /// Where the loose `<media id>.wem` streams are.
    pub const MEDIA_DIR: &str = "data/audio/sound/";
    /// The teams plugin - see [`crate::TITLE::plugin_definition`]'s own doc
    /// for why this title splits into three where HD ships one.
    pub const TEAM_PLUGIN_DEFINITION: &str = r"Data\Plugins\teams\Definition.xml";
    /// The circuits plugin - [`crate::TITLE::track_plugin_definition`].
    pub const TRACK_PLUGIN_DEFINITION: &str = r"Data\Plugins\tracks\Definition.xml";
    /// The soundtrack plugin, [`oag_title::StateTracks::declared_in`].
    pub const MUSIC_PLUGIN_DEFINITION: &str = r"Data\Plugins\music\Definition.xml";
}

/// The nine archives Wipeout: Omega Collection ships, split across a base
/// package and a day-one patch. The console requires the patch; this build
/// also opens the base alone, see [`DATA_CANDIDATES`].
///
/// Named by tail (`uroot/dataNN.psarc`), the house style
/// [`oag_2048::DATA_CANDIDATES`]'s own doc states, so a `source` pointed at
/// `data/extracted/ps4` (the common parent, this crate's own template) or
/// straight at `data/extracted/ps4/omega-eu-patch` resolves the same way.
///
/// | Archive | Package | Front-end content |
/// | --- | --- | --- |
/// | `data00.psarc` | base | 42 `frontend/gui` files, `skin.xml` among them |
/// | `data01.psarc`-`data04.psarc` | base | none |
/// | `data05.psarc` | patch | 1 `frontend/gui` XML |
/// | `data07.psarc` | patch | 1 `frontend/gui` XML (garbage past a
///   corrupted offset) |
/// | `data08.psarc` | patch | 9 `frontend/gui` XML, the bulk of FE assets |
/// | `data09.psarc` | patch | 45 `frontend/gui` XML, all of `skin.xml`/
///   `mainmenu_definition.xml`/`cellmode_definition.xml`/
///   `racebox_definition.xml`, **and no circuits at all** |
///
/// See [`docs/formats/omega-frontend.md`]'s census for the full table this
/// summarises, and its "Load order is not settled" section for what this
/// module's own ordering choice does and does not claim.
///
/// [`docs/formats/omega-frontend.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/formats/omega-frontend.md
pub mod archives {
    /// Base package, archive 0: an older build of the front end (42
    /// `frontend/gui` files including `skin.xml`, `mainmenu_definition.xml` and
    /// `racebox_definition.xml`) beside the game's own non-front-end content
    /// (`ingame_definition.xml`, `manual_definition.xml` and friends).
    pub const DATA00: &str = "uroot/data00.psarc";
    /// Base package, archives 1-4: no front-end/language content at all.
    pub const DATA01: &str = "uroot/data01.psarc";
    pub const DATA02: &str = "uroot/data02.psarc";
    pub const DATA03: &str = "uroot/data03.psarc";
    pub const DATA04: &str = "uroot/data04.psarc";
    /// Patch, archive 5: three front-end files among 8,205 entries.
    pub const DATA05: &str = "uroot/data05.psarc";
    /// Patch, archive 7: six entries total - a stale `cellmode_definition.xml`,
    /// two Korean font pairs, a `Zone` ship model fix.
    pub const DATA07: &str = "uroot/data07.psarc";
    /// Patch, archive 8: the bulk of front-end *assets* - fonts, `.gnf`
    /// images, `.rcsmodel` flyers - and 43 `frontend/gui` XML files, a front
    /// end of its own that `data09` supersedes (`skin.xml` and 23 language
    /// tables differ; the rest of the plugin tree is identical bar three
    /// `_demo` files).
    pub const DATA08: &str = "uroot/data08.psarc";
    /// Patch, archive 9: almost entirely front-end/language/plugin XML (91 of
    /// 120 entries): the newest and largest front-end file set (45
    /// `frontend/gui` files; `data00` and `data08` carry older layers of the
    /// same files). No circuits, no ship models, no textures.
    pub const DATA09: &str = "uroot/data09.psarc";

    /// What a PS4 package's content id holds when it is this title's. Read on
    /// the European package only (`EP9000-CUSA05670_00-WIPEOUTOMEGA00EU`,
    /// `docs/formats/ps4-package.md`, "System art").
    pub const PKG_CONTENT_ID: &str = "WIPEOUTOMEGA";

    /// All nine, in package-then-archive-number order.
    pub const ALL: &[&str] = &[
        DATA00, DATA01, DATA02, DATA03, DATA04, DATA05, DATA07, DATA08, DATA09,
    ];
}

/// The bulk archive's candidates: `data09`, the patch's newest front-end
/// copy, then the base package's `data00`.
///
/// **`data09` is not "the biggest archive" or "the base package", the way
/// [`oag_hd`]'s and [`oag_2048`]'s own bulk candidates are - it is the one
/// chosen to win a name collision.** [`oag_assets::Archives::holder_of`]
/// checks `data` before `fe` before `extra`, so whichever archive fills this
/// role is served first for any path more than one archive carries.
/// `data09.psarc` holds the newest and largest plugin/language set (a superset
/// of `data08`'s, which supersedes `data00`'s: every archive reads whole, and
/// `data00` and `data08` each carry a front end too), and is the
/// highest-numbered patch archive - the same circumstantial shape
/// `oag_hd::TITLE`'s own `DATA00` had before its RPCS3 capture confirmed it.
/// **This is that shape of evidence again, not the capture: chosen, not
/// measured.** `docs/formats/omega-frontend.md`'s "Load order is not
/// settled" section is the record of what would close it;
/// `crates/omega/tests/omega_title_ground_truth.rs`'s
/// `data09_serves_every_front_end_file_this_crate_reads` names which archive
/// actually serves each front-end file this crate reads, as a tripwire
/// rather than a log line - a future capture that settles a different order
/// fails that test by name instead of only disagreeing with a boot report
/// nobody kept.
///
/// **`data00` only when there is no `data09`**, which is a source with no
/// patch: the base package carries an older build of the whole front end, and
/// [`oag_title::ArchiveCandidates::base_only`] is what the loader report says
/// it lacks. [`EXTRA_CANDIDATES`] names `data00` too; the asset layer mounts
/// it once, in the role that came first. `docs/formats/omega-status.md`,
/// "The base package alone".
///
/// **Carries no circuit.** A circuit is in a base archive (`data02`) with
/// its `.EnvSettings` repacked in the patch's `data08`, so [`EXTRA_CANDIDATES`]
/// puts the patch's other archives ahead of the base - the closest this
/// crate's role slots come to a real overlay.
const DATA_CANDIDATES: &[(&str, Platform)] = &[
    (archives::DATA09, Platform::Ps4),
    (archives::DATA00, Platform::Ps4),
];

/// What the base package lacks, said once per load when `data09` is absent.
/// `docs/formats/omega-status.md`, "The base package alone", has the census;
/// "(not mounted)" is the phrase `oag_raceplay::loader_log` warns on.
const BASE_ONLY: &str = "base package alone, the day-one patch (not mounted): an older \
    front end (its menu backdrop authors no far plane and is cut off in the distance), \
    older circuit preview poses, track environments and sound banks; no VR craft, no Zone \
    or Detonator livery for Tigron and VanUber, and one song fewer";

/// The other archives, all mounted, searched after [`DATA_CANDIDATES`]:
/// the patch's `data08`, `data07` and `data05` first, then the base package.
///
/// **Patch ahead of base, and that is chosen, not measured** - no PS4 was
/// watched mounting these. What *is* measured is that the choice matters:
/// 10,921 of the 27,077 distinct paths across the nine archives are named by
/// more than one (the patch repacks most of the base), and where the copies
/// differ the patch's is the newer one - 29 of 40 sampled race-relevant
/// collisions (`.EnvSettings`, `.vex`, `.col`, `.final.rcsmodel`,
/// `handlingstats.xml`) differ, every `.EnvSettings` among them is the base's
/// ~4.8 KB against the patch's ~5.6 KB. A base-first order would serve the
/// older copy of every one of those, so the patch goes first, highest number
/// first, the way [`DATA_CANDIDATES`] already puts `data09` ahead of all of
/// them. Order among the three patch archives is unmeasured too.
///
/// **What this order does not change, checked 2026-09-29:** every front-end XML
/// this crate reads is served by `data09` before any of these (see
/// `crates/omega/tests/omega_title_ground_truth.rs`), and the images the boot
/// samples come from these eight archives - so the boot's `image` report was
/// diffed before and after this order on both the short-read and the
/// corrected extraction and is line-for-line identical (14 and 11 lines). What
/// it does change is which copy of a `.EnvSettings` a race reads, and the
/// patch's copy carries no HDR/bloom block the reader recognises where the
/// base's does, so the read bloom chain is off in a race; which copy the
/// game itself reads is the thing nobody has observed.
const EXTRA_CANDIDATES: &[(&str, Platform)] = &[
    (archives::DATA08, Platform::Ps4),
    (archives::DATA07, Platform::Ps4),
    (archives::DATA05, Platform::Ps4),
    (archives::DATA00, Platform::Ps4),
    (archives::DATA01, Platform::Ps4),
    (archives::DATA02, Platform::Ps4),
    (archives::DATA03, Platform::Ps4),
    (archives::DATA04, Platform::Ps4),
];

/// Opens whichever archives `source` carries, as Wipeout: Omega Collection.
///
/// # Errors
///
/// Propagates [`Archives::open`].
pub fn open(source: &str) -> Result<Archives> {
    Archives::open(source, TITLE)
}

/// 2048's pad sets, with the speed pads kept in a free Eliminator: Omega's flag writer
/// (`0x013e3550`) leaves them on where no event object is held
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md`, "The speed pads").
const OMEGA_PAD_SETS: oag_title::weapon_pad::WeaponPadSets = oag_title::weapon_pad::WeaponPadSets {
    eliminator_speed_pads: true,
    ..oag_title::weapon_pad::WeaponPadSets::LINEAGE
};

#[cfg(test)]
mod tests;
