//! The race stage: a loaded track, and the scene that draws it.

use crate::medal_watch::ticks_to_centiseconds;
use oag_display::display;
use oag_present::upscale;
use oag_raceplay as race;

use crate::app::gpu::GpuContext;

pub(crate) mod auto_replay;
pub(crate) mod drawn_half;
pub(crate) mod endrace;
pub(crate) mod endrace_pure;
pub(crate) mod endrace_touch;
pub(crate) mod ghost;
pub(crate) mod hd_loyalty;
mod medal_message;

/// A race, and everything only it needs.
pub(crate) struct RaceStage {
    /// The race on the GPU. `None` only while the race is finished and held under a replay
    /// watch of itself: the watch sheds it on the way in and hands its own back on the way out
    /// (`docs/architecture/memory.md`, "A finished race held under its replay (ADR-0099 step
    /// 5)"). A stage without one draws no scene.
    pub(crate) scene: Option<Box<race::Scene>>,
    pub(crate) race: Box<race::Race>,
    /// The race's keyframes since its first tick, for photo mode's rewind; `None` where photo
    /// mode is not offered (`crate::photo::WRITES`).
    pub(crate) keeper: Option<Box<race::timeline::Keeper>>,
    /// The HUD, or `None` when the disc's layout could not be read.
    pub(crate) hud: Option<Box<crate::hud_overlay::Overlay>>,
    /// The results table, drawn once the race has one.
    ///
    /// Always built (it needs only a font, and `oag_ui::font::Atlas::build` always answers
    /// with the built-in 5x7 set); `None` only while a watch of this finished race has it
    /// ([`Self::over_drawn_half`]).
    pub(crate) scoreboard: Option<Box<crate::scoreboard::Overlay>>,
    /// The start-line countdown's own `<Mode3D>` model, or `None` when this
    /// mode's layout carries no `Cockpit321Go` widget to place it by - see
    /// `crate::hud_countdown`.
    pub(crate) countdown: Option<Box<crate::hud_countdown::StartModels>>,
    /// Detonator's three medal models, or `None` outside a Detonator race on a title that shows
    /// them - see `crate::hud_medal`.
    pub(crate) medals: Option<Box<crate::hud_medal::Medals>>,
    /// The countdown art's own clock in seconds while a resume counts down (and
    /// `GO` lingers after it), set by the session each frame; `None` otherwise.
    /// The art is drawn on this clock through the same model the start uses, and
    /// over the gantry's circuits too, since a gantry stands at the start line and
    /// a resume happens wherever the race was paused. See `session::pause`.
    pub(crate) resume_art: Option<f32>,
    /// The language's `GO` for a count drawn as text, a resume's or a start's; set
    /// by the session while one may show, empty otherwise.
    pub(crate) count_go: String,
    /// What the last HUD draw counted with, `art` or the word; `--drive` reports it.
    pub(crate) count_shown: Option<String>,
    /// The track-description panel over the pre-race flyby, or `None` off Pulse's PSP disc and
    /// when any part of it would not read - see `crate::track_panel`.
    pub(crate) track_panel: Option<Box<crate::track_panel::Overlay>>,
    /// The screen an attract demo draws over its race, when the title authors one and it read.
    pub(crate) demo_overlay: Option<Box<crate::demo_overlay::Overlay>>,
    /// Which circuit/mode/class row [`crate::records`] persists this
    /// race's outcome under - resolved once, at load, from
    /// [`oag_raceplay::Loaded::title`] and the [`oag_raceplay::Options`]
    /// that produced it, because neither is reachable from a finished or an
    /// escaped race any other way. See `Session::frame`'s finish-transition
    /// arm and `Session::escape`, the only two readers.
    pub(crate) result_key: crate::records::Key,
    /// The archive entry of the circuit the race loaded, as the loader names it
    /// (`oag_raceplay::Loaded::circuit`).
    pub(crate) circuit: String,
    /// What the HUD's `RECORD` readout counts down to: the stored best under
    /// [`Self::result_key`] as it stood at load, and the track's authored
    /// time. `None` for a mode with no such readout and whenever the track's
    /// `stats.xml` did not load. See `oag_hud::RecordTarget`.
    pub(crate) record_target: Option<oag_hud::RecordTarget>,
    /// This race's own personal-best comparison, computed once at the finish
    /// transition and drawn on the results table alongside
    /// [`oag_raceplay::scoreboard::Board`] - see [`RaceStage::draw_hud`].
    ///
    /// `None` until the finish arm sets it, and forever `None` on a race that
    /// is escaped rather than finished: [`oag_raceplay::SimRace::results`] is
    /// `None` on that path too, so there is no table for it to be drawn on.
    /// See `Session::frame`'s finish-transition arm, the only writer.
    pub(crate) personal_best: Option<crate::records::PersonalBest>,
    /// A Detonator run's record notice, judged where the race is saved (before it is folded in).
    pub(crate) score_record: Option<oag_ui_screens::endrace::ScoreRecord>,
    /// Whether this race's result has already been folded into
    /// `Session::records` and saved **since this stage last became live** -
    /// not "ever", which is why `Session::resume_race` clears it back to
    /// `false` on the way out of a park.
    ///
    /// **Read and set at both capture sites, for two different reasons.**
    /// `Session::frame`'s finish-transition arm re-enters every tick for as
    /// long as the results table sits on screen, so without this check a
    /// finished race would resave the identical result every frame; without
    /// setting it there, `Session::escape` leaving that same race a moment
    /// later would save it a second time for nothing new to say. Reading it
    /// in `escape` too covers the mirror case: a race that finished and was
    /// saved is then escaped from its own results table without the finish
    /// arm's every-tick check ever seeing it happen again.
    ///
    /// **Clearing it on resume is not optional.** A race `escape` parks
    /// (`ActivityStack::paused_race`, an unfinished race only) keeps this same
    /// `RaceStage`, flag included, across the trip through the menus. Left
    /// set, a Speed Lap improved after resuming would never be recorded -
    /// `escape`'s own guard would see it as already saved - and a Time
    /// Trial escaped mid-race and then resumed to a real finish would have
    /// that finish silently swallowed by `Session::frame`'s guard instead of
    /// reaching `Store::record` at all. The race genuinely was captured once
    /// on the way into the park; clearing the flag on the way back out does
    /// not lose that write; it only stops it from blocking the next one.
    pub(crate) result_saved: bool,
    /// The run this race belongs to (ADR-0099), moved in from `Session::run` the moment this
    /// stage is built (`crate::app::session::load`'s `advance_race_build`): its campaign cell,
    /// rung, skill scale and the options it launched with. RACE AGAIN, NEXT RACE and RESTART
    /// relaunch from a clone of it. Default (no cell) for an ordinary RACE-page or `--race`
    /// launch.
    pub(crate) run: crate::app::run_context::RunContext,
    /// The title this race runs, for the law its campaign cell's medal is read with
    /// ([`oag_title::Campaign::counting_modes`]).
    pub(crate) title: &'static oag_title::Title,
    /// Whether the race is drawn as two eyes (`crate::stereo`), as last asked.
    pub(crate) stereo: crate::stereo::Window,
    /// The final standings rank this leg earns against its run's tournament
    /// (`RunContext::tournament`), or `None` on every leg but a Tournament
    /// cell's own last one.
    ///
    /// **Read by [`RaceStage::campaign_medal`] alone**, and read off the run's
    /// standings at the same finish-transition
    /// (`Session::frame`'s `result_saved` guard) that
    /// `RaceStage::observation` is next built from - the mirror of
    /// the run's campaign cell's "moved once, read once" shape, except
    /// this is written *after* the stage already exists rather than at
    /// build time, because the rank is not known until the leg itself
    /// finishes.
    pub(crate) tournament_final_rank: Option<u8>,
    /// Whether a window of this frame has already drawn, and so did the frame's
    /// camera-independent work (`Scene::render_window`'s `shared`). Cleared once a frame by
    /// [`RaceStage::begin_frame`]; set by the first window that draws, so a frame does that work
    /// once however many windows it has - and a window 1 that draws nothing leaves it to window 2.
    pub(crate) shared_frame_work: bool,
    /// The Wipeout 2048 campaign event this race was launched against, or
    /// `None` for every other title and for an ordinary `--race`/menu
    /// launch on 2048 itself. Resolved by `race::load_event` onto
    /// [`race::Loaded::campaign_2048_event`] and carried straight through -
    /// see that field's own doc for why this rides on `Loaded` rather than
    /// through `Session` the way the run's campaign cell does.
    pub(crate) campaign_2048_event: Option<race::Campaign2048Progress>,
    /// A replay's event, which its results page words itself from
    /// ([`race::Loaded::watched_event`]).
    pub(crate) watched_event: Option<race::Campaign2048Progress>,
    /// What the finish banked into the profile's XP total, for the EndRace page: `None` until the
    /// finish banks, and for a race that armed no tally.
    pub(crate) xp_banked: Option<crate::endrace::touch::XpBanked>,
    /// The EndRace flow (`Results` -> `Rewards`/`Menu`) once the race has
    /// finished and this title carries `EndRace_Definition.xml` - `None`
    /// until then, and forever `None` on a title that does not (or on an
    /// open source [`endrace::EndRaceRuntime::new`] could not read), which
    /// falls this stage back to [`RaceStage::scoreboard`] exactly as before
    /// this existed. Built once, by `Session::frame`'s finish-transition
    /// arm - see `crate::app::session::endrace`. [`Self::endrace_unavailable`]
    /// is what makes that "forever" true rather than "retried every frame".
    pub(crate) endrace: Option<endrace_touch::EndRace>,
    /// Set once [`Session::build_endrace`] has tried to build
    /// [`Self::endrace`] and failed, so it is never tried again for this
    /// race.
    ///
    /// **Without it the failure path is a per-frame loop, not a log line.**
    /// `Session::frame` calls `build_endrace` every frame the race sits
    /// finished, and the `endrace.is_some()` guard only stops the *success*
    /// case from repeating: a source whose screens cannot be read reopened
    /// its disc image and all seven of HD's archives 60 times a second, and
    /// said so on every one of them, for as long as the results table was on
    /// screen. Set at each of the three exits past that point - the source
    /// not opening, the screens not reading, the renderer not building - and
    /// at none of the guards before it, which mean "not yet" rather than
    /// "never".
    ///
    /// Per race rather than per process: a second race on a source that has
    /// no screens says so once more, which is a fact about that race.
    ///
    /// [`Session::build_endrace`]: crate::app::session::Session::build_endrace
    pub(crate) endrace_unavailable: bool,
    /// The worker building [`Self::endrace`]'s screens while the race runs, so the finishing frame
    /// does no disc read or GPU build. See `crate::app::session::endrace::prefetch`.
    pub(crate) endrace_prefetch: Option<crate::app::session::endrace::prefetch::Prefetch>,
    /// Whether that worker has been offered a start, so it is started once per race.
    pub(crate) endrace_prefetch_started: bool,
    /// Raised when this stage is dropped so the worker stops at its next phase; see the `Drop`.
    pub(crate) endrace_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The best medal [`Self::tick_messages`] has already announced, so a medal
    /// is raised once however many ticks it stays earned.
    pub(super) earned_medal: Option<oag_tables::race_campaign::Medal>,
    /// The header a recording of this race is filed under: the records key, the team, the seed
    /// and the launch settings. Kept from the build so the session can start the recording once
    /// it has finished writing to the race.
    pub(crate) replay_header: oag_replay::Header,
    /// Whether this race is recorded for the REPLAYS page and not yet written
    /// ([`Self::arm_auto_replay`]).
    pub(crate) auto_replay: bool,
    /// The recording's start, last tick and stopped time ([`Self::observe_recording`]).
    pub(crate) recording_clock: crate::replays::clock::RecordingClock,
    /// The file [`Self::write_auto_replay`] wrote, kept for a finished race to be watched again.
    pub(crate) recorded: Option<auto_replay::Recorded>,
    /// Whether this race is a recording being watched: it is never parked behind the menus, and
    /// nothing it does is a record, a ghost or a replay.
    pub(crate) watching: bool,
    /// Set when this race is an attract demo: every craft is flown by the AI, nothing it does is
    /// a result, a ghost or a recording, and it is never parked behind the menus.
    pub(crate) demo: Option<crate::demo::Run>,
    /// Set when this race is the in-game benchmark: its frames are timed, nothing it does is a
    /// result, a ghost or a recording, and its end raises the stats screen
    /// (`session::benchmark`).
    pub(crate) benchmark: Option<Box<crate::benchmark::Live>>,
    /// What this race keeps of its load to be run or watched again without one
    /// ([`Self::over_drawn_half`]); `None` on a stage that is itself such a watch.
    pub(crate) kept: Option<Box<drawn_half::KeptLoad>>,
    /// Whether this stage is a watch built by [`Self::over_drawn_half`], whose scene and overlays
    /// go back to the race under it when it is popped ([`Self::take_back`]).
    pub(crate) rewatched: bool,
}

