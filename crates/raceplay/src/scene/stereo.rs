//! [`Scene::render_stereo`]: a race drawn as two eye views of one frame plan (ADR-0129).
//!
//! The race and every draw-side clock have advanced before this is called; each eye then draws
//! the whole picture from its own camera ([`oag_mesh::stereo::Eye`], set on the race's view for the
//! eye's draw so every reader of the camera sees it), into its own colour target, with its own
//! camera history (the blur's previous matrices, the jitter phase, the upscaler's record) and,
//! on HD, Omega and 2048, its own exposure state. **What the camera does not decide is drawn once**,
//! by the left eye, for both (`Scene::does_frame_work`): the shadow and sun occlusion maps, the
//! scenery and craft clocks, the advert cards. Where that work is culled it is culled by both
//! cameras (`Scene::onlookers`). The depth, velocity, linear scene, mirror and
//! glass are one allocation each eye rewrites before it reads (`frame_plan::plan_stereo`), so an
//! eye's commands are recorded and submitted before the next eye's, and anything that reads them
//! for that eye (an upscaler, the HUD) goes in the eye's `after_eye` hook.

use super::frame_plan::plan_stereo;
use super::lens_flare::OverScene;
use super::motion;
use super::viewports;
use super::*;
use oag_mesh::stereo::{EyePair, Side, eyes};

impl Scene {
    /// Draws `race` as stereo eyes `pair` apart, the left eye into `targets[0]`, the right into
    /// `targets[1]`, both the whole of `viewport`. `after_eye` records into each eye's encoder
    /// after its passes, before it is submitted: the caller's per-eye resolve and HUD, with
    /// that eye's record for a temporal upscaler (its depth and velocity are only its own until
    /// the next eye draws; `None` with no camera jitter). The commands are submitted here, so
    /// the caller's own encoder goes after them.
    ///
    /// `effects`' timers bracket the left eye's passes only; the right eye is untimed.
    pub fn render_stereo(
        &self,
        targets: [Gpu<'_>; 2],
        race: &Race,
        viewport: (f32, f32, f32, f32),
        (settings, effects): (ViewSettings<'_>, [WindowEffects<'_>; 2]),
        (pair, layout): (EyePair, oag_display::stereo::Layout),
        mut after_eye: impl FnMut(
            Side,
            SceneStats,
            Option<oag_present::upscale::Temporal<'_>>,
            Encoding<'_>,
        ),
    ) -> SceneStats {
        if race.view_state().viewport_count() > 1 {
            return self.render_stereo_split(
                targets,
                race,
                viewport,
                (settings, effects),
                pair,
                after_eye,
            );
        }
        let motion_blur = effects[0].motion_blur;
        let plan = plan_stereo(
            &self.frame_facts(race, viewport, &settings, motion_blur),
            eyes(pair),
            layout,
        );
        let drawn = [(race.view.viewed_slot(&race.core), viewport)];
        self.record_before(&plan.before, targets[0], race, &drawn, &settings);
        if let Some(hd) = &self.hd {
            hd.prepare_right_eye(targets[1].device, targets[1].queue);
        }
        if let Some(omega) = &self.omega {
            omega.prepare_right_eye(targets[1].device, targets[1].queue);
        }
        if let Some(wo) = &self.wo {
            wo.prepare_right_eye(targets[1].device, targets[1].queue);
        }
        let mut stats = SceneStats::default();
        let second = plan.view(1).main_view();
        self.second_eye_frustum.set(
            settings
                .cull
                .then(|| Frustum::from_view_projection(second.projection * second.view)),
        );
        self.histories[motion::RIGHT_EYE_HISTORY].join(&self.histories[0]);
        for ((gpu, eye), effects) in targets.into_iter().zip(eyes(pair)).zip(effects) {
            race.view.set_eye(Some(eye));
            self.stereo_eye.set(Some(eye.side));
            // What no camera decides is the first eye's to do; the second reads it.
            self.reuse_frame_work.set(eye.side == Side::Right);
            self.history.set(match eye.side {
                Side::Left => 0,
                Side::Right => motion::RIGHT_EYE_HISTORY,
            });
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let drawn = self.render_steps(
                Encoding {
                    gpu,
                    encoder: &mut encoder,
                },
                race,
                plan.view(eye.side.index()),
                settings,
                effects,
            );
            stats.add(drawn);
            after_eye(
                eye.side,
                drawn,
                self.temporal_of_history(),
                Encoding {
                    gpu,
                    encoder: &mut encoder,
                },
            );
            oag_gpu::split_finish::submit_with_closed(gpu.queue, encoder.finish());
            self.keep_eye_closing(eye.side, &plan.view(eye.side.index()).passes);
        }
        race.view.set_eye(None);
        self.reuse_frame_work.set(false);
        self.second_eye_frustum.set(None);
        self.stereo_eye.set(None);
        self.history.set(0);
        plan.finish();
        stats
    }

