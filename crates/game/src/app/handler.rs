//! The winit application handler, and the window it opens.
//!
//! [`App`] is what the event loop drives; it holds everything loaded before
//! the window existed and hands it to a [`Session`] on the first resume.

use anyhow::{Context, Result};
use log::{debug, error, info};
use oag_core::{TickClock, TickRate};
use winit::raw_window_handle::HasDisplayHandle;

use crate::render::Renderer;
use crate::{boot, launcher, loading, prefetch, settings};
use oag_gameplay::ControlScheme;
use oag_input::Controls;
use oag_mesh_render::mesh_render::Anisotropy;
use oag_present::perf;
use oag_present::upscale;
use oag_raceplay as race;
use oag_raceplay::pilots;
use oag_source::source;
use oag_ui::strings;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey, NativeKeyCode, PhysicalKey};
use winit::window::WindowId;

use crate::app::device_loss;
use crate::app::gpu::Gpu;
use crate::app::hints;
use crate::app::prepare;
use crate::app::session::lifecycle::Away;
use crate::app::session::{Session, Shell};
use crate::app::stage::{RaceStageArgs, Stage};
use crate::app::windows;

/// One application handler for both ways in, because there is one window.
pub(crate) struct App {
    /// The cheap half of the boot, loaded before the window opened.
    ///
    /// Half a boot rather than a whole one because the other half - the movies -
    /// is still decoding on [`Self::media`] while this window opens. See
    /// `boot::Shell`.
    pub(crate) boot_shell: Option<boot::Shell>,
    /// The movies, arriving on a thread of their own.
    ///
    /// Joined by [`Session::finish_loading`], which is also where the two
    /// halves become a `boot::Boot`.
    pub(crate) media: Option<boot::worker::MediaWorker>,
    /// `--overlay`, applied to the sequence once it exists.
    pub(crate) boot_overlay: bool,
    /// `--pick-language`: show the picker even when the settings name one.
    pub(crate) pick_language: bool,
    /// `--boot-notice`: the boot notices are shown in a run that would skip them.
    pub(crate) boot_notice: bool,
    /// `--measure-race-load`, the number of races to time. See
    /// `session::load_probe`.
    pub(crate) measure_race_load: Option<u32>,
    /// `--demo`: `Some(wallpaper)`. See `session::demo`.
    pub(crate) demo: Option<bool>,
    /// `--wallpaper-fps`, when the run is a wallpaper.
    pub(crate) demo_limit: Option<oag_present::perf::FrameLimit>,
    /// `--benchmark`: what the run asks for. See `session::benchmark`.
    pub(crate) benchmark: Option<crate::benchmark::Request>,
    /// `--ticks`: where a benchmark is stopped, when it is given (a short run for a test).
    pub(crate) benchmark_ticks: Option<u32>,
    /// `--replay-png`: the screenshot to open in the viewer once the main menu is up.
    pub(crate) replay_png: Option<std::path::PathBuf>,
    /// `--give`, resolved to a weapon at startup. See the CLI field.
    pub(crate) give: Option<oag_tables::weapons::Weapon>,
    /// `--no-intro`: skip the pre-race flyby. See the CLI field.
    pub(crate) no_intro: bool,
    /// `--original-menu`: leave out what this build adds to the disc's own screens. See the CLI field.
    pub(crate) original_menu: bool,
    /// `--preseat`, `--script`, `--frame-log`. See `crate::devrun`.
    pub(crate) dev: crate::devrun::Dev,
    /// `--connect`: the race is a server's. Joined once the race is built, then
    /// handed to the session. See `crate::net_play`.
    pub(crate) net: Option<Box<crate::net_play::NetPlay>>,
    /// `--net-bot`: fly this machine's craft with the player's own driver in a network race,
    /// `--connect` or a LAN one from the menus.
    pub(crate) net_bot: bool,
    /// `--net-laps` and `--net-port`, over a LAN race hosted from the menus.
    pub(crate) host_aids: crate::net_play::HostAids,
    pub(crate) lobby: crate::online_screen::LobbyFlags,
    /// `--prompt-style`, parsed. See `session::prompts`.
    pub(crate) prompt_style: Option<oag_input::prompt::PromptStyle>,
    /// `--autopilot`: whether the player's craft is flown for them. A
    /// verification aid - see `race::RaceSim::set_autopilot`.
    pub(crate) autopilot: bool,
    /// `--autopilot-pilot`, resolved to a pilot at startup. See the CLI field.
    pub(crate) autopilot_pilot: Option<oag_ai::Pilot>,
    /// `--autopilot-skill`. See the CLI field.
    pub(crate) autopilot_skill: Option<oag_ai::Difficulty>,
    /// `--ai`: whose driver flies the opponents. See `crate::ai_choice`.
    pub(crate) ai_choice: crate::ai_choice::AiChoice,
    /// `--players`: split-screen views of a direct `--race`. See `crate::split_screen`.
    pub(crate) players: u8,
    /// `--windows` / `--window-seats`: the people dealt across the OS windows, window 1 first;
    /// empty for the one window. See `crate::app::windows`.
    pub(crate) window_layout: Vec<crate::split_screen::WindowSeats>,
    /// `--windows-fullscreen`.
    pub(crate) windows_fullscreen: bool,
    /// `--split-cut`: which way two views are cut.
    pub(crate) split_cut: oag_render::viewport::Cut,
    /// `--anim-seconds`: pins the trackside animation clock. See
    /// `Session::anim_seconds`.
    pub(crate) anim_seconds: Option<f32>,
    /// `--pvs`, carried to the session. See `Session::pvs_culling`.
    pub(crate) pvs_culling: Option<bool>,
    /// `--camera-jitter`, carried to the session. See `Session::camera_jitter`.
    pub(crate) camera_jitter: bool,
    /// A race loaded before the window opened, which is what `--race` does.
    pub(crate) race: Option<Box<race::Loaded>>,
    /// What a race started from `Launch Game` is flown on.
    ///
    /// `None` while the chooser is up: its `source` field is the one thing a
    /// run that has not picked yet cannot state, and a placeholder there would
    /// be a path nothing checked. Filled by `Session::finish_launcher`.
    pub(crate) race_options: Option<race::Options>,
    /// The disc chooser, when this run opened with no source named and found
    /// more than one image. See [`crate::launcher`].
    pub(crate) launcher: Option<launcher::Launcher>,
    /// What the command line decided, kept because a pick is what turns it into
    /// a boot. `None` on the `--race` route, which never chooses anything.
    pub(crate) pending: Option<prepare::Pending>,
    pub(crate) trace: bool,
    pub(crate) log_every: u32,
    pub(crate) anisotropy: Anisotropy,
    /// The control scheme resolved once at startup: `--scheme` over
    /// `[controls] scheme`. See [`Session::scheme`].
    pub(crate) scheme: ControlScheme,
    /// The persisted settings, which the menus edit and write straight back.
    pub(crate) settings: settings::Settings,
    /// What the menus need, absent on the `--race` path.
    pub(crate) shell: Option<Shell>,
    /// The title `--race` opened, for the render profile it has no shell to
    /// resolve. `None` on every route that has a shell.
    pub(crate) race_title: Option<&'static oag_title::Title>,
    /// The platform that same source is for - see `settings::profile_key`,
    /// which is why this travels beside `race_title` rather than alone: a
    /// render profile is keyed on both.
    pub(crate) race_platform: Option<oag_disc::Platform>,
    /// The mixer and its device, waiting for the window that will step it.
    ///
    /// Taken by [`Session`] on the first resume, which is why it is an
    /// `Option`: there is one of these per run, not one per window, and winit
    /// may resume more than once.
    pub(crate) audio: Option<oag_sound::Audio>,
    /// Which Pulse releases this machine has, surveyed once before the window
    /// opened.
    ///
    /// Beside `audio` because it is the same kind of thing - a property of the
    /// run rather than of what is on screen - and it is here rather than in
    /// `Shell` because `--race` has no shell and still has music.
    pub(crate) music_discs: oag_sound::MusicDiscs,
    /// What `--prefetch` asked for, **not started yet**.
    ///
    /// It may not start until the boot's own movies are done: both decode
    /// into the same cache directory, and two threads
    /// writing one file is a corrupt file rather than a race that resolves.
    /// [`Session::start_prefetch`] is where it actually spawns, the moment
    /// [`Self::media`] reports finished. `None` on every ordinary boot.
    pub(crate) prefetch: Option<prefetch::Options>,
    /// The wave's glow strip and the disc's tips.
    ///
    /// Read on every windowed boot now, not only under `--prefetch`: the
    /// loading screen covers the movie decode on all of them.
    pub(crate) loading_assets: loading::Assets,
    pub(crate) state: Option<Box<Session>>,
    /// The platform took the window away (`Suspended`) and has not given one
    /// back. Nothing is drawn meanwhile; the next `Resumed` rebuilds the
    /// surface. Only ever set on Android.
    pub(crate) suspended: bool,
    /// The window is minimised or hidden (`Occluded(true)`, or a zero-sized
    /// resize), as opposed to [`Self::suspended`], which Android sends.
    pub(crate) occluded: bool,
}

