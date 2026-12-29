//! The two hull overlays' drawables, one of each per craft: the hull redrawn
//! under `absorb_surface.mip` for the second after that craft absorbs a
//! pickup, and under `leachbeam_surface.mip` while that craft's own LeachBeam
//! pulses.
//!
//! The picture is `oag_fx::hull_overlay`'s - one draw routine,
//! `HullOverlay_Submit`, serves both, and only the texture and the pulse
//! differ; this is only the per-frame half - where they are written, when
//! they are drawn - kept out of `frame.rs` under the 1,000-line rule.

use super::*;
use crate::craft_glow::{HullGlow, Overlay};
use crate::drawable::TrackCull;

impl Scene {
    /// The slots whose `which` overlay draws this frame, with how it draws.
    fn hull_overlays<'a>(
        &'a self,
        race: &'a Race,
        which: Overlay,
    ) -> impl Iterator<Item = (usize, &'a Drawable, HullGlow)> + 'a {
        let drawn = usize::from(race.core.sim.ship_count());
        let drawables = match which {
            Overlay::Absorb => &self.absorb_overlay[0],
            Overlay::LeachBeam => &self.absorb_overlay[1],
        };
        drawables
            .iter()
            .enumerate()
            .take(drawn)
            .filter_map(move |(slot, overlay)| {
                let overlay = overlay.as_ref()?;
                Some((slot, overlay, race.hull_glow(slot, which)?))
            })
    }

    /// Writes every live overlay's pose, tint and scroll: the craft's own matrix and
    /// [`Race::hull_glow`]'s answer.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn write_absorb_overlays(
        &self,
        race: &Race,
        queue: &Uploads<'_>,
        view_projection: Mat4,
        prev_vp: Mat4,
        prev: &motion::Snapshot,
        block: ViewBlock,
        cull: TrackCull<'_>,
        scratch: &mut Vec<mesh::GpuVertex>,
    ) {
        self.write_shine(
            race,
            queue,
            view_projection,
            prev_vp,
            prev,
            block,
            cull,
            scratch,
        );
        for which in Overlay::ALL {
            for (slot, overlay, glow) in self.hull_overlays(race, which) {
                overlay.write(
                    queue,
                    view_projection,
                    race.view.ship_model_matrix_of(&race.core, slot),
                    prev_vp * prev.ship(slot, race),
                );
                overlay.write_overlay(queue, glow.tint, glow.scroll, scratch);
            }
        }
    }
}
