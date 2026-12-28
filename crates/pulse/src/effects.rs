//! What Wipeout Pulse throws and draws in a race, as the `oag_title` tables the
//! raceplay loader reads instead of comparing a title's name (ADR-0058).
//!
//! Every entry is **Measured** on the PSP executable and cites its page, but Detonator's
//! (a mode Pulse does not ship), which are chosen. The PS2
//! port's own paths are unread, and the PSP is the reference this engine
//! implements, so where an entry applies to a PS2 disc too it is the PSP's law
//! carried over, which the [`LOOKS`] platform lists make explicit.

use oag_title::{
    Burst, EffectSpec, Effects, Looks, MenuHullDepth, Origin, ParticlePool, Platform, Platforms,
    Rule, ShieldPalette, ShieldPalettes, Trigger, engine_effects,
};

/// `Ship_PlayAbsorbFeedback` (`0x08840640`): the effect once per `Ship
/// Collision Fx` node, up to ten, node `i` delayed `i * 0.1` s
/// (`DAT_08abf564`). Pulse, PSP and PS2 alike - the PS2's own absorb path is
/// unread.
pub const ABSORB_BURST: Burst = Burst::Sequential {
    cap: 10,
    stagger: 0.1,
};

/// Pulse's tables: the engine's own names, and the four triggers a title
/// answers for itself. Measured; pages cited per entry.
pub const EFFECTS: &Effects = &{
    let mut effects = BASE_EFFECTS;
    // `ParticleSystem_UpdateParticles` (`0x088f635c`) steps the baked size one segment per
    // update, read live on PPSSPP; the PS2 takes the PSP's law
    // (`docs/ghidra/functions/psp-pulse-usa/particle-channels.md`).
    effects.stepped_size = Some(Origin::Measured);
    // `ParticleManager_Construct` (`0x088f2f74`): 64 blocks of 32, shared by every effect, and
    // a particle with no block is not emitted; the PS2 takes the PSP's pool
    // (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`, "The other titles").
    effects.particle_pool = Some(ParticlePool {
        particles: 64 * 32,
        origin: Origin::Measured,
    });
    effects
};

const BASE_EFFECTS: Effects = Effects::engine(Origin::Measured)
    // Names the shared engine table carries from HD and 2048 that no Pulse
    // archive holds and no Pulse executable requests - the by-design absence is
    // proven in `docs/formats/pulse-absent-effects.md`.
    .without(Trigger::PlasmaLightningExpand)
    .without(Trigger::PlasmaLightningCollapse)
    .without(Trigger::TrailHitship)
    .without(Trigger::TrailHitshipRed)
    .without(Trigger::LeachbeamAbsorb)
    .without(Trigger::MagstripSparks)
    .without(Trigger::MagstripZone)
    // The PS2 disc ships `WO_SHIP_ENGINEFLARE.POB` and nothing plays it: the
    // executable names every `Data\Psys` effect it loads in one path list and this
    // one is not in it (no name, no `0x0afe819a` hash), and GS dumps of the player's
    // nozzle at rest and after four seconds of thrust hold one 128x64 flare quad per
    // craft and no particle batch. The flare both pressings draw is the procedural
    // quad `oag_fx::exhaust` builds from the locator; `engine-trail.md`, "The engine
    // flare is one quad".
    .without(Trigger::EngineFlare)
    // `Ship_Damage` (`0x088439ac`) weapon branch; `docs/ghidra/functions/psp-pulse-usa/shield.md`.
    // The names are `WO_SHIP_COLL_SPARK_DAMAGE` and the LeachBeam variant.
    .with(
        Trigger::HitSpark,
        EffectSpec::new(engine_effects::COLLISION_SPARK_EFFECT, Origin::Measured),
    )
    .with(
        Trigger::LeachHitSpark,
        EffectSpec::new(engine_effects::LEACHBEAM_HIT_SPARK_EFFECT, Origin::Measured),
    )
    // `docs/ghidra/functions/psp-pulse-usa/shield.md`.
    .with(
        Trigger::ShieldAbsorb,
        EffectSpec::new(engine_effects::ABSORB_EFFECT, Origin::Measured).with_burst(ABSORB_BURST),
    )
    // `Ship_SetState` case 5, read live on PPSSPP 2026-10-01;
    // `docs/ghidra/functions/psp-pulse-usa/screen-flash-callers.md`.
    .with(
        Trigger::WreckNode,
        EffectSpec::new(engine_effects::FXNODE_EXPLO_EFFECT, Origin::Measured),
    )
    .with(
        Trigger::WreckSparks,
        EffectSpec::new(engine_effects::DEATH_SPARKS_EFFECT, Origin::Measured),
    )
    .with(
        Trigger::WreckExplosion,
        EffectSpec::new(engine_effects::EXPLOSION_EFFECT, Origin::Measured),
    )
    // Detonator, which Pulse ships no effect of its own for: its nearest
    // (`docs/gameplay/detonator-pulse.md`). A mine and a bomb go up as the Mine
    // does, the cannon's round sparks as the Cannon's, and the EMP draws the Repulsor's wave.
    .with(
        Trigger::DetonatorMineExploDead,
        EffectSpec::new(engine_effects::MINE_EXPLO_EFFECT, Origin::Chosen),
    )
    .with(
        Trigger::DetonatorMineExplo,
        EffectSpec::new(engine_effects::MINE_EXPLO_EFFECT, Origin::Chosen),
    )
    .with(
        Trigger::DetonatorBombExplo,
        EffectSpec::new(engine_effects::MINE_EXPLO_EFFECT, Origin::Chosen),
    )
    .with(
        Trigger::DetonatorCannonSparks,
        EffectSpec::new(engine_effects::CANNON_SPARKS_EFFECT, Origin::Chosen),
    )
    .with(
        Trigger::DetonatorEmp,
        EffectSpec::new(engine_effects::REPULSER_EFFECT, Origin::Chosen),
    );