impl App {
    /// Opens the window and builds whichever stage the command line asked for.
    ///
    /// `Ok(None)` means there was nothing to show, which only happens if the event
    /// loop resumes twice after the loaded state has been taken.
    /// The render profile for the title `--race` opened, or the default.
    ///
    /// `None` on every other leg: the launcher has chosen nothing yet and a
    /// boot has not resolved its title, so both correctly get the default and
    /// pick the real one up through `Session::render_profile` once a `Shell`
    /// exists. See [`Self::race_title`].
    fn race_profile(&self) -> settings::RenderProfile {
        self.race_title
            .zip(self.race_platform)
            .and_then(|(title, platform)| {
                self.settings
                    .render_profiles
                    .get(&settings::profile_key(title, platform))
            })
            .cloned()
            .unwrap_or_default()
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Option<Box<Session>>> {
        let gpu = Gpu::new(
            event_loop,
            &self.settings.display,
            &self.settings.graphics.renderer,
            self.settings.language.as_deref(),
        )?;
        let mut session = self.open_with(gpu)?;
        // The run before this one ended on a lost device: said once, over the first screen.
        if device_loss::marker_present()
            && let Some(session) = session.as_mut()
        {
            session.last_run_lost_its_device();
        }
        Ok(session)
    }

    /// The session on a device that is already up: the second half of [`Self::open`], and what
    /// `--drive` calls with a device that has no window (`crate::app::drive`).
    pub(crate) fn open_with(&mut self, gpu: Gpu) -> Result<Option<Box<Session>>> {
        // The boot built its menu before this device existed, so the hardware-only rows are
        // trimmed here, the first moment the device can answer.
        if let Some(shell) = self.shell.as_mut() {
            crate::texture_cache::trim_row(&mut shell.definition, crate::texture_cache::offered());
        }
        // Built before the stage, because a race's depth attachment has to match
        // this rather than the window. On the launcher and boot legs it is too
        // early to know a title to resolve `settings.render_profiles` against,
        // so it falls back to the default and `Session::frame` resizes it
        // against the real per-title value on its first frame once a `Shell`
        // exists. On the `--race` leg the title *is* known - see
        // [`Self::race_profile`] - and using it here saves that first-frame
        // reallocation.
        let render_profile = self.race_profile();
        let rect = crate::app::window::scene_rect_of(
            &self.settings.display,
            crate::app::window::is_fullscreen(&gpu.output.window),
            gpu.output.size(),
        );
        let gamescope = crate::app::window::under_gamescope_cached(
            gpu.output.window.current_monitor().as_ref(),
        );
        let target = crate::settings::web::render_target(
            rect,
            render_profile.scale_for((rect.2, rect.3), gamescope),
            gpu.device.limits().max_texture_dimension_2d,
        );
        let framebuffer = upscale::Framebuffer::new(&gpu.device, gpu.output.config.format, target)
            .context("building the upscale pipeline")?;
        // Read once here and polled from the frame loop after: the built-ins
        // are in the binary, and the player's directory is one `read_dir`.
        let screen_filters = crate::screen::Catalogue::load(crate::screen::Catalogue::directory());

        // Taken out of the boot before the front end takes the rest: it belongs
        // to the menus, which outlive the sequence that loaded it, and `--race`
        // has neither.
        //
        // Split in two here, and this is the last place both halves are in one
        // hand: the frames move onto a decode thread and the presentation - the
        // rate, the rectangle - stays behind, because a `Feed` deals in pixels
        // and knows nothing about where they go. `repeat: true`, which is the
        // whole difference between this movie and the intro.
        // **The menu's grid, which is ours and is the PSP's - not the source's.**
        // This rect is drawn by `MenuStage`'s own renderer, and `open_menus`
        // builds that one fresh and never calls `set_space`, so its `screen`
        // uniform is `Space::PSP` whatever disc is mounted. The menu layout it
        // sits behind is this project's own, authored at 480x272, which is why
        // `capture.rs` pins `Space::PSP` on the same picture.
        //
        // Handing this the *source's* space instead was a regression: on a PS2
        // disc it built the rect in a 640x448 grid for a shader normalising
        // against 480x272, and `pillarbox_in` always fills one axis of the grid
        // it is given, so the backdrop overflowed the screen on every aspect.
        // Silent on the PSP, where the two grids are the same numbers, and
        // invisible to `--menu-page`, which goes through `capture.rs`.
        // Taken before the stage rather than after it, because building the
        // front end is what starts the intro's sound and that needs the mixer
        // in hand. Moved rather than cloned: there is one mixer per run, and a
        // second one would either fight the first for the device or split a
        // `--dump-audio` capture across two buffers.
        let Some(mut audio) = self.audio.take() else {
            return Ok(None);
        };
        let mut music_place = crate::music_state::Run::preload();
        // Windows beyond the first: a front-end run asks for them here and opens them once
        // its title is known; a `--race` run sets this where it seats its views, below.
        let mut windows_wanted = if self.race.is_none() {
            u8::try_from(self.window_layout.len()).unwrap_or(u8::MAX)
        } else {
            0
        };
        let stage = if let Some(mut launcher) = self.launcher.take() {
            // Before both of the others, because it is what comes before both:
            // nothing has been opened yet and the two branches below are about
            // what was. It draws with the engine's own glyphs - see
            // `Stage::launcher` - since there is no disc to take a font from.
            if gpu
                .output
                .window
                .get()
                .and_then(|window| window.display_handle().ok())
                .is_some_and(|display| !crate::launcher::drops_files(display.as_raw()))
            {
                launcher.set_no_drop();
            }
            Stage::launcher(&gpu, launcher)?
        } else if let Some(loaded) = self.race.take() {
            gpu.output
                .window
                .set_title(&hints::race_title(&strings::project_table(
                    self.settings.language.as_deref(),
                )));
            // Straight away on this leg only: `--race` has no boot sequence, so
            // there is no intro for the music to wait behind. The front end's
            // legs below start it from the tick loop instead, the moment the
            // sequence leaves its movie - see `Audio::start_music`. Here rather
            // than back in `main` before the load, which would run seconds of
            // parsing with the music already looping and no window yet on
            // screen to account for it.
            //
            // The race playlist, not `start_music`: `--race` has no menu to
            // play under a race, and no shell to return to (`escape` quits
            // outright on this leg), so there is nothing to pause and resume -
            // just the same list a menu-launched race plays, started fresh.
            //
            // The saved place is put back first and written back like a menu
            // race's (`Session::save_race_music`, keyed on `race_title`), the
            // same `music_state::Run` on both routes. The headless captures
            // below this (`--screenshot`, `--trace-out`) stay out of it so a
            // capture never depends on a profile.
            if let Some(title) = self.race_title {
                music_place.resume(&mut audio, &self.music_discs, title.name);
            }
            oag_thread::load_program_ahead();
            crate::sound::hold_race_song(&mut audio, loaded.title);
            audio.start_race_music(
                &self.music_discs,
                self.settings.music_source(self.race_title),
                &oag_source::cache::default_audio_cache_dir(),
            );
            let ai_difficulty = loaded.setup.difficulty;
            let mut staged = Stage::race(
                &gpu,
                loaded,
                RaceStageArgs {
                    size: framebuffer.allocation(),
                    anisotropy: self.anisotropy,
                    settings: &self.settings,
                    // **The title's own profile**, and it has to be *this* one
                    // rather than the per-frame value `Session::render_profile`
                    // hands out: `msaa` is baked into every scene pipeline here,
                    // at `race::Scene::new`, and never read again for the life of
                    // the race. Passing a default here left `--race` rasterizing
                    // at one sample whatever the row or `--msaa` said, with the
                    // per-frame rows all correct around it - a half-applied
                    // profile, which reads as "MSAA costs nothing" rather than as
                    // a bug.
                    render_profile: &render_profile,
                    scheme: self.scheme,
                    autopilot: self.autopilot,
                    autopilot_pilot: self.autopilot_pilot,
                    autopilot_skill: self.autopilot_skill,
                    // `self.race_options` is this same load's own request - see
                    // `race_launch` in `headless.rs`, the only place that builds
                    // both `self.race` and `self.race_options` together.
                    track_entry: self
                        .race_options
                        .as_ref()
                        .and_then(|options| options.track.as_deref()),
                },
            )?;
            // A direct `--race` is never a campaign launch, so this is the
            // free case: the original driver unless `--ai ours`.
            if let Stage::Race(race_stage) = &mut staged
                && let Some(net) = &self.net
            {
                // The server's race: its AI, its seats, its start. No split.
                let title = self.race_title.map_or("", |title| title.name);
                // Drawn before Ready, as the menus' build thread does: the first frame
                // compiles for tens of seconds on a cold shader cache.
                let extent = framebuffer.extent();
                let drawn = crate::app::race_build::draw_first_frame(
                    race_stage,
                    &gpu,
                    crate::app::race_stage::WarmUp {
                        target: framebuffer.view(),
                        target_size: framebuffer.allocation(),
                        viewport: (0.0, 0.0, extent.0 as f32, extent.1 as f32),
                        squeeze: 1.0,
                        fov: self.settings.graphics.fov,
                        cull: self.settings.graphics.frustum_culling,
                        pvs_cull: self
                            .pvs_culling
                            .unwrap_or(self.settings.graphics.pvs_culling),
                        anim_seconds: self.anim_seconds,
                    },
                );
                net.join(&mut race_stage.race, title, drawn)?;
            } else if let Stage::Race(race_stage) = &mut staged {
                let players = self.players;
                // `--windows` / `--window-seats`: the people are dealt across windows, each cut
                // up inside its own. The windows themselves open on the first pass of the event
                // loop (`Session::screens_to_open`), when the title is known to offer them.
                let windowed = players > 1 && !self.window_layout.is_empty();
                let views = if windowed {
                    crate::split_screen::apply_windows(&mut race_stage.race, &self.window_layout)
                } else {
                    crate::split_screen::apply(
                        &mut race_stage.race,
                        usize::from(players),
                        self.split_cut,
                    )
                };
                if windowed && views > 1 {
                    windows_wanted = u8::try_from(self.window_layout.len()).unwrap_or(u8::MAX);
                }
                // After the people are dealt out, as the menu route does: the driver is
                // chosen by how many humans race, and with a second one seated this
                // project's driver flies (the original's is single-human). Applied before
                // the split, a `--race --players 2` run flew the original on a two-human grid.
                crate::ai_choice::apply(
                    &mut race_stage.race,
                    self.ai_choice,
                    crate::ai_choice::Source::Free(ai_difficulty),
                );
            }
            staged
        } else if let Some(shell) = self.boot_shell.take() {
            // **Always the loading screen**, where this used to be `--prefetch`
            // only. Every windowed boot now has something to wait for - the
            // movies, which are still decoding on `self.media` as this window
            // opens - and this is the frame that says so instead of a desktop
            // with nothing on it. `finish_loading` swaps in the front end the
            // moment they land.
            Stage::loading(
                &gpu,
                shell,
                self.media.take(),
                &self.loading_assets,
                self.trace,
                self.settings.language.as_deref(),
                self.settings.graphics.hud_safe_area,
            )?
        } else {
            return Ok(None);
        };

        let mut controls = controls_for(gpu.is_headless());
        // `--players N`: the keyboard and the first pad on slot 0, each further
        // pad on the next slot in connection order. Chosen, not measured; the
        // join screen (`Session::open_join`) seats by who pressed instead.
        if let Stage::Race(stage) = &stage
            && stage.race.view_state().viewport_count() > 1
        {
            controls.seat_default(stage.race.view_state().viewport_count());
        }
        // The pad's own preferences, which belong to the device rather than to
        // a race - so they are applied once here and then only by the menu row
        // that changes them. See `Session::apply_setting`.
        controls.set_trigger_mode(crate::app::args::resolve_triggers(&self.settings));
        controls.set_trigger_curve(self.settings.controls.trigger_sensitivity.exponent());
        // The keyboard's own live table - a rebind changes it again, and
        // persists it, through `Session::rebind`.
        controls.set_bindings(crate::app::args::resolve_bindings(&self.settings));
        controls.set_music_bindings(crate::app::args::resolve_music_bindings(&self.settings));
        controls
            .shortcut_mut()
            .set(crate::app::args::resolve_stereo_button(&self.settings));
        for name in controls.pad().ignored() {
            info!("not a gamepad, ignored: {name}");
        }

        // Built now rather than when the setting is first turned on, and from
        // **our own** 5x7 glyphs rather than the disc's font, for the same
        // reason: the overlay has to work on every route, and `--race` never
        // loads a font at all. One pipeline and a 616-byte atlas, against a
        // fallible build and a borrow dance in the middle of `frame`.
        // Its sheet is the pointer's - the one sprite the overlay pass
        // draws. The chooser's own cursor to begin with; `Session::draw`
        // swaps in the title's the frame a shell exists. See
        // `crate::cursor`.
        let cursor_sheet = crate::cursor::sheet(crate::cursor::LAUNCHER, None);
        let overlay = Renderer::new(
            &gpu.device,
            &gpu.queue,
            gpu.output.config.format,
            None,
            oag_ui::font::Atlas::build(),
            &cursor_sheet,
        )
        .context("building the performance overlay")?;

        // How long the scene pass takes on the GPU, which is the only signal
        // dynamic resolution could be controlled on: the frame-loop interval
        // is pinned to the refresh under vsync and to the limit under any
        // frame limit. `None` on a device that came back without
        // `TIMESTAMP_QUERY` - the feature is asked for in
        // `mesh_render::optional_features` and intersected with the adapter's,
        // so a device that lacks it still boots and simply cannot be asked.
        // Said out loud either way: which of the two happened decides whether
        // the eventual DRS row can be offered at all.
        let pass_timer = oag_gpu::timing::PassTimer::new(&gpu.device, &gpu.queue);
        // A ring of its own, for the reason `Session::upscale_timer` gives:
        // sharing the scene pass's would cost the resolution controller a
        // reading every frame the upscaler took a slot.
        let upscale_timer = oag_gpu::timing::PassTimer::new(&gpu.device, &gpu.queue);
        // And one more beside it, for the *other* half of that chain: the two
        // presentation-resolution dispatches are a cost the resolution
        // controller cannot lower, and telling them apart from the six that
        // shrink is the whole of ADR-0045.
        let upscale_presented_timer = oag_gpu::timing::PassTimer::new(&gpu.device, &gpu.queue);
        // And a third, for the same reason again - see `Session::blur_cost`.
        let blur_timer = oag_gpu::timing::PassTimer::new(&gpu.device, &gpu.queue);
        // And a fourth - see `Session::hd_bloom_cost`.
        let hd_bloom_timer = oag_gpu::timing::PassTimer::new(&gpu.device, &gpu.queue);
        // And one that holds a frame's every labelled pass, which the overlay and the frame
        // log show as rows of their own and the controller never reads.
        let pass_stamps = oag_gpu::timing::PassTimer::with_passes(
            &gpu.device,
            &gpu.queue,
            crate::app::session::PASS_STAMPS,
        );
        let eye_timing = crate::app::session::timing::stereo::EyeTiming::boxed(&gpu);
        debug!(
            "GPU timing: {}",
            if pass_timer.is_some() {
                "the scene pass, the motion-blur chain, the HD bloom chain and the FSR 3.1 chain are timed"
            } else {
                "no timestamps on this device"
            }
        );

        let interactive_launch = self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.cli.is_interactive());
        #[cfg(not(target_arch = "wasm32"))]
        let pipelines_ahead =
            crate::app::pipelines_ahead::PipelinesAhead::new(gpu.output.offscreen().is_none());
        crate::second_screen::set_enabled(self.settings.display.second_screen);
        let mut session = Box::new(Session {
            idle: Default::default(),
            gpu,
            framebuffer,
            stack: {
                let run = stage.own_run();
                crate::app::activity_stack::ActivityStack::new(stage, run)
            },
            controls,
            pad_dir: None,
            pointer: crate::app::pointer::Window::default(),
            pointer_grab: None,
            touch_overlay: crate::app::touch::Overlay::default(),
            gestures: oag_input::gesture::Gestures::new((1.0, 1.0)),
            audio: Box::new(audio),
            music_discs: self.music_discs.clone(),
            music_pool_seen: String::new(),
            music_place,
            screen_filters,
            missing_screen_filter: None,
            clock: TickClock::new(TickRate::DEFAULT),
            last: web_time::Instant::now(),
            meter: perf::Meter::new(),
            scene_cost: perf::Meter::new(),
            drs: oag_present::drs::Controller::new(),
            scene_squeeze: 1.0,
            pass_timer,
            pass_stamps,
            pass_costs: perf::PassCosts::new(),
            pass_scratch: Vec::new(),
            pass_sum: 0.0,
            upscale_cost: perf::ChainCost::new(),
            upscale_timer,
            upscale_presented_cost: perf::ChainCost::new(),
            upscale_presented_timer,
            blur_cost: perf::ChainCost::new(),
            blur_timer,
            blur_drawn: Default::default(),
            reflection_drawn: Default::default(),
            reflection_race: None,
            hd_bloom_cost: perf::ChainCost::new(),
            hd_bloom_timer,
            cpu_cost: perf::Meter::new(),
            present_cost: perf::Meter::new(),
            governor: oag_present::governor::Governor::new(),
            governor_gpu: None,
            governor_gpu_at: 0,
            last_present_seconds: 0.0,
            display: oag_present::refresh::Display::new(),
            logged_display_hz: None,
            display_polled: None,
            display_mode: None,
            display_configures: 0,
            frame_timing: Default::default(),
            phases: crate::app::session::phases::PhaseClock::new(self.dev.frame_log),
            drs_unreachable_said: false,
            window_ahead: Default::default(),
            eye_timing,
            frame_index: 0,
            stall_frame: 0,
            memory: perf::memory::Probe::new(),
            overlay: Box::new(overlay),
            cursor_sheet,
            cursor_title: None,
            stalled: true,
            stutter: Default::default(),
            pause: crate::pause::State::Running,
            photo: None,
            photo_writes: Default::default(),
            saves: Default::default(),
            preps: Default::default(),
            replay_list: Vec::new(),
            replay_refused: std::collections::BTreeMap::new(),
            watching: None,
            demo: crate::app::session::DemoState::with_cli(self.demo, self.demo_limit),
            benchmark: crate::app::session::BenchmarkState::with_cli(
                self.benchmark.clone(),
                self.benchmark_ticks,
            ),
            viewer: None,
            notice: None,
            boot_notice_answerable: self.boot_notice
                || !(self.demo.is_some()
                    || self.benchmark.is_some()
                    || self.replay_png.is_some()
                    || self.measure_race_load.is_some()
                    || self.net.is_some()
                    || !self.dev.script.is_empty()
                    || self.dev.preseat.is_some()
                    || self.dev.lockstep),
            boot_notice: None,
            cover: None,
            shot_cli: self.replay_png.clone(),
            shot_pending: false,
            rumbler: None,
            wall: 0.0,
            go_at: None,
            wall_origin: web_time::Instant::now(),
            next_frame: web_time::Instant::now(),
            logged_limit: None,
            cli_foreign_track: self
                .race_options
                .as_ref()
                .and_then(|options| options.foreign_track.clone()),
            race_options: self.race_options.clone(),
            pending: self.pending.take(),
            trace: self.trace,
            log_every: self.log_every,
            give: self.give,
            // A `--hash-at-tick` run's flyby would take input a headless run never gives.
            no_intro: self.no_intro || self.dev.hash_stop.is_some(),
            original_menu: self.original_menu,
            dev: std::mem::take(&mut self.dev),
            dev_clock: crate::app::session::devrun::Clock::default(),
            net: self.net.take(),
            net_bot: self.net_bot,
            host_aids: self.host_aids,
            lobby: self.lobby.clone(),
            net_over_ticks: 0,
            net_results_since: None,
            prompt: crate::prompts::PromptState {
                style_override: self.prompt_style,
                family_logged: None,
            },
            autopilot: self.autopilot,
            autopilot_pilot: self.autopilot_pilot,
            autopilot_skill: self.autopilot_skill,
            ai_choice: self.ai_choice,
            anim_seconds: self.anim_seconds,
            pvs_culling: self.pvs_culling,
            camera_jitter: self.camera_jitter,
            zone_hold: oag_mesh_render::mesh_render::zone::Hold::default(),
            scheme: self.scheme,
            anisotropy: self.anisotropy,
            launched: false,
            interactive_launch,
            player_asked: false,
            soft_keyboard: false,
            races_launched: 0,
            tip_seed: crate::race_seed::for_tips(),
            menu_source: Default::default(),
            hud_preview: Default::default(),
            opening_reads: Default::default(),
            settings: self.settings.clone(),
            // Loaded fresh here rather than carried on `App`: there is one
            // window per run and `App::open` only ever runs once for it, so
            // this is not a repeated disk read on the hot path any settings
            // or pilot load is not already on. See `crate::records::load`,
            // which cannot fail - a records file this build cannot make sense
            // of degrades to an empty store rather than failing the boot.
            records: crate::records::load(),
            ticker_tips: None,
            heard_song: 0,
            selector_phases: oag_ui_screens::campaign::pulse::SelectorPhases::default(),
            shell: self.shell.clone(),
            race_title: self.race_title,
            race_platform: self.race_platform,
            // A two-title race's title pickers - see the field's own doc comment
            // for why this is a fresh survey rather than the chooser's.
            titles: launcher::distinct_titles(&launcher::survey(&source::candidates())),
            foliage_builds: Vec::new(),
            disc_data: Default::default(),
            // The search path's tracks, then the mods' that are on (`docs/tools/mods.md`).
            custom_tracks: {
                let mut scan = crate::custom_tracks::Scan::discover();
                if let Some(shell) = &self.shell {
                    scan.set_mod_files(&shell.custom_campaigns.tracks);
                }
                scan
            },
            // Moved rather than cloned: `Assets` owns a decoded glow strip and
            // a full-screen backdrop, and `App` has no use for either once the
            // window it opened has them. What is left behind is the drawable
            // default, which is what a `--race` run has always carried.
            loading_assets: std::mem::take(&mut self.loading_assets),
            quit: false,
            lost: None,
            wound_down: false,
            last_run_lost: false,
            // Both filled by `finish_loading`, off the movies the boot's own
            // worker is still decoding as this window opens. `--race` never
            // fills them at all.
            backdrop: None,
            backdrop_shape: None,
            held_menu_backdrop: None,
            parked_map: None,
            unlock_before: None,
            raced_class: None,
            // Nothing running yet on either line: the conversion may not start
            // until the boot's own movies are done with the cache, which is
            // what `start_prefetch` waits for.
            prefetch: None,
            prefetch_pending: self.prefetch.take(),
            boot_overlay: self.boot_overlay,
            pick_language: self.pick_language,
            race_ready_at: None,
            leave_asked: None,
            launch_began: None,
            read_ahead: None,
            #[cfg(not(target_arch = "wasm32"))]
            pipelines_ahead,
            load_probe: self
                .measure_race_load
                .and_then(crate::app::session::LoadProbe::new),
            custom_campaign: None,
            split_lobby: None,
            split_cut: self.split_cut,
            screens: Vec::new(),
            screens_opened: false,
            windowed_sizes: Vec::new(),
            windows_wanted,
            window_layout: self.window_layout.clone(),
            windows_fullscreen: self.windows_fullscreen,
            window_monitors: Vec::new(),
            window_layout_chosen: false,
            focus: crate::app::windows::Focus::default(),
            seat_clicks: 0,
            multiplayer: false,
            lan: None,
            online: None,
            lan_team: String::new(),
            lan_livery: String::new(),
            lan_picking: false,
            lan_sent: None,
            lan_facts: None,
            lan_gathering: None,
            pane_people: Vec::new(),
            mp_devices: Vec::new(),
            split_picks: Vec::new(),
            shared_rows: Default::default(),
            stored_lead: self
                .settings
                .race
                .team_chosen
                .then(|| self.settings.race.clone()),
            pure_classic_entries: std::collections::BTreeMap::new(),
            run: None,
            awaiting_binding: None,
            // A load failure here is not fatal - it is the same "corrupt
            // file" case `pilots::load_from` always could hit, just reached
            // from the composition root instead of `race::start` - so this
            // falls back to the built-ins alone and logs, rather than
            // failing the whole boot over a pilot file the AI PILOTS page
            // will let the player see and fix.
            pilot_roster: pilots::load().unwrap_or_else(|e| {
                error!("could not load pilots: {e:#}");
                pilots::Roster::built_in()
            }),
        });
        // A direct `--race` lands in a race without the load hand-over that arms it.
        session.arm_rumble();
        session.arm_boot_notice();
        Ok(Some(session))
    }

