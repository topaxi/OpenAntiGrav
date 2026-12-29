//! One window's run: the state that outlives whatever stage is on screen.
//!
//! [`Session`] owns the device, the mixer, the input devices and the
//! settings, and swaps [`Stage`]s under them. Its methods are split across
//! the modules below, which are children rather than siblings so that each
//! still reaches the private fields it always could.

use oag_core::TickClock;

use crate::render::Renderer;
use crate::{boot, loading, movie, prefetch, settings};
use oag_gameplay::ControlScheme;
use oag_input::Controls;
use oag_mesh_render::mesh_render::Anisotropy;
use oag_present::{drs, perf, upscale};
use oag_raceplay::{self as race, catalogue, pilots};
use oag_ui::menu;

use crate::app::gpu::Gpu;
use crate::app::stage::Stage;

mod apply;
mod arrange;
mod benchmark;
mod boot_notice;
mod campaign;
mod campaign_editor;
pub(crate) mod campaign_read;
mod cover;
mod cpu_governor;
mod custom_tracks;
mod demo;
#[cfg(all(test, unix))]
mod detonator_circuits;
mod device_lost;
pub(crate) mod devrun;
pub(crate) mod disc_data;
mod draw;
mod drawing_settings;
pub(crate) mod endrace;
mod own_circuits;
// `Session::escape` and `Session::resume_race` - split out of `menus.rs`
// under the 1,000-line rule; see `escape.rs`'s own doc for why this pair is
// the seam.
mod escape;
mod family;
mod foliage;
mod frame;
pub(crate) mod frame_timing;
mod front_choices;
mod hints;
mod hosted_map;
#[cfg(not(target_arch = "wasm32"))]
mod hud_preview;
mod hud_rows;
mod join;
mod join_raced;
mod skins;
// The browser build takes the module named below instead (`lan_web.rs`,
// `online_web.rs`): a different file under the same module name, which only
// `#[path]` expresses.
mod ai_rows;
#[cfg(not(target_arch = "wasm32"))]
mod lan;
#[cfg(target_arch = "wasm32")]
#[path = "session/lan_web.rs"]
mod lan;
mod language;
mod launch2048;
pub(crate) use ai_rows::RaceboxAi;
mod launch_keys;
mod leave_race;
mod licences;
pub(crate) mod lifecycle;
mod load;
mod load_probe;
mod loyalty_award;
mod menu_sound;
mod menu_source;
pub(crate) mod menus;
mod mods_page;
mod multiplayer;
mod music;
mod music_pool_page;
mod net_tournament;
#[cfg(not(target_arch = "wasm32"))]
mod online;
#[cfg(target_arch = "wasm32")]
#[path = "session/online_web.rs"]
mod online;
mod opening_reads;
mod pacing;
pub(crate) mod pause;
mod pause_menu;
pub(crate) mod phases;
mod photo;
mod photo_hud;
pub(crate) mod photo_meta;
mod photo_rewind;
mod picker;
mod race_ended;
// Named `pilot_editor`, not `pilots` - `oag_raceplay::pilots` is already imported
// unaliased above, and a sibling module of the same name would shadow it.
mod pilot_editor;
mod placeholder;
mod player_name;
mod pointer;
pub(crate) mod preps;
mod pure_chain;
mod pure_reveal;
mod queries;
pub(crate) mod race_again;
mod reconnect;
pub(crate) mod replays;
mod rumble;
mod save_notice;
mod screens;
mod seat_assign;
mod shot_open;
mod shoulder;
mod stutter;
pub(crate) mod timing;

/// Timestamp pairs a frame's labelled passes may take (`Session::pass_stamps`): the shadow map
/// is one pass per cascade layer and the post chain a handful, so this is several times a busy
/// frame's use, at 16 bytes a pair.
pub(crate) const PASS_STAMPS: usize = 64;
mod tournament;
mod waiting;
#[cfg(target_os = "linux")]
mod wallpaper;
mod window_layout;
mod windows;

pub(crate) use benchmark::State as BenchmarkState;
pub(crate) use demo::State as DemoState;
pub(crate) use load_probe::LoadProbe;
pub(crate) use mods_page::Rebuilt;

/// The cursor grab a mouse drag has on the window.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PointerGrab {
    /// The platform locked the cursor, so only raw motion reports it.
    pub(crate) locked: bool,
    /// Where the drag was pressed, in window pixels.
    pub(crate) pressed_at: Option<(f32, f32)>,
}

