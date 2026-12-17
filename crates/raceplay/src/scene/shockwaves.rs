//! The shockwave rings on the GPU side of [`super::Scene`]: placed per view in `prepare_view` and
//! handed to 2048's post chain, which draws them, when it runs over that view
//! ([`oag_post::wo_composite::rings`]). A circuit without that chain draws none.

use super::motion::History;
use super::*;

impl Scene {
    /// Builds the rings' pass for a race that can raise one.
    pub fn attach_shockwaves(&self, device: &wgpu::Device, raised: bool) {
        if let Some(wo) = &self.wo {
            wo.attach_rings(device, raised, self.sample_count() > 1);
        }
    }

    /// Takes this view's rings, for [`Self::hand_shockwaves`].
    pub(super) fn place_shockwaves(&self, race: &Race, projection: Mat4) {
        *self.history().shockwaves.borrow_mut() = self
            .wo
            .is_some()
            .then(|| race.shockwave_rings(projection))
            .flatten();
    }

    /// Gives `wo`'s next run the rings the view of `history` placed.
    pub(super) fn hand_shockwaves(&self, wo: &oag_post::wo_composite::Chain, history: &History) {
        wo.set_rings(history.shockwaves.take().map(|(rings, projection)| {
            oag_post::wo_composite::Rings {
                rings,
                projection,
                depth: self.attachment_views.depth.clone(),
            }
        }));
    }
}
