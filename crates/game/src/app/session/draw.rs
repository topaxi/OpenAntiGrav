//! The draw half of [`super::Session::frame`]: everything from acquiring the
//! surface texture to presenting it.
//!
//! `frame.rs`'s own module doc names "the fixed timestep, the stage update,
//! and the draw" as three things; this is the third.
//!
//! Three values cross the cut: `now` and `frame_seconds`, `frame()`'s own
//! readings of the wall clock and the timestep, and `drs_limits`, moved down
//! bodily with its one caller. Everything else either lives only on this
//! side or is cheap and read-only enough to recompute
//! (`Session::loading_progress`) rather than thread through as a parameter.

use anyhow::Result;
use log::debug;

use crate::movie;
use oag_raceplay::pilots;

use oag_present::drs;

use oag_present::perf;

use oag_present::upscale;

use oag_display::display;

use crate::app::stage::Stage;
use crate::app::windows;

use super::{Session, timing};

impl Session {
    /// Says, once per name, that the profile names a screen filter this
    /// machine does not have - a user file that was deleted, or a settings
    /// file carried from another machine. The frame draws unfiltered; the
    /// row keeps the name, so putting the file back is enough.
    fn note_missing_screen_filter(&mut self, id: &str) {
        if self.missing_screen_filter.as_deref() == Some(id) {
            return;
        }
        log::warn!(
            "screen filter {id:?} is not a built-in and not in the shaders directory; drawing unfiltered"
        );
        self.missing_screen_filter = Some(id.to_string());
    }

    /// What bounds the dynamic-resolution controller this frame.
    ///
    /// The floor is a [`display::Scale`] and so a percentage of the **aspect
    /// rectangle**, exactly as `render_scale` is - not a fraction of the
    /// allocation. Read the other way it would mean a different pixel count at
    /// every render scale, which is not what a row spelled `50` beside a row
    /// spelled `100` says.
    /// The step the glass and sea target is drawn at under `profile`: the player's fixed choice,
    /// or under `auto` the reflection rung's (`drs::reflection`). A photo's profile is
    /// `original`, so a shot draws the full target.
    pub(super) fn reflection_step(
        &self,
        profile: &crate::settings::RenderProfile,
    ) -> oag_display::display::ReflectionResolution {
        if profile.reflection_resolution.is_auto() {
            self.drs.reflection_step()
        } else {
            profile.reflection_resolution
        }
    }

