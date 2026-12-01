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
use crate::drawable::TrackCull;

/// Which overlay a pass is over.
#[derive(Clone, Copy)]
enum Overlay {
    Absorb,
    LeachBeam,
}

impl Scene {
    /// The slots whose `which` overlay draws this frame, with its pulse.
    fn hull_overlays<'a>(
        &'a self,
        race: &'a Race,
        which: Overlay,
    ) -> impl Iterator<Item = (usize, &'a Drawable, f32)> + 'a {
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
                if !race.core.sim.ship_active(slot)
                    || (slot == 0 && !race.view.draws_own_ship(&race.core))
                {
                    return None;
                }
                let pulse = match which {
                    Overlay::Absorb => race.absorb_overlay_pulse(slot),
                    Overlay::LeachBeam => race.leach_overlay_pulse(slot),
                };
                Some((slot, overlay, pulse?))
            })
    }

    /// Writes every live overlay's pose, tint and scroll: the craft's own
    /// matrix, [`oag_fx::hull_overlay::tint`] of
    /// [`oag_fx::hull_overlay::alpha`], and
    /// the texture coordinates slid by [`oag_fx::hull_overlay::scroll`].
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
        for which in [Overlay::Absorb, Overlay::LeachBeam] {
            for (slot, overlay, pulse) in self.hull_overlays(race, which) {
                overlay.write(
                    queue,
                    view_projection,
                    race.view.ship_model_matrix_of(&race.core, slot),
                    prev_vp * prev.ship(slot, race),
                );
                let a = oag_fx::hull_overlay::alpha(pulse);
                overlay.write_overlay(
                    queue,
                    oag_fx::hull_overlay::tint(a),
                    oag_fx::hull_overlay::scroll(pulse),
                    scratch,
                );
            }
        }
    }

    /// Draws every live overlay, after the hulls so their depth is in the
    /// buffer the overlay tests against.
    pub(super) fn draw_absorb_overlays<'a>(
        &'a self,
        race: &'a Race,
        frustum: Option<&Frustum>,
        list: &mut super::record::DrawList<'a>,
    ) {
        self.draw_shine(race, frustum, list);
        for which in [Overlay::Absorb, Overlay::LeachBeam] {
            for (_, overlay, _) in self.hull_overlays(race, which) {
                list.overlay(overlay);
            }
        }
    }
}