    /// Waits for a conversion the window has outlived.
    ///
    /// Here rather than in `main` because the handle moved onto the [`Session`]
    /// at the first resume - see [`Session::prefetch`]. The window is gone by
    /// now, so a conversion still running has nothing to stay responsive for,
    /// but it does have work worth not throwing away, and it prints as it goes.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn finish_prefetch(&mut self) {
        let Some(prefetch) = self
            .state
            .as_mut()
            .and_then(|session| session.prefetch.as_mut())
        else {
            return;
        };
        let outstanding = prefetch.progress();
        if !outstanding.finished {
            info!(
                "waiting for --prefetch: {} of {} converted",
                outstanding.done, outstanding.total
            );
        }
        prefetch.join();
    }

    /// Writes the `--dump-audio` WAV once the event loop has returned.
    ///
    /// Here and not in a winit callback: `exiting` is not guaranteed to run on
    /// every platform, and a capture that silently produced no file would be
    /// indistinguishable from one that produced silence.
    ///
    /// Writes the `--dump-audio` file when the window closes (a scripted
    /// front-end walk, the only way to hear the session's own cues), and
    /// nothing without that flag or under a device.
    ///
    /// # Errors
    ///
    /// Propagates a file that cannot be written.
    pub(crate) fn finish_audio(&self) -> Result<()> {
        match &self.state {
            // The window opened, so `open` took the mixer and `Session` has it.
            Some(session) => session.audio.finish(),
            // It never did - a device that would not start, or a resume that
            // never came. There is nothing to write and no reason to complain.
            None => Ok(()),
        }
    }
}

