//! The shockwave rings on the GPU side of [`super::Scene`]: placed per view in `prepare_view` and
//! handed to the post chain that draws them when it runs over that view: 2048's
//! ([`oag_post::wo_composite::rings`]), HD's ([`oag_post::hd_rings`]) or Omega's
//! ([`oag_post::omega_tonemap`]). A circuit with none of them draws none.

use super::motion::History;
use super::*;

impl Scene {
    /// Builds the rings' pass for a race that can raise one.
    pub fn attach_shockwaves(&self, device: &wgpu::Device, raised: bool) {
        let multisampled = self.sample_count() > 1;
        if raised {
            log::debug!("shockwave rings armed");
        }
        if let Some(wo) = &self.wo {
            wo.attach_rings(device, raised, multisampled);
        }
        if let Some(hd) = &self.hd {
            hd.attach_rings(device, raised, multisampled);
        }
        if let Some(omega) = &self.omega {
            omega.attach_rings(device, raised, multisampled);
        }
    }

    /// Takes this view's rings, for [`Self::hand_shockwaves`].
    pub(super) fn place_shockwaves(&self, race: &Race, projection: Mat4) {
        *self.history().shockwaves.borrow_mut() =
            (self.wo.is_some() || self.hd.is_some() || self.omega.is_some())
                .then(|| race.shockwave_rings(projection))
                .flatten();
    }

    /// Gives `wo`'s next run the rings the view of `history` placed.
    pub(super) fn hand_shockwaves(&self, wo: &oag_post::wo_composite::Chain, history: &History) {
        wo.set_rings(self.placed_shockwaves(history));
    }

    /// Gives HD's chain's next run the rings the view of `history` placed.
    pub(super) fn hand_shockwaves_hd(&self, hd: &oag_post::hd_bloom::Chain, history: &History) {
        hd.set_rings(self.placed_shockwaves(history));
    }

    pub(in crate::scene) fn placed_shockwaves(
        &self,
        history: &History,
    ) -> Option<oag_post::wo_composite::Rings> {
        history
            .shockwaves
            .take()
            .map(|(rings, projection)| oag_post::wo_composite::Rings {
                rings,
                projection,
                depth: self.attachment_views.depth.clone(),
            })
    }
}
