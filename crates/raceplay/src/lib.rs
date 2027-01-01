//! Flying a ship on a real track: the composition every layer beneath this was
//! built for.
//!
//! # Where this crate stops
//!
//! This is `oag-game`'s old `race/` module, extracted whole. It is renderer-coupled
//! on purpose (it builds the scene, the effects and the HUD readout from the same
//! tick that steps the simulation), so it sits above `oag-render`, `oag-fx`,
//! `oag-mesh`, `oag-sound`, `oag-hud`, `oag-livery` and `oag-present`, and below
//! `oag-game`. It is not a gameplay crate: `scripts/check-dependency-rules.py`
//! classifies it with the other drawing crates, and the pure simulation it drives
//! stays in `oag-gameplay`, `oag-physics`, `oag-ai` and `oag-race`.
//!
//! What came with it, because the load reads them and nothing else in the front end
//! owns them: [`catalogue`] (the circuits and teams a title offers), [`pilots`] (the
//! player-authored AI roster), [`loader_log`] (the load report's log levels), the
//! [`scoreboard`] table a finished race builds and the [`track_panel`] assets the
//! flyby shows. What it asks of the host it takes as plain data or does without:
//! opening a source is `oag-source`, the language tables are `oag_ui::language::load`,
//! and the loading screen's own `Progress` is built by the host from
//! [`LoadProgress`]. What stayed in `oag-game`: the headless capture
//! (`oag_game::race_capture`, which composites the front end's scoreboard, HUD,
//! countdown and track-panel overlays over [`Scene`]) and the overlays' own wgpu
//! passes.
//!
//! # What this module is
//!
//! Nothing here is a new subsystem. The track spline, the collision soup, the
//! handling parameters, the force law, the keyboard mapping, the mesh pipeline and
//! the chase camera all already exist and are all already tested; this module is
//! the wiring, and it is deliberately thin so that a surprise in the picture is a
//! surprise in one of those layers rather than in here.
//!
//! ```text
//! Data.wad -> track.vex          -> WO Track spline -> spawn pose, ribbon
//!                                -> collision nodes -> oag_physics::CollisionWorld
//!          -> Ship.vex                              -> the drawn model
//!          -> handlingstats.xml                     -> Handling, ChaseParams
//! ```
//!
//! # What is drawn
//!
//! The track's **art meshes** - the map, textured, as a player sees it. 144,351
//! triangles on `16_Track`.
//!
//! `--ribbon` swaps in the **driveable ribbon** instead, a flat band over the
//! spline, and that is a **development view** rather than a style: it is the
//! geometry the simulation actually spawns on and queries, so a picture of
//! ship-plus-ribbon shows directly whether the ship is where the physics thinks it
//! is, where the art meshes are prettier and prove less.
//!
//! **The default used to be the other way round**, and that was right while M4's
//! whole job was verifying a force law against a captured trace. It stopped being
//! right once there was a game to look at: a player launching `just play` was
//! shown a debug view of a spline.
//!
//! # Three things are not recovered, and none is papered over here
//!
//! - ~~**There is no inertia tensor in the ship data**~~, and there is not - but there
//!   is one in the *code*, and it has been read. [`box_inertia`] is now
//!   [`oag_physics::forces::ship_inertia`], the code-literal box `(12, 8, 12)` at a
//!   mass of `0.9` that `Body_SetBoxInertia`'s single call site passes, giving
//!   `(15.6, 21.6, 15.6)` for every craft in the game. The two earlier positions this
//!   module held - "a derived tensor is an invented constant, worse than a visible
//!   oddity", then "build one from `<Misc>`" - are both superseded by a reading, and
//!   the `<Misc>` derivation was `4.4x` out on roll. See [`box_inertia`].
//! - **The magnetic hold is not implemented**, so an inverted ship falls off. That
//!   is expected and documented in `docs/physics/README.md`.
//! - **The camera's `fov` unit is measured as degrees** - vertical, at the
//!   authored 480x272 aspect - by rendering a captured pose beside the
//!   original's own frame and sweeping: the RMSE minimum lands on the authored
//!   value, bounded to about two degrees. One ship, one view, so the load
//!   report still prints the value read; see
//!   `docs/ghidra/functions/psp-pulse-usa/camera.md` and
//!   `docs/tools/frame-compare.md` for the measurement.
//!
//! Nothing in this module tunes, scales or corrects a physics value. The four
//! pre-scaled handling fields are scaled exactly once, inside
//! [`oag_gameplay::handling_for`], and grid-slot assignment - which
//! `oag_gameplay::spawn` records as an open question - is not guessed at: one ship
//! starts on the racing line at the beginning of the first path.
//!
//! Two conventions *are* reconciled here, both at the boundary and both scored:
//! [`camera::chase_pos_length`], because the disc's camera offset is signed the
//! other way from the renderer's, and [`MODEL_YAW`], because a `.vex` ship is
//! authored nose along `+Z` while the simulation's forward is `-Z`. Each is one
//! expression with its evidence written next to it.
//!
//! # Where things are
//!
//! This file is the root: the constants, [`Telemetry`], the [`Race`] struct
//! itself, and the re-exports that keep every path a caller already uses. The
//! work is in the modules beside it, and each one is a move out of this file
//! rather than a rewrite.
//!
//! Loading a race: `options` (what is asked for and what comes back), `load`
//! (the read itself), `assets`, `hud`, `spawn`.
//!
//! Running one: `start`, `tick`, `field` (the racing line, the standings and
//! what one craft knows of another), `pads`, `weapons`, `respawn`, `results`
//! (the finish condition and the table it leaves), `effects`, `hash`,
//! `telemetry`, `access`, `spline`, `camera`.
//!
//! Drawing one: `scene` and its `frame` child, `drawable`, `visibility`,
//! `models`, `capture` (the headless path), `held_buttons` (the input a capture
//! drives).

