//! A race on which nothing moves: every question [`super`] answers, answered with no.

use oag_ai::Line;
use oag_core::math::Vec3;
use oag_physics::{CollisionWorld, ShipControls};

use crate::RaceSim;
use crate::routes::RouteLine;

/// How far each triggered animation has got: there is none.
#[derive(Debug)]
pub(crate) struct Runs;

/// What moves on the circuit: nothing.
#[derive(Debug, Clone, Default)]
pub struct Movers(());

impl Movers {
    /// The collision world of `track`, everything on it standing where it starts.
    #[must_use]
    pub fn take(track: &mut oag_trackfile::Track) -> (CollisionWorld, Self) {
        track.stand_still();
        let world = oag_gameplay::collision::collision_world(&track.nodes);
        (world, Self(()))
    }

    pub(crate) fn see_the_gates(&mut self, _: &CollisionWorld, _: &Line, _: &[RouteLine]) {}

    pub(crate) fn hash_circuit(&self, _: &CollisionWorld, _: &mut impl std::fmt::Write) {}

    pub(crate) fn hash_rules(&self, _: &mut impl std::fmt::Write) {}

    pub(crate) fn hash_runs(&self, _: &mut oag_core::hash::StateHasher) {}

    pub(crate) fn words(&self) -> impl Iterator<Item = u64> + '_ {
        std::iter::empty()
    }

    pub(crate) fn runs_of(&self, _: &[u64], _: u64) -> Option<Runs> {
        Some(Runs)
    }

    #[cfg(feature = "view")]
    pub(crate) fn seconds_into(&self, _: u32, _: u64, _: f32) -> Option<f32> {
        None
    }

    #[cfg(test)]
    pub(crate) fn shares_constant_half_with(&self, _: &Self) -> bool {
        true
    }

    pub(crate) fn any_triggered(&self) -> bool {
        false
    }
}

impl RaceSim {
    pub(crate) fn move_parts(&mut self) {}

    pub(crate) fn start_movers(&mut self) {}

    #[inline(always)]
    pub(crate) fn send_orders(&mut self, _: &[u32; oag_gameplay::MAX_SHIPS]) {}

    pub(crate) fn adopt_runs(&mut self, _: Runs) {}

    pub(crate) fn in_the_way(&self, _: Vec3) -> bool {
        false
    }

    pub(crate) fn no_place_for_a_crumb(&self, _: usize) -> bool {
        false
    }

    pub(crate) fn on_a_moving_floor(&self, _: usize) -> bool {
        false
    }

    pub(crate) fn watch_the_gates(&mut self) {}

    pub(crate) fn hold_for_a_gate(&self, _: usize, _: &mut ShipControls) -> bool {
        false
    }

    pub(crate) fn any_gates(&self) -> bool {
        false
    }

    pub(crate) fn way_past_a_shut_gate(&self, _: usize, _: usize, _: u16, _: bool) -> Option<u16> {
        None
    }

    pub(crate) fn short_of_the_nose(&self, _: usize, _: &RouteLine) -> bool {
        false
    }

    pub(crate) fn patience_at_a_gate(&self, _: usize) -> Option<u32> {
        None
    }
}

impl crate::Race {
    pub(crate) fn take_the_caught_away(
        &mut self,
        _: usize,
        _: &oag_physics::WallResponse,
        _: Option<usize>,
    ) -> bool {
        false
    }
}
