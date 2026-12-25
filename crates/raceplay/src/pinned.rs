//! A craft held against the scenery: an opponent that keeps its throttle open and cannot
//! get away from one place.
//!
//! **Ours.** [`oag_race::recovery::STALL_SPEED`] catches a craft that has stopped. One that
//! shuffles at two units per second along a rail, or that a neighbour nudges, starts that
//! dwell again at every twitch and used to push at the wall for a minute, or until it was
//! wrecked there. This one asks how far the craft has got instead
//! (`docs/gameplay/ai.md`, "A craft pinned in one place").
//!
//! It counts only while the hull is touching the track's walls or floor, or the hover probes
//! find no road: neither is so of a craft that hovers. So a craft that other craft are
//! holding up on the open road is left to them, and so is one that a weapon is stunning or
//! slowing, that is waiting on the grid, or that has finished.

use oag_core::math::Vec3;

use crate::RaceSim;

/// Ticks without a touch of the scenery that end the stay: a craft leaning on a rail
/// touches it several times a second and not on every tick. **Chosen, not measured.**
const LET_GO_TICKS: u8 = 60;

/// One craft's stay at the scenery it is touching.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pinned {
    /// Where the scenery first touched it.
    place: Vec3,
    /// Ticks since then with the throttle open.
    ticks: u32,
    /// Ticks of the stay left without another touch; zero is a craft that is not held.
    hold: u8,
}

impl Pinned {
    /// The scenery is holding the craft at `position` this tick.
    pub(crate) fn touched(&mut self, position: Vec3) {
        if self.hold == 0 {
            *self = Self {
                place: position,
                ticks: 0,
                hold: 0,
            };
        }
        self.hold = LET_GO_TICKS;
    }

    /// One tick at `position`, `pushing` with the throttle open.
    fn stay(&mut self, position: Vec3, pushing: bool, radius: f32) {
        self.hold = self.hold.saturating_sub(1);
        if self.hold == 0 || self.place.distance(position) > radius {
            *self = Self::default();
        } else if pushing {
            self.ticks += 1;
        }
    }

    /// Every field, for the state hash; nothing for a craft no scenery is holding.
    pub(crate) fn hash_into(&self, hasher: &mut oag_core::hash::StateHasher) {
        if self.hold > 0 {
            hasher.write_vec3(self.place);
            hasher.write_u32(self.ticks);
            hasher.write_u8(self.hold);
        }
    }
}

impl RaceSim {
    /// Whether this opponent has pushed at the scenery for
    /// [`oag_race::recovery::PINNED_TICKS`] without getting
    /// [`oag_race::recovery::PINNED_RADIUS`] away. Advances the count.
    pub(super) fn pinned_too_long(&mut self, slot: usize) -> bool {
        let ship = &self.world.ships[slot];
        let physics = &ship.physics;
        let held = physics.stun_timer > 0.0 || physics.slowdown_timer > 0.0;
        let pinned = &mut self.pinned[slot];
        if held || ship.standing.finished() {
            *pinned = Pinned::default();
        } else if physics.time_airborne > 0.0 {
            // Nothing under the hover probes: a craft that gets nowhere like this is not
            // flying, it is standing on its nose or its tail.
            pinned.touched(physics.body.position);
        }
        pinned.stay(
            physics.body.position,
            physics.thrust > 0.0,
            self.reset_triggers.pinned_radius,
        );
        pinned.ticks >= self.reset_triggers.pinned_ticks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Vec3 = Vec3::new(10.0, 0.0, 0.0);

    #[test]
    fn a_craft_that_shuffles_along_the_scenery_is_counted() {
        let mut pinned = Pinned::default();
        for tick in 0..300 {
            let at = HERE + Vec3::Z * (tick as f32 * 0.03);
            if tick % 24 == 0 {
                pinned.touched(at);
            }
            pinned.stay(at, true, 15.0);
        }
        assert_eq!(pinned.ticks, 300);
    }

    #[test]
    fn a_craft_that_no_scenery_touches_is_not_counted() {
        let mut pinned = Pinned::default();
        for _ in 0..1000 {
            pinned.stay(HERE, true, 15.0);
        }
        assert_eq!(pinned, Pinned::default());
        pinned.touched(HERE);
        for _ in 0..LET_GO_TICKS {
            pinned.stay(HERE, true, 15.0);
        }
        assert_eq!(pinned, Pinned::default(), "one touch held it for ever");
    }

    #[test]
    fn a_craft_that_scrapes_along_and_gets_away_starts_again() {
        let mut pinned = Pinned::default();
        for tick in 0..1000 {
            let at = Vec3::Z * tick as f32;
            pinned.touched(at);
            pinned.stay(at, true, 15.0);
            assert!(pinned.ticks <= 16, "{} ticks on the move", pinned.ticks);
        }
    }

    #[test]
    fn a_craft_that_is_not_pushing_is_not_counted() {
        let mut pinned = Pinned::default();
        for _ in 0..1000 {
            pinned.touched(HERE);
            pinned.stay(HERE, false, 15.0);
        }
        assert_eq!(pinned.ticks, 0);
    }
}
