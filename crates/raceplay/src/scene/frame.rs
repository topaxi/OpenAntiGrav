//! Drawing one frame of a race: [`Scene::render`] and the two attachments it
//! draws into.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/scene.rs`.

use super::super::*;
use super::Scene;
use super::motion::MotionState;
use super::record::{Draw, DrawList, ViewPass};
use super::viewports::Layer;

mod craft;
use craft::{
    cockpit_shield_visible, hd_flame_transform, shell_visible, spike_boost_visible,
    spike_part_transform,
};

/// What a view is drawn with besides its camera and its rectangle: [`Scene::render`]'s
/// arguments of that kind, read fresh off the settings each frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct ViewSettings<'a> {
    pub(super) fov: oag_display::display::Fov,
    pub(super) cull: bool,
    pub(super) pvs_cull: bool,
    pub(super) anim_seconds: Option<f32>,
    pub(super) shadows: oag_display::display::Shadows,
    pub(super) camera_jitter: Option<u32>,
    pub(super) zone_spectrum: &'a [f32],
    /// `Some` for the secondary view (`scene::portal_view`).
    pub(super) portal: Option<PortalPass>,
}

/// What a view drawn through a portal takes from the view it stands in for.
#[derive(Clone, Copy, Debug)]
pub(super) struct PortalPass {
    /// The aspect of that view, not of the texture: a point of the surface lands on the same
    /// texture coordinate as on the screen.
    pub(super) aspect: f32,
    /// That view's projection.
    pub(super) projection: Mat4,
    /// The exit's plane in eye space: nothing behind it is drawn.
    pub(super) exit_plane: oag_core::math::Vec4,
}

impl Scene {
    /// `lights` with the Detonator cannon's own appended: the muzzles are the loaded hulls'.
    fn with_detonator_lights(
        &self,
        mut lights: Vec<mesh_render::SpuLight>,
        race: &Race,
    ) -> Vec<mesh_render::SpuLight> {
        lights.extend(race.detonator_cannon_lights(&self.weapon_quads.draw));
        lights
    }

