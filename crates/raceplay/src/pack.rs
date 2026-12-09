//! The field's middle along the lap: what [`oag_ai::PackBand`] eases a craft toward, and the
//! reference the original driver's rubber band reads in a race nobody flies.
//!
//! The pack is every active craft in the world that is racing on the ring; a wreck or a
//! craft waiting to be put back is left out, or it would drag the middle back, and so is a
//! craft on a fork's other route until it rejoins. Positions are arc lengths along the
//! racing line at each craft's own driver index, which every craft's driver keeps live
//! (`oag_ai::Driver::locate`); the lap counter's standing is not used, since it stops at a
//! craft's finish and a background race runs past its laps. A lapped craft counts where it
//! is on the road, not where it is in the order.

use super::*;

impl RaceSim {
    /// Each slot's lead over the pack's middle, in units along the lap (negative behind), for
    /// every racing craft on the ring; `None` for the rest, or for every slot when nobody is.
    /// Public for an embedder that measures its own pack.
    #[must_use]
    pub fn pack_leads(&self) -> [Option<f32>; MAX_SHIPS] {
        let mut leads = [None; MAX_SHIPS];
        let line = &self.racing_line;
        let samples = line.len();
        if samples < 2 {
            return leads;
        }
        let count = self.world.ship_count as usize;
        let mut index = [0usize; MAX_SHIPS];
        let mut slots = [0usize; MAX_SHIPS];
        let mut n = 0;
        for (slot, ship) in self.world.ships.iter().enumerate().take(count) {
            if ship.active
                && ship.in_world()
                && ship.physics.craft_state == oag_physics::CraftState::Racing
                && ship.driver.branching.route == 0
            {
                index[n] = (ship.driver.index as usize).min(samples - 1);
                slots[n] = slot;
                n += 1;
            }
        }
        if n == 0 {
            return leads;
        }
        // One walk of the ring gives every craft's arc length and the lap's.
        let mut at = [0.0f32; MAX_SHIPS];
        let mut walked = 0.0f32;
        for k in 0..samples {
            for m in 0..n {
                if index[m] == k {
                    at[m] = walked;
                }
            }
            walked += line.point(k).distance(line.point((k + 1) % samples));
        }
        let Some(middle) = oag_ai::pack_middle(&at[..n], walked) else {
            return leads;
        };
        for m in 0..n {
            leads[slots[m]] = Some(oag_ai::lead_over(at[m], middle, walked));
        }
        leads
    }

    /// [`Self::pack_leads`] when the embedder's pack band (`oag_ai::PackBand`) is on, else
    /// none: measured once a tick before anyone moves. Never on in a race this game starts.
    pub(super) fn banded_pack_leads(&self) -> [Option<f32>; MAX_SHIPS] {
        if self.ai_tuning.pack_band.is_some() {
            self.pack_leads()
        } else {
            [None; MAX_SHIPS]
        }
    }

    /// The racing craft nearest the pack's middle, the lowest slot on a tie; `None` when
    /// nobody is racing or the track has no closed lap.
    pub(super) fn pack_middle_slot(&self) -> Option<usize> {
        let leads = self.pack_leads();
        (0..self.world.ship_count as usize)
            .filter_map(|slot| leads[slot].map(|lead| (slot, lead.abs())))
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
            .map(|(slot, _)| slot)
    }
}
