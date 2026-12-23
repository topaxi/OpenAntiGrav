//! What a split screen keeps per seat and stereo eye, built when it is first drawn.

use std::cell::{Cell, Ref, RefCell};

/// The most seats a split holds a lane for, as `oag_race` allows.
pub const MAX_SEATS: usize = 8;

/// Where the lane of `seat` seen by the right eye (`right`) or the left one, or a mono view, is
/// kept. The seat and the eye are clamped each on its own, so no two of them share a lane.
fn index(seat: usize, right: bool) -> usize {
    seat.min(MAX_SEATS - 1) + usize::from(right) * MAX_SEATS
}

/// The seats' lanes, built when a split first asks for them, and how many builds that took
/// (a lane forgotten and asked for again is built again, which a live count cannot show).
#[derive(Debug)]
pub(crate) struct SeatLanes<L>(RefCell<Vec<Option<L>>>, Cell<u64>);

impl<L> Default for SeatLanes<L> {
    fn default() -> Self {
        Self(RefCell::new(Vec::new()), Cell::new(0))
    }
}

impl<L> SeatLanes<L> {
    /// How many seats hold a lane right now.
    pub(crate) fn built(&self) -> usize {
        self.0.borrow().iter().flatten().count()
    }

    /// How many lanes have been built so far.
    pub(crate) fn builds(&self) -> u64 {
        self.1.get()
    }

    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    /// Forgets both eyes' lanes of `seat`.
    pub(crate) fn retire(&self, seat: usize) {
        let mut lanes = self.0.borrow_mut();
        for right in [false, true] {
            if let Some(lane) = lanes.get_mut(index(seat, right)) {
                lane.take();
            }
        }
    }

    pub(crate) fn get_or_build(
        &self,
        seat: usize,
        right: bool,
        build: impl FnOnce() -> L,
    ) -> Ref<'_, L> {
        let seat = index(seat, right);
        {
            let mut lanes = self.0.borrow_mut();
            if lanes.len() <= seat {
                lanes.resize_with(seat + 1, || None);
            }
            if lanes[seat].is_none() {
                lanes[seat] = Some(build());
                self.1.set(self.1.get() + 1);
            }
        }
        Ref::map(self.0.borrow(), |lanes| {
            lanes[seat].as_ref().expect("built above")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No two of the seats and eyes share a lane, the last seat's right eye and the first
    /// seat's left among them, and retiring a seat forgets both its eyes and no other's.
    #[test]
    fn every_seat_and_eye_has_a_lane_of_its_own() {
        let lanes = SeatLanes::<(usize, bool)>::default();
        for seat in 0..MAX_SEATS {
            for right in [false, true] {
                assert_eq!(
                    *lanes.get_or_build(seat, right, || (seat, right)),
                    (seat, right)
                );
            }
        }
        assert_eq!(lanes.built(), 2 * MAX_SEATS);
        assert_eq!(*lanes.get_or_build(0, false, || unreachable!()), (0, false));
        assert_eq!(
            *lanes.get_or_build(MAX_SEATS - 1, true, || unreachable!()),
            (7, true)
        );
        lanes.retire(3);
        assert_eq!(lanes.built(), 2 * MAX_SEATS - 2);
    }
}