impl Drop for RaceStage {
    /// Cancels and joins the EndRace worker before this stage's GPU resources are released: a
    /// worker still submitting while the main thread tears a race down crashes the driver (a
    /// SIGSEGV on leaving a race with the prefetch unfinished). Waits only for the phase the
    /// worker is in; a stage dropped off the frame thread (`drop_off_thread`) waits there.
    fn drop(&mut self) {
        self.write_auto_replay();
        self.endrace_cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(mut prefetch) = self.endrace_prefetch.take() {
            drop(prefetch.take());
        }
    }
}

/// The frame [`RaceStage::warm_up`] draws. The rest of the view settings are
/// its own choice, so this is not an `oag_raceplay::ViewSettings`.
pub(crate) struct WarmUp<'a> {
    pub(crate) target: &'a wgpu::TextureView,
    /// `target`'s own full pixel dimensions - the caller's
    /// `Framebuffer::allocation`, not `Gpu::size`. The two agree only when the
    /// window is undecorated and exactly the configured aspect; anywhere else
    /// the scene target is letterboxed smaller than the window, and passing
    /// the window's own size on to [`RaceStage::draw_hud`] is the mismatch
    /// that surfaced as a `depth attachment`/`color attachment` size
    /// validation error - see `crate::hud_countdown::Countdown::draw`'s doc for why
    /// that pass in particular is where it shows.
    pub(crate) target_size: (u32, u32),
    pub(crate) viewport: (f32, f32, f32, f32),
    /// The share of the picture's width `viewport` keeps (`Scene::set_squeeze`): the exposure a
    /// race opens on is metered here, through the camera it will be drawn with.
    pub(crate) squeeze: f32,
    pub(crate) fov: display::Fov,
    pub(crate) cull: bool,
    pub(crate) pvs_cull: bool,
    pub(crate) anim_seconds: Option<f32>,
}

