//! A circuit's spot lights on the craft: which lamps light and shadow which craft in the view being
//! drawn, and the maps that hold it
//! ([`spot-shadow-maps.md`](../../../../../docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md)).

use oag_core::math::Mat4;
use oag_core::math::frustum::Frustum;
use oag_display::display::Shadows;
use oag_mesh_render::mesh_render::spot_table;
use oag_render::shadow::lamp::{LampDraw, Maps};

use crate::Race;
use crate::spot_lights::{self, Lamp, Taken};

/// A circuit's spot lights and the maps their craft shadows are drawn into.
#[derive(Debug)]
pub(in crate::scene) struct SpotRig {
    lamps: Vec<Lamp>,
    maps: std::cell::RefCell<Maps>,
    /// The lights the view being drawn holds, a bit per light.
    in_view: std::cell::Cell<u32>,
}

impl SpotRig {
    /// The rig over `lamps`, drawing into `maps`.
    pub(in crate::scene) fn new(lamps: Vec<Lamp>, maps: Maps) -> Self {
        Self {
            lamps,
            maps: std::cell::RefCell::new(maps),
            in_view: std::cell::Cell::new(0),
        }
    }
}

/// Whether `shadows` draws the lamps' maps: the tiers that draw a craft's own shape.
fn drawn_under(shadows: Shadows) -> bool {
    matches!(shadows, Shadows::Original | Shadows::Mapped)
}

impl super::super::Scene {
    /// Says which spot lights light the view of `view_projection`. A light outside it lights
    /// nothing, even road that lists it.
    pub(super) fn write_spots_in_view(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        view_projection: Mat4,
    ) {
        let Some(rig) = &self.spots else {
            return;
        };
        let view = Frustum::from_view_projection(view_projection);
        let mask = spot_lights::visible(&rig.lamps, &view);
        rig.in_view.set(mask);
        self.track.write_spot_visibility(queue, mask);
    }

    /// What the maps of the lamps nearest this view's eye hold: the craft the view sees. Says
    /// which light has which map; [`Self::spot_maps`] draws them. The lamps a craft casts into
    /// are the ones its hull is lit by, under any shadow setting.
    ///
    /// **Per view, unlike the craft's sun maps**: the original picks the lamps by the camera's
    /// distance and frustum. Each view of a split is submitted before the next is prepared, so
    /// one layer serves them all. A 3D frame's second eye keeps the first's maps, which count a
    /// light either eye sees. No craft under a lamp in view, no pass.
    pub(super) fn choose_lamp_shadows(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        race: &Race,
        shadows: Shadows,
        frustum: Option<&Frustum>,
    ) -> Vec<LampDraw<'_>> {
        let Some(rig) = &self.spots else {
            return Vec::new();
        };
        let other = self.second_eye_frustum.get();
        let mask =
            rig.in_view.get() | other.map_or(0, |other| spot_lights::visible(&rig.lamps, &other));
        let order =
            spot_lights::nearest_first(&rig.lamps, mask, race.view.camera_position(&race.core));
        let onlookers = self.onlookers(frustum);
        let craft: Vec<(usize, Mat4, Taken)> = (0..usize::from(race.core.sim.ship_count()))
            .filter(|&slot| race.ship_drawn(slot))
            .filter(|&slot| onlookers.any(|frustum| self.hull_seen(race, slot, frustum)))
            .filter_map(|slot| {
                let (centre, radius) = self.ships.get(slot)?.bound();
                let model = race.view.ship_model_matrix_of(&race.core, slot);
                let centre = model.transform_point3(centre);
                Some((
                    slot,
                    model,
                    spot_lights::taken(&rig.lamps, &order, centre, radius),
                ))
            })
            .collect();
        let ranked = if drawn_under(shadows) {
            let taken: Vec<Taken> = craft.iter().map(|&(_, _, taken)| taken).collect();
            spot_lights::mapped(&order, &taken)
        } else {
            Vec::new()
        };
        let draws: Vec<LampDraw<'_>> = ranked
            .iter()
            .enumerate()
            .flat_map(|(rank, &lamp)| {
                craft
                    .iter()
                    .filter(move |(_, _, taken)| taken.contains(&Some(lamp)))
                    .map(move |&(slot, model, _)| LampDraw {
                        rank,
                        matrix: rig.lamps[usize::from(lamp)].matrix,
                        caster: self.ships[slot].caster(model),
                    })
            })
            .collect();
        let maps = spot_table::pack_maps(&ranked);
        self.track.write_spot_maps(queue, maps);
        for (slot, _, taken) in craft {
            self.ships[slot].write_hull_spots(queue, taken, maps);
        }
        draws
    }

    /// The spot lights' maps, `None` for a circuit with no spot light.
    pub(super) fn spot_maps(&self) -> Option<std::cell::RefMut<'_, Maps>> {
        self.spots.as_ref().map(|rig| rig.maps.borrow_mut())
    }

    /// How many draws the last view's lamp maps took, `None` for a circuit with no spot light.
    #[cfg(test)]
    pub(crate) fn lamp_shadow_draws(&self) -> Option<usize> {
        self.spots.as_ref().map(|rig| rig.maps.borrow().draws())
    }
}
