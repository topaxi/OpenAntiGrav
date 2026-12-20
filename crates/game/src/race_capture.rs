//! The headless capture path: advance a race a fixed number of ticks, draw one
//! frame without a window, and write it out.
//!
//! Lives in the composition root, not `oag_raceplay`: it drives the front end's overlays
//! (scoreboard, HUD, countdown, track panel), which draw through `crate::render::Renderer`.

use anyhow::{Context, Result};
use log::warn;
use oag_gameplay::ControlScheme;
use oag_mesh::mesh_render::Anisotropy;
use oag_raceplay::*;
mod accumulate;
mod bench;
pub mod describe;
pub mod gpu;
mod overlays;
mod picture;
pub mod pose_flaps;
pub mod pose_hold;
pub mod pose_lean;
mod probe;
mod race_bench;

/// Whether this run is a whole-race render benchmark (`race_bench`).
pub(crate) fn is_render_bench() -> bool {
    race_bench::requested().is_some()
}
mod shot;
pub mod spectrum;
pub mod tick;
use tick::advance_one_tick;

/// Where window `window`'s picture goes: `path` itself for a race that is not windowed, and
/// `path` with `-window<N>` before its extension (`shot.png` -> `shot-window2.png`) for the
/// window `N`, counting window 1 as 1.
fn window_path(path: &std::path::Path, window: Option<usize>) -> std::path::PathBuf {
    let Some(slot) = window else {
        return path.to_path_buf();
    };
    let stem = path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let name = match path.extension() {
        Some(extension) => format!("{stem}-window{}.{}", slot + 1, extension.to_string_lossy()),
        None => format!("{stem}-window{}", slot + 1),
    };
    path.with_file_name(name)
}

