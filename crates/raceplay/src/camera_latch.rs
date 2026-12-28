//! The station a craft's destroy camera will start from: the one it last drove past
//! (`docs/ghidra/functions/psp-pulse-usa/camera.md`, "The craft's latched station").
//!
//! View state, outside [`RaceSim::state_hash`], kept on [`RaceSim`] so that a snapshot carries
//! it through a rewind, a replay seek and a network correction. It needs only the stations'
//! aim points, so a build that draws with its own renderer can latch without the `view` half.

#![cfg_attr(not(feature = "camera"), allow(dead_code))]

use std::num::NonZeroU8;

use oag_core::math::Vec3;

use crate::sim::RaceSim;

/// A station's place in the circuit's list, counted from one; `None` before the craft has
/// driven past any.
pub(crate) type LatchedStation = Option<NonZeroU8>;

/// The list index a latch holds.
pub(crate) fn index(latch: LatchedStation) -> Option<usize> {
    latch.map(|held| usize::from(held.get()) - 1)
}

impl RaceSim {
    /// Has each person's craft take the first station, in list order, whose aim it is strictly
    /// within the title's radius of, and otherwise keep the one it had: the original does this
    /// every frame, in every craft state.
    pub(crate) fn latch_camera_stations(
        &mut self,
        player: usize,
        aims: impl Iterator<Item = Vec3> + Clone,
    ) {
        let Some(within) = self.destroyed.camera.latches_within else {
            return;
        };
        for slot in 0..self.world.ship_count as usize {
            if slot != player && !self.world.person_flown(slot) {
                continue;
            }
            let at = self.world.ships[slot].physics.body.position;
            let found = aims
                .clone()
                .position(|aim| (aim - at).length_squared() < within * within)
                .and_then(|station| u8::try_from(station + 1).ok())
                .and_then(NonZeroU8::new);
            if found.is_some() {
                self.camera_latch[slot] = found;
            }
        }
    }
}
