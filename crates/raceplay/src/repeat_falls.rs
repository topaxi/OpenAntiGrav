//! The third fall at one place: an AI craft the reset has put back twice, and that has
//! fallen there again, is put down past the place instead of before it.
//!
//! **Ours, a rule against a loop.** The original's reset puts a craft back on its oldest
//! crumb every time. A jump cleared or missed by a unit or two (2048's `sol`, whose own
//! track data puts the craft back at sample 3274 for the gap at 3556) then keeps a craft
//! that arrives short of its field's pace for as long as its luck holds: 15 falls in a row
//! with the original's driver. A person can fly the same jump differently; a driver that
//! has missed it three times has no other way to fly it.
//!
//! The rule fires on nothing by itself. It only moves where a reset that is already
//! happening puts an AI craft down, so a craft that is racing, stunned, held or waiting on
//! the grid never meets it, and a person's craft always gets the original's reset
//! (`docs/gameplay/ai.md`, "The third fall at one place").

use oag_core::math::Vec3;

use crate::RaceSim;
use crate::breadcrumbs::{CRUMB_SLOTS, CRUMB_SPACING, NO_CRUMB_FLAG};

/// How many times in a row a craft is put back before the place it fell at. **Chosen, not
/// measured.**
const PUT_BACK_BEFORE: u8 = 2;

/// How far apart two crumbs may be and still belong to one place: what a full ring spans,
/// since which crumb is oldest moves by the ring as a craft falls earlier or later.
const ONE_PLACE: f32 = CRUMB_SLOTS as f32 * CRUMB_SPACING;

/// The falls of one craft at the place it fell at last.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RepeatFalls {
    /// The crumb the last reset took, and the lap it was on.
    at: Vec3,
    lap: u32,
    count: u8,
}

impl RepeatFalls {
    /// Counts a fall whose reset would put the craft back on `crumb` on `lap`. Returns
    /// whether the craft has already been put back there as often as it gets.
    pub fn fell(&mut self, crumb: Vec3, lap: u32) -> bool {
        let again = self.count > 0 && self.lap == lap && self.at.distance(crumb) <= ONE_PLACE;
        self.count = if again {
            self.count.saturating_add(1)
        } else {
            1
        };
        self.at = crumb;
        self.lap = lap;
        self.count > PUT_BACK_BEFORE
    }

    /// Forgets the place: the craft was put down past it.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Every field, for the state hash; nothing for a craft that has not fallen.
    pub(crate) fn hash_into(&self, hasher: &mut oag_core::hash::StateHasher) {
        if self.count > 0 {
            hasher.write_vec3(self.at);
            hasher.write_u32(self.lap);
            hasher.write_u8(self.count);
        }
    }
}

impl RaceSim {
    /// Where craft `slot` is put down past the place it is falling at: the first sample of
    /// its own line, from where its driver has got to, that has road under it, lies past
    /// any gap within [`ONE_PLACE`] ahead, and where the track's own data lets a craft be
    /// put back. `None` where a quarter of the line holds no such sample.
    pub(super) fn past_the_fall(&self, slot: usize) -> Option<Vec3> {
        let line = self.line_of(slot);
        let n = line.len();
        if n == 0 {
            return None;
        }
        let from = self.world.ships[slot].driver.index as usize % n;
        let mut travelled = 0.0;
        let mut past = from;
        for ahead in 0..n / 4 {
            let index = from + ahead;
            if line.is_unsupported(index) {
                past = index + 1;
            }
            travelled += line.point(index).distance(line.point(index + 1));
            if travelled > ONE_PLACE && !line.is_unsupported(index + 1) {
                break;
            }
        }
        (past..past + n / 4)
            .filter(|&index| !line.is_unsupported(index))
            .filter_map(|index| self.ai_sample_for(slot, index % n))
            .find(|sample| sample.flags & NO_CRUMB_FLAG == 0)
            .map(|sample| Vec3::from_array(sample.pos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Vec3 = Vec3::new(100.0, 0.0, 0.0);

    #[test]
    fn the_third_fall_at_one_place_on_one_lap_is_the_last() {
        let mut falls = RepeatFalls::default();
        assert!(!falls.fell(HERE, 1));
        assert!(!falls.fell(HERE + Vec3::new(40.0, 0.0, 0.0), 1));
        assert!(falls.fell(HERE, 1));
    }

    #[test]
    fn another_lap_or_another_place_starts_the_count_again() {
        let mut falls = RepeatFalls::default();
        falls.fell(HERE, 1);
        falls.fell(HERE, 1);
        assert!(!falls.fell(HERE, 2));
        falls.fell(HERE, 2);
        assert!(!falls.fell(HERE + Vec3::new(500.0, 0.0, 0.0), 2));
    }

    #[test]
    fn a_craft_put_down_past_the_place_starts_clean() {
        let mut falls = RepeatFalls::default();
        for _ in 0..3 {
            falls.fell(HERE, 1);
        }
        falls.forget();
        assert_eq!(falls, RepeatFalls::default());
        assert!(!falls.fell(HERE, 1));
    }

    /// Where no road lies ahead to put the craft down on, the count goes on.
    #[test]
    fn a_craft_with_nowhere_to_go_past_the_place_keeps_falling() {
        let mut falls = RepeatFalls::default();
        for fall in 0..1000 {
            assert_eq!(falls.fell(HERE, 1), fall >= 2, "fall {fall}");
        }
    }
}