/// Everything that only exists once there is a window.
pub(crate) struct Session {
    /// Keeps the desktop awake while someone plays. Before `gpu` so it lets go of the window's
    /// surface before the window can drop.
    pub(crate) idle: crate::idle::Idle,
    pub(crate) gpu: Gpu,
    /// What is on screen, over what is paused under it (ADR-0099, `crate::app::activity_stack`).
    pub(crate) stack: crate::app::activity_stack::ActivityStack<Stage>,
    /// One set of devices for both stages: they belong to the window rather than
    /// to what is on screen, so key state carries across the handoff and a focus
    /// loss releases everything whichever stage is running.
    pub(crate) controls: Controls,
    /// The d-pad direction pressed on this tick, read before a screen consumes
    /// it, for a menu sound whose screen did not say which way it moved. See
    /// [`menu_sound::pad_direction`].
    pub(crate) pad_dir: Option<oag_ui::menu::nav::Dir>,
    /// The mouse and the touchscreen, latched between ticks the way
    /// `controls` latches a key. See `crate::app::pointer`.
    pub(crate) pointer: crate::app::pointer::Window,
    /// The cursor grab a photo-mode or viewer drag has on the window, if
    /// any, synced every tick by [`Session::sync_pointer_lock`].
    pub(crate) pointer_grab: Option<PointerGrab>,
    /// The on-screen racing controls and the Android pad's stick. See
    /// `crate::app::touch`.
    pub(crate) touch_overlay: crate::app::touch::Overlay,
    /// Fingers as camera gestures, read by photo mode and the replay viewer.
    pub(crate) gestures: oag_input::gesture::Gestures,
    /// The mixer, and the device behind it when this run has one.
    ///
    /// Beside `controls` because it is the same kind of thing: a device that
    /// belongs to the run rather than to whatever is on screen, so a race
    /// starting does not restart the music. Stepped from inside the fixed
    /// timestep and never from the frame - see [`oag_sound::Audio::tick`].
    pub(crate) audio: Box<oag_sound::Audio>,
    /// Which Pulse releases this machine has. See [`App::music_discs`].
    pub(crate) music_discs: oag_sound::MusicDiscs,
    /// What the MUSIC page's rows were last made from. See `music_pool_page`.
    pub(crate) music_pool_seen: String,
    /// The race playlist's saved place: whether this run has already put it back,
    /// what was last written and the ticks since a race last wrote it. See
    /// `crate::music_state` and `session/music.rs`.
    pub(crate) music_place: crate::music_state::Run,
    pub(crate) clock: TickClock,
    pub(crate) last: web_time::Instant,
    /// Recent frame times, for the performance overlay.
    ///
    /// Fed from the same `elapsed` the fixed timestep is driven by, which is
    /// the only wall clock in the process. Nothing the simulation reads comes
    /// back out of it - see [`perf`].
    pub(crate) meter: perf::Meter,
    /// What the race's scene pass cost on the **GPU**, in the same seconds
    /// [`Session::meter`] is fed.
    ///
    /// A second meter rather than a second number in the first one, because it
    /// measures a different thing: `meter` is the interval between loop
    /// iterations, which under `Vsync::On` is the refresh and under any
    /// `FrameLimit` is the limit. This one is work, and it is the only signal a
    /// resolution controller could be built on - see
    /// [`oag_gpu::timing::PassTimer`] and
    /// [dynamic-resolution.md](../../../../docs/rendering/dynamic-resolution.md).
    ///
    /// It feeds the `dev` overlay's own reading and, since the controller
    /// landed, sits beside the reading [`Session::drs`] is given - the same
    /// number, kept as a window here and as a policy input there.
    pub(crate) scene_cost: perf::Meter,
    /// The dynamic-resolution controller, fed the same GPU reading
    /// [`Session::scene_cost`] is.
    ///
    /// Runs only while `[graphics] target_fps` names a rate; off, it
    /// is asked for the ceiling every frame and returns it. See
    /// [`oag_present::drs`], which owns the whole policy and reads nothing.
    pub(crate) drs: drs::Controller,
    /// The share of the picture's width the last frame's extent kept (`Scene::set_squeeze`).
    pub(crate) scene_squeeze: f32,
    /// The timer behind [`Session::scene_cost`], or `None` on a device that
    /// cannot be asked - in which case dynamic resolution has no signal at all
    /// and never moves the extent, whatever the menu row says. The row cannot
    /// be greyed for it: `disabled_by` names a *setting* and an adapter
    /// capability is not one. See `docs/architecture/menus.md`.
    pub(crate) pass_timer: Option<oag_gpu::timing::PassTimer>,
    /// The ring that times every separately-encoded pass under a label of its own (the glass
    /// target, the shadow passes, the probe blend, the post passes, the HUD): the rows
    /// [`oag_present::perf::GpuCost::passes`] carries. `None` on a device that cannot be asked.
    /// The resolution controller takes their sum beside the five rings above
    /// ([`timing::whole_frame_cost`]).
    pub(crate) pass_stamps: Option<oag_gpu::timing::PassTimer>,
    /// The means behind [`Self::pass_stamps`]'s rows and the frame log's `pass_ms` field.
    pub(crate) pass_costs: perf::PassCosts,
    /// Readings [`Self::pass_stamps`] last drained, kept to reuse the allocation.
    pub(crate) pass_scratch: Vec<oag_gpu::timing::PassReading>,
    /// The labelled passes of the newest timed frame, in seconds, for the resolution
    /// controller.
    pub(crate) pass_sum: f32,
    /// What FSR 3.1's six **render-resolution** dispatches cost on the GPU, in
    /// the seconds [`Session::scene_cost`] is fed.
    ///
    /// A second meter because it measures a second thing and one a player
    /// choosing an upscaler actually has to weigh: the temporal resolve runs
    /// *after* the scene pass and is not in its reading, so a render scale
    /// that halved the scene can still cost more overall. Empty on every frame
    /// no temporal upscaler ran, which is most of them.
    ///
    /// **Six dispatches and not eight since
    /// [ADR-0045](../../../../docs/architecture/adr/0045-fsr3-splits-into-a-scaled-and-a-presented-reading.md)**:
    /// the two that resolve a pixel are [`Session::upscale_presented_cost`],
    /// because they are the half of the chain a resolution controller cannot
    /// make cheaper.
    pub(crate) upscale_cost: perf::ChainCost,
    /// The timer behind [`Session::upscale_cost`].
    ///
    /// **Its own ring rather than a share of [`Session::pass_timer`]'s**: that
    /// one feeds the dynamic-resolution controller, and a slot spent on the
    /// upscaler is a frame the controller does not get a scene reading for.
    /// Four slots each is eight tiny buffers - see `PassTimer`'s own note on
    /// what a ring costs.
    pub(crate) upscale_timer: Option<oag_gpu::timing::PassTimer>,
    /// What FSR 3.1's `accumulate` and `rcas` cost on the GPU, in the same
    /// seconds - the half of the chain that runs at presentation resolution
    /// and does not move when the extent does.
    ///
    /// See [ADR-0045](../../../../docs/architecture/adr/0045-fsr3-splits-into-a-scaled-and-a-presented-reading.md)
    /// for why this is measured apart from [`Session::upscale_cost`] rather
    /// than summed with it: it is the only part of the chain that belongs in
    /// [`drs::Cost::fixed`], and counting the whole chain there made the
    /// budget smaller than the truth.
    pub(crate) upscale_presented_cost: perf::ChainCost,
    /// The timer behind [`Session::upscale_presented_cost`], on its own ring
    /// for the reason [`Session::upscale_timer`] has one.
    ///
    /// **Claimed, abandoned and resolved in lockstep with
    /// [`Session::upscale_timer`]**, never independently.
    /// `Framebuffer::resolve_scene` returns one `bool` for both because
    /// `Fsr3::render` encodes both compute passes or neither, and two rings
    /// that disagree by a frame are two rings `Session::feed_drs` can never
    /// match again - it pairs readings by frame index and treats a missing
    /// one as "not measured yet", which stalls the controller for the run.
    pub(crate) upscale_presented_timer: Option<oag_gpu::timing::PassTimer>,
    /// What the motion-blur chain costs on the **GPU**, in the same seconds.
    ///
    /// **The third meter, and the one that made the budget honest.** Motion
    /// blur draws through the render extent, so its cost falls with the
    /// resolution exactly as the scene pass's does - and it was entirely
    /// invisible: measured on an HD/Fury circuit at 2560x1440,
    /// `high` costs about 1.7 ms against a 9.3 ms frame, with the scene pass
    /// and the FSR 3.1 chain both unmoved. A controller that could not see it
    /// was budgeting against a fifth of the work it controls. See
    /// [`oag_present::drs`].
    pub(crate) blur_cost: perf::ChainCost,
    /// The timer behind [`Session::blur_cost`], on its own ring for the reason
    /// [`Session::upscale_timer`] has one.
    ///
    /// **Bracketed across six passes with one pair**, which is what
    /// `PassTimer::half_writes` exists for: the chain is prepare, two tile
    /// reductions, a neighbour-max, a gather and a copy, and timing any single
    /// one of them would measure a fraction of the cost.
    pub(crate) blur_timer: Option<oag_gpu::timing::PassTimer>,
    /// Which recent frames encoded the motion-blur chain, so a reading
    /// [`Session::blur_timer`] has not brought back is told "blur did not run"
    /// (free) from "not measured" (a skipped frame). See [`timing::Drawn`].
    pub(crate) blur_drawn: timing::Drawn,
    /// The step each recent frame drew the glass and sea target at under REFLECTION RESOLUTION
    /// `auto`, `None` for a frame drawn otherwise, so the reflection rung is fed only readings
    /// of the step it is at (`oag_present::drs::reflection`).
    pub(crate) reflection_drawn: timing::Drawn<Option<oag_display::display::ReflectionResolution>>,
    /// The race the reflection rung last learned on (`cpu_governor::combination`): another
    /// circuit's target starts it again from the original's size.
    pub(crate) reflection_race: Option<u64>,
    /// What Wipeout HD/Fury's read bloom chain costs on the **GPU**, in the
    /// same seconds.
    ///
    /// **The fourth meter, and the fix for a gap ADR-0042 recorded rather than
    /// closed.** `oag_post::hd_bloom::Chain::run` draws through the
    /// render extent - the same viewport every level of its ladder follows -
    /// so its cost belongs beside the scene pass and the motion-blur chain in
    /// [`drs::Cost::scalable`], not folded into `drs::RESIDUAL_SHARE` as an
    /// assumed constant. See
    /// [ADR-0043](../../../../docs/architecture/adr/0043-hd-bloom-joins-the-scalable-budget.md).
    ///
    /// `None` on Pulse, Pure, and any HD circuit whose `track.envsettings`
    /// carries no `HDR and Bloom` block - `race::scene::frame::Scene::hd` is
    /// `None` there too, and `stats.hd_bloom_encoded` is how the frame loop
    /// tells the two "nothing measured" cases (no chain, ring full) apart.
    pub(crate) hd_bloom_cost: perf::ChainCost,
    /// The timer behind [`Session::hd_bloom_cost`], on its own ring for the
    /// reason [`Session::upscale_timer`] has one.
    ///
    /// **Bracketed the same way [`Session::blur_timer`] is**, with one
    /// simplification: `Chain::run` has no early return, so the only way a
    /// claim goes unwritten is a scene with no `Chain` at all, never a
    /// mid-chain bail-out.
    pub(crate) hd_bloom_timer: Option<oag_gpu::timing::PassTimer>,
    /// How long [`Session::frame`] itself took, in the same seconds
    /// [`Session::meter`] is fed - the **fifth** meter, and the first one that
    /// is not a GPU timestamp at all. Measured from the swapchain acquire near
    /// its top (`Gpu::acquire`) to the present, so both blocking swapchain
    /// calls are inside it and inside [`Session::present_cost`] alike.
    ///
    /// **What the `OTHER` row could never say.** That row is
    /// `frame - (every timed pass)`, and a large one has three possible
    /// causes - idle sleep under a frame limiter or vsync, CPU work on this
    /// thread, and GPU passes nothing brackets - which no amount of further
    /// device timing can tell apart, because the first of them is not GPU
    /// work and not work at all. Two `Instant`s do tell them apart, and they
    /// need no adapter feature: a machine with no `TIMESTAMP_QUERY` gets this
    /// breakdown when it gets no other. See [`perf::CpuCost`].
    ///
    /// Deliberately **display-only**. It is not fed to [`Session::drs`] and
    /// must not be: `drs::Cost` splits GPU cost by whether the render extent
    /// moves it, and a CPU reading answers a different question - see
    /// `race::scene::frame::Scene::render`'s own note on which passes may be
    /// timestamped for the controller.
    pub(crate) cpu_cost: perf::Meter,
    /// How much of [`Session::cpu_cost`] went into the two swapchain calls
    /// that may block - `Surface::get_current_texture` and `Queue::present`.
    ///
    /// The sixth meter, and the one that separates a loop *waiting* from a
    /// loop *working*: under [`perf::Vsync::On`] the wait for the refresh
    /// happens inside the frame rather than in the limiter's own sleep, so
    /// without this a vsync-bound run reads as CPU-bound.
    pub(crate) present_cost: perf::Meter,
    /// The CPU governor (`oag_present::governor`): the live level of this project's own
    /// CPU-heavy extras held down, as a runtime override ([`Session::governed_profile`]).
    pub(crate) governor: oag_present::governor::Governor,
    /// The newest whole-frame GPU time the resolution controller was fed, in seconds: the
    /// governor's "is the GPU the bound side" reading.
    pub(crate) governor_gpu: Option<f32>,
    /// The frame index [`Session::governor_gpu`] was written on, so a reading older than a few
    /// frames (a build with no scene, a skipped window) is not taken for this frame's.
    pub(crate) governor_gpu_at: u64,
    /// The last frame's swapchain acquire plus `present` time, in seconds, so the governor
    /// reads CPU time without the wait.
    pub(crate) last_present_seconds: f32,
    /// What the output can show: the monitor's report and the frames that prove it
    /// (`oag_present::refresh`), read through [`oag_present::refresh::held_hz`].
    pub(crate) display: oag_present::refresh::Display,
    /// The last display rate logged, so a change is one `debug` line.
    pub(crate) logged_display_hz: Option<Option<u32>>,
    /// When the monitor's report was last asked for.
    pub(crate) display_polled: Option<web_time::Instant>,
    /// The present mode the current race's display frames were taken under, or `None` outside a
    /// race; a change drops the measurement.
    pub(crate) display_mode: Option<wgpu::PresentMode>,
    /// The surface's configure count the display frames were taken under; a rebuilt swapchain
    /// (a resize, an outdated or lost surface) drops the measurement.
    pub(crate) display_configures: u64,
    /// Where each window frame's input sample sat against its swapchain
    /// acquire, summed a second at a time and logged at `debug`. See
    /// [`frame_timing`].
    pub(crate) frame_timing: frame_timing::FrameTiming,
    /// Which stretch of the frame the thread's CPU goes into, for `--frame-log`. See [`phases`].
    pub(crate) phases: phases::PhaseClock,
    /// Whether the "this target is out of reach" line has already been said
    /// for the spell the controller is currently in.
    ///
    /// The condition is per-frame and would otherwise be a log line per frame;
    /// what a reader wants is the edge. Cleared when the controller stops
    /// reporting it, so a target that becomes reachable again and then does
    /// not says so twice.
    pub(crate) drs_unreachable_said: bool,
    /// Window 1's cost of each frame of a multi-window race, until every further window's
    /// rings have come back for it and the sum is fed to [`Session::drs`]
    /// ([`Session::feed_windows`]). Empty with one window.
    pub(crate) window_ahead: std::collections::BTreeMap<u64, drs::Cost>,
    /// The right eye's timers in 3D ([`timing::stereo`]).
    pub(crate) eye_timing: Box<timing::stereo::EyeTiming>,
    /// Which frame the loop is on, counted rather than timed.
    ///
    /// Exists because a GPU reading arrives a frame or more after the frame it
    /// describes, so it has to name one: see
    /// [`oag_gpu::timing::Reading::frame`] and [`Session::stall_frame`].
    pub(crate) frame_index: u64,
    /// The most recent frame that carried a load.
    ///
    /// A reading from that frame or earlier is thrown away rather than
    /// recorded, which is [`Session::stalled`]'s guard applied to a
    /// measurement that arrives late: `meter.clear()` cannot reach a reading
    /// that has not come back yet, and a track load measured as a frame would
    /// drive a controller to the floor and take seconds to climb back.
    pub(crate) stall_frame: u64,
    /// The `Dev` overlay's memory line, throttled - see [`perf::memory::Probe`].
    pub(crate) memory: perf::memory::Probe,
    /// Draws the overlay over whatever the stage drew.
    ///
    /// A renderer of its own because a race has none: `race::Scene` draws
    /// meshes and knows nothing about text.
    pub(crate) overlay: Box<Renderer>,
    /// The cursor's own sprite, on `overlay`'s sheet - see
    /// `crate::cursor`. Rebuilt whenever the title changes, which is
    /// once: the chooser's own until a disc is picked, the title's after.
    pub(crate) cursor_sheet: oag_hud::sprite::Sheet,
    /// Which title `cursor_sheet` was built for; `None` is the chooser's.
    pub(crate) cursor_title: Option<(&'static str, usize)>,
    /// Set whenever the loop is about to stall on a load, so the frame that
    /// carries it is dropped from [`Session::meter`] rather than measured.
    ///
    /// Starts `true`: the first frame's `elapsed` reaches back to before the
    /// window existed.
    pub(crate) stalled: bool,
    /// The `frame: N ms` warn's rate limit - see [`stutter::Stutter`].
    pub(crate) stutter: stutter::Stutter,
    /// Moved by `Start` while a race is running on a title with no pause screen
    /// of its own, or in a split-screen race: freezes the tick, nothing else,
    /// and counts a resume down in a race with more than one person. There is
    /// deliberately no pause screen behind it, only the line under it (a title
    /// that has one opens it instead, `session::pause_menu`) - see
    /// `session::pause`, which owns the rules and the one gate
    /// (`pause::State::ticks`).
    pub(crate) pause: crate::pause::State,
    /// Photo mode while it is open: the race stands still and the camera is the player's
    /// (`session::photo`).
    pub(crate) photo: Option<Box<photo::Open>>,
    /// Photos still being written, which outlive the mode that took them.
    pub(crate) photo_writes: crate::photo::writes::Writes,
    /// The reads started on a worker for a screen (`session::preps`).
    pub(crate) preps: preps::Preps,
    /// The recorded races the REPLAYS page lists, read each time the menus open
    /// (`session::replays`).
    pub(crate) replay_list: Vec<crate::replays::Entry>,
    /// Replays WATCH opened and the rebuild refused, with the reason: the page lists them
    /// dimmed (`crate::replays::page::Context::refused`).
    pub(crate) replay_refused: std::collections::BTreeMap<std::path::PathBuf, String>,
    /// A recording WATCH asked to open, from the launch to the race's hand-over
    /// (`session::replays`).
    pub(crate) watching: Option<Box<replays::Watching>>,
    /// The attract demo's idle count, chain and the demo being loaded (`session::demo`).
    pub(crate) demo: demo::State,
    /// The in-game benchmark's launch and what to restore after it (`session::benchmark`).
    pub(crate) benchmark: benchmark::State,
    /// The replay viewer while a recording is being watched (`session::replays`).
    pub(crate) viewer: Option<replays::Active>,
    /// The line over the screen that says why a dropped screenshot did not open
    /// (`session::shot_open`).
    pub(crate) notice: Option<shot_open::Notice>,
    pub(crate) saves: save_notice::State,
    /// Whether this run has a player to answer a boot notice: every run but a scripted or
    /// timed one, unless `--boot-notice` asks (`session::boot_notice`).
    pub(crate) boot_notice_answerable: bool,
    /// The boot notices still to show over the loading screen (`session::boot_notice`).
    pub(crate) boot_notice: Option<boot_notice::BootNotice>,
    /// The screenshot `--replay-png` names, until the main menu is up to open it.
    pub(crate) shot_cli: Option<std::path::PathBuf>,
    /// A screenshot's viewer is loading: a failure then is told to the player, not listed.
    pub(crate) shot_pending: bool,
    /// The live race's pad rumble, or `None` (`session::rumble`).
    pub(crate) rumbler: Option<crate::rumble::Rumbler>,
    /// The session's wall clock in seconds, read once a frame: what a pause's
    /// owner timeout and the resume countdown are measured on. A race that is
    /// frozen has no ticks to count, so this is not simulation time and is never
    /// hashed.
    pub(crate) wall: f64,
    /// When [`Self::wall`] last had the race move again out of a resume
    /// countdown, so `GO` can linger on screen for a moment.
    pub(crate) go_at: Option<f64>,
    /// Where [`Self::wall`] counts from.
    pub(crate) wall_origin: web_time::Instant,
    /// When the next frame is due, under a frame limit.
    ///
    /// A schedule rather than a stopwatch - see
    /// [`Session::schedule_next_frame`], which is where the difference between
    /// asking for 240 and getting it lives.
    pub(crate) next_frame: web_time::Instant,
    /// The limit [`Session::schedule_next_frame`] last logged, so a switch
    /// between the front end's cap and the race's is one line in the log and a
    /// steady run is none.
    pub(crate) logged_limit: Option<perf::FrameLimit>,
    /// What `Launch Game` starts, kept because the front end is loaded long
    /// before anyone knows whether a race will be asked for.
    ///
    /// `None` only while the chooser is on screen: it names a `source`, and
    /// which source is precisely what has not been decided yet. See
    /// [`Session::finish_launcher`]. The menus' own copy: a launch snapshots it into its run
    /// (`RunContext::options`), and a relaunch, a demo or a benchmark reads that instead.
    pub(crate) race_options: Option<race::Options>,
    /// The track the command line named (`--ballisticng-track`/`--track-file`), which
    /// every launch that does not pick its own sets on `race_options`; a CUSTOM
    /// a two-title race sets its file there instead, and RACE AGAIN keeps whatever was
    /// raced. See [`Session::inherit_cli_foreign_track`].
    pub(crate) cli_foreign_track: Option<std::path::PathBuf>,
    /// What the command line decided, until a pick turns it into a boot.
    ///
    /// Taken by [`Session::finish_launcher`], which is what makes that
    /// once-only: a second pick would find `None` and do nothing.
    pub(crate) pending: Option<crate::app::prepare::Pending>,
    /// `--trace`, kept because the stage that reads it may be built here.
    ///
    /// Every other stage is built in `App::open`, which has the flag in hand;
    /// the loading screen a pick opens is built in [`Session::finish_launcher`]
    /// long after that.
    pub(crate) trace: bool,
    pub(crate) log_every: u32,
    /// `--give`, carried into the race loop. See the CLI field.
    pub(crate) give: Option<oag_tables::weapons::Weapon>,
    /// `--no-intro`, carried into the race loop. See the CLI field.
    pub(crate) no_intro: bool,
    /// `--original-menu`, carried into the loop. See the CLI field.
    pub(crate) original_menu: bool,
    /// `--preseat`, `--script`, `--frame-log`, carried into the loop. See `session::devrun`.
    pub(crate) dev: crate::devrun::Dev,
    /// When the script and the frame log started counting, and the frame log's window.
    pub(crate) dev_clock: crate::app::session::devrun::Clock,
    /// `--connect`: the race is stepped through the server's protocol instead of
    /// `Race::tick`. See `crate::net_play`.
    pub(crate) net: Option<Box<crate::net_play::NetPlay>>,
    /// `--net-bot`, carried so a LAN race started from the menus is flown by the driver too.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "LAN play is native only")
    )]
    pub(crate) net_bot: bool,
    /// `--net-laps` and `--net-port`, over a LAN race hosted from the menus.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "LAN play is native only")
    )]
    pub(crate) host_aids: crate::net_play::HostAids,
    /// `--default-lobby` and `--lobby-ca`, over the menus' ONLINE connect step.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "online play is native only")
    )]
    pub(crate) lobby: crate::online_screen::LobbyFlags,
    /// Ticks a network race has stood ended with nobody finished (`session::frame`).
    pub(crate) net_over_ticks: u32,
    /// When a network Tournament's results came up, for the leg that starts by itself
    /// (`session::net_tournament`).
    pub(crate) net_results_since: Option<web_time::Instant>,
    /// `--autopilot`, carried the same way and applied to every race this
    /// session starts - including one launched from the menus, which is how
    /// the results table is reached without driving. See
    /// `race::RaceSim::set_autopilot`.
    pub(crate) autopilot: bool,
    /// `--autopilot-pilot`, carried the same way. See `race::RaceSim::set_autopilot_pilot`.
    pub(crate) autopilot_pilot: Option<oag_ai::Pilot>,
    /// `--autopilot-skill`, carried the same way. See `race::RaceSim::set_autopilot_tuning`.
    pub(crate) autopilot_skill: Option<oag_ai::Difficulty>,
    /// `--ai`, carried the same way. See `crate::ai_choice`.
    pub(crate) ai_choice: crate::ai_choice::AiChoice,
    pub(crate) anisotropy: Anisotropy,
    /// The control scheme every race this session starts is driven with.
    ///
    /// Resolved once, at startup, from `--scheme` over `[controls] scheme`, and
    /// not re-read afterwards. Deliberate: a scheme changed mid-race would leave
    /// a half-finished gesture armed in `ShipState`, so the `CONTROLS` row says
    /// the change applies to the next race the way `BOOST FOV KICK` does.
    pub(crate) scheme: ControlScheme,
    /// Set the first time `Launch Game` starts a race, so a load that fails is
    /// reported once rather than on every frame.
    pub(crate) launched: bool,
    /// Whether a person is at this launch (`Cli::is_interactive`): only then may the first-run
    /// name prompt open.
    pub(crate) interactive_launch: bool,
    /// The first-run prompt has been shown this run, answered or not.
    pub(crate) player_asked: bool,
    /// Whether the phone's soft keyboard is up (`soft_keyboard`).
    pub(crate) soft_keyboard: bool,
    /// The persisted settings, kept because the menus change them and every
    /// change is written straight back.
    pub(crate) settings: settings::Settings,
    /// Best lap, best total time and the last result, per circuit/mode/class -
    /// loaded once at [`Session`] construction and rewritten whenever a race
    /// finishes or is left. See `crate::records`'s own module doc for why
    /// this exists at all, and `Session::frame`/`Session::escape` for the two
    /// places that ever call [`oag_records::Store::record`].
    pub(crate) records: oag_records::Store,
    /// The `started` count of the race song last counted ([`Self::count_heard_song`]).
    pub(crate) heard_song: u32,
    /// The footer ticker's messages and what they were drawn from (the title and the lifetime
    /// counters' events), so the draw runs again only when a counted event changes it.
    pub(crate) ticker_tips: Option<((&'static str, u64), Vec<String>)>,
    /// Where the campaign's `Selector` pulses stood when the screens were last left; a new
    /// `RACE CAMPAIGN` resumes them. Memory only: a relaunch is a cold start.
    pub(crate) selector_phases: oag_ui_screens::campaign::pulse::SelectorPhases,
    /// `--anim-seconds`: pins the trackside animation clock instead of deriving
    /// it from the tick.
    ///
    /// **Not in [`Self::settings`], on purpose.** It is a harness knob, and the
    /// boolean it replaced (`[graphics] animated_textures`) was persisted -
    /// which is how a value written before the default flipped went on
    /// freezing circuits long after the animation stopped being a guess.
    pub(crate) anim_seconds: Option<f32>,
    /// `--pvs`: overrides `[graphics] pvs_culling` for this run.
    ///
    /// **Not in [`Self::settings`], on purpose**, for the reason
    /// [`Self::anim_seconds`] is not: it is a harness knob for answering "did
    /// the visibility set take that geometry, or something else?", and a value
    /// persisted into a settings file would keep answering it long after the
    /// question was closed.
    pub(crate) pvs_culling: Option<bool>,
    /// `--camera-jitter`: offsets the camera by a sub-pixel each frame.
    ///
    /// **Not in [`Self::settings`], on purpose**, and for a stronger reason
    /// than [`Self::anim_seconds`] and [`Self::pvs_culling`] are not: those are
    /// harness knobs, where this is infrastructure for an upscaler that does
    /// not exist yet. On its own it strictly worsens the picture, so there is
    /// no version of it a player should be offered a row for - and a value
    /// persisted now would still be set when the real gate ("is a temporal
    /// upscaler selected") arrives to replace it. See `oag_post::jitter`.
    pub(crate) camera_jitter: bool,
    /// The Zone visualiser's per-band peak-hold.
    ///
    /// On the session rather than on the race stage because it is ballistics
    /// over time: a hold rebuilt when a stage is is a hold that restarts from
    /// silence, and the original keeps its own sixteen floats in a struct
    /// that outlives a frame. See
    /// `oag_mesh_render::mesh_render::zone::Hold` for the recovered rule.
    pub(crate) zone_hold: oag_mesh_render::mesh_render::zone::Hold,
    /// Where every stage draws, before it is stretched onto the surface.
    ///
    /// On the session rather than a stage because it outlives them: a race
    /// taking the window over does not want a fresh target, and its size is a
    /// property of the window and the settings, not of what is on screen.
    pub(crate) framebuffer: upscale::Framebuffer,
    /// How many races this run has launched, which is what varies the loading
    /// screen's feature draw.
    ///
    /// **A counter rather than a clock**, so a run is reproducible: the seed a
    /// screen draws with is this, and two runs that launch the same races in
    /// the same order see the same features. See `loading::Screen::new`.
    pub(crate) races_launched: u64,
    /// Drawn at launch, so the first race's loading tip differs from run to run
    /// ([`crate::race_seed::tip_draw`]).
    pub(crate) tip_seed: u64,
    /// Set when a menu asks to quit, read by the event loop.
    pub(crate) quit: bool,
    /// The graphics device was lost and the session has saved what it could
    /// (`session::device_lost`); the run ends, or restarts itself on the front end.
    pub(crate) lost: Option<crate::app::device_loss::Lost>,
    /// [`Session::wind_down`] has run: a second call has nothing left to save.
    pub(crate) wound_down: bool,
    /// The run before this one ended on a lost device and the menu has not said so yet.
    pub(crate) last_run_lost: bool,
    /// What the menus need, when this run has menus at all.
    pub(crate) shell: Option<Shell>,
    /// The source the race box's selection screens read, opened on a worker on the first menu
    /// frame - see `session::menu_source`.
    pub(crate) menu_source: menu_source::MenuSource,
    /// The HUD the `hud` settings page shows while it is up.
    pub(crate) hud_preview: super::hud_preview::HudPreview,
    /// What Track Select and Ship Select would open on, read ahead - see
    /// `session::opening_reads`.
    pub(crate) opening_reads: opening_reads::OpeningReads,
    pub(crate) prompt: crate::prompts::PromptState,
    /// Every screen filter this run can offer: the built-ins and the player's
    /// own `shaders/` directory, polled once a second by the frame loop so a
    /// saved edit shows without a restart. See `crate::screen`.
    pub(crate) screen_filters: crate::screen::Catalogue,
    /// The last `screen_filter` id the profile named that the catalogue could
    /// not find, so the frame loop says so once rather than sixty times a
    /// second. See `Session::note_missing_screen_filter`.
    pub(crate) missing_screen_filter: Option<String>,
    /// The title `--race` opened - see `App::race_title`. Read only when
    /// `shell` is `None`, which is exactly the `--race` route.
    pub(crate) race_title: Option<&'static oag_title::Title>,
    /// The platform that same source is for - see `App::race_platform`.
    pub(crate) race_platform: Option<oag_disc::Platform>,
    /// Every title this machine can currently open a source for, one row per
    /// distinct title - what a `titles_available` and a `craft_titles` row
    /// offer, and how a `launch_race` row with a title key turns a picked
    /// title's name back into a source path.
    ///
    /// Surveyed once here rather than reused from whatever decided the disc
    /// chooser in `app.rs`: the two run in different processes' worth of
    /// state (this is `App`/`Session`, the chooser's own decision is local to
    /// `app.rs`) and threading one through costs more than a second survey,
    /// which happens once per windowed boot, not per frame. See
    /// `crate::launcher::{survey, distinct_titles}`.
    pub(crate) titles: Vec<oag_ui_screens::shell::launcher::Candidate>,
    /// A two-title race page's CUSTOM tracks. See [`crate::custom_tracks`].
    pub(crate) custom_tracks: crate::custom_tracks::Scan,
    /// What each craft disc holds of a mode's data, for a two-title race page's MODE row.
    pub(crate) disc_data: disc_data::DiscData,
    /// Workers compiling the foliage pipelines of a race the player switched to
    /// `ScenerySort::Depth` - see `foliage.rs`.
    pub(crate) foliage_builds: Vec<oag_thread::Task<()>>,
    /// What the loading screen draws, kept for the *second* time it goes up.
    ///
    /// The boot's own screen used to consume these on the way past, which was
    /// enough while the only wait they covered was the one before the front
    /// end. A race load puts the same screen up again, and the title's own
    /// backdrop, tips and caption were read once with the archives open - so
    /// they are held here rather than read again with a menu on screen. See
    /// `Session::launch_race`.
    pub(crate) loading_assets: loading::Assets,
    /// The picked game's picture over the boot.
    pub(crate) cover: Option<cover::Cover>,
    /// The looping picture the menus are drawn on, when this source has one.
    ///
    /// On the session and not in [`Shell`], which is `Clone`d into every stage
    /// that needs it: a movie is a decoder and a multi-megabyte blob, held once.
    /// The menu stage borrows the feed for the one upload it needs and owns the
    /// playhead. See [`MenuStage::backdrop`].
    ///
    /// **It outlives the menu stage on purpose.** A player walking menu -> race
    /// -> menu goes on with the same decoder and the same frame: nothing takes
    /// from the feed while a race is on screen or parked under the menus, so
    /// the worker fills its ring and parks.
    ///
    /// **It also outlives the boot sequence, and that is the whole reason there
    /// is one movie here rather than two.** The front end draws out of this same
    /// feed under `Show Logo` and hands its playhead to the menus when it ends -
    /// see [`frontend::Player::carried_loop`] - so nothing is restarted on that path. A
    /// [`movie::Feed::restart`] is only for a menu stage with no playhead to
    /// continue.
    pub(crate) backdrop: Option<movie::Feed>,
    /// The backdrop's frame rate and where on screen it goes, kept because the
    /// feed carries pixels and not presentation.
    pub(crate) backdrop_shape: Option<BackdropShape>,
    /// The menus' movie, put aside while no menu stage holds it: the playhead and
    /// the picture it was drawing, so the next menus go on from that frame
    /// ([`Session::keep_menu_backdrop`]). `None` before the first race and after
    /// the feed it belongs to is replaced.
    pub(crate) held_menu_backdrop: Option<crate::app::menu_stage::Backdrop>,
    /// The 2048 map the running event was launched from (`session::hosted_map`).
    pub(crate) parked_map: Option<hosted_map::ParkedMap>,
    /// The profile as it stood before the first campaign event finished since the map was
    /// last shown: what the unlock cards are the difference from. On Pure, the profile as the
    /// last race was set up: what the `Show Unlocks` reveal is the difference from
    /// (`Session::open_pure_reveal`).
    pub(crate) unlock_before: Option<Box<oag_records::Store>>,
    /// The speed class of the last race set up, as its launch resolved it: the class whose
    /// successor the `Show Unlocks` reveal may name.
    pub(crate) raced_class: Option<String>,
    /// The `--prefetch` worker, when this run started one.
    ///
    /// **On the session and not on the loading stage.** The stage is replaced
    /// the moment the wait is over, and a handle owned by it would be dropped by
    /// that replacement - `Prefetch`'s `Drop` sets the stop flag, so a run whose
    /// loading screen finished planning first would silently abandon everything
    /// still to convert. Here it outlives every stage and is joined once, at the
    /// exit, by [`App::finish_prefetch`].
    pub(crate) prefetch: Option<prefetch::Prefetch>,
    /// What `--prefetch` asked for, until it is safe to start. See
    /// [`App::prefetch`] and [`Session::start_prefetch`].
    pub(crate) prefetch_pending: Option<prefetch::Options>,
    /// `--overlay`, applied when the sequence is assembled. Not to be confused
    /// with [`Self::overlay`] above, which is the performance overlay's own
    /// renderer: this one draws the intro's frame counter.
    pub(crate) boot_overlay: bool,
    /// `--pick-language`, read at the same moment.
    pub(crate) pick_language: bool,
    /// When the race scene finished building, kept until the first race frame
    /// is presented.
    ///
    /// Diagnostic only - it exists to answer "where did the wait actually go"
    /// with a timestamp rather than a guess, while the fade-to-race hand-off
    /// is still being tuned. See [`Session::advance_race_build`],
    /// [`Session::finish_race_loading`] and [`Session::frame`], which log the
    /// three points a stall could be hiding in: the build itself, the hand-off,
    /// and the first frame drawn with the new scene - the last of which is
    /// where a driver that defers pipeline compilation to first use would show
    /// up, since building the pipeline object earlier does not force that.
    pub(crate) race_ready_at: Option<web_time::Instant>,
    /// When leaving the network race was asked about (`session::leave_race`).
    pub(crate) leave_asked: Option<web_time::Instant>,
    /// When the LAUNCH RACE press was handled, kept until the first race frame is presented:
    /// the wait a player sees, which a window-less `--drive` run reads off the `debug` line
    /// that frame logs.
    pub(crate) launch_began: Option<web_time::Instant>,
    /// The confirmed circuit's bytes, read while Ship Select is up and handed to the load the
    /// launch starts (`Session::start_read_ahead`), or the next tournament leg's, read while the
    /// finished leg's end screens are up (`Session::start_next_leg_read_ahead`). Dropped on Back,
    /// on a new pick, on leaving the race, and when a launch takes it.
    pub(crate) read_ahead: Option<oag_raceplay::Prefetch>,
    /// The race pipelines compiled while the menus are up.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) pipelines_ahead: crate::app::pipelines_ahead::PipelinesAhead,
    /// `--measure-race-load`, when this run was asked to time its race
    /// loads. See `session::load_probe`.
    pub(crate) load_probe: Option<load_probe::LoadProbe>,
    /// The run being launched (ADR-0099): its campaign slots, a 2048 event, and once
    /// `Session::launch_race` has run, the options it launched with. The race build moves it
    /// into the `RaceStage`, so it is `None` while a race is on screen unless a relaunch is
    /// starting. A RACE-page or keyed launch drops whatever an abandoned launch left here.
    pub(crate) run: Option<crate::app::run_context::RunContext>,
    /// The mod campaign the campaign screens show, by
    /// `crate::campaign::custom::Custom::key`; `None` is the disc's own. Kept
    /// across a race so RETURN TO GRID reopens the same campaign.
    pub(crate) custom_campaign: Option<String>,
    /// The split-screen lobby Start left, from the join screen's START until the
    /// race it asked for is built (`crate::split_screen::seat_for_launch`, which drains it)
    /// or the player backs out of the race box's screens (which drop it). `None`
    /// is an ordinary race.
    pub(crate) split_lobby: Option<oag_input::lobby::Lobby>,
    /// Which way a two-person race is cut: `--split-cut` at the start, then the race box's
    /// `SPLIT SCREEN` row on a title that authors it, set when the join screen starts the
    /// race. Kept across a restart from the end screens, which keeps the seats.
    pub(crate) split_cut: oag_render::viewport::Cut,
    /// The windows after the first of a `--windows N` run (`crate::app::windows`): empty until
    /// [`Session::open_screens`] has opened them, and then one per seat still open.
    pub(crate) screens: Vec<crate::app::windows::Screen>,
    /// Whether this run has opened seats: from then on an event for a window that is
    /// neither window 1 nor an open seat is dropped, and a lost focus means every window's.
    /// Stays set when the last seat closes, so a late event of a closed window is still
    /// not window 1's. Never set on a run with one window.
    pub(crate) screens_opened: bool,
    /// The windowed inner size of each window F11 sent fullscreen, to put it back on the way out.
    pub(crate) windowed_sizes: Vec<(winit::window::WindowId, winit::dpi::PhysicalSize<u32>)>,
    /// How many windows `--windows` asked for, in all, until the seats are opened (or
    /// refused for the title); `0` for a run with one window. See [`Session::screens_to_open`].
    #[cfg_attr(
        any(target_arch = "wasm32", target_os = "android", target_os = "ios"),
        allow(dead_code)
    )]
    pub(crate) windows_wanted: u8,
    /// What `--windows` / `--window-seats` asked for, kept for the run: a race the menus launch is
    /// laid out by it ([`crate::split_screen::layout_for`]). Empty for one window.
    pub(crate) window_layout: Vec<crate::split_screen::WindowSeats>,
    /// `--windows-fullscreen`: each window borderless fullscreen on a monitor of its own.
    #[cfg_attr(
        any(target_arch = "wasm32", target_os = "android", target_os = "ios"),
        allow(dead_code)
    )]
    pub(crate) windows_fullscreen: bool,
    /// Whether [`Self::window_layout`] is the layout screen's choice for the split race it started
    /// (rather than `--windows`/`--window-seats`, which seat everyone a menu race fields): a
    /// later one-person race from the menus stays one person in window 1
    /// ([`Session::seat_the_windows`]), whatever windows are still open.
    pub(crate) window_layout_chosen: bool,
    /// The monitor each further window was chosen to sit on, by name, window 2 first: the
    /// layout screen's choice (`Session::apply_window_layout`). Empty for a `--windows` run,
    /// whose windows sit beside window 1.
    #[cfg_attr(
        any(target_arch = "wasm32", target_os = "android", target_os = "ios"),
        allow(dead_code)
    )]
    pub(crate) window_monitors: Vec<String>,
    /// Which of the run's windows have focus. Used only while there are seats: with one
    /// window a lost focus is acted on at once, as it always was.
    pub(crate) focus: crate::app::windows::Focus,
    /// Windows (bit `i` is window `i + 1`, window 1 being 0) a left click landed on since
    /// the last tick. Only the further windows set one: window 1's is `pointer`'s. Read by
    /// the pause as that window's first seat's Start, and nothing else.
    pub(crate) seat_clicks: u8,
    /// Set while the RACE page is the LOCAL MULTIPLAYER flow's settings step
    /// (`Session::open_multiplayer_settings`): the lobby the join screen made is kept through
    /// the page's changes and the Track and Ship Select that follow. Cleared, with the lobby,
    /// when the menu leaves the page (`Session::sync_multiplayer`).
    pub(crate) multiplayer: bool,
    /// LAN play, from HOST GAME or JOIN GAME until the menus reopen after the race
    /// (`session::lan`). It owns the in-process host and the connection while they run.
    pub(crate) lan: Option<lan::Lan>,
    /// Online play, from the ONLINE row until the player leaves the ONLINE page
    /// (`session::online`). It owns the lobby connection through the race.
    pub(crate) online: Option<online::Online>,
    /// The ship this machine flies in a LAN race: its own pick, sent in the hello.
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "LAN play is native only")
    )]
    pub(crate) lan_team: String,
    /// The livery folder sent with [`Self::lan_team`], empty for the team's default paint.
    pub(crate) lan_livery: String,
    /// Ship Select is up over a LAN room.
    pub(crate) lan_picking: bool,
    /// The pick last sent to the LAN room, and whether it was ready.
    pub(crate) lan_sent: Option<(String, String, bool)>,
    /// This machine as the host list compares it with a host (`session::lan`).
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "LAN play is native only")
    )]
    pub(crate) lan_facts: Option<lan::LanFacts>,
    /// [`Self::lan_facts`] being read on a worker, for the JOIN GAME list.
    pub(crate) lan_gathering: Option<oag_thread::Task<lan::LanFacts>>,
    /// Who sits in each pane of the layout, the panes counted across the windows from 0: the
    /// seat assignment screen's answer, kept for the race, a race again and a RETURN TO MENU
    /// race until the flow ends ([`Session::sync_multiplayer`]). Empty deals the slots in
    /// order ([`crate::split_screen::window_slots`]).
    pub(crate) pane_people: Vec<usize>,
    /// The devices the join screen last seated this session, seated again the next time it
    /// opens where they are still connected. **In memory only**: a restart joins again.
    pub(crate) mp_devices: Vec<oag_input::lobby::Device>,
    /// What the people seated after the first picked on their own Ship Select,
    /// in seat order, until the launch moves them into
    /// `oag_raceplay::Options::seat_picks`. Empty outside a split-screen race box.
    pub(crate) split_picks: Vec<picker::SeatChoice>,
    /// The two halves of the shared Ship Select as they were last left (see `picker::seat`).
    /// In memory only (`docs/ui/selection-screens.md`, "What a seat opens on").
    pub(crate) shared_rows: [Option<picker::SharedRow>; 2],
    /// The stored race settings as the game started, `None` with no team picked: what the first
    /// half of the shared page opens on until it is moved.
    pub(crate) stored_lead: Option<oag_raceplay::settings::Race>,
    /// Where the `Classic` circuits a Pure campaign event races are, by
    /// `PI_Track` name: the shell's catalogue lists only the ordinary ones.
    /// Filled when the list opens, read by `launch_campaign_cell`.
    pub(crate) pure_classic_entries: std::collections::BTreeMap<String, String>,
    /// A CONTROLS binding row a player just confirmed, waiting for the key
    /// that will replace it.
    ///
    /// Set by [`Session::maybe_begin_binding`] off a raw `Input::take` on the
    /// selected row - `Entry::Binding` stays a `Menu::activate` no-op, so this
    /// is what makes confirming one mean something - and read by `app.rs`'s
    /// `KeyboardInput` handler, which is where the *raw* key a rebind needs
    /// actually lives: by the time a key reaches `Input`, it has already gone
    /// through `Controls::set_key`'s abstract-button mapping, and an unbound
    /// key never reaches it at all. `Some` freezes `Stage::Menu`'s own
    /// navigation for the tick - see [`Session::frame`] - and diverts every
    /// keyboard event away from `Controls::set_key` until [`crate::app::rebind::decide`]
    /// resolves it one way or the other.
    pub(crate) awaiting_binding: Option<oag_gameplay::input::Button>,
    /// The in-game pilot editor's own roster: the four built-ins, then
    /// whatever `pilots::directory` holds - see [`pilot_editor`].
    ///
    /// **Not what a race resolves pilots from.** `race::start` calls
    /// `pilots::load` fresh every time a race launches, deliberately never
    /// caching it - a race already in progress must not change out from under
    /// itself because a player saved an edit mid-race. This copy is purely
    /// for the AI PILOTS page to list and edit; the next race to launch reads
    /// the file, not this field.
    pub(crate) pilot_roster: pilots::Roster,
}

