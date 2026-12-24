//! The shell casing each Cannon round throws out, with its smoke puff:
//! `WO_SPENT_CARTRIDGE`, or `WO_SUPER_CARTRIDGE` for a gifted magazine
//! (`docs/ghidra/functions/vita-2048-eu-v104/cannon-casings.md`).
//!
//! The effect is spawned once where the round left and is not kept on the craft. A title whose
//! table answers neither trigger, and every race in the HD-lineage modes, throws none.

use super::*;

/// How much of the firing craft's velocity the casing carries (`0x811dda50`: the craft's
/// velocity over `60`, times `0.75`, in units per tick).
pub(crate) const CASING_VELOCITY_SHARE: f32 = 0.75;

/// Where the internal view throws from: behind the craft node and beside it, along the node's
/// rows (`0x811dcff8`).
const INTERNAL_BACK: f32 = 2.0;
const INTERNAL_SIDE: f32 = 2.5;

#[cfg(feature = "view")]
impl RaceView {
    /// Starts one casing effect for every round that left on the last step. After
    /// `projectile::step`, before `Stage::advance`.
    pub(crate) fn advance_cannon_casings(&mut self, core: &SimRace) {
        // No ports is the HD-lineage modes, which throw no casing from either view.
        if self.cannon_ports.is_empty() {
            return;
        }
        let dt = core.sim.dt;
        for projectile in &core.sim.world.projectiles.slots {
            // A round is one step old on exactly one pass of this.
            let age = oag_weapons::projectile::MAX_FLIGHT_SECONDS - projectile.lifetime;
            if projectile.kind != Some(oag_tables::weapons::Weapon::Cannon)
                || !(0.5 * dt..1.5 * dt).contains(&age)
            {
                continue;
            }
            let owner = usize::from(projectile.owner);
            let trigger = if core.sim.gift_cannon_of(owner).is_some() {
                Trigger::CannonSuperCasing
            } else {
                Trigger::CannonCasing
            };
            let Some(effect) = self.handles.get(trigger).cloned() else {
                continue;
            };
            let Some((at, up)) = self.casing_port(core, projectile) else {
                continue;
            };
            let velocity = core.sim.world.ships[owner].physics.body.linear_velocity;
            if let Some(playing) = self.stage.play_expendable(&effect, at, 1.0) {
                self.stage.orient_surface(playing, up);
                self.stage
                    .carry(playing, &effect, velocity * CASING_VELOCITY_SHARE);
            }
        }
    }

    /// Where a round's casing leaves and the `+Y` it is thrown along: the round's muzzle
    /// locator, or, for the craft the internal view sits in, beside the craft node.
    fn casing_port(
        &self,
        core: &SimRace,
        projectile: &oag_weapons::projectile::Projectile,
    ) -> Option<(Vec3, Vec3)> {
        let slot = usize::from(projectile.owner);
        if slot == 0 && self.camera_view == oag_display::display::CameraView::Internal {
            let body = &core.sim.world.ships.get(slot)?.physics.body;
            let model = self.ship_model_matrix_of(core, slot);
            let side = if (projectile.position - body.position).dot(body.right()) < 0.0 {
                -INTERNAL_SIDE
            } else {
                INTERNAL_SIDE
            };
            let at = model.w_axis.truncate()
                + model.z_axis.truncate() * INTERNAL_BACK
                + model.x_axis.truncate() * side;
            return Some((at, model.y_axis.truncate().normalize_or_zero()));
        }
        let (at, axes) = self.cannon_port_matrix(core, &self.cannon_ports, projectile)?;
        Some((at, axes[1]))
    }
}

#[cfg(feature = "view")]
impl Race {
    /// Live particles of the `(spent, super)` casing effects, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn casings_for_tests(&self) -> (usize, usize) {
        let alive = |trigger| {
            self.view
                .handles
                .get(trigger)
                .map_or(0, |effect| self.view.stage.alive_of_effect(effect))
        };
        (
            alive(Trigger::CannonCasing),
            alive(Trigger::CannonSuperCasing),
        )
    }
}
