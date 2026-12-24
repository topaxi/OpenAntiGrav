//! `--detonator-bomb`: the original's bomb, laid in ours and held at what was read of it.

use log::warn;

/// A bomb of the original's at a captured frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarriedBomb {
    /// Where it stood.
    pub position: oag_core::math::Vec3,
    /// Its envelope and age ([`oag_raceplay::Race::pin_bombs`]).
    pub pin: oag_raceplay::BombPin,
}

impl CarriedBomb {
    /// Lays the bomb on ours' nearest lane and holds it.
    pub(super) fn lay(&self, race: &mut oag_raceplay::Race) {
        match race.core.sim.carry_detonator_bomb(self.position) {
            Some(lane) => race.pin_bombs([(lane, self.pin)]),
            None => warn!("--detonator-bomb: no survey lane near {:?}", self.position),
        }
    }
}