impl Drop for Session {
    /// The GPU workers finish before the device, the surface and the instance go: see
    /// [`oag_thread::gpu_workers`]. Every route out of a run (window close, QUIT, a finished
    /// `--drive` or `--screenshot`) drops the session, so the wait lives here once.
    ///
    /// A race let go of just before is among those workers, and starts writing its recording only
    /// as it is torn down: the wait for the recordings comes after.
    fn drop(&mut self) {
        oag_thread::gpu_workers::finish();
        crate::replays::finish_background_keeps();
    }
}

/// What the menus need to know about the backdrop besides its pixels.
///
/// Read off the [`movie::Movie`] before its frames moved onto a decode thread,
/// because that is the last moment both are in one place.
#[derive(Clone, Copy)]
pub(crate) struct BackdropShape {
    /// The rate this cut presents frames at. A `.PMF` is 30000/1001; the PS2's
    /// `.IPF` cuts are 25/1 or 30000/1001 depending on which one it is.
    frame_rate: (u64, u64),
    /// Where the picture goes on the 480x272 screen, pillarboxed if the cut's
    /// display aspect is not the screen's.
    rect: [f32; 4],
    /// The depth the title gives this cut ([`oag_title::MovieDepth`]).
    depth: Option<oag_title::MovieShape>,
}