impl RaceStage {
    /// `&mut self` rather than `&self`, unlike the other stages: the HUD's
    /// renderers own a growable instance buffer, the same reason
    /// [`Renderer::overlay`] takes `&mut self`. The scene stays immutable behind
    /// its own `RefCell`.
    ///
    /// `alpha` is how far between the race's previous tick and its current
    /// one the poses are drawn, `1.0` being the current tick exactly - see
    /// [`race::between_ticks`]. It stays set for the HUD that follows, so the
    /// reticle sits on the craft as drawn, and the caller puts `1.0` back once
    /// the frame is drawn.
    pub(crate) fn render(
        &mut self,
        recording: race::Encoding<'_>,
        alpha: f32,
        viewport: (f32, f32, f32, f32),
        settings: race::ViewSettings<'_>,
        effects: race::WindowEffects<'_>,
        // The right eye's target, when the frame is drawn in stereo ([`Self::stereo_wanted`]).
        right_eye: Option<crate::stereo::RightEye<'_, '_>>,
    ) -> oag_present::perf::SceneStats {
        let eyes = self.stereo.eyes();
        // The Zone stage grade, pointed at the zone the race has reached before
        // the frame is built - the same per-frame order `Zone_UpdateStage` runs
        // in on 2048, where it is called from the render update rather than the
        // simulation. See `race::Scene::sync_zone_grade`.
        //
        // A step rebuilds bind group 2 on the drawables that read the Zone
        // effect for real, so the stage's own textures follow the transition
        // sphere the same frame its colours do - see
        // `race::Scene::rebind_zone_art`. Gated on the edge `sync_zone_grade`
        // reports, not run every frame, the same "log the edge, not the
        // state" rule its own info! call follows.
        let Some(scene) = self.scene.as_mut() else {
            return oag_present::perf::SceneStats::default();
        };
        if scene.sync_zone_grade(&self.race) {
            scene.rebind_zone_art(recording.gpu.device, recording.gpu.queue);
        }
        self.race.set_draw_alpha(alpha);
        // A multi-window race deals its views across the windows: this is window 1's. See
        // `Self::render_window`, which the other windows call too.
        // A stereo frame is one window's: several windows are refused (`crate::stereo::for_race`).
        if self.race.windowed() && !(eyes.is_some() && right_eye.is_some()) {
            return self.render_window(
                recording,
                race::Placement {
                    window: 0,
                    area: viewport,
                    shared: false,
                },
                settings,
                effects,
            );
        }
        // Stereo draws both eyes in command buffers of their own, as a split draws its views,
        // each into a target of its own; the caller resolves and draws the HUD per eye
        // (`docs/rendering/stereo.md`, "Wired").
        if let Some((eyes, right)) = eyes.zip(right_eye) {
            // Jitter is for a resolve that reconstructs each eye from it; the other
            // reconstructions draw stereo unjittered.
            let settings = race::ViewSettings {
                camera_jitter: settings.camera_jitter.filter(|_| right.resolve.is_some()),
                ..settings
            };
            return eyes.render(
                (scene, &self.race),
                recording.gpu,
                right,
                viewport,
                (settings, effects),
            );
        }
        // A split screen draws one scene per view, in command buffers of its own, so
        // the caller's encoder keeps only what the caller records after it: see
        // `Scene::render_viewports`. The blur and HD's bloom run once per view after the last,
        // each one timestamp pair bracketing every chain, and each view's scene pass takes a
        // ring of its own (`view_timers`). Each view jitters on its
        // seat's own sequence, and the upscaler resolves each view with a chain of its own.
        if self.race.view_state().viewport_count() > 1 {
            return scene.render_viewports(
                recording.gpu,
                &self.race,
                viewport,
                settings,
                race::WindowEffects {
                    motion_blur: effects.motion_blur,
                    blur_timestamps: effects.blur_timestamps,
                    hd_bloom_timestamps: effects.hd_bloom_timestamps,
                    view_timers: effects.view_timers,
                    ..Default::default()
                },
            );
        }
        // The scene and nothing else. The HUD used to follow it here, into the
        // same target; it composites at presentation resolution now - see
        // [`RaceStage::draw_hud`].
        scene.render(recording, &self.race, viewport, settings, effects)
    }

    /// What the caller draws over the race's recorded frame (`oag_raceplay::Scene::closing`):
    /// the HUD alone with no scene.
    pub(crate) fn closing(&self) -> race::Closing {
        self.scene
            .as_ref()
            .map_or_else(race::Closing::hud_only, |scene| scene.closing())
    }