// Run-once functions are built for size on the consoles (`docs/tools/releases.md`,
// "What a console build leaves out").
#![cfg_attr(
    any(target_os = "psp", target_os = "horizon"),
    feature(optimize_attribute)
)]

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
#[cfg(feature = "view")]
use oag_core::Rng;
#[cfg(feature = "view")]
use oag_core::math::frustum::Frustum;
use oag_core::math::{Mat4, Quat, Vec3};
use oag_core::{TickClock, TickRate};
#[cfg(feature = "fx")]
use oag_fx::exhaust::FlareTexture;
#[cfg(feature = "view")]
use oag_fx::exhaust::{self, Exhaust};
#[cfg(feature = "fx")]
use oag_fx::psys;
#[cfg(feature = "view")]
use oag_fx::shield::ShipShield;
#[cfg(feature = "view")]
use oag_fx::sparks;
use oag_gameplay::{
    ControlScheme, GRID_SLOTS, InputSnapshot, MAX_SHIPS, Pose, Ship, World, collision_world,
    handling_for, ship_controls,
};
#[cfg(feature = "view")]
use oag_livery::Livery;
#[cfg(feature = "view")]
use oag_livery::entry::ps2_texture_set;
#[cfg(feature = "view")]
use oag_mesh::camera::chase::Chase;
#[cfg(feature = "view")]
use oag_mesh::camera::internal::InternalParams;
#[cfg(feature = "fx")]
use oag_mesh::mesh;
#[cfg(feature = "view")]
use oag_mesh::mesh::{DrawCall, Model};
#[cfg(feature = "view")]
use oag_mesh::pvs::{
    ChunkSet, DrawSections, PlacementStats, SectionPadding, SwapConflicts, UNPLACED, VisibleSet,
};
#[cfg(feature = "view")]
use oag_mesh_render::mesh_render;
#[cfg(feature = "view")]
use oag_mesh_render::mesh_render::Anisotropy;
use oag_physics::{CollisionWorld, Environment, Evaluated, Handling};
#[cfg(feature = "view")]
use oag_present::perf::SceneStats;
use oag_race::chase_rig::{ChaseParams, Target};
use oag_race::recovery::{PLAYER_RESCUE_HALF_WIDTHS, RESCUE_HALF_WIDTHS, RESPAWN_GIVE_UP};
use oag_race::sight;
use oag_race::{Course, Mode, RaceState};
#[cfg(feature = "view")]
use oag_render::collision as render_collision;
#[cfg(feature = "view")]
use oag_render::track as track_render;
use oag_tables::handling;
use oag_tables::handling::SpeedClass;
use oag_vex::track::{AiTrack, Sample, StartPosition};
use oag_vex::vex;

#[cfg(feature = "view")]
mod absorb;
mod access;
pub mod advert_slots;
#[cfg(feature = "view")]
pub mod adverts;
pub mod ai_driver;
mod ai_kill_floor;
#[cfg(feature = "sound")]
mod air_brake_sound;
pub mod airbrake_flaps;
mod assets;
#[cfg(feature = "view")]
pub mod between_ticks;
#[cfg(feature = "view")]
mod blast_models;
#[cfg(feature = "view")]
mod bomb_blast;
mod breadcrumbs;
mod camera;
mod camera_latch;
pub mod campaign;
#[cfg(feature = "fx")]
pub mod cannon_quads;
pub mod catalogue;
#[cfg(feature = "view")]
pub mod catch_up;
#[cfg(feature = "fx")]
pub mod craft_fx;
#[cfg(feature = "fx")]
pub mod craft_glow;
#[cfg(feature = "craft-shadow")]
pub mod craft_shadow;
#[cfg(feature = "front")]
pub mod flow;
#[cfg(feature = "front")]
pub mod front;
#[cfg(feature = "fx")]
pub mod hull_pose;
mod movers;
mod pinned;
#[cfg(feature = "fx")]
pub mod port_arming;
#[cfg(feature = "camera")]
pub mod race_camera;
mod repeat_falls;
#[cfg(feature = "fx")]
mod sections;
#[cfg(feature = "fx")]
pub mod wall_sparks;
#[cfg(feature = "fx")]
pub mod weapon_fx;
#[cfg(feature = "fx")]
pub mod weapon_poses;