/// What the boot knew that a live rebuild of the mods' menu tree needs again
/// (`crate::app::prepare::mods_menu`); the title and strings are the shell's own.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MenuRebuild {
    /// Whether the title's update is mounted: 2048's main menu grows two tiles with it.
    pub(crate) updated: bool,
}

/// Everything the menus need, gathered where it is loaded.
///
/// `None` on the `--race` path, which opens a window straight onto a track and
/// never loads a front end - so there is no font, no sprite sheet, and nothing
/// to draw a menu with. That is a real state rather than an oversight, and
/// [`Session::open_menus`] says so rather than unwrapping.
#[derive(Clone)]
pub(crate) struct Shell {
    pub(crate) definition: menu::Definition,
    /// The mods the MODS page lists, built with [`Self::definition`].
    pub(crate) mods: Vec<crate::mods::Listing>,
    /// The mod campaigns this title can play, compiled with
    /// [`Self::definition`]'s campaign picker.
    pub(crate) custom_campaigns: std::sync::Arc<crate::campaign::custom::Installed>,
    /// What a MODS page switch rebuilds [`Self::definition`], [`Self::mods`] and
    /// [`Self::custom_campaigns`] from; `None` for a `--menu` file, which has no mods.
    pub(crate) rebuild: Option<MenuRebuild>,
    /// The front end's navigation sounds, decoded at boot from the title's
    /// front-end bank. `None` where the boot never read one; a title without
    /// the bank holds an empty [`oag_sound::sfx::MenuSfx`] and plays nothing.
    pub(crate) menu_sfx: Option<oag_sound::sfx::MenuSfx>,
    /// Every raceable circuit and the name to show for it.
    pub(crate) tracks: Vec<(catalogue::Track, String)>,
    /// Every circuit a Zone race can be picked from, on the same terms as
    /// [`Self::tracks`] - what the CIRCUIT row shows once MODE is Zone. See
    /// `boot::Shell::zone_tracks` and [`Self::tracks_for`].
    pub(crate) zone_tracks: Vec<(catalogue::Track, String)>,
    /// The circuits of [`Self::tracks`] a Detonator race is offered on
    /// ([`crate::title_lists::offers_circuit`]).
    pub(crate) detonator_tracks: Vec<(catalogue::Track, String)>,
    /// The title's half of its family (`boot::Shell::half`).
    pub(crate) half: Option<oag_title::cross_play::Half>,
    /// The campaigns of the downloadable packages mounted.
    pub(crate) add_on_campaigns: Vec<&'static str>,
    /// The family's craft a mixed room adds to [`Self::teams`].
    pub(crate) family_teams: Vec<menu::Choice>,
    /// The ship variants this install does not ship (`catalogue::Team::absent_variants`).
    pub(crate) absent_ships: Vec<String>,
    /// What the title's `DemoConfig.xml` authors for its attract demo (`session::demo`).
    pub(crate) demo_config: Option<oag_tables::demo_config::DemoConfig>,
    /// The title's benchmark presets (`session::benchmark`).
    pub(crate) benchmark_presets: Option<crate::benchmark::presets::Presets>,
    /// Every team, valued by its id and labelled off the disc's string table.
    ///
    /// A pack's teams are in here too, and indistinguishable from the disc's -
    /// which is the point: the front end has no concept of downloadable
    /// content, only of what this source offers.
    pub(crate) teams: Vec<menu::Choice>,
    /// Every language this source offers, valued by its English name and
    /// labelled in itself.
    pub(crate) languages: Vec<menu::Choice>,
    /// The chosen language's table, kept for the one thing that re-reads the
    /// disc after boot: swapping the loading screen's styling needs the
    /// feature's strings again, and they were resolved once with the archives
    /// open. See `Session::reload_loading_assets`.
    pub(crate) strings: oag_ui::language::StringTable,
    /// The chosen language's table entry, for the same reload. See
    /// `boot::Shell::pure`.
    pub(crate) pure: Option<std::sync::Arc<oag_raceplay::campaign::pure_list::PureDisc>>,
    /// `boot::Shell::map_reads`.
    pub(crate) map_reads: Option<std::sync::Arc<crate::boot::reveals2048::MapReads>>,
    /// `boot::Shell::entries`.
    pub(crate) entries: Option<String>,
    /// The front-end stylings this source ships art for, valued and labelled by
    /// the disc's own names for them.
    ///
    /// One row on every title but Wipeout HD, which ships two - see
    /// `oag_title::loading::FeatureStyle`. Resolved once at boot for the reason
    /// the circuits are: it is a property of the source and does not change
    /// while the game runs.
    pub(crate) front_end_styles: Vec<menu::Choice>,
    /// The race modes, valued by their token and labelled off the disc.
    ///
    /// Resolved once here rather than each time the menus open, the same way the
    /// circuits are: the strings do not change while the game runs, and the
    /// string table is not kept past boot.
    pub(crate) modes: Vec<menu::Choice>,
    /// The title's own mode data something other than a mod held at boot
    /// ([`crate::boot::RaceSetup::mode_data_held`]): with the mods on now, what [`Self::modes`]
    /// is recomputed from when a mod is switched ([`Self::adopt_rebuilt`]).
    pub(crate) mode_data_held: Vec<String>,
    /// The modes this source's network races leave out
    /// ([`crate::boot::RaceSetup::network_modes_withheld`]).
    pub(crate) network_modes_withheld: Vec<oag_race::Mode>,
    /// The `KILLS` row's values, off the disc's own `Eliminations` list.
    pub(crate) kill_targets: Vec<menu::Choice>,
    /// The `TARGET` row's values, off the disc's own `Eliminations` slider.
    pub(crate) score_targets: Vec<menu::Choice>,
    /// Where the `TARGET` row stands untouched ([`crate::boot::RaceSetup::score_target_default`]).
    pub(crate) score_target_default: Option<String>,
    /// The `ZONE TARGET` row's values ([`crate::boot::RaceSetup::zone_targets`]).
    pub(crate) zone_targets: Vec<menu::Choice>,
    /// Where the `ZONE TARGET` row stands untouched
    /// ([`crate::boot::RaceSetup::zone_target_default`]).
    pub(crate) zone_target_default: Option<String>,
    /// The `WEAPONS` row's two states, valued by the disc's `On`/`Off` and
    /// labelled by its own `FE_ON`/`FE_OFF` strings.
    pub(crate) weapons: Vec<menu::Choice>,
    pub(crate) font: oag_ui::font::Atlas,
    /// Shared, not copied, with the preview workers: the sheet is large and a read starts on a
    /// frame.
    pub(crate) sprites: std::sync::Arc<oag_hud::sprite::Sheet>,
    /// The front end's own `FEGlobals` table, carried from `boot::Shell`'s
    /// parsed screens for the one thing that re-reads the disc's XML after
    /// boot: a selection screen's per-entity `screen.xml` declares no globals
    /// and still names them for its stills' colour. See
    /// `oag_ui_screens::picker::slideshow::Slideshow::read`.
    pub(crate) globals: Vec<(String, String)>,
    /// Wipeout HD/Fury's own circuit-name fold, carried from
    /// `boot::Shell::circuit_names` for
    /// `crate::app::session::campaign::open_campaign`, the one place after
    /// boot that resolves a track id to a name outside the RACE page's own
    /// rows (which use [`Self::tracks`]/[`Self::zone_tracks`], already
    /// folded above). `CircuitNames::default()` on every other title, which
    /// is free to carry and a no-op to consult - see
    /// `oag_ui_screens::campaign::draw::track_line`'s own doc.
    pub(crate) circuit_names: oag_ui::language::CircuitNames,
    /// How this title lays its menus out and colours them, carried from the
    /// serial that identified the source. See `boot::Shell::menu_skin`.
    pub(crate) menu_skin: &'static oag_title::MenuSkin,
    /// Which title this is, carried the same way `menu_skin` is - from
    /// `boot::Shell::title`, not re-derived. Lets the RACE page's own
    /// VARIANT row ask this title's own
    /// [`oag_title::RaceDefaults::team_variants`] for whichever team
    /// `race.team` names, the same question a two-title race page's craft-side VARIANT
    /// row asks of a *picked* title instead of the booted one.
    pub(crate) title: &'static oag_title::Title,
    /// Which console this source is for, carried the same way `title` is -
    /// from `boot::Shell::platform`, not re-derived. See
    /// `settings::profile_key`, which is why this is carried at all: a
    /// PS2-sourced Pulse race and a PSP-sourced one now read and write
    /// different `[render_profiles.<key>]` rows.
    pub(crate) platform: oag_disc::Platform,
    /// The disc's serial, from `boot::Shell::serial`: what a screenshot names the pressing by.
    pub(crate) serial: Option<String>,
    /// The grid that skin's numbers are in, and the one the rows are drawn in.
    ///
    /// Carried beside the skin for the reason the skin is carried at all: it is
    /// a property of the source, settled while the archives were still open, and
    /// re-deriving it when the menus open would mean asking the disc a question
    /// it has already answered. See `boot::Shell::space`.
    pub(crate) space: oag_display::space::Space,
    /// The face menu rows are drawn in, which is a bigger one than the rest
    /// of the front end uses. `None` draws them in `font`.
    pub(crate) menu_font: Option<oag_ui::font::Atlas>,
    /// A touch front end's tile label face (`crate::boot::Shell::label_face`).
    pub(crate) label_face: Option<oag_ui_screens::shell::fonts::LabelFace>,
    pub(crate) face_scales: Vec<(String, f32)>,
    /// The face the screen title is drawn in, when this title names a role
    /// for it. `None` draws it in whichever face the frame is already bound
    /// to - see `boot::Shell::title_font` and
    /// `oag_title::MenuSkin::title_font`.
    pub(crate) title_font: Option<oag_ui::font::Atlas>,
    /// The PlayStation button-glyph face, when this source's language
    /// plugins name one - see `boot::Shell::buttons_font` and
    /// `render::Renderer::set_buttons_atlas`.
    pub(crate) buttons_font: Option<oag_ui::font::Atlas>,
    /// The disc's own frame around every menu page, read off the front-end XML
    /// while it was still in hand.
    ///
    /// Built here rather than when the menus open for the reason `space` is
    /// carried: it is a property of the source, it does not change while the
    /// game runs, and building it needs the parsed screens - which the boot
    /// shell has and a running session does not. Empty for a title whose frame
    /// is unread, which draws the menus exactly as they were drawn before this
    /// existed. See `oag_ui::menu::read_frame`.
    pub(crate) frame: menu::Frame,
    /// The front-end root's own `Confirm`/`Back` legend, carried from
    /// `boot::Shell::nav_legend` for the same reason [`Self::frame`] is - a
    /// property of the source, read once while the archives were open.
    /// `None` for a source whose root authors no `NavigationController`
    /// with either half [`oag_ui_screens::campaign::footer::NavigationLegend::read`]
    /// reads.
    pub(crate) nav_legend: Option<oag_ui_screens::campaign::footer::NavigationLegend>,
    /// The front-end root's own footer ticker layout, carried from
    /// `boot::Shell::ticker` on the same terms `nav_legend` is - a property
    /// of the source, read once while the archives were open. `None` for a
    /// source whose root authors no `TextInfoIsAlwaysLast` viewport, which is
    /// every title but Pulse today.
    pub(crate) ticker: Option<oag_ui_screens::campaign::footer::TickerLayout>,
    /// The style's menu backdrop, read at boot - see `crate::boot::backdrop`.
    /// `None` where the source has none, and then the menus sit on the movie or
    /// the page's clear.
    pub(crate) fury_backdrop: Option<std::sync::Arc<crate::boot::backdrop::MenuBackdrop>>,
    /// The title's pause screens as its disc lays them out, read at boot - see
    /// `crate::boot::Shell::pause_screens`.
    pub(crate) pause_screens: oag_ui_screens::shell::pause::PauseScreens,
    /// The race box's two selection screens, read at boot - see
    /// `crate::boot::Shell::track_select`. `None` launches straight from
    /// the RACE page.
    pub(crate) track_select: Option<oag_ui_screens::picker::Layout>,
    pub(crate) ship_select: Option<oag_ui_screens::picker::Layout>,
    /// The two halves of `Team SelectionSplit`, where the source authors it.
    pub(crate) ship_select_split: Option<[oag_ui_screens::picker::Layout; 2]>,
    /// Every team with what the ship picker shows for it - its ratings and
    /// its skins - where [`Self::teams`] is only the id and the label the
    /// RACE page's own row needs.
    pub(crate) team_details: Vec<catalogue::Team>,
    /// What gates [`Self::team_details`]' models on Ship Select (`oag_raceplay::campaign::unlock::model_gate::ModelGate`).
    pub(crate) model_gate: oag_raceplay::campaign::unlock::model_gate::ModelGate,
    /// The 2048 campaign map this title's chooser hands off to, when it has
    /// one - see `crate::boot::map_seed`.
    pub(crate) map: Option<crate::boot::map_seed::MapSeed>,
}