    /// The step's name in a race whose circuit draws a glass or sea target, for the overlay and
    /// the frame log; `None` otherwise.
    pub(super) fn reflection_drawn_name(&self) -> Option<&'static str> {
        match self.stack.top() {
            Stage::Race(race)
                if race
                    .scene
                    .as_ref()
                    .is_some_and(|scene| scene.reflection_target_size().is_some()) =>
            {
                Some(self.reflection_step(&self.render_profile()).name())
            }
            _ => None,
        }
    }

    fn drs_limits(&self) -> drs::Limits {
        let surface = self.gpu.output.size();
        // A multi-window race shares one scene allocation, the largest any window wants, so
        // window 1's ceiling is its own target rather than that allocation.
        let ceiling = if self.windowed_race() {
            self.target_for(self.fullscreen(), surface)
        } else {
            self.framebuffer.allocation()
        };
        self.drs_limits_for(self.fullscreen(), surface, ceiling)
    }

    /// The bounds for a window of `surface` pixels, `fullscreen` or not, whose ceiling is `ceiling`: window 1's, or a
    /// further window's of a multi-window race (the one controller's scale is applied to each
    /// window's own ceiling).
    pub(super) fn drs_limits_for(
        &self,
        fullscreen: bool,
        surface: (u32, u32),
        ceiling: (u32, u32),
    ) -> drs::Limits {
        let rect = crate::app::window::scene_rect_of(&self.settings.display, fullscreen, surface);
        // Off the **render profile**, like the ceiling it pairs with: a target
        // Pulse holds comfortably is not one HD/Fury holds, which is the whole
        // reason those rows are per title.
        let profile = self.render_profile();
        // The blur rung's ceiling is the player's gather resolution, and
        // there is nothing to shed with the blur off (ADR-0075).
        let blur = (profile.motion_blur != display::MotionBlur::Off)
            .then_some(profile.motion_blur_resolution);
        if profile.target_fps.is_original() {
            return timing::original_limits(self.title_raced(), ceiling, self.held_hz())
                .with_blur(blur);
        }
        let floor = crate::settings::web::render_target(
            rect,
            profile.minimum_resolution,
            self.gpu.device.limits().max_texture_dimension_2d,
        );
        drs::Limits::new(
            ceiling,
            floor,
            // Held under the limiter and under the output: aiming above a rate
            // the loop is not allowed to produce, or the display cannot show,
            // would drop the resolution permanently to buy frames that are
            // never presented. The menu warns about the limiter pairing; this
            // is what stops either costing anything.
            oag_present::refresh::held_target(
                profile.target_fps.resolve(self.display.hz()),
                self.limiter_hz(),
                &self.display,
            ),
        )
        .with_blur(blur)
    }

    /// Draws whatever stage is on screen into the image [`Session::frame`]
    /// acquired before its ticks ([`crate::app::gpu::Gpu::acquire`]), and presents.
    ///
    /// Returns whether it got that far. No image - a surface that was
    /// `Outdated`, `Lost` or otherwise unavailable at the acquire, or a
    /// reconfigure since that let it go - abandons the frame, which is a
    /// frame nothing measured, and the caller's cue not to record one either.
    /// `acquire_wait` is how long that acquire blocked, the first half of the
    /// `PRESENT` row. Without that, `Session::cpu_cost` would carry frames
    /// `Session::present_cost` does not and the `CPU` row - the difference
    /// between their two means - would be a subtraction across two different
    /// populations of frames after every window resize.
    ///
    /// `now` and `frame_seconds` are [`Session::frame`]'s own readings, taken
    /// once at the top of the fixed timestep rather than re-read here: `now`
    /// feeds the memory probe's own timeline, and `frame_seconds` is `None`
    /// on a frame that carried a load, which is not a frame time - see
    /// [`Session::read_timing_and_feed_drs`].
    pub(super) fn draw(
        &mut self,
        now: web_time::Instant,
        frame_seconds: Option<f32>,
        acquire_wait: f32,
    ) -> Result<bool> {
        let Some(frame) = self.gpu.output.take_acquired() else {
            return Ok(false);
        };
        // Recomputed rather than threaded through from `Session::frame`:
        // `loading_progress` is a plain read of settled state, nothing
        // between the two call sites changes its answer, and passing it
        // instead would be a parameter earning its keep only on the one
        // stage (`Stage::Loading`) that reads it.
        let (phase, progress) = self.loading_progress();
        // Only the frames that got an image are measured: the early return
        // above comes before this, and a frame that never drew is not a frame
        // time on any of these meters. The acquire's own wait is the first of
        // the two swapchain calls that are allowed to block, and the reason
        // `PRESENT` is a row of its own: with `Vsync::On` it is where the wait
        // for the refresh lands, and a loop waiting there looks exactly like a
        // loop doing too much work in the frame time alone. See `perf::CpuCost`.
        let mut present_seconds = acquire_wait;
        let view = frame
            .texture()
            .create_view(&wgpu::TextureViewDescriptor::default());
        // The scene may close this encoder part-way, its first passes finished on another
        // thread while the rest records (`oag_gpu::split_finish`); `frame_work` submits it all.
        let frame_work = oag_gpu::split_finish::Frame::begin();
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        // Where the game goes on the surface, and how many pixels it is drawn
        // with. One rectangle for every stage, so a change moves the whole game
        // rather than only what happens to be on screen.
        let rect = display::viewport(self.gpu.output.size(), self.aspect());
        let pose_view = self.pose_view_shown();
        let viewer_hud_off = self.race_hud_hidden();
        // The presentation target follows the *surface*, not the render scale -
        // it is where the resolved frame and the UI meet, so it is sized in the
        // pixels a player actually has. Cheap when nothing moved; a window
        // resize is the only thing that reallocates it.
        self.framebuffer
            .resize_output(&self.gpu.device, self.gpu.output.size());
        let scene_rect = self.scene_rect(self.gpu.output.size());
        let own_wanted = crate::settings::web::render_target(
            scene_rect,
            self.render_scale_for(scene_rect),
            self.gpu.device.limits().max_texture_dimension_2d,
        );
        // **A multi-window race shares one scene allocation** (the scene's depth and
        // multisample attachments are one size, and a pass wants its attachments equal),
        // the largest any window wants; each window draws into its own extent of it.
        let windowed = self.windowed_race();
        let wanted = if windowed {
            windows::shared_allocation(own_wanted, self.screen_targets())
        } else {
            own_wanted
        };
        if self.framebuffer.resize(&self.gpu.device, wanted) {
            log::debug!(
                "render target {}x{} for a {}x{} surface",
                wanted.0,
                wanted.1,
                self.gpu.output.size().0,
                self.gpu.output.size().1
            );
            // A depth attachment whose size does not match the colour one is a
            // validation error, so the race's has to follow - and now that is
            // true of a scene sitting in `LoadingStage::built_race` as well:
            // `Session::advance_race_build` builds it against this size while
            // the loading screen is still up, and it can wait out a whole fade
            // there before `finish_loading` ever swaps it in. A resize that
            // lands during that wait has to reach it in place, or the swap
            // hands over a scene sized for a framebuffer that no longer exists.
            match self.stack.top_mut() {
                Stage::Race(stage) => {
                    if let Some(scene) = stage.scene.as_mut() {
                        scene.resize(
                            &self.gpu.device,
                            self.gpu.output.config.format,
                            self.framebuffer.allocation(),
                        );
                    }
                }
                Stage::Loading(stage) => {
                    if let Some(Ok(built)) = stage.built_race.as_mut()
                        && let Some(scene) = built.scene.as_mut()
                    {
                        scene.resize(
                            &self.gpu.device,
                            self.gpu.output.config.format,
                            self.framebuffer.allocation(),
                        );
                    }
                }
                _ => {}
            }
            // A race under the stack's top (paused under the menus, or finished
            // under a replay watch) is not reached by the match above, and what
            // is over it is free to change window mode, size or render scale.
            // Same validation-error reasoning as the two arms above: its
            // depth attachment has to track the framebuffer too, or the resize
            // that greeted the menus leaves `resume_race`'s scene sized for a
            // framebuffer that no longer exists.
            for scene in self
                .stack
                .races_under_top_mut()
                .filter_map(|stage| stage.scene.as_mut())
            {
                scene.resize(
                    &self.gpu.device,
                    self.gpu.output.config.format,
                    self.framebuffer.allocation(),
                );
            }
        }

        // **The controller's own rectangle, re-applied every frame and not
        // only when it moves.** `Framebuffer::resize` above resets the extent
        // to the allocation whenever it reallocates, so a scale applied once
        // would silently return to full size on the next window resize - and
        // it has to land *after* that block and *before* `extent()` is read
        // below, or the projection and ADR-0039's jitter follow a stale
        // rectangle. Both failure modes are silent.
        //
        // Off, and on every capture path, `drs::Controller::extent` is the
        // allocation and this is inert.
        let drs_limits = self.drs_limits();
        // A multi-window race runs the one controller on the cost summed over its windows
        // (`Session::feed_windows`) and applies its scale to each window's own ceiling, while
        // every window holds one seat; with a window of several seats (a split, whose views are
        // not timed) the scale holds at the ceiling, as a split screen's does.
        // Photo mode draws at the configured render size, not the dynamic resolution's: a shot is
        // the picture at its best, and the race is not being timed while it stands still.
        let held_full = self.photo.is_some();
        let (extent, squeeze) = if (windowed && !self.drs_runs()) || held_full {
            (own_wanted, 1.0)
        } else {
            let extent = self.drs.extent(drs_limits);
            (extent, drs_limits.squeeze(extent))
        };
        self.framebuffer.set_extent(extent);
        // The controller's second output, the blur's gather resolution
        // (ADR-0075), re-derived every frame the same way and held to the
        // player's own wherever the extent is held.
        let blur_resolution = if (windowed && !self.drs_runs()) || held_full {
            self.render_profile().motion_blur_resolution
        } else {
            self.drs.blur_resolution(drs_limits)
        };
        let bloom = self.render_profile().bloom;
        let glow_offset = self.render_profile().glow_offset;

        // **Two targets, and which one a stage draws into is whether it has a
        // scene**, per [ADR-0038](../../../../../docs/architecture/adr/0038-a-stage-with-no-scene-draws-at-presentation-resolution.md).
        //
        // A race draws into the *scene* target, at the render scale, and fills
        // it - the target is the game's rectangle, and the bars are the surface
        // the blit does not cover.
        //
        // Every other stage is UI all the way down: the launcher, the loading
        // screen, the front end and the menus draw into the *presentation*
        // target instead, at the aspect rectangle, and `resolve_scene` is
        // skipped for them entirely. `Renderer::render` clears, so that clear
        // draws the bars exactly where the blit's own would have. Their
        // backdrop movie comes along at presentation size, which is one
        // resample rather than two.
        // **The extent, not the allocation** - `inside` is a viewport, and
        // since [ADR-0037](../../../../../docs/architecture/adr/0037-dynamic-resolution-varies-a-viewport-not-an-allocation.md)
        // the scene texture can be larger than the rectangle drawn into it.
        // Everything that normalises against this inherits the extent for
        // free, the camera jitter of ADR-0039 included.
        // A photo mode shot of several frames stands the race at its next frame and says how far
        // between ticks to draw it (`session::photo_rewind`).
        let job_alpha = self.photo_job_prepare();
        let photo_job = self.photo_hides_hud();
        let size = self.framebuffer.extent();
        let inside = (0.0, 0.0, size.0 as f32, size.1 as f32);
        let scene_target = self.framebuffer.view();
        let ui_target = self.framebuffer.output();
        // Whether this frame has anything for the upscaler to carry. Read
        // before the match, which borrows `self.stack` mutably.
        //
        // **A parked race counts too.** `ActivityStack::paused_race` renders into
        // `scene_target` from inside the `Stage::Menu` arm below, exactly as
        // `Stage::Race` does directly - so there is a scene for `resolve_scene`
        // to carry into the presentation target whenever one is parked, and
        // ADR-0038 ("a stage with no scene draws at presentation resolution")
        // does not apply: the menus over a parked race are a stage *with* one.
        let has_scene = matches!(self.stack.top(), Stage::Race(_))
            || (self.stack.menus().is_some() && self.stack.paused_race().is_some());
        // Claim a timestamp pair for the scene pass, on the frames that have
        // one. Here rather than inside the match for the same reason
        // `pvs_culling` is read here: the match borrows `self.stack`. Paired
        // with exactly one `resolve` below, which is why the claim is gated on
        // the same `has_scene` the pass itself is.
        if has_scene && let Some(timer) = self.pass_timer.as_mut() {
            timer.begin(self.frame_index);
        }
        // And one for the motion-blur chain, on the same terms. **Claimed
        // before it is known whether the chain will encode anything**, because
        // the claim has to precede the pass and only `MotionBlur::render`
        // knows whether its scratch targets are built yet - `stats.blur_encoded`
        // is the answer, and the `abandon` below is what a `false` costs.
        if has_scene && let Some(timer) = self.blur_timer.as_mut() {
            timer.begin(self.frame_index);
        }
        // And one for the HD/Fury bloom chain, on the same terms as the blur
        // claim above. **Claimed before it is known whether this scene even
        // has one**: `race::scene::frame::Scene::hd` is `None` on Pulse,
        // Pure and any HD circuit with no `HDR and Bloom` block, and there is
        // no cheap way to ask that here, above the match that borrows
        // `self.stack`. `stats.hd_bloom_encoded` is the answer and the
        // `abandon` below is what a `false` costs - see `SceneStats::hd_bloom_encoded`.
        if has_scene && let Some(timer) = self.hd_bloom_timer.as_mut() {
            timer.begin(self.frame_index);
        }
        // And the ring that times every labelled pass of the frame (`oag_gpu::timing::stamp`),
        // armed for this thread until `resolve` or `abandon` below. **Not with further windows
        // open**: their passes are recorded into encoders this one is not submitted after, so
        // a pair resolved here could be read before its pass has run.
        if self.screens.is_empty() {
            if let Some(timer) = self.pass_stamps.as_mut() {
                timer.begin(self.frame_index);
            }
        } else {
            // No claim, so no readings: what was last measured must not linger in the rows
            // and in `OTHER`.
            self.pass_costs.stalled(self.frame_index);
        }
        // Read before the match, which borrows `self.stack` mutably.
        let pvs_culling = self.pvs_culling();
        // Read before `self.stack` is borrowed mutably below, for the same
        // reason `pvs_culling` is.
        let render_profile = self.governed_profile();
        let reflection_step = self.reflection_step(&render_profile);
        // Photo mode frames one still picture: the game's motion blur smears a frozen race
        // (the camera the player flies moves the velocity buffer), so the mode draws none
        // whatever the setting says, and leaving puts the player's setting back untouched.
        let motion_blur = if self.photo.is_some() {
            oag_display::display::MotionBlur::Off
        } else {
            render_profile.motion_blur
        };
        // Diagnostic only, and read before the match for the same reason
        // `pvs_culling` is: whether this is the frame `race_ready_at` is still
        // waiting on. Splits `Session::race_ready_at`'s single "since the scene
        // was ready" number into where inside this one frame it actually goes -
        // see the timers below and in `Session::finish_race_loading`.
        let timing_first_race_frame =
            self.race_ready_at.is_some() && matches!(self.stack.top(), Stage::Race(_));
        let resume_art = crate::pause::art_seconds(self.pause, self.go_at, self.wall);
        // Read before the match, which borrows `self.stack` mutably.
        let stepping = self.race_stepping();
        // The menus step on every tick too, and a `--drive` frame is exactly one of them: the
        // drive's picture is the step itself (`docs/rendering/between-ticks.md`, "The front end").
        let menu_alpha =
            if (self.dev.lockstep && self.dev.lockstep_fraction.is_none()) || self.dev.waiting {
                1.0
            } else {
                self.clock.interpolation_alpha()
            };
        self.phases.mark(super::phases::Phase::Setup);
        let (scene_stats, video_label) = match self.stack.top_mut() {
            Stage::Launcher(stage) => {
                stage.render(&self.gpu, &mut encoder, ui_target, rect);
                (None, None)
            }
            Stage::Loading(stage) => {
                stage.notice = self
                    .boot_notice
                    .as_ref()
                    .map(|notice| notice.draws(&stage.atlas))
                    .unwrap_or_default();
                stage.render(&self.gpu, &mut encoder, ui_target, rect, phase, &progress);
                (None, None)
            }
            Stage::Frontend(stage) => {
                // The same feed the menus will borrow, and it is alive from the
                // session opening rather than from the menus opening - so the
                // backdrop under `Show Logo` is the one already looping, not a
                // second decoder.
                stage.render(
                    &self.gpu,
                    &mut encoder,
                    ui_target,
                    rect,
                    self.framebuffer.output_size(),
                    self.backdrop.as_mut(),
                )?;
                (None, stage.video_label())
            }
            // The menu's own rows draw later, past the resolve below - see the
            // block that follows `draw_hud`. What happens here is only the
            // parked race's scene, when there is one, into `scene_target`:
            // the same call `Stage::Race` makes below, so the picture behind
            // the menus is the real thing rather than a stand-in for it.
            Stage::Menu(_) | Stage::Screen(_) => {
                let scene_blur = self.stack.menus().map_or(0.0, |menus| menus.scene_blur);
                let stats = self.stack.paused_race_mut().map(|parked| {
                    let spectrum = self.audio.output().spectrum().levels();
                    let zone_spectrum = self.zone_hold.advance(&spectrum).to_vec();
                    parked.race.set_model_detail(render_profile.model_detail);
                    parked
                        .race
                        .set_texture_detail(render_profile.texture_detail);
                    parked.race.set_trail_order(render_profile.trail_order);
                    parked.race.set_scenery_sort(render_profile.scenery_sort);
                    parked.race.set_trail_length(render_profile.trail_length);
                    parked.race.set_weather(render_profile.weather);
                    // The pause screen's GHOST list takes hold under the menus.
                    if let Some(shell) = &self.shell {
                        parked
                            .race
                            .set_ghost_visible(self.settings.display.ghost_ship_shown(shell.title));
                    }
                    if let Some(scene) = parked.scene.as_mut() {
                        scene.set_reflection_resolution(reflection_step);
                        scene.set_blur_resolution(blur_resolution);
                        scene.set_bloom(&self.gpu.device, bloom);
                        scene.set_glow_offset(glow_offset);
                        scene.set_scene_blur(scene_blur);
                        scene.set_squeeze(squeeze);
                        scene.set_band_levels(spectrum);
                        scene.set_music_level(self.audio.output().spectrum().total());
                    }
                    parked.render(
                        oag_raceplay::Encoding {
                            gpu: oag_raceplay::Gpu {
                                device: &self.gpu.device,
                                queue: &self.gpu.queue,
                                view: scene_target,
                            },
                            encoder: &mut encoder,
                        },
                        // The tick it was parked on, exactly: it is not
                        // stepping, so a blend would rock the still picture
                        // between its last two ticks.
                        1.0,
                        inside,
                        oag_raceplay::ViewSettings {
                            fov: self.settings.graphics.fov,
                            cull: self.settings.graphics.frustum_culling,
                            pvs_cull: pvs_culling,
                            anim_seconds: self.anim_seconds,
                            shadows: render_profile.shadows,
                            // No jitter: `temporal` below stays `None` for this
                            // stage, so there is no reconstruction pass to feed a
                            // phase to, and a frozen picture has no motion for one
                            // to reconstruct from anyway.
                            camera_jitter: None,
                            zone_spectrum: &zone_spectrum,
                            portal: None,
                        },
                        oag_raceplay::WindowEffects {
                            motion_blur,
                            timestamps: self
                                .pass_timer
                                .as_ref()
                                .and_then(oag_gpu::timing::PassTimer::writes),
                            blur_timestamps: self.blur_timer.as_ref().and_then(|timer| {
                                Some(oag_post::motion_blur::ChainTimestamps {
                                    begin: Some(timer.half_writes(oag_gpu::timing::Half::Begin)?),
                                    end: Some(timer.half_writes(oag_gpu::timing::Half::End)?),
                                })
                            }),
                            hd_bloom_timestamps: self.hd_bloom_timer.as_ref().and_then(|timer| {
                                Some(oag_post::hd_bloom::ChainTimestamps {
                                    begin: timer.half_writes(oag_gpu::timing::Half::Begin)?,
                                    end: timer.half_writes(oag_gpu::timing::Half::End)?,
                                })
                            }),
                            ..Default::default()
                        },
                    )
                });
                (
                    stats,
                    self.backdrop.as_ref().map(movie::Feed::decoder_label),
                )
            }
            Stage::Race(stage) => {
                let start = timing_first_race_frame.then(web_time::Instant::now);
                // The Zone visualiser's own input - see
                // `oag_audio::spectrum` and `race::scene::frame::Scene::render`'s
                // own doc comment on this parameter. Through the recovered
                // peak-hold on the way, which is the original's own
                // per-frame ballistics and belongs on this side of the seam
                // for the same reason its state does: it is one hold for the
                // frame, not one per drawable that reads it.
                stage.resume_art = resume_art;
                if resume_art.is_none() {
                    stage.count_go.clear();
                } else if stage.count_go.is_empty() {
                    stage.count_go = super::pause::say(
                        self.settings.language.as_deref(),
                        crate::pause::strings::GO,
                    );
                }
                let spectrum = self.audio.output().spectrum().levels();
                let zone_spectrum = self.zone_hold.advance(&spectrum).to_vec();
                // Every frame, so the MODEL DETAIL, TEXTURE DETAIL, TRAIL ORDER
                // and BLUR RESOLUTION rows apply live.
                stage.race.set_model_detail(render_profile.model_detail);
                stage.race.set_texture_detail(render_profile.texture_detail);
                stage.race.set_trail_order(render_profile.trail_order);
                stage.race.set_scenery_sort(render_profile.scenery_sort);
                stage.race.set_trail_length(render_profile.trail_length);
                stage.race.set_weather(render_profile.weather);
                // And the DYNAMIC HUD row, for the same reason.
                stage
                    .race
                    .set_dynamic_hud(self.settings.display.dynamic_hud);
                // And the GHOST SHIPS VISIBLE row; a demo never shows the player's ghost.
                if let Some(shell) = self.shell.as_ref().filter(|_| stage.demo.is_none()) {
                    stage
                        .race
                        .set_ghost_visible(self.settings.display.ghost_ship_shown(shell.title));
                    stage
                        .race
                        .set_player_tags(self.settings.display.multiplayer_tags_shown(shell.title));
                }
                if let Some(hud) = &mut stage.hud {
                    hud.set_dynamic_hud(
                        self.settings.display.dynamic_hud,
                        stage.race.camera_view() == oag_display::display::CameraView::Internal,
                    );
                    // And the SCREEN SIZE row.
                    hud.set_safe_area(self.settings.graphics.hud_safe_area);
                }
                // The glass and sea target at the profile's fraction, which a photo's frame
                // draws at the original's size (`RenderProfile::for_a_photo`).
                let reflection_drawn = stage.scene.as_mut().is_some_and(|scene| {
                    scene.set_reflection_resolution(reflection_step);
                    scene.set_blur_resolution(blur_resolution);
                    scene.set_bloom(&self.gpu.device, bloom);
                    scene.set_glow_offset(glow_offset);
                    // The pause screen's blur stops the frame the race runs again.
                    scene.set_scene_blur(0.0);
                    scene.set_squeeze(squeeze);
                    scene.set_band_levels(spectrum);
                    scene.set_music_level(self.audio.output().spectrum().total());
                    scene.reflection_target_size().is_some()
                });
                self.reflection_drawn.mark(
                    self.frame_index,
                    (render_profile.reflection_resolution.is_auto() && reflection_drawn)
                        .then_some(reflection_step),
                );
                let stats = stage.render(
                    oag_raceplay::Encoding {
                        gpu: oag_raceplay::Gpu {
                            device: &self.gpu.device,
                            queue: &self.gpu.queue,
                            view: scene_target,
                        },
                        encoder: &mut encoder,
                    },
                    // **Between the last two ticks**, by how far the frame
                    // clock is into the next one, so motion is smooth at any
                    // frame rate - and the tick exactly while paused, when the
                    // race is not stepping. See `race::between_ticks`.
                    job_alpha.unwrap_or_else(|| {
                        oag_raceplay::between_ticks::frame_alpha(&self.clock, stepping)
                    }),
                    inside,
                    oag_raceplay::ViewSettings {
                        fov: self.settings.graphics.fov,
                        cull: self.settings.graphics.frustum_culling,
                        pvs_cull: pvs_culling,
                        anim_seconds: self.anim_seconds,
                        shadows: render_profile.shadows,
                        // **Derived from the upscaler, not read from the flag**,
                        // and computed here because this is the one place that
                        // holds both sizes the count depends on: `size` is the
                        // extent the scene is drawn at and `rect` the rectangle it
                        // resolves into. See `upscale::jitter_phases`.
                        camera_jitter: upscale::jitter_phases(
                            self.camera_jitter,
                            render_profile.reconstruction,
                            self.gpu.temporal,
                            size,
                            (rect.2 as u32, rect.3 as u32),
                        ),
                        zone_spectrum: &zone_spectrum,
                        portal: None,
                    },
                    oag_raceplay::WindowEffects {
                        motion_blur,
                        timestamps: self
                            .pass_timer
                            .as_ref()
                            .and_then(oag_gpu::timing::PassTimer::writes),
                        // The two halves of one pair, for the chain's first and
                        // last pass - see `PassTimer::half_writes`.
                        blur_timestamps: self.blur_timer.as_ref().and_then(|timer| {
                            Some(oag_post::motion_blur::ChainTimestamps {
                                begin: Some(timer.half_writes(oag_gpu::timing::Half::Begin)?),
                                end: Some(timer.half_writes(oag_gpu::timing::Half::End)?),
                            })
                        }),
                        // The same split, for the HD/Fury bloom chain.
                        hd_bloom_timestamps: self.hd_bloom_timer.as_ref().and_then(|timer| {
                            Some(oag_post::hd_bloom::ChainTimestamps {
                                begin: timer.half_writes(oag_gpu::timing::Half::Begin)?,
                                end: timer.half_writes(oag_gpu::timing::Half::End)?,
                            })
                        }),
                        ..Default::default()
                    },
                );
                if let Some(start) = start {
                    debug!("first race frame: encoded in {:?}", start.elapsed());
                }
                // A split screen draws one scene per view, each in a pass of its
                // own, and times none of them: the claim above was never written
                // into and has to be given back, as the blur and HD-bloom ones
                // are below. Timing one view of `N` would read as a cheap frame
                // and send the render scale up, so **resolution holds its scale
                // while split** - chosen, not measured.
                // A window of one seat in a multi-window race is the exception: its pass is
                // timed like a whole screen's (`Scene::render_window`).
                let timed = if stage.race.windowed() {
                    stage.race.window_drawn(0).len() == 1
                } else {
                    stage.race.view_state().viewport_count() <= 1 && !stage.stereo.on()
                };
                if !timed && let Some(timer) = self.pass_timer.as_mut() {
                    timer.abandon();
                }
                // Each view of a split records on a thread of its own, where nothing is armed,
                // so the glass and shadow passes of a split would be missing from a sum that
                // still held the HUD's: no per-pass rows while split.
                if !timed && let Some(timer) = self.pass_stamps.as_mut() {
                    timer.abandon();
                    self.pass_costs.stalled(self.frame_index);
                }
                (Some(stats), None)
            }
        };

        // **A claim the chain did not write into is given back here**, not
        // left to resolve: `MotionBlur::render` encodes nothing at `off` or
        // before its scratch targets exist, and a slot whose closing timestamp
        // was never written reads back an unspecified value rather than a zero.
        // Four unresolved claims end measurement for the run, so this is the
        // difference between "motion blur is off" and "nothing is timed any
        // more".
        if has_scene {
            self.blur_drawn.mark(
                self.frame_index,
                scene_stats.is_some_and(|stats| stats.blur_encoded),
            );
        }
        if !scene_stats.is_some_and(|stats| stats.blur_encoded)
            && let Some(timer) = self.blur_timer.as_mut()
        {
            timer.abandon();
        }
        // **And what it last cost stops being reported**: a frame whose scene drew no blur (the
        // setting is off, or the pass failed to build) has no reading to replace the last
        // one, and the overlay went on naming it (it did for a split, before the split drew
        // its own). Only on a frame that had a scene - a menu frame says nothing about the chain.
        if has_scene
            && !scene_stats.is_some_and(|stats| stats.blur_encoded)
            && self.blur_cost.after_frame(
                self.frame_index,
                has_scene,
                scene_stats.is_some_and(|stats| stats.blur_encoded),
            )
        {
            debug!(
                "motion blur chain not drawn on frame {}: its cost is no longer reported",
                self.frame_index
            );
        }
        // The same rule for the HD/Fury bloom chain: `false` on Pulse, Pure,
        // or an HD circuit with no `HDR and Bloom` block, all of which claim a
        // slot above with nothing to write into it. `Chain::run` has no early
        // return once it starts, so this is the only way the claim goes
        // unwritten - see `SceneStats::hd_bloom_encoded`.
        if !scene_stats.is_some_and(|stats| stats.hd_bloom_encoded)
            && let Some(timer) = self.hd_bloom_timer.as_mut()
        {
            timer.abandon();
        }
        if has_scene
            && !scene_stats.is_some_and(|stats| stats.hd_bloom_encoded)
            && self.hd_bloom_cost.after_frame(
                self.frame_index,
                has_scene,
                scene_stats.is_some_and(|stats| stats.hd_bloom_encoded),
            )
        {
            debug!(
                "hd bloom chain not drawn on frame {}: its cost is no longer reported",
                self.frame_index
            );
        }

        // Only sampled under `Dev`, which is the one tier that shows it - a
        // reader that costs nothing at 4 Hz would still be a syscall a frame
        // at the four-figure rates `Vsync::Off` can reach, paid on every
        // stage for a line nobody but `Dev` draws. See `perf::memory::Probe`.
        let memory = match self.settings.graphics.perf_overlay {
            perf::Overlay::Dev => self.memory.sample(now).map(|resident| perf::Memory {
                resident,
                caches: Some(crate::app::race_cache::caches()),
            }),
            _ => None,
        };
        // The same tier shows the loading block, and it is the only one that makes a thread
        // register for it (`oag_assets::load_trace::live`).
        let dev_overlay = self.settings.graphics.perf_overlay == perf::Overlay::Dev;
        oag_assets::load_trace::live::set(dev_overlay);

        // **Only when there was a scene to carry.** A UI-only stage has already
        // drawn straight into the presentation target above, and its own clear
        // put the bars there; running the resolve now would blit a stale scene
        // over the top of it. See
        // [ADR-0038](../../../../../docs/architecture/adr/0038-a-stage-with-no-scene-draws-at-presentation-resolution.md).
        //
        // For a race this is the upscaler and the blit, into the presentation
        // target rather than onto the surface - so that this and a `--presented`
        // capture cannot drift apart, and so the HUD below lands on a frame that
        // is already at presentation size. Ungraded on purpose; `composite`
        // grades.
        let mut upscale_encoded = false;
        if has_scene {
            let presentation = {
                let render_profile = self.render_profile();
                upscale::Presentation {
                    reconstruction: render_profile.reconstruction,
                    sharpness: render_profile.upscale_sharpness.stops(),
                    brightness: self.settings.display.brightness,
                    gamma: self.settings.display.gamma,
                }
            };
            // **Only a race answers, and only on an adapter that can run it.**
            // Every other stage has no scene to reconstruct from (ADR-0038) and
            // hands `None`, which falls the fallback ladder one rung exactly as
            // an unsupported adapter does. Read *after* the stage rendered
            // above, which is what makes it this frame's camera rather than the
            // previous one's.
            // A windowed race keeps a record per window, and a window of several seats (a
            // split) has none: `None` there, as a menu frame.
            let temporal = match self.stack.top() {
                Stage::Race(stage) if self.gpu.temporal => stage.temporal(0),
                _ => None,
            };

            // **The claim is here, not up beside the scene pass's, and it is
            // gated on the same three things `resolve_scene` decides with.**
            // A timestamp pair that no pass writes does not resolve to zero -
            // its value is unspecified, and the query set is not cleared
            // between frames, so a slot reused four frames later can hand back
            // the pair a *previous* frame wrote. That reads as a plausible
            // number attributed to the wrong frame, which is worse on an
            // overlay than a blank. So a slot is claimed only when the chain
            // will actually run.
            //
            // `resolve` below stays unconditional: `PassTimer::begin`'s own
            // documentation is that a claimed-and-unresolved slot never comes
            // back, and four of those end measurement for the run. Claim less,
            // always resolve.
            let will_upscale_temporally = temporal.is_some()
                && presentation.reconstruction == oag_display::display::Reconstruction::Fsr3
                && self.framebuffer.temporal_upscaler_viable();
            if will_upscale_temporally {
                super::timing::claim_upscale(
                    self.upscale_timer.as_mut(),
                    self.upscale_presented_timer.as_mut(),
                    self.frame_index,
                );
            }

            upscale_encoded = self.framebuffer.resolve_scene(
                &self.gpu.device,
                &self.gpu.queue,
                &mut encoder,
                rect,
                &presentation,
                temporal,
                super::timing::upscale_timestamps(
                    self.upscale_timer.as_ref(),
                    self.upscale_presented_timer.as_ref(),
                ),
            );
            // **The same rule the blur and HD-bloom claims already follow**:
            // a claim `will_upscale_temporally` made and `resolve_scene` did
            // not write into is given back here, not left to resolve to an
            // unspecified value. Without this, a shader that fails to build
            // on one adapter and not another (RADV and NVIDIA's proprietary
            // driver disagree on more than one WGSL corner) leaks the one
            // slot claimed on the failing frame - and, because
            // `Session::render_profile().reconstruction.is_temporal()` reads
            // the *setting* rather than whether FSR 3.1 is actually running,
            // every frame after that reads `Cost::fixed` as `None` forever
            // and `Controller::record` is never called again: the render
            // scale freezes wherever it happened to be the instant the build
            // failed, with no way back. See
            // `Session::read_timing_and_feed_drs`'s own `has_hd_bloom`-style
            // fix for the read-back half of the same bug.
            if will_upscale_temporally && !upscale_encoded {
                super::timing::abandon_upscale(
                    self.upscale_timer.as_mut(),
                    self.upscale_presented_timer.as_mut(),
                );
            }
        }

        // **And what the upscaler last cost stops being reported** the frame it does not run: a
        // split (no temporal record), a setting that turned it off or a shader that failed to
        // build leave no reading to replace the last one. Both halves run or neither
        // (`resolve_scene` returns one answer), so they idle together.
        if self
            .upscale_cost
            .after_frame(self.frame_index, has_scene, upscale_encoded)
        {
            debug!(
                "upscaler not run on frame {}: its cost is no longer reported",
                self.frame_index
            );
        }
        self.upscale_presented_cost
            .after_frame(self.frame_index, has_scene, upscale_encoded);

        // The HUD, after the resolve and at presentation size, laid out against
        // the aspect rectangle rather than the offscreen extent - so it stays
        // sharp at any render scale and an upscaler never sees it. It is still
        // *inside* the grade, which is the whole reason the presentation target
        // exists rather than the HUD simply going onto the surface the way the
        // performance overlay does. See
        // [ADR-0036](../../../../../docs/architecture/adr/0036-ui-composites-at-presentation-resolution.md).
        //
        // Only the race has one; every other stage that draws straight into
        // this target already did, above - **except the menus**, which draw
        // here instead. See the block below.
        self.phases.mark(super::phases::Phase::Scene);
        if let Some(cover) = &mut self.cover {
            let (renderer, list) = cover.drawn(rect);
            let (device, queue) = (&self.gpu.device, &self.gpu.queue);
            renderer.overlay(
                device,
                queue,
                &mut encoder,
                self.framebuffer.output(),
                &list,
                rect,
            );
        }
        // The average of a finished photo mode shot goes in under the HUD (`photo_hud`).
        self.photo_encode_average(&mut encoder);
        if let Stage::Race(stage) = self.stack.top_mut() {
            // Pure's glow lands before its HUD (`Looks::bloom_under_hud`); a no-op elsewhere.
            if let Some(scene) = &stage.scene {
                scene.composite_bloom_under_hud(&mut encoder, self.framebuffer.output(), rect);
            }
            // `Framebuffer::output_size`, not `self.gpu.output.size()`: the two
            // usually agree, since `resize_output` above just asked for
            // exactly that, but not always - a failed reallocation there
            // keeps the previous, smaller target and only warns, so reading
            // the size back off the framebuffer is what stays correct on
            // that path too. `RaceStage::draw_hud`'s `target_size` has to be
            // `view`'s real size rather than assumed from `gpu.output.config`
            // internally - see its own doc.
            // Photo mode draws the race's HUD only when its row is on, and never the end
            // screens or the track panel: the picture is the view.
            match stage.race.photo().map(oag_raceplay::photo::Photo::hud) {
                // POSE VIEW: hulls at their recorded poses, no HUD. A viewer whose SQUARE
                // turned the HUD off draws none either.
                None if pose_view => {}
                None if viewer_hud_off => {
                    stage.draw_demo_screen(&self.gpu, &mut encoder, self.framebuffer.output(), rect)
                }
                None => stage.draw_hud(
                    &self.gpu,
                    &mut encoder,
                    self.framebuffer.output(),
                    rect,
                    self.framebuffer.output_size(),
                ),
                // Every frame of a shot of several leaves the HUD out; the average has it once.
                Some(true) if photo_job => {}
                Some(true) => stage.draw_view_hud(
                    &self.gpu,
                    &mut encoder,
                    self.framebuffer.output(),
                    rect,
                    self.framebuffer.output_size(),
                ),
                Some(false) => {}
            }
            // Pulse's bloom over the HUD (PSP measured, PS2 inherited), as
            // the queue order draws it: see
            // `oag_raceplay::Scene::composite_bloom`.
            if let Some(scene) = &stage.scene {
                scene.composite_bloom(&mut encoder, self.framebuffer.output(), rect);
            }
            // The scene and the HUD were drawn between ticks; whatever reads
            // the race before the next draw - the next tick, the listener -
            // reads the tick itself. See `RaceStage::render`.
            stage.race.set_draw_alpha(1.0);
        }
        // A race parked behind the menus has no HUD, except under a pause screen whose title
        // keeps it (dimmed by the tint the menus draw over it); its glow still lands, before
        // the menu rows go on.
        let pause_table = match self.stack.menus() {
            // A title whose pause page is the front end's own list (Pulse) has no view, and its table
            // still says what stays under the tint.
            Some(menu) if menu.pause_scrim.is_some() => menu
                .pause_view
                .as_ref()
                .map(|view| view.table)
                .or_else(|| self.shell.as_ref().and_then(|shell| shell.title.pause_menu)),
            _ => None,
        };
        let hud_under_tint = pause_table.is_some_and(|table| table.hud_under_scrim);
        let song_line_held = pause_table.is_some_and(|table| !table.song_line_under_scrim);
        let in_menus = self.stack.menus().is_some();
        if let Some(parked) = self.stack.paused_race_mut().filter(|_| in_menus) {
            if let Some(scene) = &parked.scene {
                scene.composite_bloom_under_hud(&mut encoder, self.framebuffer.output(), rect);
            }
            if hud_under_tint {
                if let Some(hud) = &mut parked.hud {
                    hud.hold_song_line(song_line_held);
                }
                parked.draw_view_hud(
                    &self.gpu,
                    &mut encoder,
                    self.framebuffer.output(),
                    rect,
                    self.framebuffer.output_size(),
                );
                if let Some(hud) = &mut parked.hud {
                    hud.hold_song_line(false);
                }
            }
            if let Some(scene) = &parked.scene {
                scene.composite_bloom(&mut encoder, self.framebuffer.output(), rect);
            }
        }

        // **The menus draw here, after the resolve, rather than in the match
        // above.** Every other stage owns the presentation target outright and
        // draws into it first; the menus cannot, because a race parked behind
        // them (`ActivityStack::paused_race`) rendered its own scene into
        // `scene_target` in that same match, and `resolve_scene` above has not
        // run yet at that point in the function - drawing the menu there and
        // resolving the scene here would have the resolve overwrite the rows
        // the menu had just drawn. Waiting until here, in the same slot the
        // HUD already uses, means the menu paints onto whatever the frame
        // already carries: the parked race's resolved picture when one is
        // parked, or nothing when the presentation target was never touched
        // this frame (`has_scene` is `false`) - either way `MenuStage::render`
        // itself decides whether to clear or load, off `ActivityStack::paused_race`.
        // The CONTROLS page's own key-capture prompt, resolved here rather
        // than carried on `MenuStage` itself: the text names the button
        // being rebound, off `Session::awaiting_binding`, and `MenuStage`
        // holds no session state to read that from - the same reason
        // `bound_keys` two lines down is a closure built at this call site
        // rather than a field on the stage. `crate::app::rebind::prompt` is the
        // pure half of this, under its own unit test - this method needs a
        // live `Gpu` to reach at all, which is exactly why that lookup does
        // not live inline here. See `docs/architecture/menus.md`'s Rebinding
        // section for why this prompt exists at all and `MenuStage::render`'s
        // own doc for how it is drawn.
        let binding_prompt = self.awaiting_binding.map(|button| {
            crate::app::rebind::prompt(button, self.shell.as_ref().map(|s| &s.strings))
        });
        let paused = self.stack.paused_race().is_some();
        let lobby_line = self.online_lobby_line();
        if let Some((stage, screen)) = self.stack.menus_and_screen_mut() {
            stage.renderer.set_glow_offset(glow_offset);
            // What the `AXIS` row currently means, read live off the page's
            // own rows - `None` off any page but AI PILOTS. Computed here
            // rather than inside `MenuStage::render`, which holds no
            // `StringTable` of its own; see `pilots::axis_preview_for`'s own
            // doc for why the pure half of this lives in the library crate
            // rather than beside `session::pilot_editor`'s other rows.
            // The ONLINE page says which lobby it is on in the same line.
            let axis_preview =
                pilots::axis_preview_for(&stage.menu, self.shell.as_ref().map(|s| &s.strings))
                    .or_else(|| lobby_line.filter(|_| stage.menu.page().id == "online"));
            // The RECORDS page's own per-class table - `None` off any page
            // but RECORDS, or before a shell has loaded, both of which
            // `crate::app::records_page::table_for` already answers with an
            // empty table rather than a missing one. See that function's
            // own doc.
            let records_table = self
                .shell
                .as_ref()
                .and_then(|shell| {
                    crate::app::records_page::table_for(&stage.menu, shell, &self.records)
                        .or_else(|| {
                            crate::mods::table_for(&stage.menu, &shell.mods, &shell.strings)
                        })
                        .or_else(|| {
                            let cx = super::replays::context(
                                shell,
                                &self.replay_refused,
                                self.settings.replay.record,
                            );
                            crate::replays::page::table_for(&stage.menu, &self.replay_list, &cx)
                        })
                })
                .unwrap_or_default();
            // The footer ticker's own honest rotation, off `Session::records` -
            // `None` shell answers empty, the same "nothing loaded yet" gap
            // `records_table` above already has. See
            // `crate::records::ticker_tips`'s own doc for why this is the
            // one function every reader of this save file rotates through.
            if let Some(shell) = self.shell.as_ref() {
                let from = (
                    shell.title.name,
                    self.records.lifetime(shell.title.name).events(),
                );
                if self
                    .ticker_tips
                    .as_ref()
                    .is_none_or(|(key, _)| *key != from)
                {
                    let tips = crate::records::ticker_tips(
                        shell.ticker.as_ref(),
                        &shell.strings,
                        &self.records,
                        crate::records::session_ticker_seed(),
                    );
                    self.ticker_tips = Some((from, tips));
                }
            }
            let ticker_tips = self
                .ticker_tips
                .as_ref()
                .map_or(&[][..], |(_, tips)| tips.as_slice());
            stage.draw_alpha = menu_alpha;
            stage.render(
                &self.gpu,
                &mut encoder,
                self.framebuffer.output(),
                rect,
                self.backdrop.as_mut(),
                &|button| self.controls.bound_keys(button),
                paused,
                binding_prompt.as_deref(),
                axis_preview.as_deref(),
                &records_table,
                ticker_tips,
                self.framebuffer.output_size(),
                screen,
            )?;
        }

        // Last, and the only pass that writes the surface: everything a player
        // sees is in the presentation target by now, so this is where
        // brightness and gamma can reach all of it - and where the profile's
        // screen filter, which simulates a display and so wants all of it
        // too, runs first. Once a second the player's `shaders/` directory is
        // re-read, so a preset saved in an editor shows on the next frame;
        // the preset is resolved by name every frame because `set_screen_filter`
        // is what decides whether that name still means the same shader.
        if self.frame_index.is_multiple_of(60) {
            self.start_screen_scan();
        }
        let profile = self.render_profile();
        let preset = self.screen_filters.get(&profile.screen_filter).cloned();
        if preset.is_none() && profile.screen_filter != crate::settings::SCREEN_FILTER_OFF {
            self.note_missing_screen_filter(&profile.screen_filter);
        }
        // Cloned above rather than borrowed: `set_screen_filter` compares the
        // id and revision and returns before anything else on every frame
        // the preset did not change, so the clone is a short string and a
        // body it never reads.
        self.framebuffer
            .set_screen_filter(&self.gpu.device, preset.as_ref());
        // The title's own grid, for a preset that wants the original panel's
        // row count rather than the window's. Off the menu shell when this
        // run has one; the `--race` route has none, so a race's HUD answers
        // instead, and a run with neither reads as the PSP's.
        let native = self.native_size();
        self.framebuffer.composite(
            &self.gpu.device,
            &self.gpu.queue,
            &mut encoder,
            &view,
            upscale::Composite {
                brightness: self.settings.display.brightness,
                gamma: self.settings.display.gamma,
                screen: upscale::ScreenFrame {
                    native,
                    strength: profile.screen_filter_strength,
                },
            },
        );

        // **After** the resolve, and onto the surface rather than the offscreen
        // target: the overlay composites at presentation resolution, per
        // [ADR-0036](../../../../../docs/architecture/adr/0036-ui-composites-at-presentation-resolution.md).
        // `rect` rather than `inside` for the same reason - the 480x272 grid
        // this lays out in is mapped onto the aspect rectangle of the *surface*
        // now, which is the same rectangle on screen and a different set of
        // pixels to rasterise into.
        //
        // This overturns `perf.rs`'s older "the overlay should cost what the
        // game costs". That is right for a render scale a player sets once and
        // wrong for one that moves: the overlay is the row somebody reads to
        // judge what a resolution controller is doing, and an overlay
        // resampling along with the scene cannot be read while it moves. It
        // also takes the overlay out of FXAA, SMAA and FSR 1, whose treatment
        // of coverage-atlas glyphs [ADR-0013](../../../../../docs/architecture/adr/0013-anti-aliasing-architecture.md)
        // flagged as inherited doubt rather than intent.
        //
        // The cost of this is that the overlay is no longer graded, since the
        // grade rides in the resolve above. Deliberate and permanent for this
        // one element: it is an instrument, and a frame-time graph a brightness
        // of 20 % makes unreadable is a worse instrument. Every *other* piece of
        // UI keeps the grade when it moves, which is what the presentation
        // target in ADR-0036's decision is for.
        //
        // `Renderer::overlay` loads rather than clears, so the blit and the
        // aspect bars underneath it survive. One pass, skipped entirely when the
        // setting is off.
        // **The whole window, not `rect`**: the panels belong on the glass's
        // own corners, so the overlay gets a full-surface viewport and a grid
        // as wide as the window's aspect (`perf::grid`), with no letterbox.
        let surface = self.gpu.output.size();
        self.phases.mark(super::phases::Phase::Compose);
        let overlay_space = perf::grid(surface);
        let overlay_rect = (0.0, 0.0, surface.0 as f32, surface.1 as f32);
        self.overlay.set_space(overlay_space);
        // The network block, only in a network race. `Dev` shows it; `draw_list` gates.
        let net_readout = self
            .net
            .as_deref()
            .and_then(crate::net_play::NetPlay::readout);
        // The simulation mods block, only in a modded race.
        let mods_readout = match self.stack.top() {
            Stage::Race(stage) => crate::mod_extensions::readout(&stage.race),
            _ => None,
        };
        let mut list = perf::draw_list(
            &self.meter,
            self.settings.graphics.perf_overlay,
            self.presentation_hz(),
            scene_stats,
            video_label,
            memory,
            // Only where there was a scene: every other stage draws straight
            // into the presentation target, so the scaled target's size would
            // name a texture nothing on screen came from. Read after the draw
            // rather than before, so the row is what this frame *was* drawn
            // at - the resize above is the only thing that moves either size,
            // and it happens before the stage renders.
            has_scene.then(|| perf::RenderSize {
                extent: self.framebuffer.extent(),
                allocation: self.framebuffer.allocation(),
            }),
            // All five GPU readings, whatever the stage: a reading is a
            // frame or more old, so gating this on `has_scene` would blank the
            // row on the menu frame that is finally reporting the last race
            // frame's cost. Each is `None` until its own first reading lands.
            perf::GpuCost {
                scene: self.scene_cost.stats().map(|s| s.mean_ms / 1000.0),
                blur: self.blur_cost.stats().map(|s| s.mean_ms / 1000.0),
                bloom: self.hd_bloom_cost.stats().map(|s| s.mean_ms / 1000.0),
                upscale: self.upscale_cost.stats().map(|s| s.mean_ms / 1000.0),
                upscale_presented: self
                    .upscale_presented_cost
                    .stats()
                    .map(|s| s.mean_ms / 1000.0),
                passes: self.pass_costs.rows(),
                reflection: self.reflection_drawn_name(),
            },
            // The wall-clock half, and a frame behind for a plainer reason
            // than the GPU readings are: this frame's own duration is not
            // known until it ends, which is after this list is built. A mean
            // over the last window of frames is what the row wants anyway -
            // the panel beside it reports one too.
            perf::CpuCost {
                frame: self.cpu_cost.stats().map(|s| s.mean_ms / 1000.0),
                present: self.present_cost.stats().map(|s| s.mean_ms / 1000.0),
            },
            net_readout.as_ref(),
            mods_readout.as_ref(),
            perf::panel_width(overlay_space.size.0),
        );
        if dev_overlay {
            let loading: Vec<_> = oag_assets::load_trace::live::rows()
                .into_iter()
                .map(|row| perf::load::Row {
                    thread: row.thread,
                    stage: row.stage.to_string(),
                    ms: row.running.as_secs_f32() * 1000.0,
                    stored: row.stored,
                })
                .collect();
            list.extend(perf::load::draw_list(
                self.settings.graphics.perf_overlay,
                &loading,
                overlay_space.size.1 / perf::PANEL_SCALE,
            ));
        }
        perf::shrink(&mut list);
        // The on-screen racing controls, under the pointer. Empty unless this
        // is a touch device mid-race with no pad in use - see `crate::app::touch`.
        list.extend(self.draw_touch(
            (surface.0 as f32, surface.1 as f32),
            overlay_space.size.1 / surface.1.max(1) as f32,
        ));
        // A network race whose link is gone: RECONNECTING over the last frame.
        list.extend(self.reconnect_screen(overlay_space.size));
        // The line under a split race's pause: who paused and when it is anyone's.
        list.extend(self.pause_line(overlay_space.size));
        // Photo mode's screen, over the surface and so not in a shot.
        list.extend(self.photo_screen(overlay_space.size));
        // The replay viewer's bar, controls and banner.
        list.extend(self.viewer_screen(overlay_space.size));
        // Why a dropped screenshot did not open, over whichever screen it was dropped on.
        list.extend(self.notice_screen(overlay_space.size));
        // The TOUCH CONTROLS page's picture of the overlay, over its rows.
        if let Some(stage) = self.stack.menus()
            && let Some(art) = crate::touch_controls::art::Art::from_sheet(&self.cursor_sheet)
        {
            list.extend(crate::touch_controls::preview::for_page(
                &stage.menu.page().id,
                &art,
                overlay_space,
                &self.settings.controls,
                stage.drawn_ticker_elapsed(),
            ));
        }
        // The pointer, last of all, so it is over the overlay's own text
        // too. Only where a pointer means something - see
        // `Session::shows_cursor` - and only while there is a mouse over
        // the window; a finger draws none, and a mouse that left draws
        // nothing.
        // Positioned off the window's latest reading rather than the last
        // tick's, so it keeps up with the mouse between ticks, and mapped
        // through the same full-window grid the overlay is drawn in.
        if self.shows_cursor()
            && let Some(at) = self.pointer.cursor_at()
        {
            self.refresh_cursor();
            let at = crate::render::to_grid(overlay_space, overlay_rect, at);
            list.extend(crate::cursor::draw(&self.cursor_sheet, at));
        }
        // The pad's cursor on the 2048 campaign map is the same arrow, at the
        // grid point the front end holds it, so a stick shows where Confirm lands.
        let stick_cursor = match self.stack.top() {
            Stage::Frontend(stage) => stage.frontend.map_cursor().map(|at| {
                let space = stage.frontend.space();
                let inset = stage.renderer.inset();
                crate::render::from_grid(
                    space,
                    rect,
                    crate::render::inset::inset_point(at, inset, space),
                )
            }),
            _ => None,
        };
        if let Some(window) = stick_cursor {
            self.refresh_cursor();
            let at = crate::render::to_grid(overlay_space, overlay_rect, window);
            list.extend(crate::cursor::draw(&self.cursor_sheet, at));
        }
        if !list.is_empty() {
            self.overlay.overlay(
                &self.gpu.device,
                &self.gpu.queue,
                &mut encoder,
                &view,
                &list,
                overlay_rect,
            );
        }

        // Last thing into the encoder, and only when this frame claimed a pair:
        // the copy has to follow the pass that wrote the timestamps and
        // precede the submit that runs both.
        if let Some(timer) = self.pass_timer.as_mut() {
            timer.resolve(&mut encoder);
        }
        if let Some(timer) = self.pass_stamps.as_mut() {
            timer.resolve(&mut encoder);
        }
        super::timing::resolve_upscale(
            self.upscale_timer.as_mut(),
            self.upscale_presented_timer.as_mut(),
            &mut encoder,
        );
        if let Some(timer) = self.blur_timer.as_mut() {
            timer.resolve(&mut encoder);
        }
        if let Some(timer) = self.hd_bloom_timer.as_mut() {
            timer.resolve(&mut encoder);
        }

        self.phases.mark(super::phases::Phase::Overlay);
        let submit_start = timing_first_race_frame.then(web_time::Instant::now);
        frame_work.submit(&self.gpu.queue, encoder);
        // A photo mode shot reads the picture this frame just drew.
        self.finish_photo_shot();
        if let Some(reaper) = &self.gpu.reaper {
            reaper.reap();
        }
        self.phases.mark(super::phases::Phase::Submit);
        // **After the submit**, which is what makes it safe to start a map on
        // the buffer this frame just copied into. What comes back is a frame or
        // more old and says which frame it was - so a reading from a frame that
        // carried a load is dropped rather than recorded as a 300 ms scene.
        self.read_timing_and_feed_drs(&render_profile, frame_seconds, drs_limits);
        if let Some(start) = submit_start {
            debug!("first race frame: submitted in {:?}", start.elapsed());
        }
        // Unconditional, unlike the `submit_start` above it: this one is both
        // the first race frame's diagnostic *and* the second half of the
        // `PRESENT` row, which every frame contributes to.
        self.phases.mark(super::phases::Phase::Readback);
        let present_start = web_time::Instant::now();
        frame.present(&self.gpu.queue);
        self.phases.mark(super::phases::Phase::Present);
        present_seconds += present_start.elapsed().as_secs_f32();
        if timing_first_race_frame {
            debug!(
                "first race frame: presented in {:?}",
                present_start.elapsed()
            );
        }
        // The same guard `Session::meter` is under, said the same way: a frame
        // that carried a load is not a frame time, and `frame_seconds` is how
        // the caller says so. See `Session::present_cost`.
        if frame_seconds.is_some() {
            self.present_cost.record(present_seconds);
        }
        self.last_present_seconds = present_seconds;
        self.feed_display(frame_seconds, present_seconds);
        // `--frame-log`'s once-a-second line, on every stage.
        self.dev_log(has_scene.then(|| self.framebuffer.extent()));
        // The third and last diagnostic timestamp - see `Session::race_ready_at`.
        // Taken rather than read, so this fires once: the first frame drawn
        // with the new scene, not every frame after it.
        if matches!(self.stack.top(), Stage::Race(_))
            && let Some(began) = self.launch_began.take()
        {
            debug!(
                "race load: confirm to first race frame {:.1} ms",
                began.elapsed().as_secs_f64() * 1000.0
            );
        }
        if matches!(self.stack.top(), Stage::Race(_))
            && let Some(ready_at) = self.race_ready_at.take()
        {
            debug!(
                "first race frame presented: {:?} since the scene was ready",
                ready_at.elapsed()
            );
        }
        Ok(true)
    }

    /// The title's own grid, for a screen-filter preset that wants the original panel's
    /// row count rather than the window's. Off the menu shell when this run has one;
    /// the `--race` route has none, so a race's HUD answers instead, and a run with
    /// neither reads as the PSP's.
    pub(super) fn native_size(&self) -> (f32, f32) {
        match (&self.shell, self.stack.top()) {
            (Some(shell), _) => shell.space,
            (None, Stage::Race(stage)) => stage
                .hud
                .as_ref()
                .map_or(oag_display::space::Space::PSP, |hud| hud.space()),
            (None, _) => oag_display::space::Space::PSP,
        }
        .size
    }

    /// Whether the stage on screen answers a pointer, which is when one is
    /// drawn: the chooser, the boot sequence, the menus with everything on
    /// them, and a race only once it is paused or over, or while photo mode
    /// or the replay viewer is up (their footer hints take a click). A
    /// running race reads no pointer, and a cursor over it would say
    /// otherwise. Only a mouse in use draws it (`crate::app::pointer`).
    pub(crate) fn shows_cursor(&self) -> bool {
        match self.stack.top() {
            Stage::Launcher(_) | Stage::Frontend(_) | Stage::Menu(_) | Stage::Screen(_) => true,
            Stage::Loading(_) => false,
            Stage::Race(stage) => {
                self.paused()
                    || stage.race.core.sim.finished()
                    || self.photo.is_some()
                    || self.viewer.is_some()
            }
        }
    }

    /// The drive's reading of the painted cursor: `hidden` while a drag
    /// holds the pointer lock, `shown` where the stage would paint it, and
    /// `none` where no cursor means anything.
    pub(crate) fn cursor_report(&self) -> &'static str {
        if self.pointer.drag_lock() {
            "hidden"
        } else if self.shows_cursor() && self.pointer.cursor_at().is_some() {
            "shown"
        } else {
            "none"
        }
    }

    /// Puts the current title's cursor on the overlay's sheet, once per
    /// title: the chooser's own until a shell exists, the title's after.
    /// See `crate::cursor`.
    fn refresh_cursor(&mut self) {
        let title = self.shell.as_ref().map(|shell| shell.title.name);
        if title == self.cursor_title {
            return;
        }
        self.cursor_title = title;
        let svg = self
            .shell
            .as_ref()
            .map_or(crate::cursor::LAUNCHER, |shell| shell.title.cursor);
        self.cursor_sheet = crate::cursor::sheet(svg);
        self.overlay
            .set_sprites(&self.gpu.device, &self.gpu.queue, &self.cursor_sheet);
    }
}