/// Whether this build draws (the `view` feature): the load then reads textures, meshes,
/// animation clips and sound banks the simulation never uses. The server extractor refuses to
/// run in such a build, because it would keep all of that.
pub const VIEW: bool = cfg!(feature = "view");
#[cfg(feature = "view")]
mod ammo_gauge;
#[cfg(feature = "view")]
pub mod big_screen;
#[cfg(feature = "view")]
pub mod branch_light;
#[cfg(feature = "camera")]
mod cockpit_hit;
#[cfg(feature = "camera")]
pub use cockpit_hit::load_noise as load_cockpit_hit_noise;
#[cfg(feature = "camera")]
pub use load::load_flight;
#[cfg(all(feature = "camera", feature = "hud", feature = "endrace-pages"))]
pub use load::load_panel as load_track_panel;
pub use load::mode_forces_skin;
pub use load::{SlotWorn, boost_entries, hull_entry, offered_skins};
#[cfg(feature = "view")]
mod contact_fx;
#[cfg(feature = "fx")]
mod contact_gates;
#[cfg(feature = "view")]
pub mod correction;
pub mod countdown;
#[cfg(feature = "fx")]
pub mod craft_edges;
#[cfg(feature = "view")]
mod craft_flash;
#[cfg(feature = "craft-light")]
pub mod craft_light;
mod cues;
#[cfg(feature = "view")]
mod damage_fx;
mod demo;
#[cfg(feature = "view")]
mod demo_follow;
#[cfg(feature = "view")]
pub mod demo_overlay;
#[cfg(feature = "camera")]
mod destroy_camera;
mod destroyed_cues;
mod detonator;
#[cfg(feature = "view")]
mod detonator_bomb;
#[cfg(feature = "view")]
mod detonator_fx;
#[cfg(feature = "view")]
mod detonator_hud;
#[cfg(feature = "view")]
mod detonator_look;
#[cfg(feature = "view")]
mod detonator_models;
#[cfg(feature = "view")]
mod drawable;
#[cfg(feature = "view")]
mod effects;
mod eliminator;
#[cfg(feature = "view")]
mod emp_repulsor;
#[cfg(feature = "view")]
pub mod engine_light;
#[cfg(feature = "view")]
pub mod env_probes;
pub mod extension_effects;
#[cfg(feature = "extensions")]
mod extension_pickup;
#[cfg(feature = "view")]
pub mod extension_shaders;
#[cfg(feature = "view")]
pub mod extension_sounds;
pub mod extensions;
mod field;
#[cfg(feature = "view")]
mod field_sparks;
#[cfg(feature = "camera")]
pub mod finish_camera;
mod finished_thrust;
#[cfg(feature = "view")]
mod flare_start;
mod flip;
#[cfg(feature = "view")]
mod floor_sparks;
pub mod foreign;
#[cfg(feature = "gantry-clock")]
pub mod gantry;
mod ground_height;
#[cfg(feature = "view")]
mod light_barrier_models;
pub mod settings;
pub mod zone_battle;
pub use ground_height::GROUND_REACH;
#[cfg(feature = "view")]
pub mod hand;
#[cfg(feature = "fx")]
#[cfg_attr(
    not(feature = "view"),
    allow(dead_code, reason = "a port plays the weapons' effects alone")
)]
mod handles;
mod hash;
#[cfg(feature = "view")]
mod held_buttons;
mod hit_shake;
#[cfg(feature = "view")]
mod hit_sparks;
#[cfg(feature = "hud")]
mod hud;
#[cfg(feature = "fx")]
pub use craft_fx::effect_dir_key;
#[cfg(feature = "hud")]
pub use hud::{hud_lineage_key, race_hud};
#[cfg(feature = "view")]
mod hull_charge;
#[cfg(feature = "view")]
pub mod hull_gather;
#[cfg(feature = "view")]
mod hull_shake;
#[cfg(feature = "hud")]
mod incoming_warnings;
#[cfg(feature = "camera")]
pub mod intro_camera;
mod landed;
pub mod lap_messages;
pub mod launch_hover;
#[cfg(feature = "view")]
mod leach_balls;
#[cfg(feature = "view")]
mod leach_bursts;
#[cfg(feature = "fx")]
mod leach_pulses;
#[cfg(feature = "view")]
pub mod leach_strip;
#[cfg(feature = "view")]
pub mod light_select;
#[cfg(feature = "camera")]
mod live_choices;
mod load;
pub mod loader_log;
mod lock;
#[cfg(feature = "view")]
mod mag_floor_fx;
#[cfg(feature = "view")]
mod magstrip_wake;
#[cfg(feature = "view")]
mod mine_halo;
#[cfg(feature = "view")]
mod missile_blast;
#[cfg(feature = "view")]
pub mod missile_smoke;
#[cfg(feature = "view")]
mod models;
#[cfg(all(feature = "hud", any(feature = "view", feature = "sound")))]
pub mod now_playing;
mod options;
mod original_ai;
mod original_tables;
mod quake_road;
#[cfg(feature = "sound")]
pub mod sound;
mod sound_edges;
#[cfg(feature = "view")]
mod spot_lights;
pub use original_tables::original_driver_names_class;
#[cfg(feature = "view")]
mod cannon_casings;
mod eliminator_trigger;
mod observation;
mod outcome;
mod pack;
mod pad_meter;
mod pad_refusal;
mod pads;
#[cfg(feature = "fx")]
mod perfect_start;
#[cfg(feature = "view")]
pub mod photo;
mod pilot_assist;
pub mod pilots;
#[cfg(feature = "view")]
mod plasma_launch;
pub mod player_step;
#[cfg(feature = "view")]
mod player_tags;
#[cfg(feature = "view")]
mod portal_view;
#[cfg(feature = "endrace-pages")]
pub mod pure_pages;
pub mod race_mods;
#[cfg(feature = "hud")]
mod readout;
#[cfg(all(feature = "camera", feature = "hud"))]
mod rear_markers;
mod reconcile;
pub mod replay;
#[cfg(feature = "fx")]
mod repulser_field;
mod respawn;
mod results;
#[cfg(feature = "view")]
pub mod rocket_smoke;
#[cfg(feature = "fx")]
mod roll_payout;
mod routes;
#[cfg(feature = "view")]
pub mod rumble_library;
#[cfg(feature = "view")]
mod scene;
#[cfg(feature = "view")]
pub mod scenery_fx;
mod score_law;
pub mod score_pace;
#[cfg(feature = "view")]
mod score_popups;
pub mod scoreboard;
pub mod screen_video;
pub mod server_state;
mod session_end;
#[cfg(feature = "view")]
pub mod sh_probes;
#[cfg(feature = "view")]
pub mod shadow;
#[cfg(feature = "view")]
mod ship_debris;
#[cfg(feature = "ship-select")]
pub mod ship_select;
#[cfg(feature = "view")]
mod shockwaves;
mod sim;
mod sim_race;
#[cfg(feature = "view")]
mod slot_hud;
mod spawn;
mod speed_plan;
mod spline;
mod spline_table;
#[cfg(feature = "view")]
mod split_gap;
#[cfg(feature = "view")]
mod stage;
mod stages;
mod start;
#[cfg(feature = "view")]
mod taken_effects;
mod takeoff_line;
mod telemetry;
pub mod texture_pack;
#[cfg(feature = "view")]
mod texture_sink;
mod tick;
pub mod timeline;
pub mod tournament;
#[cfg(all(feature = "camera", feature = "hud", feature = "endrace-pages"))]
pub mod track_panel;
pub mod track_race;
pub mod transit;
#[cfg(feature = "view")]
mod transit_camera;
#[cfg(feature = "view")]
mod view;
#[cfg(feature = "view")]
pub mod viewer;
#[cfg(feature = "view")]
mod viewpoint;
#[cfg(feature = "view")]
mod visibility;
#[cfg(feature = "view")]
mod wake;
#[cfg(feature = "view")]
mod water_tail;
mod way_back;
#[cfg(feature = "view")]
mod weapon_light;
mod weapons;
#[cfg(feature = "view")]
pub mod wingtip;
#[cfg(feature = "fx")]
mod wreck_fx;
mod wrong_way_kill;
pub use wrong_way_kill::WRONG_WAY_DOT;
#[cfg(feature = "view")]
mod zone_end;
#[cfg(feature = "view")]
pub(crate) use weapons::{CannonAssets, CannonDraw};
#[cfg(feature = "view")]
mod gpu_texture;
#[cfg(feature = "view")]
pub mod video_screens;
#[cfg(feature = "view")]
mod worker;
pub mod xp_tally;
#[cfg(feature = "view")]
mod zone_composite;
pub mod zone_equaliser;
#[cfg(feature = "view")]
pub mod zone_grade;
#[cfg(feature = "view")]
mod zone_growing;
pub mod zone_waves;