impl Shell {
    /// The circuits and ships this install can load a network race with.
    pub(crate) fn held(&self) -> crate::online_screen::Held {
        let circuits: Vec<String> = self
            .tracks
            .iter()
            .chain(&self.zone_tracks)
            .map(|(track, _)| track.entry_name())
            .collect();
        let races: Vec<&oag_title::RaceDefaults> = std::iter::once(self.title.race)
            .chain(self.half.map(|half| half.race()))
            .collect();
        let craft = crate::online_screen::flyable(
            (self.teams.iter())
                .chain(&self.family_teams)
                .map(|team| team.value.as_str()),
            &races,
            &self.absent_ships,
        );
        crate::online_screen::Held::new(
            circuits.iter().map(String::as_str),
            self.absent_ships.clone(),
        )
        .flying(craft)
        .in_family(self.half)
        .of_title(self.title)
    }

    /// Builds every field a booted [`boot::Shell`] settles, keeping
    /// `definition` as the caller's own rather than re-deriving it.
    ///
    /// **The one place this literal is written**, so a first boot
    /// ([`crate::app::prepare::Pending::windowed`]) and a live LANGUAGE-row switch
    /// ([`Session::resupply_language`]) cannot drift onto two different
    /// readings of the same `boot::Shell` - which is exactly the shape of bug
    /// this project has already hit once: [`oag_raceplay::hud::load_hud`]'s
    /// own `None` language stayed correct for months because nothing forced
    /// its one caller to agree with the picker.
    ///
    /// `definition` stays the caller's rather than being read off `title`
    /// again: the row *structure* a title offers - which rows exist, which
    /// are dropped by [`menu::Definition::drop_unavailable_race_variant`]/
    /// [`menu::Definition::drop_rows_picked_on_screen`] - does not depend on
    /// which language draws their labels, so a live switch passes in the
    /// menus' own current definition unchanged and only the fields below
    /// move.
    pub(crate) fn from_boot(
        title: &'static oag_title::Title,
        definition: menu::Definition,
        boot_shell: &boot::Shell,
    ) -> Self {
        let mut shell = Self {
            definition,
            mods: Vec::new(),
            custom_campaigns: std::sync::Arc::default(),
            rebuild: None,
            menu_sfx: None,
            title,
            platform: boot_shell.platform,
            serial: boot_shell.serial.clone(),
            circuit_names: boot_shell.circuit_names.clone(),
            strings: boot_shell.strings.clone(),
            entries: boot_shell.entries.clone(),
            map_reads: boot_shell.map_reads.clone(),
            pure: boot_shell.pure.clone(),
            modes: Vec::new(),
            detonator_tracks: Vec::new(),
            mode_data_held: boot_shell.race_setup.mode_data_held.clone(),
            network_modes_withheld: boot_shell.race_setup.network_modes_withheld.clone(),
            kill_targets: (boot_shell.race_setup.kill_targets.iter())
                .map(menu::Choice::plain)
                .collect(),
            score_targets: (boot_shell.race_setup.score_targets.iter())
                .map(menu::Choice::plain)
                .collect(),
            score_target_default: boot_shell.race_setup.score_target_default.clone(),
            zone_targets: (boot_shell.race_setup.zone_targets.iter())
                .map(menu::Choice::plain)
                .collect(),
            zone_target_default: boot_shell.race_setup.zone_target_default.clone(),
            weapons: boot_shell.race_setup.weapon_choices(&boot_shell.strings),
            // The disc's own names for its stylings, so the row offers what the
            // source has rather than a list this build holds.
            front_end_styles: boot_shell
                .loading
                .map(|loading| {
                    loading
                        .features
                        .iter()
                        .map(|style| menu::Choice::plain(style.name))
                        .collect()
                })
                .unwrap_or_default(),
            teams: boot_shell
                .teams
                .iter()
                .map(|team| menu::Choice::labelled(&team.id, team.label(&boot_shell.strings)))
                .collect(),
            tracks: boot_shell
                .tracks
                .iter()
                .map(|track| {
                    (
                        track.clone(),
                        crate::boot::tiers2048::list_name(
                            boot_shell
                                .title
                                .front_end
                                .map_or(&[][..], |front_end| front_end.card_track_aliases),
                            track,
                            &boot_shell.circuit_names,
                            &boot_shell.strings,
                            &boot_shell.tracks,
                        ),
                    )
                })
                .collect(),
            demo_config: boot_shell.demo_config.clone(),
            benchmark_presets: boot_shell.benchmark_presets.clone(),
            half: boot_shell.half,
            add_on_campaigns: boot_shell.add_on_campaigns.clone(),
            family_teams: boot_shell
                .family_teams
                .iter()
                .map(|team| menu::Choice::labelled(&team.id, team.label(&boot_shell.strings)))
                .collect(),
            absent_ships: boot_shell
                .teams
                .iter()
                .flat_map(|team| team.absent_variants.iter().cloned())
                .collect(),
            zone_tracks: boot_shell
                .zone_tracks
                .iter()
                .map(|track| {
                    (
                        track.clone(),
                        crate::boot::tiers2048::list_name(
                            boot_shell
                                .title
                                .front_end
                                .map_or(&[][..], |front_end| front_end.card_track_aliases),
                            track,
                            &boot_shell.circuit_names,
                            &boot_shell.strings,
                            &boot_shell.zone_tracks,
                        ),
                    )
                })
                .collect(),
            languages: boot_shell
                .languages
                .iter()
                .map(|language| menu::Choice::labelled(&language.name, &language.native_name))
                .collect(),
            font: boot_shell.font.clone(),
            menu_skin: boot_shell.menu_skin,
            space: boot_shell.space,
            menu_font: boot_shell.menu_font.clone(),
            label_face: boot_shell.label_face.clone(),
            face_scales: boot_shell.face_scales.clone(),
            title_font: boot_shell.title_font.clone(),
            buttons_font: boot_shell.buttons_font.clone(),
            sprites: std::sync::Arc::new(boot_shell.sprites.clone()),
            globals: boot_shell
                .screens
                .globals
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            // The disc's own chrome, read by the boot itself - which is where
            // the parsed XML, the sheet and the grid were all in hand.
            frame: boot_shell.frame.clone(),
            nav_legend: boot_shell.nav_legend.clone(),
            ticker: boot_shell.ticker.clone(),
            fury_backdrop: boot_shell.fury_backdrop.clone(),
            pause_screens: boot_shell.pause_screens.clone(),
            track_select: boot_shell.track_select.clone(),
            ship_select: boot_shell.ship_select.clone(),
            ship_select_split: boot_shell.ship_select_split.clone(),
            team_details: boot_shell.teams.clone(),
            model_gate: boot_shell.model_gate.clone(),
            map: crate::boot::map_seed::MapSeed::of(boot_shell),
        };
        shell.offer_modes(boot_shell.race_setup.modes(title));
        shell
    }