/// What a headless capture should do before it draws.
#[derive(Debug, Clone)]
pub struct CaptureOptions {
    /// What the screenshot's text and `--from-png` need beyond the race.
    pub shot: crate::shot_meta::Context,
    /// The device the load streamed its textures through; `None` opens one.
    pub gpu: Option<gpu::CaptureGpu>,
    /// Where to write the PNG.
    pub path: std::path::PathBuf,
    /// Ticks to advance the simulation first.
    pub ticks: u32,
    /// Buttons held on every one of those ticks.
    pub held: u32,
    /// Drive the run from a committed `.inputs` script instead of `held`/`pressed` - the same
    /// file `scripts/psp-trace.py --script` feeds the emulator, so one authored input
    /// produces both sides of a visual comparison. Ticks past the end coast released.
    pub input_script: Option<oag_trace::script::Script>,
    /// Fly the player's craft with an opponent's driver. `--autopilot`.
    ///
    /// **The only way a capture can reach a finished race**, so the only way `--screenshot`
    /// shows the results table: `--hold cross` drives into the first wall. See
    /// [`RaceSim::set_autopilot`](oag_raceplay::RaceSim::set_autopilot), a verification aid.
    pub autopilot: bool,
    /// `--demo`: nobody is in the race ([`Race::fly_as_demo`]).
    pub demo: bool,
    /// `--wallpaper`: a demo nobody can press a button in, so its screen is not drawn.
    pub wallpaper: bool,
    /// `--pilot-assist`: the player's Pilot Assist ([`RaceSim::set_pilot_assist`]).
    pub pilot_assist: oag_physics::pilot_assist::Level,
    /// `--autopilot-pilot`: a named pilot, not the baseline. See [`RaceSim::set_autopilot_pilot`].
    pub autopilot_pilot: Option<oag_ai::Pilot>,
    /// `--autopilot-skill`: a stated AI skill. See [`RaceSim::set_autopilot_tuning`].
    pub autopilot_skill: Option<oag_ai::Difficulty>,
    /// `--ai`. See [`crate::ai_choice`].
    pub ai_choice: crate::ai_choice::AiChoice,
    /// `--players`: how many split-screen views. See [`crate::split_screen`].
    pub players: u8,
    /// `--windows` / `--window-seats`: the people dealt across windows, each cut up inside its
    /// own, and the capture writes one PNG per window. Empty is one picture, `players` views.
    /// See [`crate::split_screen::apply_windows`].
    pub window_layout: Vec<crate::split_screen::WindowSeats>,
    /// `--split-cut`: which way two views are cut.
    pub cut: oag_render::viewport::Cut,
    /// `--force-shake TICK:SEVERITY`: arm the camera shake as a wall hit would.
    /// See [`Race::force_shake`].
    pub force_shake: Option<(u32, f32)>,
    /// `--force-boost-kick TICK:OPEN`: open the boost's field-of-view kick
    /// with no boost. See [`Race::force_boost_kick`].
    pub force_boost_kick: Option<(u32, f32)>,
    /// Play this many ticks of the pre-race flyby first, held to the grid's first
    /// tick. See `race::intro_camera`.
    pub intro_ticks: u32,
    /// Where the flyby's voice-over is read from. See [`crate::sound::prepare_intro_voice`].
    pub music_discs: oag_sound::MusicDiscs,
    /// `--force-wreck TICK:SLOT`: that craft is destroyed at the end of that
    /// tick. See [`RaceSim::force_destroy`].
    pub force_wreck: Option<(u32, usize)>,
    /// `--force-hit TICK:SLOT`: see [`Race::force_weapon_hit`].
    pub force_hit: Option<(u32, usize)>,
    /// `--force-detonator-score TICK:SCORE`: the Detonator score is set at the end of a tick.
    pub force_detonator_score: Option<(u32, i32)>,
    /// `--force-wall-slide TICK:SLOT`: see [`RaceSim::force_wall_slide`].
    pub force_wall_slide: Option<(u32, usize)>,
    /// `--force-leach-lock TICK:TARGET`: see [`RaceSim::force_leach_lock`].
    pub force_leach_lock: Option<(u32, usize)>,
    /// `--leach-path FILE`, parsed: see [`Race::force_leach_path`].
    pub leach_path: Option<Vec<oag_core::math::Vec3>>,
    /// `--force-shot-at TICK:X,Y,Z`: see [`RaceSim::force_shot_at`].
    pub force_shot_at: Option<(u32, oag_core::math::Vec3)>,
    /// `--force-bomb-trip TICK:SLOT`: see [`RaceSim::force_bomb_trip`].
    pub force_bomb_trip: Option<(u32, usize)>,
    /// `--force-missile-hit TICK:SLOT`.
    pub force_missile_hit: Option<(u32, usize)>,
    /// `--force-rocket-hit TICK:SLOT`.
    pub force_rocket_hit: Option<(u32, usize)>,
    /// `--force-rocket-hit-velocity`: the struck craft's velocity at that hit.
    pub force_rocket_hit_velocity: Option<oag_core::math::Vec3>,
    /// `--force-rocket-hit-at`, each wave.
    pub force_rocket_hit_at: Vec<tick::ForcedRocketHit>,
    /// `--force-quake TICK:SLOT`: see [`SimRace::force_quake`].
    pub force_quake: Option<(u32, usize)>,
    /// `--force-remote-correction`: see [`oag_raceplay::correction::Scene`].
    pub remote_correction: Option<oag_raceplay::correction::Scene>,
    /// `--connect`: the race is a server's, stepped through
    /// [`crate::net_play::NetPlay`] on the wall clock. See [`crate::net_play`].
    pub net: Option<std::rc::Rc<crate::net_play::NetPlay>>,
    /// Draw the network block of the `Dev` performance overlay into a `--connect` capture, and the
    /// simulation mods block into a modded one (`--overlay`, or `[graphics] perf_overlay = "dev"`).
    /// A capture has no frame loop, so no other part of that overlay exists here.
    pub net_overlay: bool,
    /// `--no-weapon-lights`.
    pub no_weapon_lights: bool,
    /// `--stage-seed SEED`.
    pub stage_seed: Option<u64>,
    /// Every `--force-shield TICK:PERCENT`: the player's shield, as a
    /// percentage of its maximum, written at the end of that tick.
    pub force_shield: Vec<(u32, f32)>,
    /// `--force-medal` and `--campaign-cell`: the HUD's medal lines. See [`tick::Medals`].
    pub medals: tick::Medals,
    /// Which control scheme maps the buttons. `[controls] scheme`.
    ///
    /// Here rather than left at the default because the novice sideshift is a
    /// *gesture*, and a headless run is the only way to exercise one without a
    /// window: `--scheme novice --hold cross,l --press left` is the flick.
    pub scheme: ControlScheme,
    /// Buttons pressed and released on alternating ticks, for gestures that read
    /// an edge rather than a level.
    ///
    /// The same convention the front-end capture uses, so `--press` means one thing across the
    /// whole tool. A tap every other tick is well inside the veteran sideshift's `0.25 s` window,
    /// which makes `--press l` a double-tap generator.
    pub pressed: u32,
    /// Image size.
    pub size: (u32, u32),
    /// Print a telemetry line every this many ticks. Zero prints none.
    pub log_every: u32,
    /// Keep the player's pickup slot topped up with this weapon.
    ///
    /// **A debug affordance for captures, and the reason it exists is worth
    /// keeping.** A weapon is only visible once something fires it, and a capture holds the
    /// throttle without steering, so it never crosses a `Weapon Pad` and never receives a pickup.
    /// Every visual change to a projectile was therefore unverifiable from a screenshot - two
    /// rocket changes shipped blind before this existed, and one was wrong: three pieces of track
    /// scenery were read as a fanned volley. See [`Race::rocket_model_matrices`].
    ///
    /// Written **outside** [`Race::tick`], only when the slot is already empty,
    /// so firing still spends it and nothing here reaches a determinism hash.
    pub give: Option<oag_tables::weapons::Weapon>,
    /// `--give-once`: hand [`Self::give`] over at tick 0 only.
    pub give_once: bool,
    /// The shape to draw at inside the frame, leaving bars.
    ///
    /// A capture is a picture of a window, so it letterboxes the way a window
    /// does. At the default `--size`, which is the PSP's own shape, every value
    /// of this fills the frame and nothing changes.
    pub aspect: oag_display::display::Aspect,
    /// Anisotropic filtering level for the track and ship textures.
    pub anisotropy: Anisotropy,
    /// Which adapter to draw with, for the same reason `aspect` and `fov` are
    /// here: a capture is only evidence about what a player sees if it was
    /// drawn on the device they see it on. A driver is exactly the kind of
    /// thing a rendering difference gets blamed on, so a capture that quietly
    /// used a different one would be the wrong picture to argue from.
    ///
    /// There is no surface here, so an adapter that could not present is still
    /// eligible - which is the one way this list can be wider than the menu's.
    pub renderer: oag_display::display::Renderer,
    /// The field-of-view setting, for the same reason `aspect` is here: a
    /// capture should frame what a player at these settings would have seen.
    pub fov: oag_display::display::Fov,
    /// Whether the view frustum culls before the frame is drawn.
    ///
    /// Honoured rather than forced off, so that the screenshot comparison this
    /// project already claims for `[graphics] frustum_culling` can actually be
    /// run from a capture, and so a report of geometry going missing can be
    /// attributed to a tier rather than guessed at.
    pub frustum_culling: bool,
    /// Whether the authored PVS culls before the frame is drawn.
    ///
    /// Here, and honoured, so that `--screenshot` with `[graphics] pvs_culling`
    /// on and off produces two images to compare. **That comparison is the only
    /// way to show the association rule in `oag_render::pvs` places geometry in
    /// the right sections rather than merely in some section**, and it is the
    /// bar that setting has to clear before it can default on - the same one
    /// frustum culling passed. Frustum culling stays off in a capture either
    /// way, so the two images differ by this tier alone.
    pub pvs_culling: bool,
    /// Pins the animation clock, in seconds, instead of deriving it from the tick.
    ///
    /// `None` in a race, and set by `--anim-seconds`. Two captures at two times
    /// are how an animated surface is shown to move at all headlessly, and a
    /// comparison against a still of the original wants our phase matched to
    /// theirs rather than left where the tick put it. The tick already makes a
    /// capture reproducible; this makes it *aimable*.
    pub anim_seconds: Option<f32>,
    /// How strong the boost's field-of-view kick is. Honoured for a sharper
    /// version of the same reason: the effect is **authored**, so a capture meant
    /// to be compared against the running original wants it at
    /// [`oag_display::display::BoostFovKick::OFF`], and that comparison is the only
    /// way anyone will find out whether the original has something like it.
    pub boost_fov_kick: oag_display::display::BoostFovKick,
    /// Which of the three perspectives to render from.
    ///
    /// Honoured because a headless capture is the **only** way to get a frame of
    /// the cockpit view without a window, and therefore the only way anyone
    /// checks it: `--camera-view internal --screenshot`. `[graphics] camera_view`.
    pub camera_view: oag_display::display::CameraView,
    /// Hold the look-back button through the capture. `--look-back`.
    pub look_back: bool,
    /// How many samples the rasterizer takes. Honoured for the same reason
    /// the two culling tiers are: a capture is how `msaa` gets compared
    /// against itself off and against the running original.
    pub msaa: oag_display::display::Msaa,
    /// Offset the camera by a sub-pixel each frame. `--camera-jitter`.
    ///
    /// Honoured here because a capture is the only way to *see* that jitter is
    /// live at all: two `--screenshot` runs differing only by this flag differ
    /// by well under a pixel, which is invisible in a window and obvious in a
    /// byte diff. The phase is [`Scene`]'s own frame counter, which starts at
    /// zero and advances on every `Scene::render` - **including the primer
    /// render above and each `OAG_RENDER_BENCH` iteration**, so it is a
    /// function of the whole invocation rather than of the tick count alone.
    /// The same command is reproducible; the same tick count reached a
    /// different way is not necessarily the same phase. See
    /// [`oag_post::jitter`].
    pub camera_jitter: bool,
    /// `--draw-alpha`: how far between the last two ticks the captured frame
    /// is drawn, `1.0` the tick itself. See `oag_raceplay::between_ticks`.
    pub draw_alpha: f32,
    /// Force the exhaust into the state it holds this many seconds after a
    /// speed pad entry, at saturated intensity, before the frame is drawn.
    ///
    /// `--pose-boost`. A posed capture (`--pose-from --ticks 0`) never crosses
    /// a pad, so this is the only way a frame comparison can see the boost
    /// visuals at a chosen age. The state is reached by replaying
    /// [`Exhaust::advance`] rather than by poking fields, so what is captured
    /// is the same trajectory a real crossing produces.
    pub pose_boost: Option<f32>,
    /// With [`Self::pose_boost`]: the intensity at the entry tick, instead of a
    /// saturated ramp. `--pose-intensity`.
    ///
    /// See [`Race::force_boost_state`] for why a saturated default is the wrong
    /// one to compare a teleported capture against.
    pub pose_intensity: Option<f32>,
    /// With [`Self::pose_boost`]: the speed in units/s to advance the exhaust
    /// at, instead of `120`. `--pose-speed`.
    pub pose_speed: Option<f32>,
    /// `--pose-hold`, `--pose-hold-ticks`: when ship 0 is put back on its start pose. See
    /// [`pose_hold`].
    pub pose_hold: pose_hold::Hold,
    /// `--pose-hold-launch`: the pose ship 0 is held on before it is parked. See
    /// [`pose_hold::Launch`].
    pub pose_launch: Option<pose_hold::Launch>,
    /// `--pose-lean`: ship 0's drawn lean and roll phase as the pose's trace row recorded them, put on
    /// after the ticks. See [`pose_lean`].
    pub pose_lean: Option<pose_lean::PoseLean>,
    /// `--pose-flaps`: ship 0's air brake levels from the pose's trace row, after the ticks. See [`pose_flaps`].
    pub pose_flaps: Option<pose_flaps::PoseFlaps>,
    /// `--no-grid-flaps`, or a posed capture (`--pose-from`, `--field-from`, `--pose`), which stands
    /// for a craft off the grid: the grid state does not force the flaps out. See
    /// [`oag_raceplay::Race::stow_grid_flaps`].
    pub stow_grid_flaps: bool,
    /// A posed capture that runs no tick stands for a moment mid-race, so every craft's engine
    /// glow is on: see [`oag_raceplay::Race::light_engine_glows`].
    pub light_engine_glows: bool,
    /// `--field-from`'s `steer_lean` / `roll_phase` columns: the opponents' drawn lean and roll phase
    /// as the original's RAM held them, slots 1.. in order; `None` for a craft whose row has no columns.
    pub field_lean: Vec<Option<pose_lean::PoseLean>>,
    /// `--field-warmup`: each craft's captured velocity, slot order, the player first. The
    /// exhaust of every craft is replayed on a straight path to its pose before the frame
    /// ([`Race::warm_up_field`]).
    pub field_warmup: Option<Vec<oag_core::math::Vec3>>,
    /// `--detonator-mines`: the original's mine positions, laid on ours' nearest survey lanes in place of
    /// the seeded opening layout ([`oag_raceplay::RaceSim::carry_detonator_mines`]).
    pub detonator_mines: Option<Vec<oag_core::math::Vec3>>,
    /// `--detonator-mine-envelopes`: the football's and spikes' envelope and the visualiser's `PitchOffset` of each
    /// `detonator_mines` position, in its order, held as the original read them ([`oag_raceplay::Race::pin_mines`]).
    pub detonator_mine_envelopes: Option<Vec<(f32, f32, f32)>>,
    /// `--detonator-mine-ages`: the age of each `detonator_mines` position's mine, in its order, held as the original
    /// read it ([`oag_raceplay::Race::pin_mines`]).
    pub detonator_mine_ages: Option<Vec<f32>>,
    /// `--detonator-mine-volumes`: the visualiser's `MasterVolume` and `PitchVolume` of each `detonator_mines`
    /// position's mine, in its order, held as the original read them ([`oag_raceplay::Race::pin_mines`]).
    pub detonator_mine_volumes: Option<Vec<(f32, f32)>>,
    /// `--detonator-emp-charge` ([`oag_raceplay::RaceSim::charge_detonator_emp`]).
    pub detonator_emp_charge: Option<u32>,
    /// `--detonator-gauge-speed` ([`oag_raceplay::Race::pin_ammo_gauge_speed`]).
    pub detonator_gauge_speed: Option<f32>,
    /// `--pose-spark`: contact sparks the original threw before the frame, thrown that long
    /// before it on the warmed field ([`Race::warm_up_contact_sparks`]).
    pub pose_sparks: Vec<oag_raceplay::ContactSeed>,
    /// Capture the frame the way a **window** presents it, rather than the
    /// scene the way it is drawn.
    ///
    /// `None` is the ordinary capture: the scene, straight out of the target it
    /// was drawn into, ungraded, at exactly `size`. That is the right default
    /// for a bug report, and it is deliberately not a picture of a window - see
    /// [`oag_present::upscale`].
    ///
    /// `Some` puts the whole presentation path in the way: the render scale,
    /// the upscaler, the grade and the aspect bars. **This is the only way to
    /// see an upscaler's output at all**, because the ordinary path never
    /// reaches the blit, and it is therefore what a still-frame comparison
    /// between resamplers has to use. It is also, necessarily, an sRGB pipeline
    /// throughout, exactly as a window is.
    pub presented: Option<Presented>,
    /// How hard the frame is smeared along each surface's own motion.
    ///
    /// This one changes the *shape* of the run: every velocity is a delta against
    /// the previous tick, so a one-render capture measures zero everywhere. With it
    /// on, the capture holds the last tick back, renders a **primer** frame at the
    /// tick-before-last pose (discarded; it seeds the previous-transform cache),
    /// runs the final tick, and renders the frame written out. See
    /// `oag_post::motion_blur` and `docs/rendering/motion-blur.md`.
    pub motion_blur: oag_display::display::MotionBlur,
    /// The blur's gather resolution (`--motion-blur-resolution`). See `Scene::set_blur_resolution`.
    pub motion_blur_resolution: oag_display::display::BlurResolution,
    /// The glow to draw (`graphics.bloom`) and where PS2 adds it back (`graphics.glow_offset`).
    pub bloom: oag_display::display::BloomLevel,
    pub glow_offset: oag_display::display::GlowOffset,
    /// `--touch-overlay`: the on-screen racing controls, drawn in this pose.
    pub touch_demo: Option<crate::touch_controls::Demo>,
    /// `[graphics] hud_scale`, which only a raster HUD obeys.
    pub hud_scale: oag_display::display::HudScale,
    /// `[graphics] hud_safe_area`, which only a title with a `Safe Area Setting` obeys.
    pub hud_safe_area: Option<u8>,
    /// `[display] dynamic_hud`, which only a title with a `Dynamic HUD` option obeys.
    pub dynamic_hud: oag_display::display::DynamicHud,
    /// `[display] ghost_ship_visible`, resolved by [`crate::settings::Display::ghost_ship_shown`].
    pub ghost_visible: bool,
    /// Whether the other people's multiplayer tags are drawn
    /// ([`crate::settings::Display::multiplayer_tags_shown`]).
    pub player_tags: bool,
    /// The stored player name, which names seat 1 ([`crate::split_screen::name_first_seat`]).
    pub player: crate::settings::Player,
    /// What casts a shadow in the captured frame: `--shadows`. Unlike [`Self::motion_blur`] it needs
    /// no primer frame, a blob being placed from the tick's own pose.
    pub shadows: oag_display::display::Shadows,
    /// How far authored `LodGroup`s switch out: `[render_profiles.<title>] model_detail`, or `--lod`.
    pub model_detail: oag_mesh::mesh::ModelDetail,
    /// `[render_profiles.<title>] texture_detail`, or `--texture-detail`.
    pub texture_detail: oag_mesh::mesh_render::TextureDetail,
    /// `[render_profiles.<title>] trail_order`, or `--trail-order`.
    pub trail_order: oag_display::display::TrailOrder,
    /// `[render_profiles.<title>] scenery_sort`, or `--scenery-sort`.
    pub scenery_sort: oag_display::display::ScenerySort,
    /// `[render_profiles.<title>] trail_length`, or `--trail-length`.
    pub trail_length: oag_display::display::TrailLength,
    /// `[render_profiles.<title>] weather`, or `--weather`.
    pub weather: oag_display::display::Weather,
    /// Whether the drawn hulls shake, `Race::set_hull_shake`; `--no-hull-shake` turns it off.
    pub hull_shake: bool,
    /// `--hud-text-rows-down`: a comparison switch, `0` in play ([`crate::hud_overlay::Overlay::set_text_rows_down`]).
    pub hud_text_rows_down: u8,
    /// Where the band levels the frame is drawn with come from: the live spectrum, a
    /// fixed ramp (`--zone-spectrum-test`) or levels read off the original
    /// (`--zone-bands`); see [`spectrum::ZoneFeed`].
    pub zone_feed: spectrum::ZoneFeed,
    /// The row [`crate::records::Store`] already held for this circuit/mode/
    /// class before this capture, if any - read by the caller, off the same
    /// `<config dir>/oag/records.toml` a real session would, so a
    /// `--race --screenshot` of the results table shows the same "personal
    /// best" line a player would actually see. `None` on a fresh install with
    /// no such row yet.
    ///
    /// **Read-only, on purpose.** This capture never calls
    /// [`crate::records::save`] - `crate::records`'s own module doc names
    /// exactly two capture sites, `Session::frame`'s finish-transition arm
    /// and `Session::escape`, and a verification aid writing a player's real
    /// save data on every `--screenshot` run would be a third one nobody
    /// asked for.
    pub previous_best: Option<crate::records::Record>,
    /// `--ghost` and `--record-ghost`: a ghost to race and a file for the
    /// run's own best lap. See [`GhostCapture`].
    pub ghost: GhostCapture,
    /// The screen filter the profile names, resolved by the caller through
    /// `crate::screen::Catalogue`, and how much of it shows.
    ///
    /// **Honoured only under [`Self::presented`]**, the same footing the
    /// grade is on: an ordinary capture is the scene as drawn, and a display
    /// simulation baked into a bug report's PNG would be as wrong as a
    /// brightness setting baked into one. Under `--presented` it is the one
    /// way to see what a preset does to a still frame - with last frame's
    /// output black, since there is no last frame here.
    pub screen_filter: Option<oag_post::screen::Preset>,
    pub screen_filter_strength: oag_display::display::FilterStrength,
}