#[cfg(feature = "view")]
#[cfg(feature = "view")]
pub use blast_models::PlasmaBlastModels;
#[cfg(feature = "view")]
pub use camera::LapArt;
pub use camera::chase_params;
pub use cues::ContactReport;
#[cfg(feature = "view")]
pub use detonator_bomb::BombPin;
#[cfg(feature = "view")]
pub use detonator_look::MinePin;
pub use field::{FireLaw, PadSeeking};
#[cfg(feature = "view")]
pub use handles::EffectHandles;
#[cfg(feature = "view")]
pub use held_buttons::HeldButtons;
pub use hit_shake::HitShakeRules;
#[cfg(feature = "view")]
pub use hit_sparks::ContactSeed;
#[cfg(feature = "view")]
pub use hud::{hud_layout, hud_model_texture, splice_assist_indicator};
#[cfg(feature = "camera")]
pub use live_choices::LiveChoices;
#[cfg(feature = "view")]
pub use load::load_view;
#[cfg(feature = "view")]
pub use load::prefetch::Prefetch;
pub use load::prototype_roster;
#[cfg(feature = "quake-road")]
pub use load::ripple::{
    Held, MovableBatch, Ripples, SpanPlaces, build_over as build_ripples,
    movable_batches as quake_movable_batches, movable_vertices as quake_movable,
};
#[cfg(feature = "quake-road")]
pub mod quake_ripple;
pub use load::{ModsDiffer, PadsArmed, SimLoad, export_track, load, load_sim};
pub use load::{authored_length, circuit_stats, stats_entry};
#[cfg(feature = "view")]
pub use load::{authored_light, hd_bloom_params};
#[cfg(feature = "view")]
pub use load::{
    export_host_textures, export_named_host_textures, list_host_textures, suggest_host_textures,
};
#[cfg(feature = "view")]
pub use load::{load_event, load_event_sim};
#[cfg(feature = "view")]
pub(crate) use oag_title::Trigger;
#[cfg(feature = "view")]
pub use options::StartArt;
pub use options::{
    CameraOverride, Campaign2048Progress, CaptureHeadToHead, CaptureHud, CaptureShieldFlash,
    CaptureSong, CaptureZone, LaidPoses, Loaded, Options, PoseRequest, SeatPick, Sighting,
    SimSetup, ViewSetup, WingtipContrails,
};
#[cfg(feature = "fx")]
pub use options::{CaptureMist, CaptureWeather};
#[cfg(feature = "view")]
pub use player_tags::TagSettings;
pub use replay::{ApplyError, Launch, OriginalAi, UnknownOption, rebuild};
#[cfg(feature = "view")]
pub use replay::{Ghost, GhostCapture};
pub use respawn::RespawnCause;
pub use results::RunStats;
pub use routes::{fork_own_score, fork_placement_score, fork_point_score};
#[cfg(feature = "view")]
pub use scene::Recording;
#[cfg(feature = "view")]
pub use scene::behind_glass::BehindGlassModels;
#[cfg(feature = "view")]
pub use scene::early::{Armed as EarlyArmed, EarlyPipelines, SceneTarget, arm as arm_early};
#[cfg(feature = "view")]
pub use scene::{
    Build, CallerPass, Closing, Encoding, Gpu, Placement, ViewSettings, WindowEffects,
};
#[cfg(feature = "view")]
pub use scene::{Scene, SceneBuild};
pub use sim::RaceSim;
pub use sim_race::SimRace;
pub use speed_plan::{PlanSteps, RouteProbe};
pub use spline::{Spline, circuit_length};
pub use telemetry::{Telemetry, describe};
#[cfg(feature = "view")]
pub use texture_sink::TextureSink;
#[cfg(feature = "view")]
pub use view::RaceView;
#[cfg(feature = "view")]
pub use viewpoint::WindowViews;
#[cfg(feature = "view")]
pub use visibility::TrackVisibility;
#[cfg(feature = "view")]
pub use weapon_fx::sparks::HIT_SPARK_SEVERITY;
#[cfg(feature = "view")]
pub use worker::{LoadProgress, LoadWorker, PlansAhead};

// `pub`, not `pub(crate)`: the selection screens' previews are built by the
// composition root's own `picker_stage`, which is the `[[bin]]` over this
// `[lib]` and draws a PS2 circuit's outline and craft through the same
// texture-set rule a race does.
// The two exhaust names are re-exported so a ground-truth test can assert the
// report line each one produces without spelling the literal a second time -
// the names are the executable's, and one copy of them is the point.
#[cfg(feature = "fx")]
use assets::listed_particle_effect;
#[cfg(feature = "view")]
pub use assets::{FLARE_TEXTURE, NOISE_TEXTURE};
#[cfg(feature = "view")]
use assets::{unrecovered_or_absent, untextured_note};

#[cfg(feature = "camera")]
use camera::target_of;
#[cfg(all(test, feature = "view"))]
pub(crate) use drawable::Uniforms;
#[cfg(feature = "view")]
use drawable::draw::Lists;
#[cfg(feature = "view")]
use drawable::{Drawable, SceneBlocks, SceneKind, Staging, UniformBlocks, Uploads, ViewBlock};
#[cfg(all(test, feature = "view"))]
pub(crate) use held_buttons::key_for_button;
#[cfg(feature = "view")]
use hud::load_hud;
#[cfg(feature = "fx")]
use hull_pose::model_matrix_of;
#[cfg(feature = "view")]
use hull_pose::shaken_model_matrix_of;
use spawn::{grid_poses, grid_ranks, grid_row, spawn_pose, start_position_of};
use spline::{ai_order, racing_line};
#[cfg(feature = "view")]
use visibility::visible;