    /// Fills the MODE row from `modes` and the Detonator circuit list from [`Self::tracks`],
    /// dropping Detonator where that list is empty on a title that keeps it off its own circuits.
    pub(crate) fn offer_modes(&mut self, mut modes: Vec<oag_race::Mode>) {
        self.detonator_tracks = (self.tracks.iter())
            .filter(|(track, _)| {
                crate::title_lists::offers_circuit(self.title, oag_race::Mode::Detonator, track)
            })
            .cloned()
            .collect();
        crate::title_lists::drop_modes_without_circuits(
            &mut modes,
            self.title,
            self.tracks.iter().map(|(track, _)| track),
        );
        self.modes = menu::mode_choices(&self.strings, &modes);
    }

    /// Takes what a rebuild for the mods made: its tree, listing and campaigns, its mods'
    /// fallback entries (registered for every later open) and the modes they now offer.
    pub(crate) fn adopt_rebuilt(&mut self, rebuilt: mods_page::Rebuilt) {
        let (definition, listing, installed, for_loads) = rebuilt;
        self.definition = definition;
        self.mods = listing;
        self.custom_campaigns = std::sync::Arc::new(installed);
        // A mod's fallback entries can add a mode's data (ADR-0100): the MODE row follows.
        for_loads.register();
        self.offer_modes(oag_raceplay::catalogue::modes::offered_modes(
            self.title,
            &self.mode_data_held,
        ));
    }

