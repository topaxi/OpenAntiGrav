//! A gate that is shut for good opens by itself once it has kept a craft waiting for as long as its
//! author allows, so that no road is ever closed on a whole field for the rest of a race
//! (`docs/physics/moving-collision.md`, "In a race", gives way).

use oag_gameplay::MAX_SHIPS;
use oag_physics::CraftState;
use oag_race::RaceState;

use super::gates::Order;
use crate::RaceSim;

/// How near to a shut gate a person's craft waits at it, in world units. **Chosen**: a few lengths
/// more than a driver stops at, so that somebody who circles before it is still there.
const WAITS: f32 = 120.0;

impl RaceSim {
    /// What the craft that have waited too long would have opened, by slot. An opponent waits
    /// where it stands still, a person wherever they are before the gate; both count in
    /// `stalled_ticks`.
    pub(super) fn who_waited_too_long(&mut self) -> [Option<Order>; MAX_SHIPS] {
        let mut waited = [None; MAX_SHIPS];
        if !self.movers.any_gives_way() {
            return waited;
        }
        for (slot, waited) in waited
            .iter_mut()
            .enumerate()
            .take(self.world.ship_count.into())
        {
            let order = if self.world.person_flown(slot) {
                let order = self.person_waits_for(slot);
                self.stalled_ticks[slot] = match order {
                    Some(_) => self.stalled_ticks[slot].saturating_add(1),
                    None => 0,
                };
                order
            } else {
                self.movers.held.order(slot)
            };
            *waited = order.filter(|&order| {
                (self.movers.gives_way(order))
                    .is_some_and(|ticks| self.stalled_ticks[slot] >= ticks)
            });
        }
        waited
    }

    /// What would open the gate a person's craft waits at.
    fn person_waits_for(&self, slot: usize) -> Option<Order> {
        let ship = &self.world.ships[slot];
        let races = ship.in_world()
            && ship.physics.craft_state == CraftState::Racing
            && !ship.standing.finished()
            && !RaceState::thrust_gated(self.world.tick);
        races
            .then(|| self.shut_before(ship.physics.body.position, WAITS))
            .flatten()
    }
}