    /// Sets what stereo is asked for this frame. Whether the race draws as two eyes, so the
    /// caller needs a second target and must call [`Self::render`] with it.
    pub(crate) fn set_stereo(&mut self, config: Option<crate::stereo::Config>) -> bool {
        self.stereo
            .set(config, self.title, self.race.several_windows())
            .is_some()
    }

    /// Window `window`'s views of a multi-window race drawn into `view`: the one seat it holds
    /// full-frame (`Scene::render_view`, recorded into `encoder`), or several cut up inside it
    /// as a split screen cuts its views (`Scene::render_window_views`, which submits its own
    /// command buffers first). The caller submits `encoder` before the next window draws, and
    /// has set the draw alpha. `effects` is the window's blur, jitter and timers, for a window of
    /// one seat (a window of several is a split and draws the blur only). A window with no seats draws
    /// nothing.
    pub(crate) fn render_window(
        &mut self,
        recording: race::Encoding<'_>,
        place: race::Placement,
        settings: race::ViewSettings<'_>,
        effects: race::WindowEffects<'_>,
    ) -> oag_present::perf::SceneStats {
        // Pointed at the zone the race has reached, as `Self::render` does; a second window
        // of the same frame finds it already there and the rebuild is not repeated.
        let Some(scene) = self.scene.as_mut() else {
            return oag_present::perf::SceneStats::default();
        };
        if scene.sync_zone_grade(&self.race) {
            scene.rebind_zone_art(recording.gpu.device, recording.gpu.queue);
        }
        let window = place.window;
        let drawn = !self.race.window_drawn(window).is_empty();
        let stats = scene.render_window(
            recording,
            &self.race,
            race::Placement {
                shared: place.shared || self.shared_frame_work,
                ..place
            },
            settings,
            effects,
        );
        self.shared_frame_work |= drawn;
        stats
    }

    /// A new frame begins: no window has drawn yet, so the first to draw does the
    /// camera-independent work and the rest read it (`Self::shared_frame_work`).
    pub(crate) fn begin_frame(&mut self) {
        self.shared_frame_work = false;
    }