    /// Whether the MODE row offers `mode` ([`Self::modes`]).
    pub(crate) fn offers_mode(&self, mode: oag_race::Mode) -> bool {
        self.modes.iter().any(|choice| choice.value == mode.name())
    }

    /// The list the CIRCUIT row shows for `mode` - [`Self::zone_tracks`] under
    /// Zone, and under a Detonator that flies the Zone circuit
    /// (`oag_title::Detonator::races_zone_circuit`), [`Self::tracks`] otherwise. The one place
    /// that dispatch is made, so the row drawn, the row seeded and the circuit a launched race
    /// resolves against cannot disagree about which list is current.
    pub(crate) fn tracks_for(&self, mode: oag_race::Mode) -> &[(catalogue::Track, String)] {
        let zone_circuit = mode == oag_race::Mode::Zone
            || (mode == oag_race::Mode::Detonator
                && self
                    .title
                    .race
                    .detonator
                    .is_some_and(|d| d.races_zone_circuit));
        if zone_circuit {
            &self.zone_tracks
        } else if mode == oag_race::Mode::Detonator {
            &self.detonator_tracks
        } else {
            &self.tracks
        }
    }

    /// Which circuit a stored `race.track` names, if this source has it on
    /// the list `mode` shows.
    pub(crate) fn track(&self, mode: oag_race::Mode, id: &str) -> Option<&catalogue::Track> {
        self.tracks_for(mode)
            .iter()
            .map(|(track, _)| track)
            .find(|track| track.id == id)
    }
}

impl Session {
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.gpu.output.config.width = width;
        self.gpu.output.config.height = height;
        self.gpu.output.configure(&self.gpu.device);
        // The depth attachment follows the *framebuffer*, not the window, and
        // `frame` resizes both together - so a resize only has to invalidate,
        // which configuring the surface above already did.
    }
}

impl Session {
    /// Whether the authored visibility set culls this frame: `--pvs` when it
    /// was given, `[graphics] pvs_culling` otherwise.
    pub(crate) fn pvs_culling(&self) -> bool {
        self.pvs_culling
            .unwrap_or(self.settings.graphics.pvs_culling)
    }
}
