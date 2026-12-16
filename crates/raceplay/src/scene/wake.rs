//! The wakes of 2048's own craft on the GPU side of [`super::Scene`]: placed per view in
//! `prepare_view` and drawn over its resolved scene in `finish_view`, ahead of the sun's flare and
//! the post chain (`oag_fx::exhaust::wake`).

use super::lens_flare::OverScene;
use super::*;

impl Scene {
    /// Builds the wakes' pass for a race that lays any.
    pub fn attach_wakes(&self, device: &wgpu::Device, format: wgpu::TextureFormat, laid: bool) {
        *self.wakes.borrow_mut() = laid.then(|| {
            oag_fx::exhaust::wake::pipeline::Pipeline::new(
                device,
                self.scene_format(format),
                self.sample_count() > 1,
            )
        });
    }

    /// Takes this view's wakes, for [`Self::encode_wakes`].
    pub(super) fn place_wakes(
        &self,
        race: &Race,
        projection: Mat4,
        viewport: (f32, f32, f32, f32),
    ) {
        let built = self.wakes.borrow().is_some();
        *self.history().wakes.borrow_mut() = built
            .then(|| race.wake_placement(projection, viewport))
            .flatten();
    }

    /// Whether [`Self::encode_wakes`] has anything to draw for this view.
    pub(super) fn wakes_placed(&self) -> bool {
        self.history().wakes.borrow().is_some()
    }

    /// Draws the wakes [`Self::place_wakes`] left for this view into the scene target.
    pub(super) fn encode_wakes(&self, over: &mut OverScene<'_>) {
        let Some(placement) = self.history().wakes.borrow_mut().take() else {
            return;
        };
        if let Some(pipeline) = self.wakes.borrow().as_ref() {
            pipeline.encode(
                over.device,
                over.queue,
                over.encoder,
                self.linear_scene_view().unwrap_or(over.view),
                &self.attachment_views.depth,
                &placement,
            );
        }
    }
}