/// The devices a run reads. A run with no window (`--drive`) is non-interactive
/// and gets no gamepad, so a pad in use on the host cannot steer it; a test that
/// needs pad input injects a synthetic one. The one place that decides.
pub(crate) fn controls_for(headless: bool) -> Controls {
    if headless {
        Controls::without_pad()
    } else {
        Controls::new()
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(session) = self.state.as_mut() {
            if self.suspended {
                match session.gpu.recreate_surface(event_loop) {
                    Ok(()) => {
                        self.suspended = false;
                        let (width, height) = session.gpu.output.size();
                        session.resize(width, height);
                        // A minimised desktop window never gets here, but a
                        // resume on top of one would be wrong to restart.
                        if !self.occluded {
                            session.window_back();
                        }
                    }
                    Err(e) => {
                        error!("{e:#}");
                        event_loop.exit();
                    }
                }
            }
            return;
        }
        match self.open(event_loop) {
            Ok(Some(session)) => self.state = Some(session),
            Ok(None) => event_loop.exit(),
            Err(e) => {
                error!("{e:#}");
                event_loop.exit();
            }
        }
    }

    fn memory_warning(&mut self, _: &ActiveEventLoop) {
        crate::app::race_cache::memory_warning(
            self.state
                .as_ref()
                .map(|session| &session.gpu.race_pipelines),
        );
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.suspended = true;
        if let Some(session) = self.state.as_mut() {
            session.controls.release_all();
            session.pointer.release();
            session.drop_pointer_grab();
            session.gestures.release_all();
            // Home, app switch or screen off: the race parks in its pause
            // menu and does not come back by itself, and the device stops.
            session.window_away(Away::Suspended);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.suspended {
            return;
        }
        let Some(session) = self.state.as_mut() else {
            return;
        };

        // A `--windows` run: which window is this for? The keyboard is one device whichever
        // window has the focus, so its events go the way window 1's do; a seat window's
        // own life (resize, close, focus) is handled here; the rest of what a seat
        // receives is not for it (the front end, the pointer and drops are window 1's).
        if session.screens_opened {
            let ids = session.screen_ids();
            let primary = session.gpu.output.window.id();
            let Some(which) = windows::which(id, primary, &ids) else {
                // A window this run let go of: whatever it still has to say (a late
                // focus, a resize, a redraw) is not window 1's.
                return;
            };
            let is_seat = which != windows::Which::Primary;
            if let (
                WindowEvent::CloseRequested | WindowEvent::Destroyed,
                windows::Closed::Screen(index),
            ) = (&event, windows::closed(id, primary, &ids))
            {
                session.close_screen(index);
                return;
            }
            match &event {
                WindowEvent::Focused(gained) => {
                    session.focus.changed(id, *gained, web_time::Instant::now());
                    // A key held in a window that lost focus is never seen to come up: the
                    // keyboard seat of that window lets go (its other windows' seats keep theirs,
                    // and so does a seat bound to its physical keyboard).
                    if !*gained {
                        if session.keys_by_window() {
                            session.window_lost_focus(id);
                        } else if session.windowed_race() {
                            session.controls.let_go();
                        } else {
                            session.controls.release_all();
                        }
                        if !is_seat {
                            session.pointer.release();
                            session.drop_pointer_grab();
                            session.gestures.release_all();
                        }
                    }
                    return;
                }
                // A click on a further window is that window's first seat's Start while the
                // race is paused (`Session::seat_clicked`); the rest of its pointer is
                // ignored, as before.
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: winit::event::MouseButton::Left,
                    ..
                } if is_seat => {
                    if let windows::Which::Screen(index) = which {
                        session.seat_clicked(index + 1);
                        session.seat_pointer(index, &event);
                    }
                    return;
                }
                // The rest of a seat window's mouse and touch is its own pointer's, which the
                // end screens read (`Session::seat_pointers`).
                WindowEvent::CursorMoved { .. }
                | WindowEvent::CursorLeft { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::Touch(_)
                    if is_seat =>
                {
                    if let windows::Which::Screen(index) = which {
                        session.seat_pointer(index, &event);
                    }
                    return;
                }
                WindowEvent::Resized(size) if is_seat => {
                    if let Some(index) = ids.iter().position(|seat| *seat == id) {
                        session.resize_screen(index, *size);
                    }
                    return;
                }
                WindowEvent::KeyboardInput { .. } | WindowEvent::ModifiersChanged(_) => {}
                _ if is_seat => return,
                _ => {}
            }
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::Resized(size) => {
                log::debug!("window resized to {}x{}", size.width, size.height);
                let hidden = size.width == 0 || size.height == 0;
                if hidden != self.occluded {
                    self.occluded = hidden;
                    if hidden {
                        session.drop_pointer_grab();
                        session.window_away(Away::Minimized);
                    } else {
                        session.window_back();
                    }
                }
                let monitor = session.gpu.output.window.current_monitor();
                let held = crate::app::window::held_to_monitor(
                    size,
                    crate::app::window::under_gamescope_cached(monitor.as_ref()),
                    monitor.map(|m| (m.size().width, m.size().height)),
                );
                session.resize(held.width, held.height);
                session.reseed_hud_width();
            }

            // A key held while the window loses focus is never seen to come up, and
            // the ship would keep turning while the player is elsewhere. A click
            // that landed just before was for whatever took the focus.
            WindowEvent::Focused(false) => {
                session.controls.release_all();
                session.pointer.release();
                session.drop_pointer_grab();
                session.gestures.release_all();
                session.window_away(Away::FocusLost);
            }

            // Minimised or hidden, where winit reports it: pause the race and
            // stop the device. Not reported by every backend (X11 has no such
            // event), so a zero-sized resize, which Windows sends on minimise,
            // counts too.
            WindowEvent::Occluded(hidden) => {
                self.occluded = hidden;
                if hidden {
                    session.drop_pointer_grab();
                    session.window_away(Away::Minimized);
                } else {
                    session.window_back();
                }
            }

            // The mouse and the touchscreen, latched for the tick loop - see
            // `crate::app::pointer`. Every stage reads them through
            // `Session::frame`; nothing is mapped or decided here.
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = session.to_canvas(position.x, position.y);
                session.pointer.cursor_moved(x, y);
            }
            WindowEvent::CursorLeft { .. } => session.pointer.cursor_left(),
            WindowEvent::MouseInput { state, button, .. } => {
                session.pointer.button(button, state);
            }
            WindowEvent::MouseWheel { delta, .. } => session.pointer.wheel(delta),
            WindowEvent::Touch(mut touch) => {
                (touch.location.x, touch.location.y) =
                    session.to_canvas(touch.location.x, touch.location.y);
                session.touch(touch);
            }

            // A file dragged onto the chooser: a disc image
            // (see `Launcher::dropped`). winit's Wayland backend reports none
            // of these, so a drop works under X11 and on Windows and macOS.
            WindowEvent::HoveredFile(_) => session.file_hover(true),
            WindowEvent::HoveredFileCancelled => session.file_hover(false),
            WindowEvent::DroppedFile(path) => session.file_dropped(&path),

            WindowEvent::ModifiersChanged(modifiers) => {
                session.pointer.modifiers(modifiers.state());
            }

            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                // The keyboard is the device in use now, whatever the key:
                // the drawn cursor goes until the mouse moves again. See
                // `crate::app::pointer::Window::other_device`.
                if event.state == ElementState::Pressed {
                    session.pointer.other_device();
                    // Any key, bound or not, is somebody at the machine (`session::demo`).
                    session.demo.key = true;
                }
                // A CONTROLS row is waiting for its new key, and this raw event
                // is the only place that key still exists as itself - past
                // this point `Controls::set_key` would already have mapped it
                // through the very table a rebind is here to change, dropping
                // it silently if it is not already bound to something. Neither
                // the abstract `Input` nor `Menu::update` sees this event at
                // all while a capture is open.
                if let Some(awaiting) = session.awaiting_binding {
                    match crate::app::rebind::decide(
                        awaiting,
                        &event.logical_key,
                        event.state == ElementState::Pressed,
                        event.repeat,
                    ) {
                        crate::app::rebind::Capture::Bind(button, name) => {
                            session.rebind(button, name)
                        }
                        crate::app::rebind::Capture::Cancel => session.cancel_binding(),
                        crate::app::rebind::Capture::Ignore => {}
                    }
                    return;
                }
                if session.stereo_button_key(&event, is_synthetic) {
                    return;
                }
                // F11: this window goes borderless on its own monitor, or back. Never a game
                // input, so it returns before any menu, race or seat routing sees it.
                #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
                if crate::app::window::is_fullscreen_key(
                    &event.logical_key,
                    event.state == ElementState::Pressed,
                    event.repeat,
                ) {
                    if crate::app::window::fullscreen_may_change(session.benchmark_running()) {
                        session.toggle_window_fullscreen(id);
                    }
                    return;
                }
                // **`repeat` matters now that escape navigates.** winit resends
                // `Pressed` while a key is held, and back-one-level repeated
                // thirty times a second walks out of the menus and quits. It
                // did not matter while escape exited on the first one.
                if event.state == ElementState::Pressed && !event.repeat {
                    // Escape quits where nothing is behind it; the Android
                    // system Back (winit names it `BrowserBack`) never does.
                    if event.logical_key == Key::Named(NamedKey::Escape) {
                        session.escape();
                        return;
                    }
                    if event.logical_key == Key::Named(NamedKey::BrowserBack) {
                        session.back();
                        return;
                    }
                }
                // An on-screen keyboard is open, and this key is one it
                // understands. **Diverted rather than shared**: a letter that
                // is also bound to a game button would otherwise type itself
                // *and* press the grid's selected key. Anything the prompt
                // does not understand - the arrows above all - falls through
                // below, which is what leaves the grid navigable from the
                // same keyboard that is typing into it.
                // An Android gamepad's button: unidentified to winit, carrying
                // the keycode. A pad key is never also a keyboard key.
                if let PhysicalKey::Unidentified(NativeKeyCode::Android(code)) = event.physical_key
                    && session
                        .controls
                        .android_key(code, event.state == ElementState::Pressed)
                {
                    return;
                }
                if session.typing_is_open() {
                    let typed = crate::app::typing::decide_with(
                        &event.logical_key,
                        event.state == ElementState::Pressed,
                        event.repeat,
                        |c| session.typing_accepts(c),
                    );
                    if session.typed(typed) {
                        return;
                    }
                }
                // In a race dealt across windows a key that was let go as the focus moved
                // stays released until it is pressed again (`Controls::let_go`). So winit's
                // own reports of the focus changing are not keys: X11 sends a synthetic
                // release for every key down to the window that loses focus (which would
                // end the wait for the key to come up before the focus event that starts
                // it) and a synthetic press for each to the window that gains it, and the
                // auto-repeat of a key still held then reaches the new window as plain
                // presses, which `let_go` holds off until the key is really released.
                if (event.repeat || is_synthetic) && session.windowed_race() {
                    return;
                }
                // A race dealt across windows reads the key by the window it arrived on; the
                // front end, a pause menu and a single window's race by the first keyboard.
                if session.keys_by_window() {
                    session.window_key(
                        id,
                        &event.logical_key,
                        event.state == ElementState::Pressed,
                    );
                    return;
                }
                session
                    .controls
                    .set_key(&event.logical_key, event.state == ElementState::Pressed);
            }

            WindowEvent::RedrawRequested => {
                #[cfg(target_arch = "wasm32")]
                if session.too_early_for_frame(web_time::Instant::now()) {
                    return;
                }
                session.sync_soft_keyboard();
                if let Err(e) = session.frame() {
                    error!("frame error: {e:#}");
                    event_loop.exit();
                } else if session.lost.is_some() {
                    after_loss(event_loop);
                }
            }

            _ => {}
        }
    }

    /// A physical keyboard's raw key event, which X11 and Windows send with the keyboard's id
    /// and Wayland and macOS do not send at all: the race keys of a second keyboard
    /// (`Session::device_key`). Delivered while one of our windows has the focus.
    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        if self.suspended {
            return;
        }
        match (self.state.as_mut(), event) {
            (Some(session), winit::event::DeviceEvent::Key(raw)) => session.device_key(
                device_id,
                raw.physical_key,
                raw.state == ElementState::Pressed,
            ),
            // A pointer locked for a photo-mode or viewer drag reports no
            // position: its motion arrives here instead.
            (Some(session), winit::event::DeviceEvent::MouseMotion { delta }) => {
                session.pointer.raw_motion(delta.0, delta.1);
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Every way out of the run ends here (window close, a menu's quit, a
        // quit from the race), so the playlist's place is saved once, whichever.
        // The goodbye first, while the session still holds its links: a dropped link closes
        // as one that was lost.
        super::close_network();
        if let Some(session) = self.state.as_mut() {
            session.wind_down();
        } else {
            crate::records::finish_background_saves();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // The further windows of a `--windows` run, opened on the first pass the title is
        // known on, and the focus decision across all of them.
        if let Some(session) = self.state.as_mut() {
            #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
            if let Some(count) = session.screens_to_open() {
                session.open_screens(event_loop, count);
            }
            if session.screens_opened && session.focus.away(web_time::Instant::now()) {
                // Nothing has the focus now, so which keys are down is unknown: the next
                // press of any key counts again.
                session.controls.release_all();
                session.controls.forget_let_go();
                session.window_away(Away::FocusLost);
            }
        }
        // A menu asking to quit is handled here rather than where it is raised:
        // the tick loop has no event loop to call, and quitting from inside a
        // frame would leave that frame half-drawn.
        if self.state.as_ref().is_some_and(|session| session.quit) {
            // The browser cannot start a second loop in this page, so the page
            // is told and reloads itself (docs/tools/web.md, "Quitting").
            #[cfg(target_arch = "wasm32")]
            super::gpu::web::quit();
            event_loop.exit();
            return;
        }
        let Some(session) = &self.state else {
            return;
        };
        // A lost device draws nothing more: the window waits to be closed.
        if session.lost.is_some() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        if self.suspended {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        // **The frame limiter is here and not in `frame`**, because the way to
        // produce fewer frames is to ask for fewer, not to draw one and then
        // sleep holding a submitted command buffer. `WaitUntil` hands the
        // waiting to the platform's own timer; `Poll` is what it was before and
        // is still what an unlimited run does.
        match session.next_frame_at() {
            // On the web winit's `Poll` and `WaitUntil` both wake the loop
            // through a `postTask` plus an `AbortController` per wake, a
            // quarter of the page's thread in a race (measured).
            // `Wait` plus a redraw request is driven by
            // `requestAnimationFrame` alone, and the limit holds by skipping
            // redraws in `RedrawRequested`.
            #[cfg(target_arch = "wasm32")]
            _ => {
                event_loop.set_control_flow(ControlFlow::Wait);
                session.gpu.output.window.request_redraw();
            }
            #[cfg(not(target_arch = "wasm32"))]
            Some(deadline) if web_time::Instant::now() < deadline => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            }
            #[cfg(not(target_arch = "wasm32"))]
            _ => {
                event_loop.set_control_flow(ControlFlow::Poll);
                session.gpu.output.window.request_redraw();
            }
        }
    }
}

/// The session has saved and stopped after a lost device. On a desktop the game starts itself
/// over on a fresh device when it may (`device_loss::restart_once`) and this process leaves; the
/// new run shows the note the old one left. When it may not, the window stays up as it is, its
/// title saying what happened, until the player closes it. A phone has no title to read and no
/// second process to start: the run ends, and the next launch says why.
fn after_loss(event_loop: &ActiveEventLoop) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    if device_loss::restart_once() {
        event_loop.exit();
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    event_loop.exit();
    #[cfg(target_arch = "wasm32")]
    let _ = event_loop;
}
