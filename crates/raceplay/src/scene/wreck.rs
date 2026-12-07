//! The craft's wreck: `shipwreck.vex` drawn **instead of** the hull while the
//! craft is out of the race.
//!
//! `Ship_SetState`'s case 5 points the entity's live model at the wreck through
//! `Ship_SelectWreckModel` (`0x0883eb68`) and the model's visible bit moves with
//! it; cases 0 to 3 and the respawn put the hull back
//! (`docs/ghidra/functions/psp-pulse-usa/ship-wreck-model.md`). Case 5 is
//! `oag_physics::CraftState::Eliminated` here, so the hull stays through
//! `Destroyed` (state 4, the explosion) and is replaced from the tick the craft
//! reaches `Eliminated` until it is put back `Racing`. Seen on a running
//! original: the hull is drawn in state 4, a dark scorched model in states 5
//! and 6 (`docs/ghidra/functions/psp-pulse-usa/ship-wreck-model.md`, "Measured on a
//! running original").

use oag_physics::CraftState;

use crate::drawable::HullLayers;

use super::per_slot::Build;
use super::*;

/// Which of a craft's two models is the live one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Live {
    Hull,
    Wreck,
}

/// The model a craft in `state` draws, for a craft that has a wreck.
///
/// State 4 keeps the hull (`Ship_SetState` case 4 never calls
/// `Ship_SelectWreckModel`); case 5 is the one caller that does.
pub(super) fn live_model(state: CraftState) -> Live {
    match state {
        CraftState::Racing | CraftState::Destroyed => Live::Hull,
        CraftState::Eliminated => Live::Wreck,
    }
}

/// [`live_model`] on a title whose wreck is selected at `from`: HD's `Ship_SetState` case 4
/// calls `Ship_SelectWreckModel` (`docs/ghidra/functions/ps3-hdfury-eu/ship-destroy.md`, row 1),
/// so its wreck is live through the explosion.
pub(super) fn live_model_for(state: CraftState, from: oag_title::destroyed::WreckFrom) -> Live {
    match (state, from) {
        (CraftState::Destroyed, oag_title::destroyed::WreckFrom::Explosion) => Live::Wreck,
        _ => live_model(state),
    }
}

/// Every slot's wreck, `None` for a slot whose source ships none.
#[derive(Debug)]
pub(super) struct Wrecks {
    hull: Vec<Option<Drawable>>,
}

impl Wrecks {
    /// The wreck drawn for `slot`, if its team has one.
    pub(super) fn hull(&self, slot: usize) -> Option<&Drawable> {
        self.hull.get(slot).and_then(Option::as_ref)
    }

    /// Moves every wreck's matrices onto the shared buffer.
    pub(super) fn share_uniforms(&mut self, device: &wgpu::Device, blocks: &mut UniformBlocks) {
        for wreck in self.hull.iter_mut().flatten() {
            wreck.share_uniforms(device, blocks);
        }
    }

    /// Moves every wreck onto the craft's scene block: it is written with the hulls'.
    pub(super) fn share_scene(&mut self, device: &wgpu::Device, blocks: &mut SceneBlocks) {
        for wreck in self.hull.iter_mut().flatten() {
            wreck.share_scene(device, blocks, SceneKind::Ship);
        }
    }

    /// Builds the wreck drawables from each slot's livery: the hull's own
    /// pipeline, depth and glow mask (the wreck is a `.vex` mesh of the same
    /// class).
    pub(super) fn build(
        slots: &Build<'_>,
        depth: mesh_render::Depth,
        zone_art: &mesh_render::zone::StageArt,
    ) -> Result<Self> {
        let mut hull = Vec::with_capacity(GRID_SLOTS as usize);
        for slot in 0..GRID_SLOTS as usize {
            let livery = &slots.liveries[slot.min(slots.liveries.len().saturating_sub(1))];
            let model = livery
                .wreck
                .as_ref()
                .map(|wreck| wreck.model.clone())
                .filter(|model| !model.indices.is_empty());
            hull.push(match model {
                Some(model) => Some(Drawable::new(
                    slots.device,
                    slots.queue,
                    model,
                    mesh_render::BuildOptions {
                        store: slots.store,
                        anisotropy: slots.anisotropy,
                        sample_count: slots.sample_count,
                        depth,
                        zone: zone_art,
                        shadow_maps: slots.shadow_maps,
                        velocity: mesh_render::Velocity::Write,
                        bindless: true,
                        ..mesh_render::BuildOptions::new(slots.format)
                    },
                )?),
                None => None,
            });
        }
        Ok(Self { hull })
    }
}

