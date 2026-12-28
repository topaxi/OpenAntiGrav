//! The effects a track file places (`crate::scenery_fx::bursts`) on the GPU side of
//! [`super::Scene`]: placed per view in `prepare_view` and drawn over its resolved scene in
//! `finish_view`, so that no surface cuts one in a hard line (`oag_fx_render::psys::soft`).

use super::lens_flare::OverScene;
use super::*;

impl Scene {
    /// Builds the pass for a race whose track places any.
    pub fn attach_bursts(&self, device: &wgpu::Device, format: wgpu::TextureFormat, placed: bool) {
        *self.bursts.borrow_mut() = placed.then(|| {
            self.sparks.borrow().soft(
                device,
                self.scene_format(format),
                self.store(),
                self.sample_count(),
            )
        });
    }

    /// Takes this view's particles, for [`Self::encode_bursts`].
    pub(super) fn place_bursts(
        &self,
        race: &Race,
        projection: Mat4,
        viewport: (f32, f32, f32, f32),
    ) {
        let built = self.bursts.borrow().is_some();
        *self.history().bursts.borrow_mut() = built
            .then(|| race.burst_placement(projection, viewport))
            .flatten();
    }

    /// Whether [`Self::encode_bursts`] has anything to draw for this view.
    pub(super) fn bursts_placed(&self) -> bool {
        self.history().bursts.borrow().is_some()
    }

    /// Draws what [`Self::place_bursts`] left for this view into the scene target.
    pub(super) fn encode_bursts(&self, over: &mut OverScene<'_>) {
        let Some(placement) = self.history().bursts.borrow_mut().take() else {
            return;
        };
        if let Some(pipeline) = self.bursts.borrow().as_ref() {
            pipeline.encode(
                over.device,
                over.encoder,
                self.linear_scene_view().unwrap_or(over.view),
                &self.attachment_views.depth,
                &placement,
            );
        }
    }
}