    /// Which of a PS3 circuit's chunks the viewed seat's craft and camera may draw: tier one on
    /// a circuit that partitions by chunk rather than by section (`oag_render::pvs::ChunkSet`).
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
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        race: &Race,
        viewport: (f32, f32, f32, f32),
        fov: oag_display::display::Fov,
        cull: bool,
        pvs_cull: bool,
        anim_seconds: Option<f32>,
        motion_blur: oag_display::display::MotionBlur,
        shadows: oag_display::display::Shadows,
        camera_jitter: Option<u32>,
        zone_spectrum: &[f32],
        timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
        blur_timestamps: Option<oag_post::motion_blur::ChainTimestamps<'_>>,
        hd_bloom_timestamps: Option<oag_post::hd_bloom::ChainTimestamps<'_>>,
    ) -> SceneStats {
        let settings = ViewSettings {
            fov,
            cull,
            pvs_cull,
            anim_seconds,
            shadows,
            camera_jitter,
            zone_spectrum,
            portal: None,
        };
        // A view of a split asks before its first view (`Scene::render_slots`).
        if matches!(self.layer.get(), Layer::Whole | Layer::Window) && self.does_frame_work() {
            let drawn = [(race.view.viewed_slot(&race.core), viewport)];
            self.draw_portal_view(device, queue, race, &drawn, &settings);
        }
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
        let pass = self.prepare_view(
            &uploads, encoder, view, race, viewport, &settings, timestamps,
        );
        // The passes so far (shadow maps, sun occlusion, adverts) are finished on another
        // thread while the race pass records, and the race pass while the post chain does,
        // when the frame loop opened a split frame (`oag_gpu::split_finish`).
        oag_gpu::split_finish::split(device, encoder);
        let mut stats = self.recorder().record(&pass, encoder);
        oag_gpu::split_finish::split(device, encoder);
        oag_gpu::perfprobe::mark("scene-pass");
        let blur_lens = pass.blur_lens;
        self.keep_view_lists(pass);
        let (hd_bloom_encoded, blur_encoded) = self.finish_view(
            device,
            queue,
            encoder,
            view,
            race,
            viewport,
            (motion_blur, blur_lens),
            blur_timestamps,
            hd_bloom_timestamps,
        );
        stats.hd_bloom_encoded |= hd_bloom_encoded;
        stats.blur_encoded = blur_encoded;
        oag_gpu::perfprobe::mark("post-chain");
        *self.upload_staging.borrow_mut() = uploads.into_staging();
        stats
    }

    /// What follows a view's scene pass, recorded into `encoder`: HD's or Omega's chain or the
    /// PSP bloom's prepare for a whole picture, the borrowed boost zoom, and the motion blur
    /// (`blur` is its strength and the lens motion it takes out). Returns whether HD's chain
    /// and the blur were encoded.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_view(
        &self,
        device: &wgpu::Device,
        queue: &dyn oag_gpu::writes::Writes,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        race: &Race,
        viewport: (f32, f32, f32, f32),
        (motion_blur, blur_lens): (oag_display::display::MotionBlur, Mat4),
        blur_timestamps: Option<oag_post::motion_blur::ChainTimestamps<'_>>,
        hd_bloom_timestamps: Option<oag_post::hd_bloom::ChainTimestamps<'_>>,
    ) -> (bool, bool) {
        let mut hd_bloom_encoded = false;
        // The wakes bend the resolved scene, and the sun flare draws over it, ahead of every post
        // pass and the HUD.
        let over = &mut super::lens_flare::OverScene {
            device,
            queue,
            encoder,
            view,
        };
        self.encode_wakes(over);
        self.encode_lens_flare(over);
        self.encode_sun_flare(over);
        let depth_view = &self.attachment_views.depth;
        let velocity_view = &self.attachment_views.velocity;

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
        // ([`Race::hd_zoom_frame`] reads the view being drawn).
        let layer = self.layer.get();
        let whole = matches!(layer, Layer::Whole | Layer::Window);
        if self.hd.is_some() {
            if whole {
                if race.picture_is_still() {
                    self.settle_hd_exposure();
                }
                self.run_hd(
                    queue,
                    encoder,
                    view,
                    viewport,
                    race.hd_zoom_frame(),
                    hd_bloom_timestamps,
                );
                hd_bloom_encoded = true;
            }
        } else if let Some(omega) = &self.omega {
            // Omega's tone map: the executable's exposure and curve over the
            // linear scene, encoded into `view`. See `Self::omega`.
            if whole {
                if race.picture_is_still() {
                    omega.settle_again(queue);
                }
                self.run_omega(omega, device, queue, encoder, view, viewport, true);
            }
        } else if let Some(wo) = &self.wo {
            // 2048's gate, blurs and composite over the linear scene, at the
            // exposure it steps once a frame. See `Self::wo`.
            if whole {
                if race.picture_is_still() {
                    wo.settle_again();
                }
                wo.set_zone(self.zone_composite());
                self.hand_shockwaves(wo, self.history());
                wo.run_blurred(
                    device,
                    queue,
                    encoder,
                    view,
                    (
                        (viewport.0, viewport.1),
                        (viewport.2 as u32, viewport.3 as u32),
                    ),
                    self.scene_blur.get(),
                );
            }
        } else if (self.bloom.is_some() || self.ps2_bloom.is_some())
            && whole
            && !self.bloom_off.get()
        {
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
            // The composite waits for the HUD: the caller runs
            // `Scene::composite_bloom` after drawing it, as Pulse PSP's queue
            // order does (`bloom.md`, "The bloom draws over the HUD"). The PS2
            // inherits that order, unmeasured on its own disc.
            if let Some(bloom) = &self.bloom {
                bloom.prepare(device, queue, encoder, frame);
            } else if let Some(bloom) = &self.ps2_bloom {
                bloom.prepare(device, queue, encoder, frame);
            }
            self.bloom_pending.set(true);
        }
        // The borrowed zoom-streak ring (`BoostZoom`): after the bloom's prepare, before the HUD.
        self.run_boost_zoom(device, queue, encoder, view, viewport, race);
        // Motion blur, last: it smears the finished frame - but not the
        // Pulse glow, whose composite comes after the HUD - and it
        // runs before the caller composites the HUD over `view`, so the
        // readouts stay sharp however the world moves. `motion_blur` is the
        // strength read fresh off the settings this frame, so the row
        // applies live; at `off` the pass encodes nothing. The scene pass
        // above wrote the velocity buffer for it because the same strength
        // opened the gate before drawing - see `scene::velocity_gate`.
        let blur_encoded = self.encode_motion_blur(
            device,
            queue,
            encoder,
            [view, velocity_view, depth_view],
            viewport,
            motion_blur,
            blur_lens,
            blur_timestamps,
        );
        // Photo mode's picture controls, last of all: they grade and blur the finished frame.
        if whole {
            // The glow of Pulse, the PS2 and Pure is added after the HUD, past the controls. While
            // a control is on it is added here instead, so the controls cover it as they cover
            // HD's, which is composited before them (`docs/ui/photo-mode.md`, "Picture controls").
            if self.bloom_pending.get()
                && race.photo_fx(crate::camera::NEAR_PLANE, self.far).is_some()
            {
                self.composite_bloom_now(encoder, view, viewport);
            }
            self.run_photo_fx(device, queue, encoder, view, viewport, race);
        }
        oag_gpu::perfprobe::mark("post-chain");
        (hd_bloom_encoded, blur_encoded)
    }

    /// One view's writes and choices, and its scene pass as a value for [`Recorder::record`]:
    /// everything [`Scene::render`] does before the pass. Its writes go through `uploads` (the
    /// queue, or the view's log under a split); its passes of other targets (the shadow maps,
    /// the advert cards, the behind-the-glass target) are recorded into `encoder`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_view<'a>(
        &'a self,
        uploads: &Uploads<'_>,
        encoder: &mut wgpu::CommandEncoder,
        view: &'a wgpu::TextureView,
        race: &'a Race,
        viewport: (f32, f32, f32, f32),
        settings: &ViewSettings<'_>,
        timestamps: Option<wgpu::RenderPassTimestampWrites<'a>>,
    ) -> ViewPass<'a> {
        let ViewSettings {
            fov,
            cull,
            pvs_cull,
            anim_seconds,
            shadows,
            camera_jitter,
            zone_spectrum,
            portal,
        } = *settings;
        // The scene blocks of the view being drawn: the craft it follows names them, so two
        // views of a frame never read or write the same one (`SceneBlocks`).
        let block = match portal {
            Some(_) => SceneBlocks::portal(),
            None => SceneBlocks::view(race.view.viewed_slot(&race.core)),
        };
        let queue = uploads;
        let aspect = portal.map_or(self.view_aspect(viewport.2, viewport.3), |p| p.aspect);
        let projection = race.view.projection(&race.core, aspect, self.far, fov);
        let view_projection = projection * race.view.view(&race.core);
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
        self.place_shockwaves(race, projection);
        let frustum = cull.then(|| Frustum::from_view_projection(view_projection));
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
            .and_then(|p| oag_render::camera::portal::oblique_near(p.projection, p.exit_plane))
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
        // section - see `oag_render::pvs::ChunkSet`. Located from world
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
        // Fog, sampled where the eye is. `oag_vex::fog::sample` reimplements
        // `FogCube_Sample`: the camera is transformed into the volume's space,
        // rejected if outside, and all six parameters interpolated across the
        // box's local Z. Outside every volume - or on a track with none - this
        // is `None` and the drawables keep `Fog::off`.
        //
        // The sky is deliberately left unfogged. It rides on the camera at a
        // radius of 18 to 62 units while fog starts at 30 to 250, so fogging it
        // would drown it in fog colour; the original's sky geometry is authored
        // `_nolight` and stands in for infinity, which is behind the fog rather than inside it.
        let eye = race.view.camera_position(&race.core);
        // Outside every volume, Wipeout HD's authored distance fog binds
        // instead - static for the race, since its curve reads view depth
        // rather than anything sampled at the camera. `Fog::off` remains for
        // every title that authors neither.
        //
        // **The Zone stage grade lays over both of these, where a race has
        // one**: `.effectSettings` authors a full palette per speed class, and
        // the stage showing recolours the circuit's own fog and rig rather
        // than replacing them - see `crate::zone_grade`. Applied per
        // frame rather than folded in at load because the stage is a *runtime*
        // selection in the original, cross-faded against the stage before it
        // over the hundred frames after a step (`ZoneGrade::follow`).
        let authored_fog = self
            .zone_grade
            .as_ref()
            .map_or(self.authored_fog, |grade| grade.fog(self.authored_fog));
        let light = self
            .zone_grade
            .as_ref()
            .map_or(self.light, |grade| grade.light(self.light));
        let mut eye_fog = authored_fog.unwrap_or_else(mesh_render::Fog::off);
        // The specular term reads the eye out of the fog block - it is the one
        // slot in bind group 2 that carries a position - so it is kept current
        // even when the fog itself is static or off.
        eye_fog.camera = eye.to_array();
        let fog = oag_vex::fog::sample(&self.fog_volumes, eye.to_array())
            .map_or(eye_fog, |p| mesh_render::Fog::new(&p, eye.to_array()));
        // The circuit's own light rig where it authors one - Wipeout HD does,
        // in `track.envsettings` - and `mesh.wgsl`'s stand-in where it does
        // not, which is every title whose rig has not been recovered.
        // **Before the scene uniform is composed, not just before the scene
        // pass.** `shadow_uniform` reports a strength only once the map has
        // casters in it, so a pass encoded after this block would leave the
        // first frame - which is the only frame a `--screenshot` capture
        // draws - reading an empty map at zero strength.
        self.render_shadow_passes(queue, encoder, race, shadows, frustum.as_ref());
        let spu_lights = self.with_detonator_lights(race.hd_spu_lights(), race);
        if let Some(select) = &self.light_select {
            let order = race.engine_light_cap_order();
            select.write(queue, &spu_lights, &order, race.engine_light_draw_cap());
        }
        let scene = mesh_render::Scene {
            fog: fog
                .with_texture_detail(race.texture_detail())
                .with_texlod_camera(projection.y_axis.y)
                .with_wet(race.wet_road()),
            // Pulse's hull lights reach the craft (see `ship_scene`) and, in this scene,
            // the track vertices a loader marked as lit by the circuit's rig alone.
            light: light.for_track(),
            // The flame surface's scroll clock - `time`, engine parameter slot
            // 0 on the original. The same `seconds` the texture and node
            // animation ride, so `--anim-seconds` pins all three at once and a
            // race runs all three off the tick.
            time: [seconds; 4],
            // The Zone stage's own shader parameters, or all-zero (and so the
            // identity on every albedo) outside a Zone race. Per frame for the
            // same reason the fog and rig above are: the stage is a runtime
            // selection in the original - and the transition sphere inside
            // it moves with the craft every frame.
            zone: self
                .zone_grade
                .as_ref()
                .map_or_else(Default::default, |grade| {
                    let mut zone = match self.zone_composite() {
                        Some(_) => grade.zone_uniform().with_display_values(),
                        None => grade.zone_uniform(),
                    };
                    if let Some(eq) = grade.equaliser_uniform(zone_spectrum) {
                        zone.eq = eq;
                    }
                    zone
                }),
            // The shadow map's own projection and strength, or `off` where
            // nothing casts - see `Scene::shadow_uniform`.
            shadow: self.shadow_uniform(shadows),
            spu_lights: mesh_render::SpuLights::from_slice(&spu_lights),
            sun_occlusion: self.sun_occlusion_matrices(),
            craft_shadow: self.shadow_map.borrow().receiver_shadows(),
            refraction: self.target_projection(section_view).to_cols_array_2d(),
            quake: race.quake_wave(),
            sea_reflection: self.sea_reflection(),
            track_fog: self
                .zone_grade
                .as_ref()
                .map_or(self.underwater_fog, |grade| grade.track_fog()),
        };
        // The visualiser's own tints - the stage's `EQ colour tint` for the bars and its
        // `EQ analogue colour tint` for the smooth slots, or `None` where the file authors
        // none (every 2048 table). Not substituted with white: a missing input draws
        // nothing, the same rule `zone_uniform` above already keeps for its own inputs.
        let zone_tint = self.zone_grade.as_ref().and_then(|grade| grade.eq_tints());
        // Cleared, not rebuilt: see `Scene::scratch`.
        let mut scratch = self.scratch.borrow_mut();
        scratch.clear();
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

        // HD's Zone sky dome takes the stage's cross-faded `Sky horizon colour`
        // and `Sky zenith colour`, as the original packs them for its draw every
        // frame (`docs/ghidra/functions/ps3-hdfury-eu/zone-sky.md`, "The dome's
        // colours"). Written only when the pair changes.
        if let (Some(dome), Some(sky), Some(grade)) = (&self.sky_dome, &self.sky, &self.zone_grade)
        {
            let palette = grade.palette();
            if let (Some(horizon), Some(zenith)) =
                (palette.sky_horizon_colour, palette.sky_zenith_colour)
                && dome.written.get() != Some((horizon, zenith))
            {
                sky.recolour_with(queue, recoloured, |vertices, out| {
                    mesh::sky_cube::shade_zone_dome(vertices, horizon, zenith, dome.store, out);
                });
                dome.written.set(Some((horizon, zenith)));
            }
        }

        let mut written = self.zone_vis_written.borrow_mut();
        for (drawable, last) in [
            Some(&self.track),
            self.collision.as_ref(),
            self.pads.as_ref(),
            self.weapon_pads.as_ref(),
        ]
        .into_iter()
        .zip(written.iter_mut())
        .filter_map(|(drawable, last)| Some((drawable?, last)))
        {
            // Called for every drawable on this list regardless of whether a
            // Zone race is running: it blanks the lookup with no spectrum or
            // no tint, and `scene.zone.enabled` already gates the glow off
            // outside a Zone race. It writes only texels that changed, so a
            // race with no Zone writes the blank lookup once.
            drawable.write_zone_vis(queue, zone_spectrum, zone_tint, last);
        }
        drop(written);
        // The equaliser target is the stage pass's, drawn once a frame whatever the views:
        // not again for a split's later view, a later window or the portal's view.
        if let (Some(equaliser), Some(grade), true) = (
            &self.zone_equaliser,
            &self.zone_grade,
            self.does_frame_work() && portal.is_none(),
        ) {
            equaliser.borrow_mut().step(
                queue,
                zone_spectrum,
                grade.equaliser_tint(),
                grade.equaliser_style(),
            );
        }
        // **The craft get the same scene with the Zone half switched off**,
        // because the disc says they are not in it. The twelve
        // `data/materials/ships/*.rcsmaterial` in `DATA03.PSARC` carry no Zone
        // variant at all, and neither do the 39 under
        // `data/weapons/materials/` - so the original leaves hulls and rockets
        // ordinarily shaded while the circuit around them goes monochrome.
        //
        // This matters now in a way it did not before: the Zone term used to
        // *add* to the albedo and was a no-op on any surface with no pure-black
        // texels, so binding it to a ship cost nothing. It now **replaces** the
        // albedo, so binding it to a ship would blank the ship. Fog and the
        // light rig still reach them unchanged - only `zone` is dropped.
        oag_gpu::perfprobe::mark("fog+zonevis");
        // The SPU lights stay - at ride height the hull is the only receiver
        // in range, and the original selects `SVC1` for the hull (read live);
        // see `race::engine_light`, "Who receives it".
        // The circuit's `Enable spu vertex lights` gates the track's lights and not the
        // hull's (`race::engine_light`, "The circuit's switch").
        let ship_scene = mesh_render::Scene {
            zone: mesh_render::Zone::default(),
            light: crate::sh_probes::hull_light(light),
            spu_lights: crate::sh_probes::hull_spu_lights(mesh_render::SpuLights::from_slice(
                &self.with_detonator_lights(race.hd_craft_spu_lights(), race),
            )),
            ..scene
        };
        let weapon_scene = Self::weapon_scene(&scene);
        // The scenery's clocks and the advert cards are functions of the race
        // clock and nothing the camera decides: a split screen runs them with its
        // first view, and the later views draw with what they left in the
        // buffers and the card textures; so does a later window of a multi-window
        // race. See `Scene::render_viewports` and `Scene::does_frame_work`.
        let first_view = self.does_frame_work();
        if first_view {
            self.write_scenery_anims(queue, seconds, race);
            self.frame_work.update(|w| super::FrameWork {
                scenery_clocks: w.scenery_clocks + 1,
                ..w
            });
        }
        // The gantry's own clock: started so the title's `GO` edge lands on the
        // release and held on `GO` (`race::gantry::Clock`); it clamps itself.
        if let Some(gantry) = &self.gantry {
            let clock = anim_seconds
                .or(race.gantry_seconds())
                .unwrap_or_else(|| gantry.clock_seconds(race));
            gantry.write(queue, view_projection, prev_vp, clock);
        }
        if first_view {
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
                set: visible_set.as_ref(),
                chunks: chunk_set.as_ref(),
                frustum: frustum.as_ref(),
            });
            crate::adverts::render(
                &self.adverts,
                uploads.queue(),
                encoder,
                seconds,
                (race, anim_seconds),
                seen,
            );
            if let Some(screens) = &self.video_screens {
                screens.upload(uploads.queue(), seconds, seen);
            }
            self.frame_work.update(|w| super::FrameWork {
                advert_cards: w.advert_cards + 1,
                ..w
            });
        }
        let (set, chunks) = (visible_set.as_ref(), chunk_set.as_ref());
        let glass = (section_view, eye, seconds);
        let behind_glass = self.render_behind_glass(
            queue,
            encoder,
            block,
            &scene,
            glass,
            set,
            chunks,
            frustum.as_ref(),
        );
        oag_gpu::perfprobe::mark("scenery-anims");
        // The craft always animate. Their blink lights are the one animation
        // on the disc confirmed against a frame-accurate capture of the
        // original, so there is nothing about them for that switch to test.
        // **A function of the race clock alone, so the first view of a frame writes it**: a
        // later view of a split reads the tables that view left (`Scene::does_frame_work`).
        if first_view {
            self.frame_work.update(|w| super::FrameWork {
                craft_anims: w.craft_anims + 1,
                ..w
            });
        }
        for drawable in self.ships.iter().filter(|_| first_view) {
            drawable.write_anims(queue, seconds);
            // A hull whose hinges are `Anim Transform` nodes (HD's, 2048's
            // `Airbrake_L`/`Airbrake_R`) bakes the flap's vertices in the
            // hinge's own space and carries its slot. The table starts as
            // all-identity, so without this the flap draws at the model's
            // origin - the middle of the hull - instead of on its hinge,
            // stowed or deflected. A no-op on a hull with none (every PSP
            // and PS2 one).
            drawable.write_node_anims(queue, seconds);
        }
        // `self.boost` is deliberately left out of both lists, at `Fog::off`
        // from `mesh_render::build`. Whether the original fogs the plume is
        // unrecovered - it is scene geometry like the ship, but additive like
        // the flare, and the flare's own post-projection draw is not answered
        // by fog either way. Left unfogged rather than guessed. Its animation
        // tables are written below instead, off its own reveal timer rather
        // than the race clock these lists ride.
        // The flame surfaces' block: see `flame_scene`.
        oag_gpu::perfprobe::mark("ship-anims");
        let flame_scene = super::scene_blocks::flame_scene(
            &scene,
            eye.to_array(),
            super::scene_blocks::flame_seconds(race.flame_seconds(), seconds),
        );
        self.write_scene_blocks(queue, block, &scene, &ship_scene, &flame_scene);

        // The sky rides with the eye. Translating it to the camera is what makes
        // an authored cube tens of units across stand in for a horizon: the
        // camera sits permanently at its centre, so the faces never approach and
        // never need to enclose the track. `race.view()` is the full view
        // matrix, roll included, so the horizon rolls with the ship through a
        // barrel roll exactly as `camera::chase` describes the original's
        // external view doing.
        oag_gpu::perfprobe::mark("flame-scene");
        if let Some(sky) = &self.sky {
            sky.write_hull(
                queue,
                // The sky rides on the eye, behind the portal's near plane.
                if portal.is_some() {
                    section_view
                } else {
                    view_projection
                },
                Mat4::from_translation(race.view.camera_position(&race.core)),
                // The previous camera's *translation* cancels against the
                // previous view-projection exactly as this frame's does
                // against this one, leaving the sky with rotation-only
                // velocity - a horizon pans, it does not approach.
                prev_vp * prev.camera_translation,
                crate::drawable::HullLayers {
                    // `grade-sky`: `0.0` unless a track module sent it.
                    sky_grey: race.core.sim.extension_sky().grey,
                    ..Default::default()
                },
            );
        }
        // The circuit's own materials that read the engine's reflection map (scenery glass) take their
        // own tint, see `ProbeTint::SCENERY`.
        self.track.write_hull(
            queue,
            view_projection,
            Mat4::IDENTITY,
            prev_vp,
            crate::drawable::HullLayers {
                env_tint: crate::env_probes::ProbeTint::SCENERY,
                ..Default::default()
            },
        );
        // How many slots this race fills, which bounds every per-craft loop from
        // here down: the scene always holds a full grid's worth of drawables and a
        // time trial fields one craft.
        oag_gpu::perfprobe::mark("sky+track-write");
        let drawn = usize::from(race.core.sim.ship_count());
        self.write_hull_uniforms(
            queue,
            race,
            view_projection,
            prev_vp,
            &prev,
            frustum.as_ref(),
        );
        // The blend of the hulls' environment probes those uniforms name, ahead of the scene
        // pass like the shadow maps.
        if let Some(probes) = &self.env_probes {
            probes.flush(queue, encoder);
        }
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
            let scale = race.shield_scale_of(0) * oag_render::shield::COCKPIT_SCALE;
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
                queue,
                view_projection,
                prev_vp,
                seconds,
                &weapon_scene,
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
        // is not. `depth_plane` below carries the scale, `plane` here does not. The scale only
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
                && !self.is_wrecked(race, slot)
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
        );
        oag_gpu::perfprobe::mark("exhaust-upload");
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
        // What the pass draws, in its order. The sky draws inside the track, between the
        // circuit's solid and blended lists - see `Recorder::draw_track` for why there.
        let mut draws = DrawList(Vec::with_capacity(64));
        draws.push(Draw::Track);
        // After the track, so a pad sitting flush on the surface wins the depth
        // test rather than z-fighting whatever it was authored on top of.
        // Frustum culling applies; the PVS does not, because a pad carries no
        // `section` id to look up - the same exemption the sky takes, for a
        // different reason.
        draws.mark("pads, gantry, shadow");
        if let Some(pads) = &self.pads {
            draws.culled(pads);
        }
        if let Some(pads) = &self.weapon_pads {
            draws.culled(pads);
        }
        // With the track and before the hulls: scenery a craft passes under.
        if let Some(gantry) = &self.gantry {
            draws.culled(gantry.drawable());
        }
        // After the track and the pads, before the hulls: the road's depth has
        // to be in the buffer for the quad to be occluded by the geometry in
        // front of it, and the hulls are opaque and write depth, so a craft
        // drawn afterwards covers its own shadow where the two overlap. Draws
        // nothing at all while `graphics.shadows` is `off` - the upload above
        // gave it no placements. **Where in the frame this sits is ours**: the
        // original's own draw-order key has no layer for a blob, because no
        // title in the lineage draws one. See `docs/rendering/draw-order.md`.
        draws.push(Draw::Shadow);
        // A mod's backdrop: over the circuit and before the hulls, so the view's own craft is
        // drawn in front of it. Nothing with no such fill.
        draws.push(Draw::Backdrop);
        // Skipped outright in the cockpit view rather than moved or scaled away:
        // the original sets one flag on the craft and draws no hull, and a draw
        // call not issued is the only version of that with no chance of a stray
        // polygon across the middle of the screen. See `RaceView::draws_own_ship`.
        // Only the *player's* hull is skipped in the cockpit view. The opponents
        // in front are exactly what a cockpit view is for.
        draws.mark("craft, weapons, shields");
        for (index, drawable) in self.ships.iter().take(drawn).enumerate() {
            if self.hull_skipped(race, index) || !race.ship_drawn(index) {
                continue;
            }
            let (centre, radius) = drawable.bound();
            if super::craft_cull::hull_in_view(
                frustum.as_ref(),
                race.view.ship_model_matrix_of(&race.core, index),
                centre,
                radius,
            ) {
                draws.flown(race.ship_flown_in_view(index), |draws| draws.mesh(drawable));
            }
        }
        // The circuit's blended list after the pads and the hulls: a list-B mesh (a tree) writes
        // no depth, so what is drawn after it lies over it whatever the distance, and the
        // original draws the pads and hulls first (`docs/rendering/draw-order.md`). With the
        // ribbons first they go down before it: the original's queue order
        // (`Recorder::draw_ribbons`), after the hulls so their depth is in the buffer for the
        // ribbon to be occluded by; the weapon bodies, wrecks and flares keep their place after
        // the blended list, as before. `trail_order = "over-floors"` moves the ribbons alone, to
        // the effects after the list (chosen, not measured). HD's tube keeps the circuit whole:
        // its queue key is unread.
        draws.blended_after_craft(ribbon_first, blended_after_craft);
        draws.mark("wrecks, weapon bodies");
        self.draw_wrecks(race, &mut draws);
        self.draw_zone_end(race, &mut draws);
        self.draw_ship_debris(race, &mut draws);
        // Every weapon's own body: opaque painted models, bounded by how many
        // matrices were written this frame, same as the plumes below.
        for drawable in self.rockets.iter().take(rocket_matrices.len()) {
            draws.mesh(drawable);
        }
        for drawable in self.mines.iter().take(mine_matrices.len()) {
            draws.mesh(drawable);
        }
        for drawable in self.bombs.iter().take(bomb_matrices.len()) {
            draws.mesh(drawable);
        }
        self.draw_detonator_parts(race, (mine_matrices.len(), bomb_matrices.len()), &mut draws);
        for drawable in self.cannon_rounds.iter().take(cannon_matrices.len()) {
            draws.mesh(drawable);
        }
        for drawable in self.plasma_blast.ball.iter().take(ball_matrices.len()) {
            draws.mesh(drawable);
        }
        self.draw_shurikens(race.shuriken_model_matrices().len(), &mut draws);
        self.draw_missile_heads(race.missile_head_model_matrices().len(), &mut draws);
        self.draw_plasma_blasts(&plasma_blast_active, &mut draws);
        self.draw_disruptor_halos(&disruptor_halo_active, &mut draws);
        self.draw_disruptor_craft_fx(&disruptor_craft_active, &mut draws);
        self.draw_bomb_blasts(&blasts_active, &mut draws);
        self.draw_leach_balls(leach_balls, &mut draws);
        // After the ships, so the hulls' depth is already in the buffer: a
        // plume's own blend pipeline writes no depth, the same reasoning as
        // the flares below. One draw per boosting craft, gated on the same
        // craft's plume the write above was gated on - a plume drawn from a
        // uniform buffer that was not written this frame would be last frame's
        // pose.
        // With the plumes and for the same reason: the hulls' depth is in the
        // buffer, and this model's own material blend writes none of its own.
        //
        // **Gated on the craft being in the race and nothing else.** The flame
        // is authored as a permanent part of the craft - `EF_Main` carries no
        // reveal condition and the file's every transform is the identity - so
        // a throttle or speed gate here would be this project's invention
        // rather than the asset's. What the original *does* animate on it is
        // unread: `EF_Main` carries one attribute, `AnimEnd = 1.0`, and
        // nothing here plays it. See docs/rendering/trail-ribbon.md.
        draws.mark("engine flares");
        for (slot, flare) in self.flares.iter().enumerate().take(drawn) {
            let Some(flare) = flare else {
                continue;
            };
            if !race.flame_drawn(slot) {
                continue;
            }
            // `draw`, not `draw_additive`: every batch of this model already
            // carries its material's own factor pair, so the ordinary path
            // routes it through the authored pipeline. The override the plume
            // needs is for a model that authors none.
            draws.flown(race.ship_flown_in_view(slot), |draws| draws.mesh(flare));
        }
        for (slot, spikes) in self.flare_spikes.iter().enumerate().take(drawn) {
            if !race.flame_drawn(slot) {
                continue;
            }
            draws.flown(race.ship_flown_in_view(slot), |draws| {
                for spike in spikes {
                    if spike.boost && !spike_boost_visible(race, slot) {
                        continue;
                    }
                    draws.mesh(&spike.drawable);
                }
            });
        }
        draws.mark("boost plumes");
        for (slot, boost) in self.boost.iter().enumerate().take(drawn) {
            let Some(boost) = boost else {
                continue;
            };
            if !race.core.sim.ship_active(slot) {
                continue;
            }
            if !race.exhaust_of(slot).plume_visible() {
                continue;
            }
            // Additive for every list, not just the transparent one - see
            // `Drawable::draw_additive`, which carries the reference frame
            // that settled it and the PS2 dispatch that has not been followed.
            draws.additive(boost);
        }
        // With the plumes, and after the hulls for the same reason: the shell
        // wraps a craft whose depth has to already be in the buffer, or the far
        // side of the shell draws over the near side of the ship inside it.
        //
        // Gated on exactly what the write above was gated on, for the reason the
        // plume's loop gives - a shell drawn from a uniform buffer that was not
        // written this frame would sit at last frame's pose *and* at last
        // frame's swell.
        draws.mark("shield shells");
        for (slot, shell) in self.shield.iter().enumerate().take(drawn) {
            let Some(shell) = shell else {
                continue;
            };
            if !race.core.sim.ship_active(slot) || !shell_visible(race, slot) {
                continue;
            }
            draws.mesh(shell);
        }
        if let Some(sphere) = &self.shield_cockpit
            && cockpit_shield_visible(race)
        {
            draws.mesh(sphere);
        }
        self.draw_absorb_overlays(race, frustum.as_ref(), &mut draws);
        self.draw_absorb_shells(race, &mut draws);
        if let Some(collision) = &self.collision {
            draws.mesh(collision);
        }
        // Last, and that ordering is load-bearing: the flare tests depth but does
        // not write it, so the hull's depth has to already be in the buffer for the
        // flare to be occluded by it. Sparks are the same kind of blended,
        // depth-tested-not-written geometry, so they follow right after for the
        // same reason.
        draws.push(Draw::Effects);
        let lists = self.take_view_lists();
        let mut shadow_runs = lists.shadow_runs;
        self.shadow_runs(&mut shadow_runs);
        ViewPass {
            layer: self.layer.get(),
            block,
            viewport,
            eye: race.view.camera_position(&race.core),
            depth_plane: plane.map(|row| row * list_b_depth_scale),
            foliage_depth: race.writes_foliage_depth() && self.foliage_ready(),
            flare_keys,
            frustum,
            visible_set,
            chunk_set,
            target,
            timestamps,
            draws,
            effects: self.effects_drawn(),
            ribbon_first,
            blended_after_craft,
            shadow_runs,
            opaque_order: std::cell::Cell::new(lists.opaque_order),
            ghost: self.ghost_draw(race, lod_eye),
            stats: behind_glass,
            blur_lens,
        }
    }
}

mod anims;
mod attachments;
mod beam;
mod hull_cache;
mod lod;
mod particles;
mod road;
mod shadow;
pub(super) use attachments::{depth_texture, msaa_color_texture};
pub(super) use hull_cache::HullCache;
pub(super) use shadow::{ShadowGathered, ShadowRank};
