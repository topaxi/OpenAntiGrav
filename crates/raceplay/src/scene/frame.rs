//! Drawing one frame of a race: [`Scene::render`] and the two attachments it
//! draws into.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/scene.rs`.

use super::super::*;
use super::Scene;
use super::frame_plan::{
    BeforePass, FinishPass, PassKind, PostChain, PreparePass, Steps, ViewRole, note_recorded,
};
use super::lens_flare::OverScene;
use super::motion::MotionState;
use super::plan::{Live, ViewFacts, plan_draws};
use super::record::{PassTarget, ViewHandles};
use super::view_pass::ViewPass;
use super::viewports::{Encoding, Gpu, Layer, WindowEffects};
use crate::drawable::TrackCull;

/// A view's seat and its rectangle of the target.
pub(super) type SeatView = (usize, (f32, f32, f32, f32));

/// What [`Scene::finish_view`] encoded.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Finished {
    pub(super) hd_bloom: bool,
    pub(super) blur: bool,
    /// Whether anything went into the encoder: a split leaves an empty one unsubmitted.
    pub(super) encoded: bool,
}

pub(in crate::scene) mod craft;
use craft::{
    cockpit_shield_visible, hd_flame_transform, shell_visible, spike_boost_visible,
    spike_part_transform,
};

/// What a view is drawn with besides its camera and its rectangle: [`Scene::render`]'s
/// arguments of that kind, read fresh off the settings each frame.
#[derive(Clone, Copy, Debug)]
pub struct ViewSettings<'a> {
    pub fov: oag_display::display::Fov,
    pub cull: bool,
    pub pvs_cull: bool,
    pub anim_seconds: Option<f32>,
    pub shadows: oag_display::display::Shadows,
    /// The jitter sequence's length, `None` for no jitter. See [`Scene::render`].
    pub camera_jitter: Option<u32>,
    pub zone_spectrum: &'a [f32],
    /// `Some` for the secondary view (`scene::portal_view`); a caller outside the crate
    /// passes `None`.
    pub portal: Option<PortalPass>,
}

/// What a view drawn through a portal takes from the view it stands in for.
#[derive(Clone, Copy, Debug)]
pub struct PortalPass {
    /// The aspect of that view, not of the texture: a point of the surface lands on the same
    /// texture coordinate as on the screen.
    pub(super) aspect: f32,
    /// That view's projection.
    pub(super) projection: Mat4,
    /// The exit's plane in eye space: nothing behind it is drawn.
    /// `None` for a view through nothing: the big screen's.
    pub(super) exit_plane: Option<oag_core::math::Vec4>,
}

impl Scene {
    /// `lights` with the Cannon muzzles' own appended: the muzzles are the loaded hulls'.
    fn with_hull_lights(
        &self,
        mut lights: Vec<mesh_render::SpuLight>,
        race: &Race,
    ) -> Vec<mesh_render::SpuLight> {
        lights.extend(race.detonator_cannon_lights(&self.weapon_quads.draw));
        lights.extend(race.cannon_muzzle_lights(&self.weapon_quads.draw));
        lights
    }

    /// Which of a PS3 circuit's chunks the viewed seat's craft and camera may draw: tier one on
    /// a circuit that partitions by chunk rather than by section (`oag_mesh::pvs::ChunkSet`).
    /// Located from world positions, because `track.pvs` carries its own cell positions and is
    /// not indexed by the `.vex` spline at all. `None` draws every chunk.
    pub(super) fn chunk_set(&self, race: &Race, pvs_cull: bool) -> Option<ChunkSet> {
        self.visibility
            .as_ref()
            .filter(|_| pvs_cull && race.photo().is_none())
            .and_then(|visibility| visibility.chunks())
            .and_then(|pvs| {
                ChunkSet::around(
                    pvs,
                    race.viewed_ship().physics.body.position,
                    race.view.camera_position(&race.core),
                )
            })
    }

    /// Draws one frame into `view`. One render pass with one clear: a
    /// second pass would either wipe the first's colour or need its own
    /// decision about the depth buffer.
    ///
    /// `cull` is `[graphics] frustum_culling` - **on** by default, see that
    /// setting's own doc comment for the measurement behind that default and
    /// for the cost the test itself carries.
    ///
    /// Returns what the track's frustum culling did, for the performance
    /// overlay - see [`SceneStats`]. `camera_jitter` is the jitter
    /// sequence's length, or `None` for no jitter at all. **Not a bool,
    /// because the length is a property of what is resolving the frames** -
    /// a temporal upscaler magnifying by two wants four times the phases it
    /// wants at native. `--camera-jitter` on its own, with nothing
    /// reconstructing from it, is a worse picture and passes
    /// [`oag_post::jitter::DEFAULT_PHASES`]. See [`Scene::jittered`].
    /// `timestamps`, `blur_timestamps` and `hd_bloom_timestamps` bracket this
    /// pass, the motion-blur chain and the HD/Fury bloom chain, `Some` only on
    /// the window's own frame loop - see [`oag_gpu::timing::PassTimer`].
    /// **These three and no others**, because they are the passes whose cost
    /// falls with the render extent: the upscaler and the composite draw at
    /// presentation size whatever the scale is, so folding them in would put a
    /// fixed cost into a budget that exists to be divided by a moving one. See
    /// [dynamic-resolution.md](../../../../../docs/rendering/dynamic-resolution.md).
    /// `zone_spectrum` is a live audio spectrum, each band `0.0..=1.0` -
    /// `oag_audio::Output::spectrum`'s own snapshot, read by the caller once
    /// a frame. Empty outside a Zone race or with nothing to draw it into is
    /// fine: [`oag_mesh_render::mesh_render::zone::write_vis`] is a no-op on an
    /// empty slice. See [`crate::zone_grade::ZoneGrade`] for the stage tint this is coloured by.
    pub fn render(
        &self,
        recording: Encoding<'_>,
        race: &Race,
        viewport: (f32, f32, f32, f32),
        settings: ViewSettings<'_>,
        effects: WindowEffects<'_>,
    ) -> SceneStats {
        let plan = self.plan_view(race, viewport, &settings, effects.motion_blur);
        // A split records its frame's own passes before its first view (`Scene::render_slots`).
        let drawn = [(race.view.viewed_slot(&race.core), viewport)];
        self.record_before(&plan.before, recording.gpu, race, &drawn, &settings);
        let stats = self.render_steps(recording, race, plan.view(0), settings, effects);
        self.keep_closing(&plan.after.passes);
        plan.finish();
        stats
    }