/// The track a race is flown on unless another is named.
///
/// **`16_Track`, and this is a measurement rather than a preference.** The reference
/// scenario every PPSSPP capture uses is Talon's Junction White (see
/// `docs/reverse-engineering/ppsspp-debugger.md`), and the directory that holds it was
/// assumed to be `01_Track` until the recording was checked against the geometry
/// instead of against the name:
///
/// - `Data\Plugins\PI001\Definition.xml` lists `<PI_Track name="16_Track">` **first**,
///   at `soundregister="1"`, with `location="Data\Environments\16_Track"`.
///   `01_Track` is `soundregister="18"`.
/// - Decisively, the capture's own 200 recorded positions were cast against every
///   track on the disc. `16_Track` is the only one that finds geometry under **200 of
///   200** of them, and the mean height it finds is **4.002** against the
///   `4.125 - 0.147 = 3.978` this crate's own spring predicts for a resting ship.
///   Every other track and every sign convention comes out at a few dozen units off
///   or misses outright.
///
/// So a trace comparison run against `01_Track` seeded the original's Talon's Junction
/// position into a different track's collision soup, which is why `grounded` read `0.0`
/// from the first tick while the recording read `1.0` on all 200. That was read as a
/// force-law failure and it was a track-selection one.
///
/// Note the reciprocal fact recorded with it: the same 200 positions sit a fairly
/// constant **~21 units** from `16_Track`'s AI racing line, so `spline_distance` and
/// "on the driveable surface" are not the same measurement for this recording.
pub use oag_pulse::race::DEFAULT_TRACK;

/// The default team: [`oag_pulse::race::DEFAULT_TEAM`], and the reason it is
/// Assegai rather than Feisar is on the constant itself.
pub use oag_pulse::race::DEFAULT_TEAM;

/// Turns the ship model's own facing into the body's.
///
/// **A `.vex` ship is authored nose along `+Z`**, and
/// [`oag_physics::Body::forward`] is `-Z`, so a model drawn straight from the body's
/// orientation faces backwards: the chase camera sits behind the body, which is the
/// model's *nose* side, and draws the ship head-on. A half turn about the model's up
/// axis reconciles them.
///
/// Measured rather than assumed, on the default team's `Ship.vex`. Sliced along `z`,
/// the hull is 5.3 units across at the `-Z` end with the full height of the model and
/// 1,175 of its 1,334 vertices, and tapers to 0.9 across at the `+Z` end. The wide,
/// detailed, full-height end of a racing ship is its engine block and the narrow
/// tapering end is its nose; there is no reading of those numbers in which `+Z` is
/// the tail.
///
/// Confidence **85**. The measurement admits one reading and is reproducible from the
/// asset, but it is an inference from the hull's shape: nothing in the executable has
/// been read that states the convention, and only one team's model was measured.
/// Applied here, at the boundary between a gameplay body and a drawn model, and
/// deliberately **not** in `oag_mesh::mesh` - `oag-view --mesh` shows a model in its
/// own space and must keep doing so.
pub const MODEL_YAW: f32 = std::f32::consts::PI;

/// The viewport shape every camera value on the disc was authored for.
///
/// The PSP renders into 480x272 and nothing else, so an authored field of view is
/// only defined at this aspect ratio. [`crate::RaceView::projection`] is where that matters.
/// Taken from [`oag_display::space::SCREEN`] rather than written again, because it is
/// the same screen: the front end lays its widgets out in it and the camera was
/// framed for it.
pub const AUTHORED_ASPECT: f32 = oag_display::space::SCREEN.0 / oag_display::space::SCREEN.1;

/// Degrees of extra field of view per unit/s of **forward** speed.
///
/// A recovered constant, not a taste decision, and it is the whole of a
/// behaviour: the original's field
/// widens as the craft goes faster. It is a code literal at `0x08a7b6a0`, read
/// at the top of `FUN_088455ec` as
/// `craft[0x790] = dot(fwd, vel) * 0.075 + craft[0x7c]`, and `craft+0x790` is
/// added to **both** tripod fovs every frame in `Ship_UpdateCameraRigs`' tail.
///
/// Verified on the running game rather than only read: against
/// `g_camera_fov_degrees` (`0x08b34310`), `fov = 60 + 0.075 * dot(fwd, vel)`
/// reproduces to a worst residual of **0.0007 degrees over 19 consecutive
/// samples** spanning 122-146 units/s - float32 precision. `craft+0x7c` is
/// exactly zero on a clean run. Confidence 94; see
/// `docs/rendering/projection-vs-the-original.md`.
///
/// Three things about the shape of it, each of which was a wrong guess first:
///
/// - **Additive degrees, not a tangent multiplier.** It does not compose the way
///   [`display::BoostFovKick`](oag_display::display::BoostFovKick) does.
/// - **Driven by `dot(fwd, vel)`, not by speed.** The two are the same number
///   whenever the craft goes where it points, and a live sample at *negative*
///   forward velocity drove the fov to `54.26` - **below** the authored 60,
///   which no speed magnitude can do. That is what settles it.
/// - **Nothing to do with boosting.** It is present with no pad involved;
///   `BoostFovKick` remains this project's own invention and is composed
///   separately.
const SPEED_FOV_GAIN_DEG: f32 = 0.075;

/// Guard rails on the composed field of view, in degrees.
///
/// **Not recovered - the original clamps nothing here**, and at any speed the
/// game can actually reach the term lands far inside these. They exist because
/// a fov at or past `0` or `180` degrees makes `tan(fov/2)` degenerate and the
/// projection matrix `NaN`, and a renderer should not produce a broken frame
/// for a craft that has been teleported or handed an absurd velocity by a test.
const FOV_GUARD_DEG: (f32, f32) = (1.0, 179.0);

/// A chase camera's vertical field of view, `authored_deg` widened by the craft's forward
/// speed (`dot(fwd, vel)`) as the original widens it ([`SPEED_FOV_GAIN_DEG`]), within
/// [`FOV_GUARD_DEG`]. Degrees.
#[must_use]
pub fn speed_widened_fov_deg(authored_deg: f32, forward_speed: f32) -> f32 {
    (authored_deg + SPEED_FOV_GAIN_DEG * forward_speed).clamp(FOV_GUARD_DEG.0, FOV_GUARD_DEG.1)
}

/// `fov` (radians) widened by the boost kick: its half-angle tangent times `1 + kick * gain`,
/// `kick` the [`step_boost_kick`] level and `gain` the setting's
/// ([`oag_display::display::BoostFovKick::gain`]). A kick of exactly zero returns `fov`
/// bit-identical.
#[must_use]
pub fn boost_kicked_fov(fov: f32, kick: f32, gain: f32) -> f32 {
    if kick == 0.0 {
        fov
    } else {
        2.0 * ((fov * 0.5).tan() * (1.0 + kick * gain)).atan()
    }
}