impl Scene {
    /// Whether this slot draws its wreck this frame: the craft is in the race,
    /// out of it, and has a wreck to show.
    pub(super) fn is_wrecked(&self, race: &Race, slot: usize) -> bool {
        self.wrecks.hull.get(slot).is_some_and(Option::is_some)
            && race.core.sim.ship_active(slot)
            && live_model_for(
                race.core.sim.world.ships[slot].physics.craft_state,
                race.core.sim.destroyed.wreck_from,
            ) == Live::Wreck
    }

    /// Whether the wreck is gone from view: from the big blast on, on a title whose blast
    /// squashes the wreck's matrix and whose state 6 never rewrites it
    /// ([`RaceView::wreck_gone`]). The hull stays undrawn: the live model is still the wreck.
    pub(super) fn wreck_hidden(&self, race: &Race, slot: usize) -> bool {
        race.view.wreck_gone(slot)
    }

    /// Whether the hull is left undrawn for `slot`: the player's own in the
    /// cockpit view (`RaceView::draws_own_ship`), or any craft whose wreck is live.
    pub(super) fn hull_skipped(&self, race: &Race, slot: usize) -> bool {
        race.view.hides_hull_of(&race.core, slot) || self.is_wrecked(race, slot)
    }

    /// Writes every live wreck's pose, as the hull's own is written.
    pub(super) fn write_wrecks(
        &self,
        queue: &Uploads<'_>,
        race: &Race,
        view_projection: Mat4,
        prev_vp: Mat4,
        prev: &motion::Snapshot,
    ) {
        for slot in 0..usize::from(race.core.sim.ship_count()) {
            if !self.is_wrecked(race, slot) || self.wreck_hidden(race, slot) {
                continue;
            }
            if let Some(wreck) = &self.wrecks.hull[slot] {
                wreck.write_hull(
                    queue,
                    view_projection,
                    race.view.ship_model_matrix_of(&race.core, slot),
                    prev_vp * prev.ship(slot, race),
                    HullLayers {
                        sun_occlusion: self.sun_occlusion_layer(slot),
                        scale: race.ship_hull_scale(slot),
                        point: race.ship_hull_points(slot, self.anim_clock.get()),
                        env: None,
                        env_tint: crate::env_probes::ProbeTint::ENGINE,
                        ..Default::default()
                    },
                );
            }
        }
    }

    /// Chooses the `LodGroup` child of every live wreck.
    pub(super) fn select_wreck_lod(
        &self,
        view: ViewBlock,
        race: &Race,
        eye: oag_mesh::mesh::LodEye,
    ) {
        for slot in 0..usize::from(race.core.sim.ship_count()) {
            if self.is_wrecked(race, slot)
                && !self.wreck_hidden(race, slot)
                && let Some(wreck) = &self.wrecks.hull[slot]
            {
                wreck.select_lod(view, race.view.ship_model_matrix_of(&race.core, slot), eye);
            }
        }
    }

    /// Draws every live wreck, where the hulls are drawn.
    pub(super) fn draw_wrecks<'a>(
        &'a self,
        race: &'a Race,
        list: &mut super::record::DrawList<'a>,
    ) {
        for slot in 0..usize::from(race.core.sim.ship_count()) {
            if !self.is_wrecked(race, slot)
                || self.wreck_hidden(race, slot)
                || race.view.hides_hull_of(&race.core, slot)
            {
                continue;
            }
            if let Some(wreck) = &self.wrecks.hull[slot] {
                list.mesh(wreck);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hull is the live model until the craft is `Eliminated`, which is
    /// `Ship_SetState`'s case 5 - the one caller of `Ship_SelectWreckModel`.
    #[test]
    fn the_wreck_is_live_from_state_5_and_not_before() {
        assert_eq!(live_model(CraftState::Racing), Live::Hull);
        assert_eq!(live_model(CraftState::Destroyed), Live::Hull);
        assert_eq!(live_model(CraftState::Eliminated), Live::Wreck);
    }

    /// HD's wreck is live from state 4; Pulse's is not.
    #[test]
    fn hds_wreck_is_live_from_state_4_and_pulses_is_not() {
        use oag_title::destroyed::WreckFrom;
        for (from, destroyed) in [
            (WreckFrom::Explosion, Live::Wreck),
            (WreckFrom::OutOfRace, Live::Hull),
        ] {
            assert_eq!(live_model_for(CraftState::Racing, from), Live::Hull);
            assert_eq!(live_model_for(CraftState::Destroyed, from), destroyed);
            assert_eq!(live_model_for(CraftState::Eliminated, from), Live::Wreck);
        }
    }
}