    /// The plan's passes ahead of every view; `drawn` is each view's seat and rectangle.
    pub(super) fn record_before(
        &self,
        before: &Steps,
        Gpu { device, queue, .. }: Gpu<'_>,
        race: &Race,
        drawn: &[SeatView],
        settings: &ViewSettings<'_>,
    ) {
        while let Some(pass) = before.next_before() {
            match pass {
                BeforePass::PortalView => {
                    self.draw_portal_view(device, queue, race, drawn, settings);
                    self.draw_big_screen(device, queue, race, drawn, settings);
                    note_recorded(PassKind::PortalView);
                }
            }
        }
    }

    /// One view's passes, as `steps` hold them: [`Scene::render`]'s view, or a split view's
    /// (`Scene::render_slots`). Recorded into the recording's encoder.
    pub(super) fn render_steps(
        &self,
        recording: Encoding<'_>,
        race: &Race,
        steps: &Steps,
        settings: ViewSettings<'_>,
        effects: WindowEffects<'_>,
    ) -> SceneStats {
        let Encoding { gpu, encoder } = recording;
        let Gpu {
            device,
            queue,
            view,
        } = gpu;
        let WindowEffects {
            motion_blur,
            timestamps,
            blur_timestamps,
            hd_bloom_timestamps,
            ..
        } = effects;
        let camera_jitter = settings.camera_jitter;
        oag_gpu::perfprobe::mark("view-begin");
        // Every drawable's matrices of this view are staged here and written once, in runs,
        // before the scene pass (`UniformBlocks`); anything else goes through to the queue.
        // Before anything draws: whether this frame has a reader of the velocity buffer
        // decides which pipelines the track and the hulls draw with.
        self.gate_velocity(self.velocity_readers(motion_blur, camera_jitter));
        let uploads = Uploads::begin(
            queue,
            &self.uniform_blocks,
            SceneBlocks::view(race.view.viewed_slot(&race.core)),
            std::mem::take(&mut *self.upload_staging.borrow_mut()),
        );
        let (pass, handles) = self.prepare_view(
            &uploads,
            encoder,
            PassTarget { view, timestamps },
            race,
            steps,
            &settings,
        );
        // The passes so far (shadow maps, sun occlusion, adverts) are finished on another
        // thread while the race pass records, and the race pass while the post chain does,
        // when the frame loop opened a split frame (`oag_gpu::split_finish`).
        oag_gpu::split_finish::split(device, encoder);
        let mut stats = SceneStats::default();
        if steps.next_scene().is_some() {
            stats = self.recorder().record(&pass, &handles, encoder);
            note_recorded(PassKind::View);
        }
        oag_gpu::split_finish::split(device, encoder);
        oag_gpu::perfprobe::mark("scene-pass");
        let blur_lens = pass.blur_lens;
        self.keep_view_lists(pass);
        let finished = self.finish_view(
            &mut OverScene {
                device,
                queue,
                encoder,
                view,
            },
            race,
            steps,
            (motion_blur, blur_lens),
            blur_timestamps,
            hd_bloom_timestamps,
        );
        stats.hd_bloom_encoded |= finished.hd_bloom;
        stats.blur_encoded = finished.blur;
        oag_gpu::perfprobe::mark("post-chain");
        *self.upload_staging.borrow_mut() = uploads.into_staging();
        stats
    }