/// One tick of the boost's field-of-view kick: open while the boost's own timer runs, close once
/// it has expired, both as an exponential approach so neither edge is a step. The player's
/// (`RaceView::boost_kick`) and every other local seat's (`Cam::boost_kick`) are this one rule.
#[must_use]
pub fn step_boost_kick(kick: f32, boosting: bool, dt: f32) -> f32 {
    let (target, rate) = if boosting {
        (1.0, BOOST_FOV_OPEN_RATE)
    } else {
        (0.0, BOOST_FOV_CLOSE_RATE)
    };
    let kick = kick + (target - kick) * rate * dt;
    // Snapped, so a closed kick is *exactly* zero and `boost_kicked_fov` takes its
    // bit-identical path rather than an `atan(tan(x))` round trip that never quite settles.
    if !boosting && kick < 1.0e-3 {
        0.0
    } else {
        kick
    }
}

/// The world's generator seed when nothing names one: `--race`, headless runs
/// and tests. The front end draws a fresh seed per race (`oag_game::race_seed`).
/// See `crates/core/src/rng.rs`.
pub const SEED: u64 = 1;

/// Seed for the player's exhaust flicker, kept distinct from [`SEED`].
///
/// The exhaust draws two numbers per tick and the simulation must not see them:
/// sharing a generator would let the picture change the physics, which is what
/// `docs/architecture/determinism.md` forbids. A separate seed also means the two
/// streams cannot be mistaken for each other when reading a capture.
///
/// **Slot 0 keeps exactly this value**, unshifted, so every capture and every
/// pinned exhaust number taken before the field had flares of its own still
/// reproduces - see [`craft_fx::exhaust_seed`].
pub const EXHAUST_SEED: u64 = 0xe8_a5_71_00;

/// The exhaust's per-frame budgets have to cover the whole grid.
///
/// `oag_fx::exhaust` sizes its two shared vertex buffers for
/// `exhaust::MAX_TRAILS` craft and cannot import [`MAX_SHIPS`] itself - rule 1 of
/// `docs/architecture/workspace-layout.md` runs the other way, but a render crate
/// reaching into the simulation for a constant is the kind of dependency that
/// only ever grows. This is the one place both numbers are visible, so this is
/// where they are compared.
///
/// A **compile-time** assertion, because the failure is the silent kind:
/// `exhaust::Pipeline::upload` clamps with `min`, so an undersized buffer drops
/// the last craft's ribbon with nothing in the logs.
#[cfg(feature = "view")]
const _: () = assert!(oag_fx::exhaust::MAX_TRAILS >= MAX_SHIPS);

/// Same reason as [`EXHAUST_SEED`]'s assertion above, for the Cannon's own
/// two quads: `oag_fx::weapon_quads` sizes its buffers for
/// [`oag_fx::weapon_quads::MAX_ROUNDS`] and cannot import
/// `oag_weapons::projectile::MAX_PROJECTILES` itself.
#[cfg(feature = "view")]
const _: () = assert!(oag_fx::weapon_quads::MAX_ROUNDS >= oag_weapons::projectile::MAX_PROJECTILES);

/// Seed for spark spawn parameters, kept distinct from [`SEED`] and
/// [`EXHAUST_SEED`] for the same determinism reason.
pub const SPARKS_SEED: u64 = 0x5_9a_2b_00;

/// Seed for the [`psys::Stage`]'s spawn parameters - the rocket flares and
/// the detonations. Distinct from [`SPARKS_SEED`] for the same reason that
/// one is distinct from [`SEED`].
pub const STAGE_SEED: u64 = 0x5_9a_2b_01;

/// Seed for the camera shake's phase draw. Distinct from the others for the
/// same determinism reason.
pub const SHAKE_SEED: u64 = 0x5_9a_2b_02;

/// Seed for the LeachBeam ribbon's own amplitude draws - see
/// `RaceView::leach_beam_rng`. Distinct from the others for the same
/// determinism reason.
pub const LEACH_BEAM_SEED: u64 = 0x5_9a_2b_03;

/// The archive entry a Rocket's model comes from.
///
/// **Recovered, confidence 85.** The string `Rocket_Ctor` (`0x0885cc24`) hands
/// its scene node, at `0x08a7c0e8` - see
/// `docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`. Backslashes, the way
/// the loader assembles paths, which is what the name hash needs.
pub const ROCKET_MODEL_ENTRY: &str = r"Data\Weapons\Rocket.vex";

/// The archive entry a Mine's model comes from.
///
/// **Recovered, confidence 92**, off `mine.md`'s reading of `Mine_Construct`
/// (`0x08859930`), which loads the entity's model by exactly this name.
///
/// **Drawn with no drop-time effect alongside it, and that is a checked
/// negative rather than an omission.** The Next Step that wired this asked
/// for `Mine_Init` (`0x08859ac8`) and `Mine_Construct` to be read for one
/// before any was; both were, live, in the same session this constant was
/// added. `Mine_Init`'s call list is two sound cues (`MINELAUNCH`,
/// `MINERADAR`, both already in `mine.md`) plus an allocator and an init for
/// the second cue's tracked handle - no call anywhere in it resolves to
/// `Psys_Spawn_q` (`0x08915484`). So a mine is laid silently on the visual
/// side, the same as it always was; only the sound and the body model are new.
/// The live-database caveat this carries: this session's Ghidra instance
/// resolves `Mine_Init`'s and `Mine_Construct`'s own function boundaries to
/// different addresses than `mine.md` records, most likely because
/// `just apply-names` has not been replayed into it - the *content* at both
/// documented addresses still matches `mine.md`'s reading byte for byte,
/// which is what this finding rests on rather than the addresses lining up).
pub const MINE_MODEL_ENTRY: &str = r"Data\Weapons\Pulse_Mine.vex";

/// The archive entry a Bomb's model comes from.
///
/// **Recovered, confidence 92**, off `mine.md`'s "The Bomb is the same
/// weapon, one size up" section: the Bomb's own model-loading group mirrors
/// the Mine's exactly, at `Data\Weapons\Pulse_Bomb.vex`. Same no-drop-effect
/// finding as [`MINE_MODEL_ENTRY`] - the two share `Mine_Init`'s code path
/// per that section, so what is true of one's drop is true of the other's.
pub const BOMB_MODEL_ENTRY: &str = r"Data\Weapons\Pulse_Bomb.vex";