const PSP: Platforms = Platforms::Only(&[Platform::Psp]);

/// Pulse's race looks.
pub const LOOKS: &Looks = &Looks {
    // `HullOverlay_DrawAbsorb`; `cannon-quake-leachbeam.md`, "the hull overlay pair".
    hull_overlay: Rule {
        on: Platforms::Any,
        origin: Origin::Measured,
    },
    // The hull's extra pass; `docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`.
    hull_shine: Rule {
        on: Platforms::Any,
        origin: Origin::Measured,
    },
    // `Ship_SetState` case 5's `shipwreck.vex` swap, measured on the PSP; the
    // PS2 disc ships the same file per team and its port is unread, so the
    // PSP's law is carried over (PS2 skins it from the preceding entry).
    hull_wreck: Rule {
        on: Platforms::Any,
        origin: Origin::Measured,
    },
    absorb_shell: Rule::UNREAD,
    // The same pass on `Team Selection`'s `ship_FE.vex`: a recorded GE list of the PSP screen
    // carries its six `TEXMAPMODE` 2 PRIMs; the PS2's screen is unrecorded and a PCSX2 frame of
    // it shows no gloss; `docs/ui/selection-screens.md`, "The craft's glass and gloss".
    menu_hull_shine: Rule {
        on: Platforms::Only(&[Platform::Psp]),
        origin: Origin::Measured,
    },
    // The same GE list draws the craft with `ZSCALE` -240 and `ZCENTER` 65241, 480 of the 65,536
    // depth steps, in an order that adds a batch's ordinary pass onto another's at an equal step;
    // `docs/ui/selection-screens.md`, "Where the glints come from".
    menu_hull_depth: MenuHullDepth {
        rule: Rule {
            on: Platforms::Only(&[Platform::Psp]),
            origin: Origin::Measured,
        },
        scale: -240,
        centre: 65241,
    },
    // `Mine_PoseNode` and `Bomb_Init`; `docs/ghidra/functions/psp-pulse-usa/mine.md`.
    laid_pose: Rule {
        on: Platforms::Any,
        origin: Origin::Measured,
    },
    // The original's press lays at the rear anchor here too; measured, not wired
    // (`docs/ghidra/functions/psp-pulse-usa/mine.md`, "A real press lays at the rear anchor").
    laid_from_rear: Rule::UNREAD,
    laid_mines_outlive_the_last: Rule::UNREAD,
    laid_mine_spins_upright: Rule::UNREAD,
    laid_pose_scaled: Rule {
        on: Platforms::Any,
        origin: Origin::Measured,
    },
    // The circuit's chrome-map pass, `oag_render::shine::build_track`, each batch's ordinary
    // pass weighted by its own texture's alpha when it carries the weight bit: a recorded
    // Pulse PSP GE list draws those ordinary passes with BLENDMODE `0x2a`, as Pure's
    // (`docs/ghidra/functions/psp-pulse-usa/circuit-shine.md`).
    track_shine: Rule {
        on: PSP,
        origin: Origin::Measured,
    },
    track_shine_weighted: Rule {
        on: PSP,
        origin: Origin::Measured,
    },
    // The caustic pass: the PSP draws it on Vostok Reef. The PS2 ships the same code behind a
    // switch that is off and no frame draws it (`caustic-pass.md`, "The PS2 never draws it").
    track_caustic: Rule {
        on: PSP,
        origin: Origin::Measured,
    },
    // GE lights, glow mask, quake: `scene-light.md`, `docs/rendering/glow-mask.md`.
    measured_draws: Rule {
        on: PSP,
        origin: Origin::Measured,
    },
    // The launch boost, watched on PPSSPP: `docs/physics/launch-boost.md`. The PS2 disc authors
    // the same `<StartBoost>` and its law is carried over, unmeasured there.
    start_boost: Rule {
        on: PSP,
        origin: Origin::Measured,
    },
    start_boost_carried: Rule {
        on: Platforms::Only(&[Platform::Ps2]),
        origin: Origin::InheritedFrom("Wipeout Pulse (PSP)"),
    },
    // The stencil-stamped mask and the bloom over it: `docs/rendering/glow-mask.md`,
    // `docs/ghidra/functions/psp-pulse-usa/bloom.md`.
    psp_glow_mask: Rule {
        on: PSP,
        origin: Origin::Measured,
    },
    // Pulse's composite sits at queue key `0x70`, after every HUD widget
    // (`bloom.md`, "The bloom draws over the HUD").
    bloom_under_hud: Rule::UNREAD,
    // `ParticleSystem_EmitLine`/`EmitSphere`, `DrawStreak` and the frame advance, read
    // on the PSP. The PS2 ships the same `.pob` files (`docs/formats/pob.md`), so the
    // PSP's law is carried over, unmeasured on the PS2.
    particle_laws: Rule {
        on: Platforms::Only(&[Platform::Psp, Platform::Ps2]),
        origin: Origin::Measured,
    },
    // The CPU's near tests read on the PSP and the GE's drop replayed on PPSSPP
    // (`particle-system.md`, "Near the eye"). The PS2 builds and rasterises its particles on
    // other hardware, unread; the PSP's law is carried over, unmeasured there.
    psp_particle_clip: Rule {
        on: Platforms::Only(&[Platform::Psp, Platform::Ps2]),
        origin: Origin::Measured,
    },
    // Measured off GS dumps of the original on PCSX2: `docs/rendering/ps2-bloom.md`.
    ps2_glow_mask: Rule {
        on: Platforms::Only(&[Platform::Ps2]),
        origin: Origin::Measured,
    },
    // The PS2 trail draw `0x001f0a08`, read statically and on a GS dump of the original on
    // PCSX2: `docs/ghidra/functions/ps2-pulse-eu/engine-trail.md`.
    ps2_trail: Rule {
        on: Platforms::Only(&[Platform::Ps2]),
        origin: Origin::Measured,
    },
    // `PsysNode_Init` and the destroy camera, read on the PSP
    // (`placed-particle-systems.md`); the PS2 circuits author the same nodes, so
    // the PSP's law is carried over.
    circuit_effects: Rule {
        on: Platforms::Only(&[Platform::Psp, Platform::Ps2]),
        origin: Origin::Measured,
    },
    // `Weather_Update` and the mist, read on the PSP (`weather.md`); the PS2
    // circuits author the same element, so the PSP's law is carried over.
    circuit_weather: Rule {
        on: Platforms::Only(&[Platform::Psp, Platform::Ps2]),
        origin: Origin::Measured,
    },
    // `Quake_UpdateSpan`, measured on PPSSPP (`cannon-quake-leachbeam.md`). The PS2
    // circuits author the same table (parameters in a pool, `oag_vex::quake`), so
    // the PSP's law is carried over, unmeasured on the PS2.
    road_ripple: Rule {
        on: Platforms::Only(&[Platform::Psp, Platform::Ps2]),
        origin: Origin::Measured,
    },
    // `SceneLight_BuildLightingList` and `Craft_ApplyHullLightScale`, read and
    // matched live on the PSP (`scene-light.md`) and recovered on the PS2
    // (`FUN_0013f250` + `FUN_001dd260` + VU1 `0x34f0..0x3718`,
    // `ps2-pulse-eu/hull-lights.md`).
    hull_lights: Rule {
        on: Platforms::Only(&[Platform::Psp, Platform::Ps2]),
        origin: Origin::Measured,
    },
    // `SceneLight_Rebuild` writes the colour `SceneLight_BuildLightingList` returns
    // into the material list the extra pass replays, read and matched to the unit on
    // a recorded GE list (`mesh-draw.md`, "The extra pass's colour is the light the
    // hull stands in"). The PS2 inherits the PSP's law, unmeasured there.
    hull_shine_lit: Rule {
        on: Platforms::Only(&[Platform::Psp, Platform::Ps2]),
        origin: Origin::Measured,
    },
    // Pulse has no sun flare: `lensflare` (`0x3de`) is in its name table, zero nodes
    // and zero strings (`docs/rendering/lens-flare.md`, "Cross-title").
    lens_flare: Rule::UNREAD,
    // `docs/ghidra/functions/psp-pulse-usa/shield-pickup.md`; the PS2 tint is
    // measured on PCSX2 (`oag_fx::shield::PS2_PULSE_PALETTE`).
    shield_palette: ShieldPalettes {
        ps2: ShieldPalette::Ps2Pulse,
        elsewhere: ShieldPalette::Pulse,
        origin: Origin::Measured,
    },
    // The opt-in HD-style shield, `graphics.own_shield`: `docs/rendering/own-shield.md`.
    own_shield: Rule {
        on: Platforms::Any,
        origin: Origin::Chosen,
    },
    // `camera.md`, "What each title does with the lift".
    sinking_chase_camera: Rule {
        on: Platforms::Any,
        origin: Origin::Measured,
    },
    // Both builds carry the same five constants: `camera.md`, "The tilt is applied twice".
    cockpit_aim_bob: Rule {
        on: Platforms::Any,
        origin: Origin::Measured,
    },
    // Pulse PS2 inverts the basis properly: `camera.md`, "The tilt is applied twice".
    cockpit_up_through_transpose: Rule {
        on: Platforms::Only(&[oag_title::Platform::Psp]),
        origin: Origin::Measured,
    },
    // Pulse shows its picker; this build waits at it too.
    skips_language_picker: Rule::UNREAD,
    // Pulse lights on the GE; no fragment-program output scale exists there.
    lit_output_halved: Rule::UNREAD,
    spot_lamps: Rule::UNREAD,
    // The GE selects the level by its slope law (`oag_mesh_render::mesh_render::PSP_TEXLOD_SLOPE`), not a bias.
    material_lod_bias: Rule::UNREAD,
    every_texture_lod_bias: Rule::UNREAD,
    material_render_state: Rule::UNREAD,
    // `Mesh_SetBatchDrawState` enables `GU_CULL_FACE` when `pass_mask & 0x20` is clear
    // (`docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`, "The plume is two-sided"), and a
    // Moa Therma frame at a matched pose draws one ornament where two-sided draws two
    // (`docs/rendering/batch-cull.md`).
    batch_back_face_cull: Rule {
        on: PSP,
        origin: Origin::Measured,
    },
    // The PS2 disc authors the same batch word; the PSP's law is carried over, unmeasured there.
    batch_back_face_cull_carried: Rule {
        on: Platforms::Only(&[Platform::Ps2]),
        origin: Origin::InheritedFrom("Wipeout Pulse (PSP)"),
    },
    // Two circuits author shadow hulls of their own (`docs/rendering/shadows.md`, "A circuit's own
    // shadows"); not drawn here.
    circuit_shadow_hulls: Rule::UNREAD,
    blends_encoded: Rule::UNREAD,
    shield_shell_lit: Rule::UNREAD,
    texels_srgb: Rule::UNREAD,
    final_composite_half_texel: Rule::UNREAD,
    screen_space_target: Rule::UNREAD,
    glass_sky_only_above_water: Rule::UNREAD,
    // Pulse ends its frame in its own bloom (`oag_post::bloom`), not the `wo_*` chain.
    wo_composite: Rule::UNREAD,
    sky_brightness: Rule::UNREAD,
    reduced_bloom: false,
    // Ours: this title ships no 3D. HD 02.51's race pair carried over by the chase camera's
    // distance (`docs/rendering/stereo.md`, "Pulse and Pure").
    stereo: Some(oag_title::StereoLaw {
        race: oag_title::EyeBase {
            a: 0.1536,
            b: 0.5625,
        },
        backdrop: None,
        // `b` is HD's front-end backdrop's; `a` puts zero parallax at 0.32 of the craft's
        // authored distance, as the race pair does (`docs/rendering/stereo.md`, "The
        // ship-select craft").
        craft: Some(oag_title::EyeBase { a: 0.0668, b: 0.2 }),
        movies: &crate::movies::DEPTHS,
        // The page that arrives starts short of the movie (`docs/rendering/stereo.md`, "A page
        // change").
        page_change: Some(0.03),
        origin: Origin::Chosen,
    }),
};