    /// What follows a view's scene pass, recorded into `encoder`: HD's or Omega's chain or the
    /// PSP bloom's prepare for a whole picture, the borrowed boost zoom, and the motion blur
    /// (`blur` is its strength and the lens motion it takes out). One loop over the plan's
    /// passes after the scene pass, in the plan's order.
    pub(super) fn finish_view(
        &self,
        over: &mut OverScene<'_>,
        race: &Race,
        plan: &Steps,
        (motion_blur, blur_lens): (oag_display::display::MotionBlur, Mat4),
        mut blur_timestamps: Option<oag_post::motion_blur::ChainTimestamps<'_>>,
        mut hd_bloom_timestamps: Option<oag_post::hd_bloom::ChainTimestamps<'_>>,
    ) -> Finished {
        let viewport = plan.main_view().viewport;
        let mut finished = Finished::default();
        let OverScene {
            device,
            queue,
            view,
            ..
        } = *over;
        let depth_view = &self.attachment_views.depth;
        let velocity_view = &self.attachment_views.velocity;
        while let Some(pass) = plan.next_finish() {
            match pass {
                // The wakes bend the resolved scene, and the sun flare draws over it, ahead
                // of every post pass and the HUD.
                // A multisampled split draws these after its last view resolves
                // (`Self::draw_split_effects`).
                FinishPass::OverScene | FinishPass::BoostZoom if self.effects_after.get() => {}
                FinishPass::OverScene => {
                    // Asked before they encode, which takes the flare.
                    finished.encoded |= self.lens_flare_placed()
                        || self.sun_flare_placed()
                        || self.wakes_placed()
                        || self.bursts_placed();
                    self.encode_wakes(over);
                    self.encode_bursts(over);
                    self.encode_lens_flare(over);
                    self.encode_sun_flare(over);
                    note_recorded(PassKind::OverScene);
                }
                FinishPass::Post(chain) => {
                    let encoder = &mut *over.encoder;

                    // Wipeout HD's read post chain (`oag_post::hd_bloom`): gate,
                    // downsample, the two blurs, the composite back over the linear
                    // scene, and the encode into the caller's view. Replaces the PSP
                    // bloom outright - its gate consumes the same glow-mask alpha.
                    //
                    // A split-screen view runs neither chain as it is drawn: HD's encode clears
                    // `view`, so one run per view would wipe every earlier view.
                    // `Scene::render_viewports` runs each chain once per view over its own
                    // rectangle after the last view instead (`split_exposure`).
                    //
                    // **A window's view is a whole picture** ([`Layer::Window`]): it starts at the
                    // target's origin and fills it, which is what the chains sample from, so it
                    // runs them as an unsplit race does. The boost pulse is the seat's own
                    // ([`Race::hd_zoom_frame`] reads the view being drawn). The plan holds the chain only
                    // for a whole picture (`frame_plan::plan_frame`).
                    finished.encoded = true;
                    if chain == PostChain::Hd {
                        if race.picture_is_still() {
                            self.settle_hd_exposure();
                        }
                        self.run_hd(
                            queue,
                            encoder,
                            view,
                            viewport,
                            race.hd_zoom_frame(),
                            hd_bloom_timestamps.take(),
                        );
                        finished.hd_bloom = true;
                    } else if let (PostChain::Omega, Some(omega)) = (chain, &self.omega) {
                        // Omega's tone map: the executable's exposure and curve over the
                        // linear scene, encoded into `view`. See `Self::omega`.
                        if race.picture_is_still() {
                            omega.settle_again(queue);
                        }
                        self.run_omega(omega, device, queue, encoder, view, viewport, true);
                    } else if let (PostChain::Wo, Some(wo)) = (chain, &self.wo) {
                        // 2048's gate, blurs and composite over the linear scene, at the
                        // exposure it steps once a frame. See `Self::wo`.
                        if race.picture_is_still() {
                            wo.settle_again();
                        }
                        wo.set_zone(self.zone_composite());
                        self.hand_shockwaves(wo, self.history());
                        let over = OverScene {
                            device,
                            queue,
                            encoder,
                            view,
                        };
                        self.run_wo(wo, over, viewport);
                    } else if chain == PostChain::Bloom {
                        // The recovered post-process, reading the alpha channel the scene
                        // stamped (`GlowMask::Stamped`, or the PS2's `StampedByTexel`) and
                        // adding a blurred copy of the masked colour back over the frame.
                        // `view` is the resolved image in both the MSAA and the
                        // single-sample case, which is why this runs on it rather than on
                        // `attachment_view`. See `oag_post::bloom` - its own
                        // `Frame` fields document `size`/`origin`/`viewport` in full - and
                        // `oag_post::ps2_bloom` for the PS2's own chain.
                        let size = self.depth.size();
                        let frame = oag_post::bloom::Frame {
                            scene: view,
                            size: (size.width, size.height),
                            origin: (viewport.0, viewport.1),
                            viewport: (viewport.2 as u32, viewport.3 as u32),
                        };
                        // The composite waits for the caller: `Scene::closing` lists it after the
                        // HUD, as Pulse PSP's queue order does (`bloom.md`, "The bloom draws over
                        // the HUD"; the PS2 inherits that order, unmeasured on its own disc), or
                        // before it, as Pure's does.
                        match self.stereo_eye.get() {
                            // A stereo frame's eyes are lanes of their own.
                            Some(eye) => {
                                let lanes = super::bloom::Lanes {
                                    first: eye.index(),
                                    rects: &[viewport],
                                    area: viewport,
                                };
                                self.prepare_split_bloom(device, queue, encoder, view, lanes);
                            }
                            None => {
                                if let Some(bloom) = &self.bloom {
                                    bloom.prepare(device, queue, encoder, frame);
                                } else if let Some(bloom) = &self.ps2_bloom {
                                    bloom.prepare(device, queue, encoder, frame);
                                }
                                self.bloom_pending.set(true);
                            }
                        }
                    }
                    note_recorded(PassKind::Post);
                }
                // The borrowed zoom-streak ring (`BoostZoom`): after the bloom's prepare,
                // before the HUD.
                FinishPass::BoostZoom => {
                    finished.encoded |=
                        race.borrowed_zoom_tuning().is_some() && race.hd_zoom_frame().is_some();
                    self.run_boost_zoom(device, queue, over.encoder, view, viewport, race);
                    note_recorded(PassKind::BoostZoom);
                }
                // Motion blur, last: it smears the finished frame - but not the
                // Pulse glow, whose composite comes after the HUD - and it
                // runs before the caller composites the HUD over `view`, so the
                // readouts stay sharp however the world moves. `motion_blur` is the
                // strength read fresh off the settings this frame, so the row
                // applies live; at `off` the pass encodes nothing. The scene pass
                // above wrote the velocity buffer for it because the same strength
                // opened the gate before drawing - see `scene::velocity_gate`.
                FinishPass::MotionBlur => {
                    finished.blur = self.encode_motion_blur(
                        device,
                        queue,
                        over.encoder,
                        [view, velocity_view, depth_view],
                        viewport,
                        motion_blur,
                        blur_lens,
                        blur_timestamps.take(),
                    );
                    finished.encoded |= finished.blur;
                    note_recorded(PassKind::MotionBlur);
                }
                // Photo mode's picture controls, last of all: they grade and blur the finished
                // frame.
                FinishPass::PhotoFx => {
                    finished.encoded = true;
                    // The glow of Pulse, the PS2 and Pure is added after the HUD, past the
                    // controls. While a control is on it is added here instead, so the
                    // controls cover it as they cover HD's, which is composited before them
                    // (`docs/ui/photo-mode.md`, "Picture controls").
                    if self.glow_owed()
                        && race.photo_fx(crate::camera::NEAR_PLANE, self.far).is_some()
                    {
                        self.composite_bloom(over.encoder, view, viewport);
                    }
                    self.run_photo_fx(device, queue, over.encoder, view, viewport, race);
                    note_recorded(PassKind::PhotoFx);
                }
            }
        }
        oag_gpu::perfprobe::mark("post-chain");
        finished
    }