    /// A split screen in stereo, as [`Self::render_stereo`] is called: the whole split picture
    /// once per eye, each seat's camera offset by `pair`, the right eye reading the shared work
    /// the left one did. Every seat takes the same pair (chosen, not measured;
    /// `docs/rendering/stereo.md`, "Split screen in 3D"). Each eye is submitted before the next
    /// is prepared: a later eye's queue writes would otherwise land ahead of the earlier eye's
    /// commands.
    fn render_stereo_split(
        &self,
        targets: [Gpu<'_>; 2],
        race: &Race,
        viewport: (f32, f32, f32, f32),
        (settings, effects): (ViewSettings<'_>, [WindowEffects<'_>; 2]),
        pair: EyePair,
        mut after_eye: impl FnMut(
            Side,
            SceneStats,
            Option<oag_present::upscale::Temporal<'_>>,
            Encoding<'_>,
        ),
    ) -> SceneStats {
        // A split started from the menus is window 1 of a layout of one window.
        let (slots, rects) = if race.windowed() {
            (race.window_drawn(0), race.window_rects(0, viewport))
        } else {
            let rects = race.view_rects(viewport);
            ((0..rects.len()).collect::<Vec<_>>(), rects)
        };
        for &slot in &slots {
            let left = motion::split_history(slot, Some(Side::Left));
            let right = motion::split_history(slot, Some(Side::Right));
            self.histories[right].join(&self.histories[left]);
        }
        let mut stats = SceneStats::default();
        for ((gpu, eye), effects) in targets.into_iter().zip(eyes(pair)).zip(effects) {
            race.view.set_eye(Some(eye));
            self.stereo_eye.set(Some(eye.side));
            let drawn = self.render_slots(
                gpu,
                race,
                viewports::Cut {
                    slots: &slots,
                    rects: &rects,
                    with_frame: false,
                },
                viewports::Placement {
                    window: 0,
                    area: viewport,
                    shared: eye.side == Side::Right,
                },
                settings,
                effects,
            );
            stats.add(drawn);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            after_eye(
                eye.side,
                drawn,
                self.temporal(0),
                Encoding {
                    gpu,
                    encoder: &mut encoder,
                },
            );
            oag_gpu::split_finish::submit_with_closed(gpu.queue, encoder.finish());
        }
        race.view.set_eye(None);
        self.stereo_eye.set(None);
        stats
    }

    /// 2048's gate, blurs and composite over `viewport`, a stereo eye exposed by its own state.
    pub(super) fn run_wo(
        &self,
        wo: &oag_post::wo_composite::Chain,
        over: OverScene<'_>,
        viewport: (f32, f32, f32, f32),
    ) {
        let OverScene {
            device,
            queue,
            encoder,
            view,
        } = over;
        let placed = (
            (viewport.0, viewport.1),
            (viewport.2 as u32, viewport.3 as u32),
        );
        let amount = self.scene_blur.get();
        match self.stereo_eye.get() {
            Some(side) => {
                let right = side == Side::Right;
                let reach = super::hd_chain::squeezed_share(self.squeeze.get());
                let placed = (placed.0, placed.1, reach);
                wo.run_eye((device, queue), encoder, view, placed, amount, right);
            }
            None => wo.run_blurred(device, queue, encoder, view, placed, amount),
        }
    }
}
