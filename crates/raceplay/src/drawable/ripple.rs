//! The Quake's road ripple on one drawable: which of its vertices move this
//! frame, uploaded - see [`crate::quake_ripple`] for what moves and why.

use crate::quake_ripple::{Ripple, Wave};
use oag_mesh::mesh::GpuVertex;

use super::Drawable;

impl Drawable {
    /// Gives this drawable the road spans a Quake ripples through it.
    pub(crate) fn set_ripple(&mut self, ripple: Option<Ripple>) {
        *self
            .ripple
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = ripple;
    }

    /// Moves this drawable's rippling vertices to `wave` - `None` once no
    /// Quake is in flight, which settles any it moved last frame back to where
    /// the artists put them. A no-op on a drawable nothing ripples.
    ///
    /// `scratch` is the caller's, refilled per batch - see `Scene::scratch`.
    pub(crate) fn write_ripple(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        wave: Option<Wave>,
        scratch: &mut Vec<GpuVertex>,
    ) {
        let mut slot = super::lock(&self.ripple);
        let Some(ripple) = slot.as_mut() else {
            return;
        };
        ripple.update(wave, &self.model.vertices, scratch, |first, vertices| {
            self.geometry.write(queue, first, vertices);
        });
    }
}