    /// One view's writes and choices, and its scene pass as a value for [`Recorder::record`]:
    /// everything [`Scene::render`] does before the pass. Its writes go through `uploads` (the
    /// queue, or the view's log under a split); its passes of other targets (the shadow maps,
    /// the advert cards, the behind-the-glass target) are recorded into `encoder`.
    pub(super) fn prepare_view<'a>(
        &'a self,
        uploads: &Uploads<'_>,
        encoder: &mut wgpu::CommandEncoder,
        PassTarget { view, timestamps }: PassTarget<'a>,
        race: &'a Race,
        plan: &Steps,
        settings: &ViewSettings<'_>,
    ) -> (ViewPass, ViewHandles<'a>) {
        let ViewSettings {
            fov,
            cull,
            pvs_cull,
            anim_seconds,
            shadows,
            camera_jitter,
            portal,
            ..
        } = *settings;
        // The scene blocks of the view being drawn: the craft it follows names them, so two
        // views of a frame never read or write the same one (`SceneBlocks`).
        let block = match portal {
            Some(_) => SceneBlocks::portal(),
            None => SceneBlocks::view(race.view.viewed_slot(&race.core)),
        };
        let queue = uploads;
        // The view's own camera and rectangle, from its entry in the frame's plan.
        let main = plan.main_view();
        // A split's views are planned before the first is drawn (`Scene::plan_split_frame`):
        // the camera the plan holds is the one this view draws with.
        debug_assert!(
            main.view == race.view.view(&race.core),
            "the frame plan's camera is not this view's",
        );
        let viewport = main.viewport;
        let aspect = portal.map_or(self.view_aspect(viewport.2, viewport.3), |p| p.aspect);
        let projection = main.projection;
        let view_projection = projection * main.view;
        // The previous tick's camera and model matrices, promoted from the
        // last frame that rendered a different tick - what every drawable's
        // `prev_mvp` velocity is measured against. See [`MotionState`].
        //
        // Shaken and widened views, so the buffer stays true screen motion for
        // the temporal upscaler; the blur subtracts the lens itself, `blur_lens`
        // below.
        if self.layer.get() == Layer::Whole {
            self.retire_split_histories();
            self.note_split_views(0, &[]);
        }
        // The laid mines' sizes before anything reads a mine's matrix: the motion snapshot, the shadow
        // casters and the draw all take them from the same step.
        let seconds = anim_seconds.unwrap_or_else(|| race.world_clock_seconds());
        self.anim_clock.set(seconds);
        let (_, laid) = race.detonator_mine_looks();
        if !laid.is_empty() {
            self.step_mine_envelopes(race, &laid, seconds);
        }
        let prev = MotionState::advance(
            &self.history().motion,
            race,
            &self.weapon_quads.draw,
            projection,
            view_projection,
            usize::from(race.core.sim.ship_count()),
        );
        let prev_vp = prev.view_projection;
        // The lens's own screen motion (the shake and the field of view), for the
        // blur - see `Race::lens_screen_motion`.
        let blur_lens = race.lens_screen_motion(projection, prev.projection, prev.shake);
        self.history().blur_lens.set(blur_lens);
        self.place_lens_flare(race, projection, viewport);
        self.place_wakes(race, projection, viewport);
        if portal.is_none() {
            self.place_bursts(race, projection, viewport);
        }
        self.place_shockwaves(race, projection);
        let frustum = cull.then(|| Frustum::from_view_projection(view_projection));
        self.write_spots_in_view(uploads, view_projection);
        // The same unjittered matrix, for the section boxes' view test.
        let section_view = view_projection;
        // Recorded before the offset is applied - see `Scene::record_frame`.
        self.record_frame(
            camera_jitter,
            race.view.projection(&race.core, aspect, self.far, fov),
            race.camera_view(),
            race.viewed_camera_cuts(),
        );
        // Above this line the camera is unjittered, below it is not, and the
        // frustum and the snapshot are above deliberately - see the call.
        let (view_projection, prev_vp) =
            self.jittered(camera_jitter, viewport, view_projection, prev_vp);
        // Swung onto the exit, what stands behind it clipped. The frustum and the section test
        // keep the plain matrix: the swing tilts the far plane.
        let view_projection = portal
            .and_then(|p| oag_mesh::camera::portal::oblique_near(p.projection, p.exit_plane?))
            .map_or(view_projection, |oblique| {
                oblique * race.view.view(&race.core)
            });
        // Tier one, built once a frame. Both sections come from the authored
        // spline rather than from the section boxes: a control point's
        // `section_id` is what the artists wrote, while a point-in-box test is
        // something this project invented.
        let visible_set = self
            .visibility
            .as_ref()
            .filter(|_| pvs_cull)
            .filter(|visibility| visibility.has_sections())
            .map(|visibility| race.visible_set(visibility, &section_view));
        // Tier one on a PS3 circuit, which partitions by chunk rather than by
        // section - see `oag_mesh::pvs::ChunkSet`. Located from world
        // positions rather than from spline sample ids because `track.pvs`
        // carries its own cell positions and is not indexed by the `.vex`
        // spline at all.
        let chunk_set = self.chunk_set(race, pvs_cull);
        // The animation clock, in seconds, from the tick and never the wall
        // clock - so a replay of the same tick draws the same frame. The
        // original passes every world mesh one clock that began when the
        // circuit loaded (`docs/ghidra/functions/psp-pulse-usa/texture-animation.md`,
        // the per-model clock), not the HUD clock, and each authored track wraps
        // on its own period, so a race has no global phase to keep in step.
        // [`Race::world_clock_seconds`] adds a comparison capture's measured
        // offset (zero in a race).
        //
        // `anim_seconds` overrides it, and is `None` in a race. It exists for a
        // comparison harness that needs to pin the animation phase
        // independently of the tick - `--anim-seconds`, the same flag and the
        // same meaning `oag-view` already has.
        //
        // **This replaced a `[graphics] animated_textures` boolean**, which
        // dated from when the animation was a guess at which surfaces scroll
        // and how fast. What draws now is the disc's own keyframe data, for
        // both mechanisms, so a boolean could only switch the reproduction
        // *off* - and since the `Anim Transform` port its name had quietly come
        // to cover trackside objects *moving* as well as surfaces scrolling. A
        // still-frame comparison wants a chosen time, not a freeze; a stale
        // `false` in a settings file wants nothing at all.
        let camera = prepare::ViewCamera {
            race,
            settings,
            block,
            seconds,
            projection,
            view_projection,
            prev_vp,
            section_view,
            prev: &prev,
            frustum: frustum.as_ref(),
        };
        // The plan's passes ahead of the view's scene pass, in the plan's order, each into a
        // target of its own.
        //
        // Two of them need the view's uniform writes: the glass draws with the composed scene
        // uniforms, and the probe blend takes its jobs from the hulls' uniforms. Both are
        // written when the first pass that needs them is reached, or after the loop. The scene
        // uniform reports a shadow strength only once the map has casters, so it is composed
        // after the shadow entry: composed before it, a first frame (the only one a
        // `--screenshot` draws) reads an empty map at zero strength.
        let mut composed: Option<prepare::ViewScenes> = None;
        let mut hulls_written = false;
        let mut behind_glass = SceneStats::default();
        oag_gpu::perfprobe::mark("camera");
        while let Some(pass) = plan.next_prepare() {
            match pass {
                PreparePass::ShadowMaps => {
                    self.render_shadow_passes(uploads, encoder, race, shadows, frustum.as_ref());
                    oag_gpu::perfprobe::mark("shadow-maps");
                    note_recorded(PassKind::ShadowMaps);
                }
                PreparePass::AdvertCards => {
                    let (set, chunks) = (visible_set.as_ref(), chunk_set.as_ref());
                    let frustum = frustum.as_ref();
                    // The cards draw into textures of their own with passes of their own, on the
                    // queue itself: frame work, which the first view of a split does, and the first
                    // view's writes are never kept for later (`Scene::render_slots`).
                    // Only a whole picture knows every view that samples the cards this frame: a split's
                    // later views and a later window read what the first left. A portal view reads last
                    // frame's cards and may show a card stale or blank, which is accepted
                    // (`docs/rendering/frame-thread-cpu.md`, "Advert cards: drawn only when shown").
                    let seen = (self.layer.get() == Layer::Whole).then(|| crate::adverts::Seen {
                        track: &self.track,
                        sections: self.visibility.as_ref().map(|v| &v.sections),
                        set,
                        chunks,
                        frustum,
                    });
                    let rest = self.is_second_eye();
                    crate::adverts::render(
                        &self.adverts,
                        uploads.queue(),
                        encoder,
                        seconds,
                        (race, anim_seconds),
                        seen,
                        rest,
                    );
                    if !rest {
                        if let Some(screens) = &self.video_screens {
                            // The second eye's own visible set is not known yet, so its frustum
                            // alone culls.
                            let other = self.second_eye_frustum.get();
                            let second = seen.filter(|_| self.is_first_eye()).map(|seen| {
                                crate::adverts::Seen {
                                    set: None,
                                    chunks: None,
                                    frustum: other.as_ref(),
                                    ..seen
                                }
                            });
                            screens.upload(uploads.queue(), seconds, seen, second);
                        }
                        self.frame_work.update(|w| super::FrameWork {
                            advert_cards: w.advert_cards + 1,
                            ..w
                        });
                    }
                    oag_gpu::perfprobe::mark("scenery-anims");
                    note_recorded(PassKind::AdvertCards);
                }
                PreparePass::Glass(glass) => {
                    let scenes =
                        composed.get_or_insert_with(|| self.compose_view_scenes(uploads, &camera));
                    behind_glass = self.render_behind_glass(
                        uploads,
                        encoder,
                        block,
                        &scenes.scene,
                        (
                            section_view,
                            race.view.camera_position(&race.core),
                            seconds,
                            glass.role != ViewRole::Reflection { drawn: false },
                        ),
                        TrackCull {
                            sections: self.visibility.as_ref().map(|v| &v.sections),
                            set: visible_set.as_ref(),
                            chunks: chunk_set.as_ref(),
                            frustum: frustum.as_ref(),
                        },
                    );
                    oag_gpu::perfprobe::mark("glass");
                    note_recorded(PassKind::Glass);
                }
                PreparePass::ProbeBlend => {
                    let scenes =
                        composed.get_or_insert_with(|| self.compose_view_scenes(uploads, &camera));
                    if !std::mem::replace(&mut hulls_written, true) {
                        self.write_view_hulls(uploads, &camera, scenes);
                    }
                    // The blend of the hulls' environment probes those uniforms name.
                    if let Some(probes) = &self.env_probes {
                        probes.flush(uploads, encoder);
                    }
                    note_recorded(PassKind::ProbeBlend);
                }
            }
        }
        let scenes = composed.unwrap_or_else(|| self.compose_view_scenes(uploads, &camera));
        if !hulls_written {
            self.write_view_hulls(uploads, &camera, &scenes);
        }
        let weapon_scene = scenes.weapon_scene;
        self.upload_falls(
            queue,
            view_projection,
            &scenes.scene.fog,
            seconds,
            visible_set.as_ref(),
        );
        // Cleared by the scene uniforms' composition.
        let mut scratch = self.scratch.borrow_mut();
        let super::Scratch {
            vertices,
            flares,
            trail,
            additive,
            alpha,
            cannon_bolt,
            cannon_flash,
            pads_ready,
            recoloured,
        } = &mut *scratch;
        let (set, chunks) = (visible_set.as_ref(), chunk_set.as_ref());
        // How many slots this race fills, which bounds every per-craft loop from
        // here down: the scene always holds a full grid's worth of drawables and a
        // time trial fields one craft.
        let drawn = usize::from(race.core.sim.ship_count());
        let lod_eye = race.lod_eye(aspect, fov);
        self.select_lod(block, race, lod_eye);
        // The flaps move in *model* space, before the ship's own matrix, so
        // this is a vertex write and not a second uniform - see
        // `Drawable::deflect_airbrakes`. Unconditional rather than
        // change-gated: two kilobytes a frame is cheaper than the state needed
        // to know they have not moved, and a gate would have to be invalidated
        // by anything that ever rebuilds the buffer.
        let mut stowed = self.flaps_stowed.get();
        for (slot, ship) in self.ships.iter().enumerate().take(drawn) {
            let [left, right] = race.airbrake_flaps_of(slot);
            let swung = left != 0.0 || right != 0.0;
            // A person's craft every frame; any other craft only to fold a flap that was
            // left deflected (its seat went to the AI) back to rest, once.
            if race.core.sim.world.person_flown(slot) || swung || !stowed[slot] {
                ship.deflect_airbrakes(queue, left, right, recoloured);
                stowed[slot] = !race.core.sim.world.person_flown(slot) && !swung;
            }
        }
        self.flaps_stowed.set(stowed);
        // The shield shell: the craft's own matrix with a uniform swell on top,
        // and its colour written into the vertex buffer.
        //
        // **The scale is applied on the right**, after the craft's rotation and
        // translation, so it grows the shell about the hull's own origin rather
        // than sliding it along the world axes. The original composes the same
        // way - its update builds a scale matrix from the identity basis and
        // installs it under the craft's node.
        //
        // Skipped while invisible rather than written and left undrawn, the same
        // as the plume: there is nothing for stale buffer contents to affect,
        // and a shell that is not up is the common case for every craft in every
        // race.
        for (slot, shell) in self.shield.iter().enumerate().take(drawn) {
            // `None` is a slot whose source ships no shell under either name -
            // a reported absence, not a hidden one. See `livery::shield::shell`.
            let Some(shell) = shell else {
                continue;
            };
            if !race.core.sim.ship_active(slot) || !shell_visible(race, slot) {
                continue;
            }
            // The swell at the draw alpha (`Race::shield_scale_of`).
            let scale = Mat4::from_scale(Vec3::splat(race.shield_scale_of(slot)));
            // The previous pose composed with *this* frame's swell: the
            // shell's velocity is its craft's, and folding the swell delta
            // in would smear a stationary shell for growing.
            shell.write(
                queue,
                view_projection,
                race.view.ship_model_matrix_of(&race.core, slot) * scale,
                prev_vp * prev.ship(slot, race) * scale,
            );
            shell.tint(
                queue,
                race.view.shell_colour_of(&race.core, slot),
                recoloured,
            );
            // The authored `u` scroll, on the global clock (shield-pickup.md).
            shell.write_anims(queue, seconds);
        }
        // The cockpit sphere replaces the player's shell (`ShipShield_Update` draws one
        // *or* the other), at `cockpit_scale`, the recovered `1.8` times the shell's own,
        // so it encloses a camera sitting inside the hull.
        if let Some(sphere) = &self.shield_cockpit
            && cockpit_shield_visible(race)
        {
            let state = race.shield_of(0);
            // `ShipShield::cockpit_scale` at the draw alpha's swell.
            let scale = race.shield_scale_of(0) * oag_fx::shield::COCKPIT_SCALE;
            let scale = Mat4::from_scale(Vec3::splat(scale));
            sphere.write(
                queue,
                view_projection,
                race.view.ship_model_matrix_of(&race.core, 0) * scale,
                prev_vp * prev.ship(0, race) * scale,
            );
            sphere.tint(queue, state.colour(), recoloured);
        }
        self.write_absorb_overlays(
            race,
            queue,
            view_projection,
            prev_vp,
            &prev,
            block,
            crate::drawable::TrackCull {
                sections: self.visibility.as_ref().map(|v| &v.sections),
                set,
                chunks,
                frustum: frustum.as_ref(),
            },
            recoloured,
        );
        self.write_absorb_shells(race, queue, view_projection, prev_vp, &prev, recoloured);
        self.write_ghost(race, queue, view_projection, prev_vp);
        oag_gpu::perfprobe::mark("ship+shield-write");
        let (rocket_matrices, ball_matrices, mine_matrices, bomb_matrices, cannon_matrices) = self
            .write_weapon_models(
                race,
                &prev,
                seconds,
                &super::weapon_models::WeaponWrite {
                    queue,
                    view_projection,
                    prev_vp,
                    scene: &weapon_scene,
                },
            );
        let plasma_blast_active =
            self.write_plasma_blasts(race, queue, view_projection, &weapon_scene);
        let disruptor_halo_active =
            self.write_disruptor_halos(race, queue, view_projection, &weapon_scene);
        let disruptor_craft_active =
            self.write_disruptor_craft_fx(race, queue, view_projection, seconds, &weapon_scene);
        let blasts_active =
            self.write_bomb_blasts(race, queue, view_projection, seconds, &weapon_scene);
        let leach_balls = self.write_leach_ball(race, queue, view_projection, &weapon_scene);
        // Same model matrix as the ship: the original parents the plume to the
        // craft, not to the flare - see `Loaded::boost_model`. Skipped while
        // hidden rather than written and left undrawn, since there is nothing
        // for the stale buffer contents to affect either way.
        //
        // The UVs are the authored ones, scrolled: the plume draws under
        // `TEXMAPMODE` 0 (settled live - mesh-draw.md, "The plume is replayed
        // under `TEXMAPMODE` 0"), sampling its authored coordinates through
        // the keyframed `TEXSCALE`/`TEXOFFSET` transform the file itself
        // carries. Not `oag_render::texgen`:
        // texgen's environment mapping is real but belongs to the
        // transparent-pass bracket, which the plume is not inside.
        //
        // The clock is the plume's own life timer, not the race clock: the
        // original's updater receives `flare+0x88` verbatim (measured at its
        // entry, t == the timer on every hit), and that field resets to 0 at
        // each reveal. So every boost plays the 90-frame track exactly once -
        // bright first key at reveal, darkening as it fades, clamped at the
        // last key just as the plume hides (`PLUME_SECONDS` and the track
        // span are both 1.5 s, by authoring, not coincidence). A free-running
        // clock here is visibly wrong in both directions: a boost can start
        // mid-ramp already faded, and one that outlives the wrap re-brightens
        // as a second pulse. `Exhaust::plume_timer` carries exactly the
        // original's reset-at-reveal semantics.
        //
        // **Per craft, and each on its own timer.** Eight craft can be mid-boost
        // at once and their reveals are independent, so the sample time is that
        // craft's `plume_timer` rather than one shared clock. Indexed by slot -
        // not `zip`ped over `ship_model_matrices`, which filters inactive craft
        // and so does not keep slot alignment.
        // The always-on flame, on the craft's own matrix and nothing else: its
        // vertices were already moved to the `Engine Flare` locator at load, so
        // it rides the hull exactly as the plume does. See
        // `oag_livery::flare::per_team` for why the placement is baked.
        for (slot, flare) in self.flares.iter().enumerate().take(drawn) {
            let Some(flare) = flare else {
                continue;
            };
            if !race.ship_drawn(slot) {
                continue;
            }
            // HD breathes the flame with the craft: `EngineFlare_PlaceShapes`
            // scales `EF_Main` by the smoothed throttle plus the boost blend,
            // about the nozzle the model is baked at. Identity when the HD
            // exhaust is not active - the flame then draws as authored, and
            // the load report already carries what is missing.
            let flame = hd_flame_transform(race, slot, false, self.flare_origins[slot].always);
            let model = race.view.ship_model_matrix_of(&race.core, slot) * flame;
            // This frame's flame scale on the previous pose, like the shell's
            // swell: the flame's velocity is its craft's.
            flare.write(
                queue,
                view_projection,
                model,
                prev_vp * prev.ship(slot, race) * flame,
            );
        }
        // The five spikes, each on its own flicker scale: split out of the
        // groups above, so they get no part of those groups' length scale.
        for (slot, spikes) in self.flare_spikes.iter().enumerate().take(drawn) {
            if !race.ship_drawn(slot) {
                continue;
            }
            for spike in spikes {
                if spike.boost && !spike_boost_visible(race, slot) {
                    continue;
                }
                let flame = spike_part_transform(
                    race,
                    slot,
                    spike.scale,
                    spike.boost,
                    spike.index,
                    spike.origin,
                );
                spike.drawable.write(
                    queue,
                    view_projection,
                    race.view.ship_model_matrix_of(&race.core, slot) * flame,
                    prev_vp * prev.ship(slot, race) * flame,
                );
            }
        }
        for (slot, boost) in self.boost.iter().enumerate().take(drawn) {
            // `None` is a slot whose *team* ships no plume, which is a
            // reported absence rather than a hidden one - see `livery::plume`.
            let Some(boost) = boost else {
                continue;
            };
            // An inactive slot has nothing current to sample - its craft is
            // out of the race, not merely hidden. See `RaceSim::ship_active`.
            if !race.core.sim.ship_active(slot) {
                continue;
            }
            // Two reveals, per source. HD's plume has **no** visibility gate:
            // `EngineFlare_PlaceShapes` scales `EF_Boost`'s length by
            // `blend * 2.0` unconditionally, so it grows out of the nozzle
            // while the boost timer holds the blend at 1.0 and collapses back
            // over ~10 ticks after - `hd::Flame` is that state machine. The
            // PSP/PS2 plume keeps the recovered `plume_visible` reveal.
            if race.hd_trail_active() {
                if !race.hd_flame_of(slot).boost_visible() {
                    continue;
                }
            } else if !race.exhaust_of(slot).plume_visible() {
                continue;
            }
            let flame = hd_flame_transform(race, slot, true, self.flare_origins[slot].boost);
            let model = race.view.ship_model_matrix_of(&race.core, slot) * flame;
            boost.write(
                queue,
                view_projection,
                model,
                prev_vp * prev.ship(slot, race) * flame,
            );
            let (scale, offset) = match self.boost_uv_transforms.get(slot).and_then(Option::as_ref)
            {
                Some(transform) => {
                    let t = race.exhaust_of(slot).plume_timer() * 60.0;
                    (transform.scale.sample(t), transform.offset.sample(t))
                }
                None => ((1.0, 1.0), (0.0, 0.0)),
            };
            boost.apply_uv_transform(queue, scale, offset);
            // **The PS2 plume is two nozzle flares on moving anchors; the PSP
            // one is loose geometry with none.** Both meshes of every PS2
            // `shipboost.vex`/`Zoneboost.vex` sit under an `Anim Transform`,
            // so they are baked in that node's space (`mesh::anim_node`) and
            // this table is what puts them back at the nozzles - all twelve
            // teams, at roughly `(+-1.0, -0.2, -6.5)`. Leaving it identity, as
            // this loop used to, drew both fins on top of each other at the
            // craft's own origin, several units forward of the engines. A PSP
            // plume carries no `Anim Transform` at all, so this early-returns
            // there and the PSP picture is untouched.
            //
            // **The clock is the shared race clock, not the plume's own
            // reveal timer** - recovered, confidence 90, not the earlier
            // approximate fit. `AnimTransform_Update` (`0x001d0350` in
            // `ps2-pulse-eu`) is the per-frame driver for every `Anim
            // Transform` node on the disc, plume anchors included: it reads
            // one shared session clock (`g_ingame`, with a fallback global,
            // neither per-object), advances it, and wraps it at the node's
            // own `LoopEnd` through `fmodf`. See
            // `docs/ghidra/functions/ps2-pulse-eu/anim-transform.md`. This
            // is the same clock every other `Anim Transform` node in this
            // frame already rides - `seconds`, below - so the plume anchors
            // were the one outlier still wired to a per-craft timer. Unlike
            // the UV scroll above, there is no independent evidence the
            // node clock ever resets per reveal; the disc drives it exactly
            // like scenery.
            //
            // Seconds, not frames. `vex::AnimTransform::sample` takes seconds
            // and wraps at the track's own `loop_seconds`, where the UV track
            // above takes 60 Hz frames and clamps.
            boost.write_node_anims(queue, seconds);
        }
        oag_gpu::perfprobe::mark("rockets+plumes");
        if let Some(collision) = &self.collision {
            collision.write(queue, view_projection, Mat4::IDENTITY, prev_vp);
        }
        // The Quake's ripple, then the pads' uniforms and the weapon pads'
        // tint, in that order - see `Scene::write_road`.
        self.write_road(
            queue,
            race,
            seconds,
            (view_projection, prev_vp),
            pads_ready,
            recoloured,
        );
        // **A speed pad is not recoloured at all, on any title.** Its class'
        // own `update` slot, `Pad_UpdateRefreshTimer` (`0x089265f0`,
        // `docs/ghidra/functions/psp-pulse-usa/pads.md`), decrements a timer
        // and writes no colour, so the original never overrides what the
        // artists painted - and what they painted is the whole picture on
        // every title measured: Pulse's `flicker1nonalpha_GLOW.tga` is the
        // gold chevron, HD's `ds_speedup_cs.gtf` the blue one. See
        // `docs/rendering/pads.md`.
        oag_gpu::perfprobe::mark("pads+tint");
        // The camera's own axes, read out of the view matrix: for a view matrix
        // `V`, world-space right and up are rows 0 and 1 of its rotation part.
        // Building the quad from these is what makes it face the viewer, and it is
        // the whole reason this is world-space rather than the original's
        // post-projection sprite.
        let camera = race.view.view(&race.core);
        let right = Vec3::new(camera.x_axis.x, camera.y_axis.x, camera.z_axis.x);
        let up = Vec3::new(camera.x_axis.y, camera.y_axis.y, camera.z_axis.y);
        // One flare and one ribbon per craft, the player's first, all in the two
        // buffers `exhaust::Pipeline` owns - a flare is six vertices and a ribbon
        // is a fixed 648, so eight of each is one upload and one draw call apiece
        // rather than eight. The budgets are sized for exactly this: see
        // `exhaust::MAX_SPRITES`' table and `exhaust::MAX_TRAILS`.
        //
        // **The player's own flare is not skipped in the cockpit view**, and that
        // is deliberate rather than overlooked: the nozzle sits behind the eye, so
        // it falls outside the frustum on its own. See `RaceView::draws_own_ship`,
        // which skips the *hull* because a hull drawn around the camera really
        // does put polygons across the middle of the screen.
        oag_gpu::perfprobe::mark("pre-exhaust");
        // With the ribbons first the engine flares are queued among the circuit's blended list,
        // by the depth of the nozzle (`ExhaustFlare_Submit`), and the pass draws them there;
        // otherwise they stay in the sprite buffer and draw after it.
        let ribbon_first = race.ribbons_first();
        let blended_after_craft = race.blended_after_craft();
        let plane = [
            section_view.x_axis.w,
            section_view.y_axis.w,
            section_view.z_axis.w,
            section_view.w_axis.w,
        ];
        // The list-B depth the circuit's meshes are keyed at is scaled by `fov / 65`; a flare's
        // is not. `blended_view` below carries the scale, `plane` here does not. The scale only
        // matters to the picture where the flares are queued among the list-B meshes, so it is
        // applied there alone.
        let list_b_depth_scale = if ribbon_first {
            race.camera_fov_degrees() / oag_mesh::mesh::REFERENCE_FOV_DEGREES
        } else {
            1.0
        };
        let mut flare_keys = Vec::new();
        for slot in 0..drawn {
            // Per craft, unlike the nozzle check below - an inactive slot is
            // out of the race regardless of what its model authors. `continue`
            // rather than `break`: the slots after it can still be racing.
            // See `RaceSim::ship_active`.
            if !race.core.sim.ship_active(slot) {
                continue;
            }
            // No locator, nothing drawn - rather than a flare at the origin.
            // `break` rather than `continue` because the whole field shares one
            // model, so a missing `Engine Flare` node is missing for every craft.
            let Some(nozzle) = race.view.nozzle_of(&race.core, slot) else {
                break;
            };
            let exhaust = race.exhaust_of(slot);
            // HD never gets the quad: its flare is the authored shapes and
            // the sprite, and `Race::engine_flare_effect` is false there
            // because HD does not play the PS2 particle either.
            // The flare quad only where the source authors no effect for it
            // - see `Race::engine_flare_effect` - and not on a wreck, which
            // shows none on a running original (`scene::wreck`). The ribbon always.
            if !race.hd_trail_active()
                && !race.engine_flare_effect()
                && crate::craft_edges::dressing(
                    self.wrecks.hull(slot).is_some(),
                    &race.core.sim,
                    slot,
                )
                .flare
            {
                super::scratch::queue_flare(
                    ribbon_first,
                    &exhaust.vertices(nozzle, right, up),
                    oag_mesh::mesh::flare_key(plane, nozzle.to_array()),
                    vertices,
                    (flares, &mut flare_keys),
                );
            }
            // HD's sprite flare - Engine_Flare_Rich.gtf, enabled by the
            // disc's own tuning file - is the bright core the exhaust's
            // "solidity" comes from; the flare texture slot holds it on HD.
            if !(race.sprite_hidden_on_a_wreck() && self.is_wrecked(race, slot)) {
                vertices.extend_from_slice(&race.hd_sprite_quad(slot, right, up, section_view));
            }
            // Wipeout HD draws its own measured tube - three fins over a
            // 54-sample ring, extruded in the craft's frame rather than the
            // camera's - and every other source the PSP preset's ribbon.
            if race.hd_trail_active() {
                race.extend_hd_trail_vertices(trail, slot);
            } else {
                exhaust.extend_trail_vertices(
                    trail,
                    race.trail_head_of(slot),
                    right,
                    up,
                    race.view.trail_law(),
                );
            }
        }
        // Only the billboard *fallback*, per kind: a body whose own model did
        // not load, or a Missile whose title authors no head.
        vertices.extend(race.projectile_sprites(right, up, |kind| match kind {
            oag_tables::weapons::Weapon::Rocket => !self.rockets.is_empty(),
            oag_tables::weapons::Weapon::Mine => !self.mines.is_empty(),
            oag_tables::weapons::Weapon::Bomb => !self.bombs.is_empty(),
            oag_tables::weapons::Weapon::Cannon => !self.cannon_rounds.is_empty(),
            oag_tables::weapons::Weapon::Plasma => !self.plasma_blast.ball.is_empty(),
            oag_tables::weapons::Weapon::Shuriken => !self.plasma_blast.shuriken.is_empty(),
            oag_tables::weapons::Weapon::Missile => !self.plasma_blast.missile_head.is_empty(),
            _ => false,
        }));
        self.gather_cannon_quads(race, right, up, cannon_bolt, cannon_flash);
        oag_gpu::perfprobe::mark("exhaust-gather");
        // Shared by every upload below - `to_cols_array_2d` is otherwise
        // recomputed once per pipeline for the same one matrix.
        let vp = view_projection.to_cols_array_2d();
        self.exhaust.borrow_mut().upload(
            queue,
            &vp,
            race.view.camera_position(&race.core),
            vertices,
            flares,
            trail,
        );
        self.clouds.borrow_mut().upload(
            queue,
            &vp,
            race.core.sim.world.tick,
            &race.view.camera_frame(&race.core),
            visible_set.map_or(oag_vex::pvs::ALL_VISIBLE, |set| set.mask()),
            race.view.draw_alpha(),
        );
        oag_gpu::perfprobe::mark("exhaust-upload");
        if portal.is_some() {
            // Such a view has no pass over its scene, so these draw with its other particles.
            race.extend_burst_vertices(additive, alpha, right, up);
        }
        self.upload_particles(race, queue, &vp, right, up, additive, alpha);
        self.upload_mist(race, queue, 1.0 / projection.y_axis.y);
        self.upload_cannon_quads(queue, &vp, cannon_bolt, cannon_flash);
        self.upload_beam(race, queue, &vp);
        self.upload_ribbons(race, queue, &vp);
        if portal.is_none() {
            self.upload_mod_shaders(race, queue, &vp);
        }

        // Both shadow tiers' geometry - its own file, see `frame/shadow.rs`.
        self.upload_shadow_geometry(queue, &vp, race, shadows);
        oag_gpu::perfprobe::mark("shadow-gather");

        oag_gpu::perfprobe::mark("psys-gather");
        // Under the HD chain the whole scene draws into its linear float
        // target instead of the caller's view; the chain's own encode pass is
        // what reaches `view`, after the read bloom. See `Self::hd`.
        let target = match portal {
            Some(_) => view,
            None => self.linear_scene_view().unwrap_or(view),
        };
        uploads.flush();
        // What the pass draws, in its order: `plan_draws` decides it from the race and what the
        // frame's uploads wrote, and the recorder looks each draw up.
        let draws = plan_draws(&ViewFacts {
            race,
            frustum: frustum.as_ref(),
            roster: &self.roster(),
            live: Live {
                rockets: rocket_matrices.len(),
                mines: mine_matrices.len(),
                bombs: bomb_matrices.len(),
                cannon_rounds: cannon_matrices.len(),
                plasma_balls: ball_matrices.len(),
                shurikens: race.shuriken_model_matrices().len(),
                missile_heads: race.missile_head_model_matrices().len(),
                leach_balls,
                detonator_flashes: race.detonator_flash_matrices(&self.weapon_quads.draw).len(),
                detonator_pads: self.bomb_blast.detonator.pad.len(),
                plasma_blasts: &plasma_blast_active,
                disruptor_halos: &disruptor_halo_active,
                disruptor_craft: &disruptor_craft_active,
                bomb_blasts: &blasts_active,
            },
            ribbon_first,
            blended_after_craft,
        });
        let lists = self.take_view_lists();
        let mut shadow_runs = lists.shadow_runs;
        self.shadow_runs(&mut shadow_runs);
        let (effects, drawers) = self.effects_drawn();
        let pass = ViewPass {
            layer: self.layer.get(),
            resolves: self.view_resolves.get(),
            block,
            viewport,
            eye: race.view.camera_position(&race.core),
            blended_view: oag_mesh::mesh::BlendedView {
                depth_plane: plane.map(|row| row * list_b_depth_scale),
                eye: race.view.camera_position(&race.core).to_array(),
            },
            foliage_depth: race.writes_foliage_depth() && self.foliage_ready(),
            flare_keys,
            frustum,
            visible_set,
            chunk_set,
            draws,
            effects,
            ribbon_first,
            blended_after_craft,
            shadow_runs,
            opaque_order: std::cell::Cell::new(lists.opaque_order),
            ghost: self.ghost_draw(race, lod_eye),
            stats: behind_glass,
            blur_lens,
        };
        let handles = ViewHandles {
            target,
            timestamps,
            drawers,
        };
        (pass, handles)
    }
}

mod anims;
mod attachments;
mod beam;
mod hull_cache;
pub(super) mod lamp_shadow;
mod lod;
mod particles;
mod prepare;
mod road;
mod shadow;
pub(super) use attachments::{depth_texture, msaa_color_texture, transient_saves_memory};
pub(super) use hull_cache::HullCache;
pub(super) use shadow::{ShadowGathered, ShadowRank};