/// The archive entry a Cannon round's model comes from.
///
/// **Recovered, confidence 85.** `Cannon_Construct` (`0x088651d8`) calls
/// `Vex_LoadModel` with exactly this string (`0x08a7c85c`) for every one of
/// the sixty round instances `CannonPool_Construct` (`0x088573b0`)
/// allocates, and hangs the node it gets at `instance+0xc0` - see
/// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "What
/// draws a Cannon round". The entry resolves in `Data.wad` on both PSP
/// pressings (name hash `b94a2a6c`, entry 1048, 6,608 bytes).
///
/// **The name is the file's, not a description**, and it is worth saying
/// once: the mesh is called *muzzleflash* while the round it is loaded for
/// is the bolt. Each round instance also builds two GU display lists of
/// hand-written quads in its constructor, textured from
/// `Data\\Weapons\\Textures\\Cannon_bolt.mip` and
/// `Cannon_muzzle_flash.mip` (`Cannon_LoadTextures`, `0x08864b00`) - see
/// [`CANNON_BOLT_TEXTURE_ENTRY`]/[`CANNON_MUZZLE_FLASH_TEXTURE_ENTRY`],
/// which list is which, and both quads' own geometry, now recovered and
/// drawn; see `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
pub const CANNON_MODEL_ENTRY: &str = r"Data\Weapons\pulse_muzzleflash.vex";

/// The archive entry the Cannon round's bolt streak textures from.
///
/// **Recovered, confidence 88.** `Cannon_DrawRound` (`0x0886545c`) binds
/// `g_cannon_bolt_texture` immediately before `Cannon_BuildBoltList`'s
/// `Gu_CallList` every frame a round is alive - see
/// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "Which
/// display list is the bolt and which the flash". Resolves in `Data.wad` on
/// both PSP pressings (name hash `ee06a033`, entry 1057, 2,064 bytes); the
/// directory layout is one level deeper than the model's own -
/// `Data\Weapons\Textures\`, not `Data\Weapons\`.
pub const CANNON_BOLT_TEXTURE_ENTRY: &str = r"Data\Weapons\Textures\Cannon_bolt.mip";

/// The archive entry the Cannon round's muzzle flash textures from.
///
/// **Recovered, confidence 88.** `Cannon_DrawRound` binds
/// `g_cannon_muzzle_flash_texture` before `Cannon_BuildMuzzleFlashList`'s
/// `Gu_CallList`, gated on the round's own age (`+0xc8 < 0.1` seconds) - see
/// [`CANNON_BOLT_TEXTURE_ENTRY`]. Resolves in `Data.wad` on both PSP
/// pressings (name hash `1762ad77`, entry 1058, 5,136 bytes), immediately
/// after the bolt's own entry.
pub const CANNON_MUZZLE_FLASH_TEXTURE_ENTRY: &str =
    r"Data\Weapons\Textures\Cannon_muzzle_flash.mip";

/// The three archive entries the Plasma's own detonation loads: a halo and
/// two hemispheres, "the expanding shell of the blast".
///
/// **Recovered, confidence 88.** `PlasmaBlast_Construct` (`0x0885fd90`) reads
/// all three strings directly out of `.rodata` - see
/// `docs/ghidra/functions/psp-pulse-usa/plasma.md#the-detonation-and-the-three-models-under-it`.
/// The load order is `PLASMA_BLAST_HALO_MODEL_ENTRY`, then
/// `PLASMA_BLAST_HEMISPHERE2_MODEL_ENTRY`, then
/// `PLASMA_BLAST_HEMISPHERE1_MODEL_ENTRY` (hemisphere2 before hemisphere1,
/// which is the file's own order, not a typo) - `weapons::blast_models`
/// keeps that order because it is also the order `PlasmaBlast_Update`'s own
/// per-model anim-time rate table pairs against.
pub const PLASMA_BLAST_HALO_MODEL_ENTRY: &str = r"Data\Weapons\pulse_plasma_halo1.vex";
/// See [`PLASMA_BLAST_HALO_MODEL_ENTRY`].
pub const PLASMA_BLAST_HEMISPHERE1_MODEL_ENTRY: &str = r"Data\Weapons\pulse_plasma_hemisphere1.vex";
/// See [`PLASMA_BLAST_HALO_MODEL_ENTRY`].
pub const PLASMA_BLAST_HEMISPHERE2_MODEL_ENTRY: &str = r"Data\Weapons\pulse_plasma_hemisphere2.vex";

/// Half-width of the sprite a projectile in flight is drawn as, in world units.
///
/// **Invented**, and now only a *fallback*: a rocket is drawn as
/// [`ROCKET_MODEL_ENTRY`]'s model when that model loaded, and as this billboard
/// only when it did not. Small enough to read as a bolt rather than a fireball
/// at the distance a rocket is fired from.
pub const PROJECTILE_SPRITE_HALF_SIZE: f32 = 1.5;

/// Every `Data\Psys` effect this race loads, and what triggers it.
///
/// Defined beside the triggers themselves in [`mod@effects`], and re-exported
/// here because that is where callers have always found it.
#[cfg(feature = "view")]
pub use effects::RACE_EFFECTS;

/// What an opponent assumes a Turbo adds to its speed, when deciding whether
/// it can afford to fire one: its peak is taken as `speed + TURBO_GAIN`.
///
/// **Ours, chosen, not measured off the original.** The boost is thrust added
/// after the cap (`T += Engine.turbo`, `docs/ghidra/functions/psp-pulse-usa/engine.md`),
/// so it adds rather than multiplies. The 2.2 ratio this replaced checked a
/// Turbo fired a tick after a respawn, at 8, for 18; it peaked at 226. Fifteen
/// lone Ace fires on Pulse, from 8 to 222, gained 100 to 230 and peaked at 198
/// to 358. Chosen over 160 de Konstruct field races (seeds 4-23, four classes,
/// both layouts) against a gain of 120 with a floor of 220, and against a
/// one-second tail; see
/// `docs/gameplay/ai.md`, "The Turbo gate reads the plan".
const TURBO_GAIN: f32 = 220.0;

/// How much clear road a craft wants in front before it spends a Turbo. Ours.
///
/// A boost more than doubles the speed, so a craft that fires one at a rival
/// two hull lengths ahead arrives in its gearbox.
const TURBO_CLEARANCE: f32 = 60.0;

/// How close along the track two craft have to be to count as alongside rather
/// than ahead or behind. Ours - about two hull lengths.
const ALONGSIDE_GAP: f32 = 16.0;