/// [`Presented`] with the scene size worked out.
#[derive(Debug, Clone, Copy)]
struct PresentedState {
    scene_size: (u32, u32),
    presentation: oag_present::upscale::Presentation,
}

/// The settings a `--presented` capture needs that an ordinary one does not.
#[derive(Debug, Clone, Copy)]
pub struct Presented {
    /// What fraction of the aspect rectangle the scene is drawn at.
    pub render_scale: oag_display::display::Scale,
    /// The upscaler, its sharpness, and the grade.
    pub presentation: oag_present::upscale::Presentation,
}

/// Runs a race headless and writes one frame to a PNG.
///
/// Through the same [`Scene`] the window draws, for the same reason
/// [`crate::capture`] goes through the same renderer the front end's window does: a
/// separate capture path would prove nothing about what a player sees.
///
/// `audio` is advanced one step per simulation tick, in the same loop, so a
/// `--dump-audio` capture is as long as the ticks it was given whatever the
/// machine's speed. Writing the WAV is the caller's, not this function's: a
/// capture reached from [`crate::capture::run`] has already accumulated the
/// front end's ticks into the same buffer, and finishing here would truncate
/// the file to the race leg.
///
/// # Errors
///
/// Propagates adapter and device creation, pipeline building, the readback map and the file write.
pub fn capture(
    loaded: Loaded,
    options: &CaptureOptions,
    audio: &mut oag_sound::Audio,
) -> Result<()> {
    oag_assets::load_trace::phase("race start");
    let (width, height) = options.size;
    let title_name = loaded.title.name;
    let mut shot_facts = shot::Facts::of(&loaded, options);
    let Loaded {
        shadows,
        setup,
        view,
        modules,
        mut hud,
        track_panel,
        demo_overlay,
        track_model,
        behind_glass,
        liveries,
        collision_model,
        sky_model,
        pad_model,
        weapon_pad_model,
        billboards,
        rocket_model,
        mine_model,
        bomb_model,
        cannon_model,
        plasma_blast_models,
        bomb_blast_models,
        leach_ball_model,
        shield_cockpit,
        start_art,
        medal_models,
        fog_volumes,
        light,
        circuit_lighting,
        probes,
        authored_fog,
        hd_bloom,
        omega_tonemap,
        wo_composite,
        zone_grade,
        visibility,
        flare,
        leach_beam_texture,
        ribbon_textures,
        noise,
        trail_blend,
        trail_shape,
        cannon_quad_textures,
        clouds,
        ghost_static,
        ripples,
        track_stats,
        title,
        campaign_2048_event,
        early_pipelines,
        ..
    } = loaded;
    let mode = setup.mode;
    let previous = options.previous_best.as_ref();
    let record_target = oag_hud::RecordTarget::new(
        setup.mode,
        &setup.class,
        track_stats.as_ref(),
        previous.and_then(|record| record.best_total_ticks),
        previous.and_then(|record| record.best_lap_ticks),
    );
    // Read before `Race::start` takes `setup`; `difficulty` is `--autopilot-skill`'s fallback.
    let (weapons_on, difficulty) = (setup.weapons_on(), setup.difficulty);
    let mut race = Race::start(setup, view, modules);
    if let Some(seed) = options.stage_seed {
        race.reseed_stage(seed);
    }
    if options.stow_grid_flaps {
        race.stow_grid_flaps();
    }
    if options.light_engine_glows {
        race.light_engine_glows();
    }
    let start_pose = options.pose_hold.start(&race);
    if let Some(launch) = &options.pose_launch {
        launch.arm(&mut race);
    }
    // With a field warm-up and no ticks to run, the player's boost is armed inside the warm-up so it rides the
    // warmed trail; `force_boost_state` would clear that trail for a straight one (`Race::warm_up_field`).
    let warmed_boost = options
        .field_warmup
        .as_ref()
        .and(options.pose_boost)
        .filter(|_| options.ticks == 0);
    if let Some(velocities) = &options.field_warmup {
        let ticks = race.core.sim.field_warm_up_ticks();
        race.warm_up_field(velocities, ticks, warmed_boost);
        race.warm_up_contact_sparks(velocities, &options.pose_sparks);
    }
    if let Some(mines) = &options.detonator_mines {
        let lanes = race.core.sim.carry_detonator_mines(mines);
        race.pin_mines(lanes.iter().enumerate().filter_map(|(at, lane)| {
            let pin = oag_raceplay::MinePin {
                envelope: options
                    .detonator_mine_envelopes
                    .as_ref()
                    .and_then(|envelopes| envelopes.get(at).copied()),
                age: options
                    .detonator_mine_ages
                    .as_ref()
                    .and_then(|ages| ages.get(at).copied()),
                volumes: options
                    .detonator_mine_volumes
                    .as_ref()
                    .and_then(|volumes| volumes.get(at).copied()),
            };
            lane.filter(|_| pin != oag_raceplay::MinePin::default())
                .map(|lane| (lane, pin))
        }));
        let dropped = lanes.iter().filter(|lane| lane.is_none()).count();
        if dropped > 0 {
            warn!(
                "--detonator-mines: {dropped} of {} positions have no survey lane near them",
                mines.len()
            );
        }
    }
    if (options.detonator_emp_charge).is_some_and(|n| !race.core.sim.charge_detonator_emp(n)) {
        warn!("--detonator-emp-charge: this race runs no EMP");
    }
    if let Some(speed) = options.detonator_gauge_speed {
        race.pin_ammo_gauge_speed(speed);
    }
    // A network race's AI and seats are the server's (`oag_net::race::prepare`,
    // applied by `NetPlay::join` below).
    if options.net.is_some() || options.demo {
    } else if options.window_layout.is_empty() {
        crate::split_screen::apply(&mut race, usize::from(options.players), options.cut);
    } else {
        crate::split_screen::apply_windows(&mut race, &options.window_layout);
    }
    // After the people are seated: the driver depends on how many humans race (the original's: one).
    if options.net.is_none() {
        let (_, original) = crate::ai_choice::apply_noting(
            &mut race,
            options.ai_choice,
            crate::ai_choice::Source::Free(difficulty),
        );
        shot_facts.note_ai(original);
    }
    race.set_boost_fov_kick(options.boost_fov_kick);
    race.set_sight_fov(options.fov);
    race.set_model_detail(options.model_detail);
    race.set_texture_detail(options.texture_detail);
    race.set_trail_order(options.trail_order);
    race.set_scenery_sort(options.scenery_sort);
    race.set_trail_length(options.trail_length);
    race.set_weather(options.weather);
    race.set_dynamic_hud(options.dynamic_hud);
    race.set_ghost_visible(options.ghost_visible);
    race.set_player_tags(options.player_tags);
    crate::split_screen::name_first_seat(&mut race, &options.player, &title.profile);
    race.set_hull_shake(options.hull_shake);
    let best_lap = previous.and_then(|r| r.best_lap_ticks);
    race.watch_laps(&hud, best_lap);
    race.set_camera_view(options.camera_view);
    race.set_look_back(options.look_back);
    picture::apply(&mut race, &options.shot, &options.medals);
    race.core.sim.apply_launch(&oag_raceplay::Launch {
        scheme: options.scheme,
        difficulty,
        autopilot: options.autopilot,
        pilot_assist: options.pilot_assist,
        original_ai: None,
        campaign_skill: None,
        skill_level: None,
    });
    campaign_2048_event
        .iter()
        .for_each(|event| race.core.sim.arm_event_xp(event));
    if options.demo {
        crate::demo::hand_over(&mut race, &title.demo, options.window_layout.len());
    }
    if options.autopilot {
        let skill = options.autopilot_skill.unwrap_or(difficulty);
        if let Some(pilot) = options.autopilot_pilot {
            race.core.sim.set_autopilot_pilot(pilot, skill);
        }
        if let Some(skill) = options.autopilot_skill {
            let tuning = skill.tune(&race.core.sim.ai_measured());
            race.core.sim.set_autopilot_tuning(tuning);
        }
    }

    if let Some(net) = &options.net {
        net.join(&mut race, title.name)?;
    }
    options.ghost.arm(&mut race)?;
    shot_facts.arm(&mut race)?;
    if options.net.is_none() && options.intro_ticks > 0 && race.begin_intro() {
        crate::sound::prepare_intro_voice(audio, &options.music_discs, &race);
        for _ in 0..options.intro_ticks {
            race.tick_intro(&oag_gameplay::PlayerInputs::none());
            crate::sound::intro_cues(audio, &mut race);
            crate::sound::flyby_tick(audio, &mut race);
            // One audio step per flyby tick, as the race ticks below make, so a `--dump-audio`
            // capture of a flyby is as long as the ticks it was given.
            audio.tick();
        }
    }
    let mut held = HeldButtons::new(options.held);
    // A motion blur capture holds the **last** tick back: every velocity is a
    // delta against the previous tick, so the primer frame below has to be
    // rendered at the tick-before-last pose before that tick runs. Every
    // other capture drives all its ticks here, exactly as before.
    let race_bench = race_bench::requested();
    // A motion blur shot drawn again is driven to the tick before its first frame, and the frames
    // draw it on from there (`accumulate`).
    let mut accumulated = {
        let rect = oag_display::display::viewport((width, height), options.aspect);
        accumulate::Shot::of(options, title, &race, rect.2 / rect.3)
    };
    let deferred_tick = (race_bench.is_none()
        && accumulated.is_none()
        && options.motion_blur != oag_display::display::MotionBlur::Off
        && options.ticks > 0)
        .then(|| options.ticks - 1);
    let driven = if race_bench.is_some() {
        0
    } else if let Some(shot) = &accumulated {
        shot.driven().min(options.ticks)
    } else {
        deferred_tick.unwrap_or(options.ticks)
    };
    let mut finished_early = false;
    oag_assets::load_trace::phase("simulation ticks");
    for tick in 0..driven {
        advance_one_tick(&mut race, &mut held, audio, options, tick);
        // The race ended inside the requested tick count, so the rest is not
        // driven, as the window stops stepping a finished race - except after the
        // player's own last crossing, which the window steps on
        // ([`SimRace::runs_on_after_the_end`]); its cosmetics go on ([`Race::tick_cosmetics`]).
        // Said out loud, so a capture that ran short is not read as a lost tick.
        // A network race ends on the server's word, which `drive_to` waits for and then
        // stops stepping on. This machine's own predicted finish comes first, and a client
        // that stopped there would never hear the end or compare the board.
        if options.net.is_none() && race.core.sim.finished() && !race.core.runs_on_after_the_end() {
            println!(
                "the race finished on tick {} of the {} asked for; only its cosmetics are driven",
                race.core.sim.world.tick, options.ticks
            );
            (tick + 1..options.ticks).for_each(|_| race.tick_cosmetics());
            finished_early = true;
            break;
        }
    }

    oag_assets::load_trace::phase("gpu device");
    let gpu::CaptureGpu {
        adapter,
        device,
        queue,
        // Kept to the end of the capture, which is when it is saved.
        pipeline_cache: _pipeline_cache,
    } = options.open_gpu()?;
    // Asked here because this path builds its own adapter; see `upscale::Temporal`.
    let temporal_supported = oag_post::fsr3::supported(&adapter);
    let format = gpu::CAPTURE_FORMAT;
    // The scene's own size, which presented is the aspect rectangle scaled and
    // otherwise is the whole capture.
    let presented = options.presented.map(|state| PresentedState {
        scene_size: oag_present::upscale::target_size(
            oag_display::display::viewport((width, height), options.aspect),
            state.render_scale,
            device.limits().max_texture_dimension_2d,
        ),
        presentation: state.presentation,
    });
    // What the scene - and so its depth buffer - is actually drawn at. A depth
    // attachment of another size than the colour one is a validation error.
    let scene_size = presented.map_or((width, height), |state| state.scene_size);
    oag_assets::load_trace::phase("scene arguments");
    let mut scene = Scene::new(
        &device,
        &queue,
        SceneBuild {
            track_model,
            liveries: &liveries,
            collision_model,
            sky_model,
            pad_model,
            weapon_pad_model,
            billboards,
            weapons_on,
            rocket_model,
            mine_model,
            bomb_model,
            cannon_model,
            plasma_blast_models,
            bomb_blast_models,
            leach_ball_model,
            shield_cockpit,
            flare,
            leach_beam_texture,
            ribbon_textures,
            noise,
            trail_blend,
            trail_shape,
            cannon: cannon_quad_textures,
            cloud_layer: clouds,
            format,
            size: scene_size,
            anisotropy: options.anisotropy,
            visibility,
            msaa: options.msaa,
            scenery_sort: options.scenery_sort,
            fog_volumes,
            light,
            circuit_lighting,
            probes,
            authored_fog,
            hd_bloom,
            omega_tonemap,
            wo_composite,
            zone_grade,
            shadows,
            behind_glass,
            disc_lod_bias: title.looks.every_texture_lod_levels(),
            early: early_pipelines,
        },
    )?;
    scene.set_blur_resolution(options.motion_blur_resolution);
    scene.set_bloom(&device, options.bloom);
    scene.set_glow_offset(options.glow_offset);
    scene.attach_ripples(ripples);
    let fx = race.scenery_fx();
    scene.attach_mist(&device, &queue, format, fx.weather().mist_texture());
    scene.attach_bloom_order(fx.bloom_under_hud());
    let (lens_flare, sun_flare) = (fx.lens_flare(), fx.sun_flare());
    scene.attach_lens_flare(&device, &queue, format, lens_flare, sun_flare);
    scene.attach_wakes(&device, format, race.lays_wakes());
    scene.attach_shockwaves(&device, race.raises_shockwaves());
    scene.attach_mod_shaders(&device, &queue, race.mod_shaders());
    scene.prepare_ghost(
        &device,
        &queue,
        format,
        mode,
        &liveries,
        ghost_static.as_ref(),
    );

    oag_assets::load_trace::end_phase();
    oag_assets::load_trace::finish();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("race capture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        // `TEXTURE_BINDING` because the bloom's bright pass samples the frame
        // it was just drawn into - see `oag_post::bloom`.
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            // A shot of several frames puts its average back into the target (`accumulate`).
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let surface = target.create_view(&wgpu::TextureViewDescriptor::default());
    // Where the scene is drawn. Presented, that is an offscreen target at the
    // render scale which the blit later stretches into the aspect rectangle -
    // the same two-step a window does. Otherwise it is the capture texture
    // itself, and the scene draws into a sub-rectangle of it directly.
    let mut framebuffer = match presented {
        Some(state) => Some(
            oag_present::upscale::Framebuffer::new(&device, format, state.scene_size)
                .context("building the upscale pipeline")?,
        ),
        None => None,
    };
    let view = match &framebuffer {
        Some(framebuffer) => framebuffer.view().clone(),
        None => surface.clone(),
    };

    // Texture copies want rows aligned to 256 bytes unless
    // `UNRESTRICTED_BYTES_PER_ROW` is enabled, so the readback buffer may be
    // wider than the image and need unpadding.
    let unpadded = width as usize * 4;
    let padded = oag_gpu::texture::padded_bytes_per_row(&device, unpadded as u32, 4) as usize;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (padded * height as usize) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("race capture"),
    });
    // Shaped the same way a window is, so a screenshot frames what a player
    // would have seen at that size rather than a differently-cropped picture.
    // Presented, the offscreen target *is* that rectangle and the bars are what
    // the blit clears around it, so the scene fills its target instead.
    let rect = oag_display::display::viewport((width, height), options.aspect);
    let viewport = match presented {
        Some(state) => (
            0.0,
            0.0,
            state.scene_size.0 as f32,
            state.scene_size.1 as f32,
        ),
        None => rect,
    };
    // Computed once for all three `Scene::render` calls below, so the primer,
    // the bench loop and the real frame cannot disagree about the sequence -
    // they already share `Scene`'s own frame counter, and a differing phase
    // count would desynchronise the offsets rather than the indices.
    //
    // **`Reconstruction::Off` on an ordinary capture, and that is correct
    // rather than a shortcut**: without `--presented` nothing resolves the
    // frame at all, so nothing is reconstructing and only the flag can ask for
    // jitter. See `upscale::jitter_phases`.
    let camera_jitter = oag_present::upscale::jitter_phases(
        options.camera_jitter,
        presented.map_or(oag_display::display::Reconstruction::Off, |state| {
            state.presentation.reconstruction
        }),
        temporal_supported,
        (viewport.2 as u32, viewport.3 as u32),
        (rect.2 as u32, rect.3 as u32),
    );

    // One tick per drawn frame, each the tick exactly (draw alpha 1.0), bit
    // for bit what a capture drew before `race::between_ticks`.
    race.set_draw_alpha(1.0);

    // A whole-race bench drives the race itself from tick 0 and writes its own
    // result files, so nothing below (primer, final frame, HUD) runs for it.
    if let Some(stem) = race_bench {
        return race_bench::run(
            &stem,
            race_bench::Rig {
                device: &device,
                queue: &queue,
                adapter: adapter.get_info(),
                scene: &mut scene,
                race: &mut race,
                view: &view,
                viewport,
                camera_jitter,
                held: &mut held,
                audio,
                options,
                title: title_name,
            },
        );
    }

    // The primer frame a motion blur capture needs: the scene at the
    // tick-before-last pose, drawn into the same target and then entirely
    // overwritten by the real frame's clear. Every pixel it produces is
    // discarded; its whole product is CPU-side, `Scene::render` folding this
    // pose into `race::scene::frame::MotionState` so the real frame has a
    // previous tick to measure its `prev_mvp` velocities against. Without it
    // a one-render capture measures against itself and the velocity buffer
    // comes out zero everywhere.
    //
    // Its own encoder, submitted before the final frame's, because two
    // renders in one submission would interleave their `write_buffer`
    // uploads: a queue write lands before the submission's commands, so the
    // final frame's uniforms would reach both passes. That was already true
    // of the camera tier's one uniform buffer and is more so now - every
    // drawable's `prev_mvp` goes through the same queue.
    //
    // Then the held-back tick runs, so the frame written out is the state at
    // exactly `--ticks`, the same as a capture with the blur off.
    if let Some(tick) = deferred_tick
        && !finished_early
    {
        let spectrum = spectrum::zone_spectrum(options, audio);
        if race.windowed() {
            // Each window of a multi-window race keeps a camera history of its own, so each is
            // primed with its own view at the tick-before-last pose.
            let mut shared = false;
            for index in 0..race.windows().len() {
                if race.window_drawn(index).is_empty() {
                    continue;
                }
                let mut primer = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("race capture window primer"),
                });
                scene.render_window(
                    oag_raceplay::Encoding {
                        gpu: oag_raceplay::Gpu {
                            device: &device,
                            queue: &queue,
                            view: &view,
                        },
                        encoder: &mut primer,
                    },
                    &race,
                    oag_raceplay::Placement {
                        window: index,
                        area: viewport,
                        shared,
                    },
                    oag_raceplay::ViewSettings {
                        fov: options.fov,
                        cull: options.frustum_culling,
                        pvs_cull: options.pvs_culling,
                        anim_seconds: options.anim_seconds,
                        shadows: options.shadows,
                        camera_jitter,
                        zone_spectrum: &spectrum,
                        portal: None,
                    },
                    oag_raceplay::WindowEffects {
                        motion_blur: options.motion_blur,
                        ..Default::default()
                    },
                );
                shared = true;
                queue.submit(Some(primer.finish()));
            }
            advance_one_tick(&mut race, &mut held, audio, options, tick);
        } else {
            let mut primer = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("race capture primer"),
            });
            if race.view_state().viewport_count() > 1 {
                // A split primes every view's own camera history (it submits its own buffers;
                // `primer` stays empty).
                scene.render_viewports(
                    oag_raceplay::Gpu {
                        device: &device,
                        queue: &queue,
                        view: &view,
                    },
                    &race,
                    viewport,
                    oag_raceplay::ViewSettings {
                        fov: options.fov,
                        cull: options.frustum_culling,
                        pvs_cull: options.pvs_culling,
                        anim_seconds: options.anim_seconds,
                        shadows: options.shadows,
                        camera_jitter,
                        zone_spectrum: &spectrum,
                        portal: None,
                    },
                    oag_raceplay::WindowEffects {
                        motion_blur: options.motion_blur,
                        ..Default::default()
                    },
                );
            } else {
                scene.render(
                    &device,
                    &queue,
                    &mut primer,
                    &view,
                    &race,
                    viewport,
                    options.fov,
                    options.frustum_culling,
                    options.pvs_culling,
                    options.anim_seconds,
                    options.motion_blur,
                    options.shadows,
                    camera_jitter,
                    &spectrum,
                    // **No timestamps on any capture path**, deliberately: this
                    // project compares captures byte for byte, and a measurement is
                    // the input a resolution controller would eventually act on. See
                    // `oag_gpu::timing::PassTimer` and `perf.rs`'s own argument for
                    // why the overlay is window-only. All three pairs: the scene
                    // pass's, the motion-blur chain's, and the HD/Fury bloom chain's.
                    None,
                    None,
                    None,
                );
            }
            queue.submit(Some(primer.finish()));
            advance_one_tick(&mut race, &mut held, audio, options, tick);
        }
    }
    // The frames of a shot of several, averaged; or, for one frame with a speed blur, the zoom
    // ring's history before it.
    if let Some(shot) = accumulated.as_mut() {
        shot.refit(&race, options);
    }
    let averaged = {
        let mut rig = accumulate::Rig {
            device: &device,
            queue: &queue,
            scene: &mut scene,
            race: &mut race,
            held: &mut held,
            audio,
            options,
            view: &view,
            viewport,
            camera_jitter,
            presented: match (framebuffer.as_mut(), presented) {
                (Some(framebuffer), Some(state)) => {
                    framebuffer.resize_output(&device, (width, height));
                    Some(accumulate::Resolve {
                        framebuffer,
                        rect,
                        presentation: state.presentation,
                        temporal_supported,
                    })
                }
                _ => None,
            },
            target: &target,
        };
        match accumulated.filter(|_| !finished_early) {
            Some(shot) => Some(rig.run(&shot)?),
            None => None,
        }
    };
    options.ghost.finish(&mut race)?;
    if let (Some(age), None) = (options.pose_boost, warmed_boost) {
        race.force_boost_state(age, options.pose_intensity, options.pose_speed);
    }
    if let Some(pose) = start_pose {
        pose.restore(&mut race);
    }
    pose_lean::apply_all(options.pose_lean, &options.field_lean, &mut race);
    pose_flaps::apply(options.pose_flaps, &mut race);
    println!(
        "after {} tick(s): {}",
        race.core.sim.world.tick,
        describe(&race.core.telemetry())
    );

    // Both tiers follow their settings, because two captures differing only by
    // one of them are how that tier gets validated - see
    // `CaptureOptions::frustum_culling` and `CaptureOptions::pvs_culling`.
    // As in `RaceStage::render`: the grade follows the zone the race reached,
    // and a step rebuilds bind group 2 on the drawables that read the Zone
    // effect for real - see `race::Scene::rebind_zone_art`.
    if scene.sync_zone_grade(&race) {
        scene.rebind_zone_art(&device, &queue);
    }
    let spectrum = spectrum::feed(options, audio, &scene);
    // The captured frame alone at `--draw-alpha`, default 1.0.
    race.set_draw_alpha(options.draw_alpha);
    oag_gpu::perfprobe::reset();
    oag_gpu::perfprobe::mark("frame-start");
    // `OAG_RENDER_BENCH` and `OAG_RENDER_GPU_BENCH`: see `bench`. `cfg!`
    // rather than `#[cfg]`, so the harness still type-checks without
    // `perf-probe` and cannot rot between the runs that use it.
    if cfg!(feature = "perf-probe") {
        probe::run(probe::Probe {
            device: &device,
            queue: &queue,
            adapter: adapter.get_info(),
            scene: &mut scene,
            race: &race,
            view: &view,
            viewport,
            options,
            camera_jitter,
            spectrum: &spectrum,
        });
    }
    // A `--windows` race is one picture per window, each its own frame: the loop is the
    // windows, and a race with none is the one pass it always was.
    let windows: Vec<Option<usize>> = if race.windowed() {
        (0..race.windows().len()).map(Some).collect()
    } else {
        vec![None]
    };
    let mut first_encoder = Some(encoder);
    // Whether a window of this frame has drawn: the first does the camera-independent work,
    // the rest read it, as the window's frame loop has them.
    let mut shared_work = false;
    for window in windows {
        // The frame's work as the session's frame loop holds it, so a capture draws what a
        // player sees whatever a split does with its submissions.
        let frame_work = oag_gpu::split_finish::Frame::begin();
        let mut encoder = first_encoder.take().unwrap_or_else(|| {
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("race capture window"),
            })
        });
        // A split screen draws one scene per view, in command buffers of its own: see
        // `Scene::render_viewports`. One view is the call below, untouched.
        let stats = if let Some(average) = &averaged {
            average.stats
        } else if let Some(index) = window {
            // One window of a multi-window race: its seats cut up in it, the same call the
            // window makes for each of its windows (a window of one seat is the whole frame).
            if race.window_drawn(index).is_empty() {
                continue;
            }
            let stats = scene.render_window(
                oag_raceplay::Encoding {
                    gpu: oag_raceplay::Gpu {
                        device: &device,
                        queue: &queue,
                        view: &view,
                    },
                    encoder: &mut encoder,
                },
                &race,
                oag_raceplay::Placement {
                    window: index,
                    area: viewport,
                    shared: shared_work,
                },
                oag_raceplay::ViewSettings {
                    fov: options.fov,
                    cull: options.frustum_culling,
                    pvs_cull: options.pvs_culling,
                    anim_seconds: options.anim_seconds,
                    shadows: options.shadows,
                    camera_jitter,
                    zone_spectrum: &spectrum,
                    portal: None,
                },
                // Honoured per window, as the single frame's is: each window's history was
                // primed above, so the smear a player sees is the one the PNG shows.
                oag_raceplay::WindowEffects {
                    motion_blur: options.motion_blur,
                    ..Default::default()
                },
            );
            shared_work = true;
            stats
        } else if race.view_state().viewport_count() > 1 {
            scene.render_viewports(
                oag_raceplay::Gpu {
                    device: &device,
                    queue: &queue,
                    view: &view,
                },
                &race,
                viewport,
                oag_raceplay::ViewSettings {
                    fov: options.fov,
                    cull: options.frustum_culling,
                    pvs_cull: options.pvs_culling,
                    anim_seconds: options.anim_seconds,
                    shadows: options.shadows,
                    camera_jitter,
                    zone_spectrum: &spectrum,
                    portal: None,
                },
                // The blur per view, as the primer above set it up.
                oag_raceplay::WindowEffects {
                    motion_blur: options.motion_blur,
                    ..Default::default()
                },
            )
        } else {
            scene.render(
                &device,
                &queue,
                &mut encoder,
                &view,
                &race,
                viewport,
                options.fov,
                options.frustum_culling,
                options.pvs_culling,
                options.anim_seconds,
                // Honoured, and honest since the primer render above exists: with the
                // setting on, this render is the second of two distinct cameras, so
                // the smear a player sees is the smear the PNG shows. Off, the pass
                // never observed a previous camera and encodes nothing.
                options.motion_blur,
                options.shadows,
                camera_jitter,
                &spectrum,
                // Untimed, as the primer above is and for the same reason.
                None,
                None,
                None,
            )
        };
        oag_gpu::perfprobe::report_frame(race.core.sim.world.tick);
        // What the captured frame submitted, so a `--pvs true` / `--pvs false`
        // pair (or `--lod`, or frustum culling) can be compared by count as well as
        // by picture. The overlay's own figures, which a screenshot cannot show
        // without drawing them into the picture being compared.
        // `info`, and kept there: `wreck_ground_truth` reads this line out of the
        // log, and a `--pvs` comparison reads it by eye.
        log::info!(
            "frame at tick {}: {} draw(s) submitted, {} culled, {} triangle(s)",
            race.core.sim.world.tick,
            stats.draws_submitted,
            stats.draws_culled,
            stats.triangles,
        );

        // The HUD, into the same target. Without this a race screenshot would show
        // the track and no HUD at all, because unlike the front end's capture this
        // path has no `Framebuffer` and so no overlay pass of its own - which would
        // make `--screenshot` useless for the one thing it is most wanted for.
        //
        // **Every path is `Rgba8Unorm` since ADR-0020** - this capture, a
        // `--presented` capture and the window alike - so `Renderer::new`'s fork of
        // the sprite sheet's texture format on `format.has_srgb_suffix()` now always takes
        // the raw side, and the HUD's art reaches all three the same way. It used
        // to differ: an ordinary capture was raw while the window and `--presented`
        // were sRGB, which is exactly the disagreement the ADR removed (measured at
        // up to `73/255` on the plume). Text and fills go through the R8 coverage
        // atlas and were unaffected either way. See `docs/ui/hud.md`.
        //
        // **Or the results table, once the race has one**: a capture past the last
        // crossing shows a finished race, and the board replaces the HUD as in the
        // window - see `crate::scoreboard`.
        // The upscaler and the blit, through exactly the calls the window's frame
        // loop makes - and in the same order, which is the point. Presented, the
        // scene resolves into the presentation target *first* and the HUD goes on
        // afterwards at presentation size, per
        // [ADR-0036](../../../docs/architecture/adr/0036-ui-composites-at-presentation-resolution.md);
        // the grade comes last, in `composite`, so the HUD is inside it.
        if let (Some(framebuffer), Some(state)) = (framebuffer.as_mut(), presented)
            && averaged.is_none()
        {
            framebuffer.resize_output(&device, (width, height));
            // **A `--presented` capture is the one place an upscaler's output can
            // be looked at**, which is what this flag exists for - so the temporal
            // path has to be reachable here too, not just from the window.
            let temporal = temporal_supported
                .then(|| scene.temporal(window.unwrap_or(0)))
                .flatten();
            // No timer to abandon a claim on: a capture has no frame loop to pace
            // and no `PassTimer` to pace it with - that is per-window state the
            // session owns. The `false` this can return on a build failure is
            // exactly the picture already carrying on down the ladder; nothing
            // here claimed a slot for it to give back.
            if cfg!(feature = "perf-probe") {
                bench::run_resolve(&device, &queue, |encoder, stamps, run| {
                    // **A steady-state frame, not the capture's own**: the captured frame is
                    // a reset (`reset: phase == 0`), whose `accumulate` takes the
                    // initial-sample path and never reprojects the history. Every run after
                    // the first keeps its history and walks the jitter sequence.
                    let mut temporal = temporal.clone();
                    if let Some(temporal) = temporal.as_mut() {
                        for frame in &mut temporal.frames {
                            frame.reset = run == 0;
                            frame.jitter =
                                oag_post::jitter::offset_pixels(run as u32, frame.phase_count);
                        }
                    }
                    framebuffer.resolve_scene(
                        &device,
                        &queue,
                        encoder,
                        rect,
                        &state.presentation,
                        temporal,
                        stamps,
                    )
                });
            }
            let _ = framebuffer.resolve_scene(
                &device,
                &queue,
                &mut encoder,
                rect,
                &state.presentation,
                temporal,
                None,
            );
        }
        // The average of a shot's frames goes where the scene was, under the HUD.
        if let Some(average) = &averaged {
            let output = framebuffer
                .as_ref()
                .map_or(&target, oag_present::upscale::Framebuffer::output_texture);
            average.encode((&device, &queue), &mut encoder, output);
        }
        // The HUD goes on the presentation target's aspect rectangle, else on the scene's texture.
        let (hud_view, hud_viewport) = match framebuffer.as_ref() {
            Some(framebuffer) => (framebuffer.output().clone(), rect),
            None => (view.clone(), viewport),
        };
        crate::render::rasterise_hud_icons(&mut hud, hud_viewport, options.hud_safe_area);
        // Pure's glow lands before the panel and the HUD, so neither takes its haze
        // (`Looks::bloom_under_hud`); a no-op elsewhere.
        scene.composite_bloom_under_hud(&mut encoder, &hud_view, hud_viewport);
        // The track-description panel, over the flyby and fading out behind the chase view - the
        // same overlay `RaceStage::draw_hud` draws, ahead of the HUD as there, and on every
        // window of a multi-window race against that window's own views.
        crate::track_panel::draw_captured(
            (&device, &queue, format),
            track_panel.clone().filter(|_| !options.shot.no_hud),
            (&race, window),
            (&mut encoder, &hud_view, hud_viewport),
        );
        // An attract demo's screen, as the window draws it over a demo.
        crate::demo_overlay::draw_once(
            (&device, &queue, format),
            demo_overlay
                .as_ref()
                .filter(|_| options.demo && !options.wallpaper),
            (&mut encoder, &hud_view, hud_viewport),
            race.core.sim.world.tick as f32 / 60.0,
        );
        let scale = options.hud_scale;
        // Every window that holds a seat shows the board, as the window frame loop does
        // (`RaceStage::draw_end_screens`).
        match race.core.results().filter(|_| !options.shot.no_hud) {
            Some(board) => match crate::scoreboard::Overlay::new(&device, &queue, format, &hud) {
                Ok(mut overlay) => {
                    let observation = describe::observation(&race);
                    // A split's result is nobody's record (slot 0's was a race a second
                    // person was in): no personal-best lines, as the window draws none.
                    let personal_best = (race.view_state().viewport_count() <= 1).then(|| {
                        crate::records::PersonalBest::compare(
                            race.core.sim.world.mode().name(),
                            options.previous_best.as_ref(),
                            &observation,
                        )
                    });
                    overlay.draw(
                        &device,
                        &queue,
                        &mut encoder,
                        &hud_view,
                        board,
                        personal_best.as_ref(),
                        hud_viewport,
                    );
                }
                Err(why) => warn!("the scoreboard did not build ({why}); capturing without one"),
            },
            // A demo draws no HUD (measured on Pulse PSP), as the window's draw does not.
            None if !race.hud_shown() || options.demo || options.shot.no_hud => {}
            None => match crate::hud_overlay::Overlay::new(&device, &queue, format, &hud, scale)
                .map(|built| {
                    built.map(|mut o| {
                        o.set_text_rows_down(options.hud_text_rows_down);
                        o.set_dynamic_hud(
                            options.dynamic_hud,
                            race.camera_view() == oag_display::display::CameraView::Internal,
                        );
                        o.with_safe_area(options.hud_safe_area)
                    })
                }) {
                Ok(Some(mut overlay)) => {
                    overlays::draw_hud(
                        (&device, &queue, format),
                        &mut encoder,
                        &mut overlay,
                        &overlays::Shot {
                            view: &hud_view,
                            race: &race,
                            scene: &scene,
                            window: window.unwrap_or(0),
                            record_target: record_target.as_ref(),
                            medal_models: &medal_models,
                            start_art: &start_art,
                            viewport: hud_viewport,
                            size: (width, height),
                        },
                    );
                }
                Ok(None) => warn!("no HUD layout: capturing without one"),
                Err(why) => warn!("the HUD overlay did not build ({why}); capturing without one"),
            },
        }
        if options.net_overlay
            && let Some(net) = &options.net
        {
            crate::net_play::draw_overlay(
                net,
                (&device, &queue, format),
                &mut encoder,
                &hud_view,
                (width, height),
            )?;
        }
        // The simulation mods block, on the same switch: a modded race only.
        if options.net_overlay
            && let Some(readout) = crate::mod_extensions::readout(&race)
        {
            crate::touch_controls::overlay_pass(
                (&device, &queue, format),
                &mut encoder,
                &hud_view,
                (width, height),
                |_, space| oag_present::perf::mods::draw_list(Some(&readout), space.size.0, 0.0).0,
            )?;
        }
        if let Some(demo) = options.touch_demo {
            crate::touch_controls::draw_pose(
                demo,
                (&device, &queue, format),
                &mut encoder,
                &hud_view,
                (width, height),
            )?;
        }
        // Pulse's bloom (PSP, and the PS2 by inheritance) over the HUD, as the
        // window adds it: see `Scene::composite_bloom`.
        let hud_rect = (
            hud_viewport.0,
            hud_viewport.1,
            hud_viewport.2,
            hud_viewport.3,
        );
        scene.composite_bloom(&mut encoder, &hud_view, hud_rect);
        if let (Some(framebuffer), Some(state)) = (framebuffer.as_mut(), presented) {
            framebuffer.set_screen_filter(&device, options.screen_filter.as_ref());
            framebuffer.composite(
                &device,
                &queue,
                &mut encoder,
                &surface,
                oag_present::upscale::Composite {
                    brightness: state.presentation.brightness,
                    gamma: state.presentation.gamma,
                    screen: oag_present::upscale::ScreenFrame {
                        native: hud.space.size,
                        strength: options.screen_filter_strength,
                    },
                },
            );
        }

        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        frame_work.submit(&queue, encoder);

        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("waiting for the GPU")?;
        let mapped = slice
            .get_mapped_range()
            .context("mapping the readback buffer")?;
        let mut pixels = Vec::with_capacity(unpadded * height as usize);
        for row in mapped.chunks(padded).take(height as usize) {
            pixels.extend_from_slice(&row[..unpadded]);
        }
        drop(mapped);
        readback.unmap();

        // `shot_meta::encode` makes the frame opaque (the alpha is the bloom mask).
        oag_mesh::capture::dump_glow_mask_if_asked(width, height, &pixels)?;
        let path = window_path(&options.path, window);
        shot_facts.write(&path, (width, height), &pixels, &race, &adapter.get_info())?;
    }
    scene.dump_offscreen_if_asked(&device, &queue)?;
    Ok(())
}