    /// What a temporal upscaler needs from this frame, or `None` when nothing
    /// has been drawn yet or jitter is off.
    ///
    /// **Read after [`RaceStage::render`], never before**: it reports the frame
    /// that was drawn, and a caller that asked first would hand the upscaler the
    /// *previous* frame's camera and offset - which produces a picture rather
    /// than an error.
    ///
    /// `window` is whose frame: 0 for a race that is not dealt across windows, and for window 1.
    pub(crate) fn temporal(&self, window: usize) -> Option<upscale::Temporal<'_>> {
        // Each eye's depth and velocity are drawn over the other's, so a stereo frame is
        // resolved eye by eye inside its own draw (`crate::stereo::EyeResolve`) and the
        // window's resolve has nothing temporal left to carry.
        if self.stereo.on() {
            return None;
        }
        self.scene.as_ref()?.temporal(window)
    }

    /// Whether a replay's results page is on screen: it has finished, and the page is built or
    /// the built-in table stands in for it.
    pub(crate) fn shows_replay_results(&self) -> bool {
        self.watching && self.race.core.sim.finished() && self.race.core.results().is_some()
    }

    /// One tick of a replay's results page: the clocks its pages run off, with no press.
    pub(crate) fn tick_replay_results(&mut self) {
        if !self.shows_replay_results() {
            return;
        }
        match &mut self.endrace {
            Some(endrace_touch::EndRace::Disc(runtime)) => runtime.tick_tournament_table(),
            Some(endrace_touch::EndRace::Pure(runtime)) => runtime.tick(),
            Some(endrace_touch::EndRace::Touch(runtime)) => runtime.flow_mut().tick(),
            None => {}
        }
    }

    /// See [`endrace::on_end_screens`].
    pub(crate) fn on_end_screens(&self, networked: bool) -> bool {
        let finished = self.race.core.sim.finished();
        endrace::on_end_screens(finished, networked, self.endrace.is_some())
    }

    /// Hands the end screens the race's board when it was retaken since they were built:
    /// [`oag_raceplay::SimRace::refresh_results`]'s craft that crossed after the person, now
    /// with a time. Touches no race state; the screen keeps its page and its cursor.
    pub(crate) fn refresh_endrace_board(&mut self) {
        let (Some(endrace), Some(board)) = (&mut self.endrace, self.race.core.results()) else {
            return;
        };
        let revision = self.race.core.results_revision();
        match endrace {
            endrace_touch::EndRace::Disc(runtime) => runtime.refresh_field(board, revision),
            endrace_touch::EndRace::Pure(runtime) => runtime.refresh(board, revision),
            endrace_touch::EndRace::Touch(_) => {}
        }
    }

    /// Files a Pure Free Play race apart from Single Race, which it runs as
    /// ([`crate::records::Key::filed_for_cell`]), and makes its lap watch forget the Single Race
    /// best it was armed with at load. Called where the launch's run is handed to the stage, the
    /// first place the cell is known.
    pub(crate) fn file_free_play_apart(&mut self) {
        let cell = self
            .run
            .campaign_cell
            .as_ref()
            .map(|cell| cell.name.as_str());
        let key = self.result_key.clone().filed_for_cell(cell);
        if key != self.result_key {
            self.result_key = key;
            self.record_target = None;
            self.race.forget_stored_lap_best();
        }
    }

    /// Judges a Detonator or Zone run's score for the end screen's record notice. Before
    /// `record_run` folds the run into the store.
    pub(crate) fn judge_score(
        &mut self,
        records: &mut crate::records::Store,
        key: &crate::records::Key,
        observation: &crate::records::Observation,
        keep: bool,
    ) {
        let score = match self.race.core.sim.detonator_score() {
            Some(score) => Some(u32::try_from(score).unwrap_or(0)),
            None => observation.zone.map(|zone| zone.score),
        };
        self.score_record = score.map(|score| records.judge_score(key, score, keep));
    }

    /// Reads the player's own outcome so far, straight off [`race::Race`]'s
    /// already-public state - never from inside a tick.
    ///
    /// The one place both capture sites (`Session::frame`'s finish-transition
    /// arm and `Session::escape`) build an
    /// [`crate::records::Observation`], so the field list only has to
    /// agree with `crate::records` in one place. See that module's own
    /// doc for why it takes primitives rather than a `&Race`.
    pub(crate) fn observation(&self) -> crate::records::Observation {
        let standing = self.race.core.player_standing();
        // A destroyed craft's race is over but has no finish, no time and no lap to keep.
        let forfeited = self.race.core.result_forfeited();
        let finished = self.race.core.sim.finished() && !forfeited;
        // A scored race (an HD Eliminator) is placed on its points, the board's own order, which
        // the results table, the headline, the voice and the record all read.
        let place = self
            .race
            .core
            .results()
            .filter(|board| board.scored())
            .and_then(|board| board.row_of(self.race.core.player_slot()))
            .map_or_else(|| self.race.core.player_place(), |row| row.place);
        // A 2048 event places a wreck behind the survivors, and pays its place award for it.
        let place = if forfeited && self.campaign_2048_event.is_some() {
            self.race.core.wrecked_place()
        } else {
            place
        };
        crate::records::Observation {
            finished,
            place: Some(place),
            laps_completed: crate::records::laps_completed(
                standing.lap,
                finished,
                self.race.core.sim.world.laps_target(),
            ),
            // The racing clock, so a finish time - and the medal and record
            // it feeds - excludes the start-line countdown.
            tick: oag_race::race_clock_ticks(
                standing
                    .finish_tick
                    .unwrap_or(self.race.core.sim.world.tick),
            ),
            best_lap_ticks: standing.best_lap_ticks.filter(|_| !forfeited),
            campaign_medal: self
                .campaign_medal(finished, standing.best_lap_ticks)
                .or_else(|| self.campaign_2048_medal()),
            campaign_difficulty: self
                .run
                .campaign_difficulty
                .map(crate::unlock::to_record_difficulty),
            zone: crate::race_capture::describe::zone_run(&self.race),
        }
    }

    /// [`Self::campaign_medal`]'s own counterpart for
    /// [`Self::campaign_2048_event`] - Wipeout 2048's own two-tier
    /// pass/elite law (`oag_2048::campaign::evaluate_tier`) rather than
    /// Pulse/HD's three-tier `Cell_EvaluateMedal`.
    ///
    /// **`Tier::Elite` maps to `Medal::Gold`, `Tier::Pass` to
    /// `Medal::Bronze` - chosen, not measured, no confidence score.** 2048's
    /// own objective law never authors a middle tier (measured - see
    /// `oag_2048::campaign::objective_type`'s own doc comment), so
    /// `Medal::Silver` is never produced by this function; floor maps to
    /// floor and top to top rather than squashing the two into adjacent
    /// rungs. See `docs/architecture/persistence.md`'s own 2048 paragraph.
    fn campaign_2048_medal(&self) -> Option<crate::records::Medal> {
        let progress = self.campaign_2048_event.as_ref()?;
        let objectives = progress.objectives.as_ref()?;
        let outcome = crate::endrace::touch::event_outcome(&self.race);
        match oag_2048::campaign::evaluate_tier(objectives, &outcome)? {
            oag_2048::campaign::Tier::Elite => Some(crate::records::Medal::Gold),
            oag_2048::campaign::Tier::Pass => Some(crate::records::Medal::Bronze),
        }
    }

    /// The medal this race earns against the run's campaign cell, or `None`
    /// with no cell in play.
    ///
    /// **The value evaluated per mode, and why two of the five gate on
    /// `finished`.** Confirmed against `Data\Plugins\grids\grid_00.xml`'s
    /// own authored targets, not merely inferred from the field list:
    ///
    /// - `Race` - the finishing place, only once `finished` - a running
    ///   position mid-race is not a result.
    /// - `Time Trial` - the finish tick, converted to centiseconds, only
    ///   once `finished`. Its own gold targets (`10000`/`11500` on two
    ///   `16_Track`/`18_Track` cells) sit in the 100-120 s range a **3-lap**
    ///   Venom race actually takes (`race-modes.md` measures one ending
    ///   "around tick 7,500", 125 s) - a *total* race time, not a lap.
    /// - `Speed Lap` - the best single lap, converted the same way,
    ///   whenever one exists, gated on nothing: the mode never finishes, so
    ///   the alternative (the tick at whatever moment the race was left) is
    ///   not "how fast", it is "how long the player happened to stay" -
    ///   confirmed the same way: a `03_Track` Speed Lap cell's gold is
    ///   `4000` (40 s) against `laps="7"`, a fifth of a 7-lap total at the
    ///   same pace and squarely one lap's own length.
    /// - `Zone` - the zone counter reached so far (`RaceState::zone`, which
    ///   counts *completed* 10-second steps - `advance_zone` increments it
    ///   only after each one finishes, so no off-by-one), gated on nothing:
    ///   it only ever grows, so a value read at any moment is a real
    ///   "zones survived", the same "never ends, escape leaves" shape Speed
    ///   Lap has. `grid0_4_2`'s own `20`/`17`/`15` targets are exactly the
    ///   [`oag_tables::race_campaign::Cell::evaluate_medal`] doc's own
    ///   worked example.
    /// - `Elimination` - the player's own kill count, gated on nothing, for
    ///   the same "only ever grows" reason as `Zone`.
    ///
    /// - `Tournament` - [`Self::tournament_final_rank`], which is `Some`
    ///   only on the cell's own last leg, once that leg has finished -
    ///   exactly `tournament.md`'s "the medal-eligible value is the final
    ///   standings rank... only on the tournament's last leg" law. `None` on
    ///   every earlier leg, which this method reads as "no medal yet" the
    ///   same way an unfinished `Race` does.
    /// - `Head2Head` - the finishing place, exactly like `Race`, gated on
    ///   `finished` the same way. Confirmed by the census, not merely
    ///   inferred from the shared value shape: all 23 authored cells carry
    ///   `Gold Target="1"`/`Silver Target="0"`/`Bronze Target="0"` - win or
    ///   nothing - and `evaluate_medal`'s own three-way compare against a
    ///   finishing position (always `>= 1`) can never satisfy a `0` target
    ///   by accident. See `docs/ghidra/functions/psp-pulse-usa/head2head.md`.
    ///
    /// `Detonator` - the cannon's score (`detonator_score`), once the race is finished, compared
    /// `>=` against the cell's targets (a counting mode; the title's `counting_modes`).
    ///
    /// Everything else - `Custom Grid`, `AI Race`, `NitroBattle` - is `None`:
    /// the run's campaign cell never carries one of those, since
    /// `crate::campaign::race_mode_for_cell` refuses to map them onto a
    /// launch in the first place.
    fn campaign_medal(
        &self,
        finished: bool,
        best_lap_ticks: Option<u32>,
    ) -> Option<crate::records::Medal> {
        let tier = self.campaign_tier(finished, best_lap_ticks)?;
        Some(crate::unlock::to_records_medal(
            self.campaign_tiers().class(tier),
        ))
    }

    /// The medal tiers this race's campaign awards: a mod campaign's own list, else the title's.
    pub(crate) fn campaign_tiers(&self) -> &oag_tables::race_campaign::MedalTiers {
        self.run.campaign_custom.as_ref().map_or(
            oag_tables::race_campaign::MedalTiers::standard(),
            |launch| &launch.tiers,
        )
    }

    /// The name of the tier this race has earned on its campaign cell, as the campaign's own
    /// list calls it; recorded under a mod campaign's title by
    /// `Launch::record_result`.
    pub(crate) fn campaign_tier_name(&self) -> Option<String> {
        let standing = self.race.core.player_standing();
        let tier = self.campaign_tier(self.race.core.sim.finished(), standing.best_lap_ticks)?;
        Some(self.campaign_tiers().get(tier)?.name.clone())
    }

    /// The tier this race earns against the run's campaign cell: [`Self::campaign_medal`]'s law,
    /// as a position in [`Self::campaign_tiers`].
    fn campaign_tier(
        &self,
        finished: bool,
        best_lap_ticks: Option<u32>,
    ) -> Option<oag_tables::race_campaign::Medal> {
        use oag_tables::race_campaign::Mode as CampaignMode;
        let cell = self.run.campaign_cell.as_ref()?;
        if self.race.core.result_forfeited() {
            return None;
        }
        let value = match cell.mode {
            CampaignMode::Race | CampaignMode::Head2Head if finished => {
                Some(i64::from(self.race.core.player_place()))
            }
            CampaignMode::TimeTrial if finished => {
                let tick = self
                    .race
                    .core
                    .player_standing()
                    .finish_tick
                    .unwrap_or(self.race.core.sim.world.tick);
                Some(ticks_to_centiseconds(oag_race::race_clock_ticks(tick)))
            }
            CampaignMode::Race | CampaignMode::Head2Head | CampaignMode::TimeTrial => None,
            CampaignMode::SpeedLap => {
                best_lap_ticks.map(|ticks| ticks_to_centiseconds(u64::from(ticks)))
            }
            CampaignMode::Zone => crate::medal_watch::live_value(&cell.mode, &self.race),
            // Kills on a title that flips Elimination, the place on the end-of-race board
            // elsewhere (HD, Omega): `crate::medal_watch::elimination_value`.
            CampaignMode::Elimination => crate::medal_watch::elimination_value(
                self.title.campaign.counting_modes,
                self.run.campaign_custom.is_some(),
                finished,
                self.race.core.eliminator_count(),
                self.race.core.eliminator_place(),
            ),
            CampaignMode::Tournament => self.tournament_final_rank.map(i64::from),
            // A Detonator cell's medal is the cannon's score
            // (`crate::medal_watch::detonator_value`).
            CampaignMode::Other(ref name) if name == crate::campaign::DETONATOR_CELL_MODE => {
                crate::medal_watch::detonator_value(finished, self.race.core.sim.detonator_score())
            }
            // A Zone Battle cell's medal is the place on the standings, compared as an
            // Elimination cell's (`docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`, 70).
            CampaignMode::Other(ref name) if name == crate::campaign::ZONE_BATTLE_CELL_MODE => {
                finished.then(|| i64::from(self.race.core.player_place()))
            }
            CampaignMode::CustomGrid | CampaignMode::AiRace | CampaignMode::Other(_) => None,
        }?;
        // Evaluated against whichever rung the cell was actually launched
        // at (`Session::launch_campaign_cell`'s own doc), falling back to
        // `Medium` - the same rung `Cell::evaluate_medal` itself always
        // used - for the cells the run's rung is `None` on:
        // Pulse, and any flat-schema HD cell, both of which
        // `Cell::targets_for_difficulty` already answers identically for
        // every rung.
        let difficulty = self
            .run
            .campaign_difficulty
            .unwrap_or(oag_tables::race_campaign::Difficulty::Medium);
        match &self.run.campaign_custom {
            Some(launch) => launch.tier_targets.evaluate(&cell.mode, value, difficulty),
            None => cell.evaluate_medal_for_difficulty(
                value,
                difficulty,
                self.title.campaign.counting_modes,
            ),
        }
    }

    /// Draws the HUD, or the results table once the race has one.
    ///
    /// **Separate from [`RaceStage::render`], and drawn into a different target
    /// than the scene.** It used to go over the scene inside the offscreen
    /// target, which meant it was rasterised at the render scale and then
    /// resampled - and, with `[graphics] upscaler` set, sharpened by FSR 1 as
    /// though a coverage-atlas glyph were scene content. It now composites into
    /// the presentation target after the resolve, so it is drawn in the pixels
    /// the player has whatever the render scale is, and no upscaler ever sees
    /// it. See
    /// [ADR-0036](../../../docs/architecture/adr/0036-ui-composites-at-presentation-resolution.md);
    /// `viewport` is the aspect rectangle on the surface, not the offscreen
    /// extent.
    ///
    /// **The HUD goes when the race does.** Once the flag is out the speed bar,
    /// the lap counter and the clock are all reporting a simulation nobody is
    /// stepping any more, and the original hides the HUD at its own race end
    /// too - see the `_BLOWUP` note in `race::tick`.
    ///
    /// `target_size` is `view`'s own full pixel dimensions - **not** derived
    /// from `gpu.output.config` here, because it used to be and that is exactly what
    /// broke: the ordinary per-frame call draws into `Framebuffer::output`,
    /// which does track the surface, but [`RaceStage::warm_up`] draws this
    /// same pass into the scene's own (possibly letterboxed, smaller) target
    /// instead - see its own doc. `Countdown::draw` builds its private depth
    /// attachment from this value and has to match `view`'s real size or the
    /// pass is a validation error, so each caller passes the size of the
    /// texture it actually handed in as `view` rather than one this function
    /// would have to guess at.
    pub(crate) fn draw_hud(
        &mut self,
        gpu: &impl GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
    ) {
        oag_gpu::skip::arm_writes(gpu.device());
        if oag_gpu::skip::skipped("hud") {
            return;
        }
        if self.draw_end_screens(gpu, encoder, view, viewport, target_size) {
            return;
        }
        self.draw_track_panel(
            gpu,
            encoder,
            view,
            viewport,
            self.race.views_drawn(),
            self.race.cut(),
        );
        self.draw_window_hud(gpu, encoder, view, viewport, target_size, 0);
    }

    /// The attract demo's screen over `view`, `seconds` into the demo. Nothing off a demo, in a
    /// wallpaper (which has no one to tell to press a button) or with no screen to draw.
    pub(crate) fn draw_demo_screen(
        &mut self,
        gpu: &impl GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
    ) {
        let Some(run) = self.demo.as_ref().filter(|run| !run.wallpaper()) else {
            return;
        };
        let seconds = run.ticks() as f32 / 60.0;
        if let Some(screen) = &mut self.demo_overlay {
            screen.draw(gpu.device(), gpu.queue(), encoder, view, seconds, viewport);
        }
    }

    /// The race's HUD alone over `view`: photo mode with its HUD row on, and a parked race under
    /// the pause screen's tint. No end screens and no track panel, which are not part of the view.
    pub(crate) fn draw_view_hud(
        &mut self,
        gpu: &impl GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
    ) {
        self.draw_window_hud(gpu, encoder, view, viewport, target_size, 0);
    }

    /// What the race shows once it is over, over `view`, and whether it drew anything: the
    /// disc's own EndRace screens when this title carries `EndRace_Definition.xml` and it read
    /// (see `RaceStage::endrace`'s own doc), else the built-in results table. `false` while the
    /// race runs, where the caller draws the panel and the HUD instead. **Every window of a
    /// multi-window race calls this** and draws the one shared flow at its own size and aspect
    /// (`viewport` is the window's aspect rectangle); the flow is one state, so a press in any
    /// window moves the one menu. **Chosen, not measured.**
    pub(crate) fn draw_end_screens(
        &mut self,
        gpu: &impl GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
    ) -> bool {
        let Some(scoreboard) = self.scoreboard.as_mut() else {
            return false;
        };
        if let Some(done) = self.benchmark.as_ref().and_then(|live| live.done.as_ref()) {
            let say =
                |id: &str, english: &str| done.strings.get_or_fallback(id, english).to_string();
            let list = crate::benchmark::screen::draw_list(
                &done.report,
                scoreboard.face(),
                done.focus,
                done.saved.as_deref(),
                &say,
                done.view,
            );
            scoreboard.draw_list(gpu.device(), gpu.queue(), encoder, view, &list, viewport);
            return true;
        }
        let past_the_end = self.watching && !self.race.core.sim.finished();
        if let Some(endrace) = self.endrace.as_mut().filter(|_| !past_the_end) {
            endrace.draw(
                gpu.device(),
                gpu.queue(),
                encoder,
                view,
                viewport,
                target_size,
            );
            return true;
        }
        let Some(board) = self.race.core.results() else {
            return false;
        };
        scoreboard.draw(
            gpu.device(),
            gpu.queue(),
            encoder,
            view,
            board,
            self.personal_best.as_ref(),
            viewport,
        );
        true
    }

    /// The track panel over `view`, laid out against the first of `count` views cut `cut` in
    /// `viewport`: the circuit's name and blurb while the flyby plays, then fading behind the
    /// chase view. Nothing when there is no panel to draw or it is not on screen.
    pub(crate) fn draw_track_panel(
        &mut self,
        gpu: &impl GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        count: usize,
        cut: oag_render::viewport::Cut,
    ) {
        if let (Some(panel), Some(progress)) =
            (&mut self.track_panel, self.race.track_panel_progress())
        {
            panel.draw(
                gpu.device(),
                gpu.queue(),
                encoder,
                view,
                progress,
                crate::hud_views::panel_viewport(count, cut, viewport),
            );
        }
    }

    /// The track panel on window `window` of a multi-window race, past window 1 (which
    /// [`Self::draw_hud`] draws): laid out for that window's own views, so it fits that window's
    /// size and aspect. A window with no seat to show draws none.
    pub(crate) fn draw_window_track_panel(
        &mut self,
        gpu: &impl GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        window: usize,
    ) {
        let count = self.race.window_drawn(window).len();
        if count == 0 {
            return;
        }
        let cut = self.race.window_cut(window);
        self.draw_track_panel(gpu, encoder, view, viewport, count, cut);
    }

    /// The race HUD of window `window` over `view`, and the start-line countdown: everything
    /// [`Self::draw_hud`] draws while the race runs, for the seats a window shows. A multi-window
    /// race's further windows call this beside [`Self::draw_window_track_panel`], after
    /// [`Self::draw_end_screens`] has said the race is still running. `window` is not read when
    /// the race is not windowed.
    pub(crate) fn draw_window_hud(
        &mut self,
        gpu: &impl GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        window: usize,
    ) {
        if let Some(hud) = &mut self.hud
            && let Some(scene) = self.scene.as_deref()
            && self.race.hud_shown()
        {
            // A title with no countdown art says a resume's count in its own HUD
            // face (`oag_title::hud::ResumeCountdown::Text`), and a start with no
            // gantry shows its word (`oag_hud::start_countdown`), both inside the HUD's
            // own frame so they are not overwritten by it.
            let start = oag_hud::start_countdown::shown(
                hud.start_countdown(),
                self.race.core.sim.world.tick,
                self.race.clock_seconds(),
                scene.draws_gantry(),
            )
            .unwrap_or_default();
            let word = self
                .resume_art
                .filter(|_| hud.resume_countdown() == oag_title::hud::ResumeCountdown::Text)
                .map(|seconds| {
                    crate::hud_views::HudCount::Resume(
                        crate::pause::Count::at(seconds).text(&self.count_go),
                    )
                })
                .or_else(|| start.word.map(crate::hud_views::HudCount::Start));
            // The start's models go **under** the HUD: their `<Mode3D>` block is
            // `FirstPass`, drawn before the HUD's own text.
            let rects = crate::hud_countdown::view_rects(&self.race, window, viewport);
            let mut start_drawn = false;
            if self.resume_art.is_none()
                && let Some(models) = &mut self.countdown
            {
                for &rect in &rects {
                    start_drawn |= models.draw(
                        (gpu.device(), gpu.queue()),
                        encoder,
                        crate::hud_countdown::Surface {
                            view,
                            viewport: rect,
                            target_size,
                        },
                        &start,
                        rects.len() > 1,
                    );
                }
            }
            crate::hud_views::draw(
                hud,
                gpu.device(),
                gpu.queue(),
                encoder,
                view,
                &self.race,
                scene,
                window,
                self.run.campaign_cell.as_ref(),
                self.record_target.as_ref(),
                word,
                viewport,
            );
            // **A resume countdown draws the same art on its own clock,
            // wherever on the track the race was paused**, over the HUD, one picture
            // per view of a split, centred as it would be alone (chosen: a split's
            // seam is no place for a digit). In a multi-window race a window's views
            // are its own, so a window of one seat draws one over the whole of it.
            let anchor = (self.resume_art.is_some() && rects.len() > 1).then(|| {
                oag_hud::start_countdown::place::Anchor {
                    across: 0.5,
                    down: crate::pause::anchor_y(rects.len()),
                }
            });
            // The HUD's models: Detonator's medal (the best the score has reached) and Zone
            // Battle's bar effects, each in its widget's rectangle, where the HUD's safe area
            // puts it. One view only: a split screen runs neither mode.
            if let Some(medals) = &mut self.medals {
                let shown = self.race.hud_models_shown();
                let lean = self.race.steer_lean_follower();
                medals.draw(
                    gpu.device(),
                    gpu.queue(),
                    encoder,
                    view,
                    &shown,
                    hud.space(),
                    &|rect| hud.place_rect(rect, lean),
                    viewport,
                    target_size,
                );
            }
            self.count_shown = hud
                .count_drawn()
                .map(str::to_string)
                .or_else(|| start_drawn.then(|| "art".to_string()));
            // A resume draws the digits alone.
            if let Some(seconds) = self.resume_art
                && let Some(models) = &mut self.countdown
                && let Some(digits) = &mut models.digits
            {
                for rect in rects {
                    digits.draw(
                        (gpu.device(), gpu.queue()),
                        encoder,
                        crate::hud_countdown::Surface {
                            view,
                            viewport: rect,
                            target_size,
                        },
                        crate::hud_countdown::Pose {
                            seconds,
                            tint: None,
                            advance: 0.0,
                            anchor,
                        },
                    );
                    self.count_shown = Some("art".to_string());
                }
            }
        }
    }

    /// Forces the driver to actually compile every pipeline this scene
    /// reaches, before anyone is shown a frame that needs one.
    ///
    /// **Building a `wgpu::RenderPipeline` object is not the same as the
    /// backend having compiled it.** Several drivers defer that to the first
    /// real draw call that uses it, and building the scene eagerly - see
    /// `Session::advance_race_build` - does not touch that: it moves the CPU
    /// side of the build off the loading screen's fade, but the compile still
    /// waits for the first frame `Stage::Race` actually draws, wherever that
    /// lands. Measured at up to three seconds of a held, black frame - the
    /// loading screen's own last one, at zero opacity - between the hand-off
    /// and the first thing presented.
    ///
    /// So this draws the grid pose once, into `target`, and blocks until the
    /// GPU has actually finished it - `queue.submit` alone only queues the
    /// work, and returning before it lands would just move the stall back to
    /// whichever frame the driver gets around to it on. `target` is
    /// deliberately the caller's own framebuffer rather than a fresh scratch
    /// texture: it is the exact size and format the real first frame draws
    /// into, so the exact pipeline variants get warmed, and it is safe to
    /// overwrite because nothing is reading it: since
    /// [ADR-0038](../../../docs/architecture/adr/0038-a-stage-with-no-scene-draws-at-presentation-resolution.md)
    /// the loading screen does not draw into the scene target at all - it goes
    /// straight to the presentation target - so this target sits idle from the
    /// moment a race is being built until the first frame that draws one.
    ///
    pub(crate) fn warm_up(&mut self, gpu: &impl GpuContext, frame: WarmUp<'_>) {
        let WarmUp {
            target,
            target_size,
            viewport,
            squeeze,
            fov,
            cull,
            pvs_cull,
            anim_seconds,
        } = frame;
        if let Some(scene) = &self.scene {
            scene.set_squeeze(squeeze);
        }
        let mut encoder = gpu
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("race warmup"),
            });
        self.render(
            oag_raceplay::Encoding {
                gpu: oag_raceplay::Gpu {
                    device: gpu.device(),
                    queue: gpu.queue(),
                    view: target,
                },
                encoder: &mut encoder,
            },
            // The tick exactly: a warmup draws the grid pose once, to pay the
            // pipeline compiles, and there is no previous tick to blend from.
            1.0,
            viewport,
            oag_raceplay::ViewSettings {
                fov,
                cull,
                pvs_cull,
                anim_seconds,
                // **On, unlike the blur beside it**, and for the reason that
                // decides every entry in this list: a warmup exists to pay the
                // pipeline compiles, and the blob tier has a pipeline of its own.
                // It costs one quad per craft on a frame that is discarded.
                shadows: display::Shadows::Blob,
                // Off for the same reason, and one more: jitter is a matrix, not a
                // pipeline variant, so there is nothing here for it to warm. It
                // still costs this frame a phase - `Scene::frame_index` advances on
                // every render - so with jitter on, the first frame a player sees is
                // phase one rather than phase zero. Deterministic, and noted in
                // ADR-0039 so a shifted capture is not a mystery.
                camera_jitter: None,
                // Empty: this frame is discarded, and the Zone visualiser
                // pipeline variant it would warm is the same one every other
                // Zone draw uses regardless of what the lookup holds.
                zone_spectrum: &[],
                portal: None,
            },
            oag_raceplay::WindowEffects {
                // Off: a warmup draws one frame of the grid pose, so there is no
                // previous camera and nothing the blur pipelines add to warm -
                // they are fullscreen passes with no per-scene variants.
                motion_blur: display::MotionBlur::Off,
                // Untimed: a warmup frame is the pipeline compiles this call
                // exists to pay, so its cost is the one measurement that would
                // mislead a controller most. All three pairs, and the blur chain
                // would encode nothing here anyway at `MotionBlur::Off`.
                ..Default::default()
            },
            // A warmup compiles pipelines, which stereo shares with mono.
            None,
        );
        // The HUD's own pipelines still need warming, and still into `target`
        // even though the real frame now draws them into the presentation
        // target instead. What a driver defers is a compile, and a pipeline is
        // keyed on its format - which is the same for both targets - not on
        // the size of the attachment it is first used against. `target_size`
        // still has to be `target`'s own size and not the presentation
        // target's, though: it is what the countdown's own depth attachment
        // is built from, and that one *is* sized against the attachment
        // rather than only its format. See [`WarmUp::target_size`].
        self.draw_hud(gpu, &mut encoder, target, viewport, target_size);
        gpu.queue().submit(Some(encoder.finish()));
        // WebGPU cannot block on a submit (`PollType::Wait` is always `CantWait` there), so the
        // browser's driver compiles in the background as it always did.
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(e) = gpu.device().poll(wgpu::PollType::wait_indefinitely()) {
            // Not fatal: the worst outcome is the compile this call exists to
            // avoid happening on the first real frame instead, exactly as it
            // did before this existed.
            log::warn!("could not wait for the race scene's warmup submit: {e}");
        }
    }
}