/// And how close across. Ours - about three hull widths, so a craft on the far
/// side of a wide corridor is not "alongside" in any sense worth acting on.
const ALONGSIDE_WIDTH: f32 = 12.0;

/// Placing a ship on a track lives in [`oag_gameplay::spawn`], which is where a
/// harness that is not the composition root can reach it: `oag-trace drive` puts
/// a ship on a start line exactly the way a race does and may not depend on this
/// crate. Re-exported so every call site here, and both ground-truth tests, read
/// as they did.
pub use oag_gameplay::spawn::{box_inertia, capped_spawn_height, rig_spawn_height, spawn_height};

/// A race in progress: the world, the track it is on, and the camera behind it.
///
/// **Two halves, and the few things that are neither.** [`RaceSim`] decides what
/// happens, held as `core` in a [`SimRace`] beside the speed-plan job; [`RaceView`]
/// exists so it can be seen and heard, so no renderer handle can reach the simulation.
/// Beside them sit the recording, the replay's presentation journal and the quiet flag
/// of [`Race::tick_sim_only`]: none is either half's state.
///
/// Most methods that read and write the simulation alone are `impl RaceSim` methods,
/// reached as `race.core.sim.x()` ([`RaceSim::state_hash`] among them), and those that
/// also read the race's outcome or the speed-plan job are `impl SimRace` methods, reached
/// as `race.core.x()` ([`SimRace::results`], [`SimRace::player_slot`]). The view work the
/// tick does (effects, camera, HUD, the recording) is `impl RaceView` methods, or methods
/// on the [`Stage`](stage::Stage) of view-side fields where it also reads the recording,
/// the journal or whether the tick draws; each takes the [`SimRace`] it reads as an
/// argument, and the tick calls it where the statement stood ([`stage`]). The methods on
/// `Race` run the simulation and hand the view its work, or read both halves for a caller
/// outside the tick, or one of the fields beside them, and that is what `Race` is for.
///
/// Neither half is a crate yet. See [`sim`] for what stands between `RaceSim` and
/// being one.
#[derive(Debug)]
pub struct Race {
    /// The simulation and what sits beside it: the world, the track, the
    /// opponents and the rules, and the speed-plan job. See [`SimRace`].
    pub core: SimRace,
    /// Everything this race carries only so it can be shown or heard.
    ///
    /// The camera, the particles, the exhaust, the sound banks and the reticle,
    /// in one place instead of interleaved with the world above. Nothing in
    /// here reaches [`RaceSim::state_hash`], and nothing above it may be reached
    /// *from* here - see [`view`] for the argument.
    #[cfg(feature = "view")]
    view: Box<RaceView>,
    /// The exhausts of a race with no view, see [`craft_fx`].
    #[cfg(all(feature = "fx", not(feature = "view")))]
    fx: Box<craft_fx::CraftFx>,
    /// The follow camera of a race with no view, see [`race_camera`].
    #[cfg(all(feature = "camera", not(feature = "view")))]
    camera: Box<race_camera::RaceCamera>,
    /// The recording of this race, if one was asked for, and the ghost it
    /// races against, if any. Neither reaches [`RaceSim::state_hash`] - see
    /// [`replay`].
    #[cfg(feature = "view")]
    replay: replay::ReplayState,
    /// Set for the length of [`Race::tick_sim_only`] and nowhere else. Neither
    /// half's state: it is the caller's statement that this tick is a replay
    /// whose picture and sound already happened. Read through [`Race::draws`].
    quiet: bool,
    /// [`Race::set_rear_markers`].
    #[cfg(all(feature = "camera", feature = "hud"))]
    rear_markers_on: bool,
    /// The previous tick's side of each cue edge ([`sound_edges`]).
    edges: sound_edges::CueEdges,
    /// Each craft's `WrongWay` warning, moved on by drawn ticks: its cue, the HUD widget and the
    /// pad follow it. Which craft has one depends on who is watched, so it is not in [`RaceSim`].
    #[cfg(feature = "sound")]
    wrong_way: [oag_race::wrong_way::Warning; oag_gameplay::MAX_SHIPS],
    /// Each locked LeachBeam's cursor along its chain, by pool entry, moved on by drawn ticks
    /// (`leach_pulses`).
    #[cfg(feature = "fx")]
    leach_chains: [Option<oag_fx::beam::Chain>; leach_pulses::POOL],
    /// Where the title's warning departs from the law ([`oag_title::hud::WrongWayArt`]).
    #[cfg(feature = "sound")]
    wrong_way_art: oag_title::hud::WrongWayArt,
    /// Which of the cues only some titles have this race raises ([`Race::hear`]).
    #[cfg(not(feature = "view"))]
    heard: sound_edges::Heard,
    /// The weapon events a replay raised and a drawn tick presented, matched by
    /// [`Race::settle_presentation`]. Neither half's state: no hash reads it.
    #[cfg(feature = "view")]
    journal: catch_up::Journal,
    /// What each person-flown slot's controls were on the last tick, so a test can
    /// record a driver's output as an input stream (`tests::reconcile_predict`).
    #[cfg(test)]
    last_controls: [oag_physics::ShipControls; oag_gameplay::MAX_PLAYERS],
    /// The craft pairs that touched on the last tick, for the same test.
    #[cfg(test)]
    pair_contacts: Vec<(usize, usize)>,
    /// Each of [`Self::pair_contacts`]' contact impulse, in the same order.
    #[cfg(test)]
    pair_impulses: Vec<f32>,
}

/// How fast the kick opens, per second, as an exponential approach.
///
/// Faster than [`BOOST_FOV_CLOSE_RATE`] on purpose: the boost should arrive as a
/// shove and let go slowly. Authored, like [`oag_display::display::BoostFovKick`].
pub const BOOST_FOV_OPEN_RATE: f32 = 9.0;

/// How fast the kick closes again, per second. See [`BOOST_FOV_OPEN_RATE`].
pub const BOOST_FOV_CLOSE_RATE: f32 = 3.5;

/// The drawn flap level of a craft in the grid state, on the airbrake's `0..=100` scale: both
/// flaps fully out from the race's load until the green light (`docs/physics/grid-state.md`,
/// "The flaps on the grid").
pub const GRID_FLAP_LEVEL: f32 = 100.0;

#[cfg(test)]
mod tests;
#[cfg(feature = "view")]
mod zoom;
