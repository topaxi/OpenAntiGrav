//! The heavy Cannon a craft with `gift_cannon_time` is handed on a timer instead of taking
//! pickups, 2048's and Omega's Qirex prototype
//! (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`).

use crate::sim::RaceSim;
use oag_tables::weapons::{CannonStats, GiftCannonStats, Weapon};

impl RaceSim {
    /// The `GiftCannon` block `slot`'s craft fires and hits with, or `None` for a craft with
    /// no gift (or a table with no block).
    pub(crate) fn gift_cannon_of(&self, slot: usize) -> Option<GiftCannonStats> {
        self.world.ships[slot].armament.gift_cannon_time?;
        self.weapons.as_deref()?.gift_cannon()
    }

    /// The Cannon figures `slot` fires with: the gift block for a gifted craft.
    pub(crate) fn cannon_stats_of(&self, slot: usize, cannon: &CannonStats) -> CannonStats {
        self.gift_cannon_of(slot)
            .map_or(*cannon, |gift| gift.cannon)
    }

    /// What absorbing `weapon` pays `slot`. A gifted Cannon pays its block's figure for the
    /// share of the magazine still in it, an ungifted one the same share of the table's on a
    /// title whose executable does (2048, Omega); everything else the table's whole figure.
    pub(crate) fn absorb_figure(&self, slot: usize, weapon: Weapon) -> Option<f32> {
        if weapon == Weapon::Cannon
            && let Some(gift) = self.gift_cannon_of(slot)
        {
            let held = self.world.ships[slot].pickup.cannon_rounds;
            return Some(gift.cannon.absorb * f32::from(held) / f32::from(gift.full().max(1)));
        }
        if weapon == Weapon::Cannon && self.cannon_absorb_by_magazine {
            let cannon = self.weapons.as_deref()?.cannon()?;
            let full = cannon.rounds.clamp(0.0, 255.0) as u8;
            // `0` is a magazine not yet armed, which is a full one
            // (`oag_weapons::pickup::Held::cannon_rounds`).
            let held = match self.world.ships[slot].pickup.cannon_rounds {
                0 => full,
                held => held,
            };
            return Some(cannon.absorb * f32::from(held) / f32::from(full.max(1)));
        }
        self.weapons.as_deref()?.absorb(weapon)
    }

    /// One tick of every gifted craft's timer. It runs while the craft's slot is empty or its
    /// Cannon holds less than a full magazine, and each time it reaches
    /// `gift_cannon_time` the craft gains `rounds / num_clips`.
    pub(crate) fn tick_gift_cannons(&mut self) {
        let dt = self.dt;
        for slot in 0..self.world.ship_count as usize {
            let Some(gift) = self.gift_cannon_of(slot) else {
                continue;
            };
            let ship = &mut self.world.ships[slot];
            if !ship.in_world()
                || ship.physics.on_grid
                || ship.physics.craft_state != oag_physics::CraftState::Racing
            {
                continue;
            }
            let held = match ship.pickup.weapon {
                None => 0,
                Some(Weapon::Cannon) => ship.pickup.cannon_rounds,
                // Another weapon in the slot is only reachable by `--give` or a mod; it is
                // left alone.
                Some(_) => continue,
            };
            let full = gift.full();
            if ship.pickup.weapon.is_some() && held >= full {
                continue;
            }
            let Some(every) = ship.armament.gift_cannon_time else {
                continue;
            };
            ship.gift_timer += dt;
            if ship.gift_timer < every {
                continue;
            }
            ship.gift_timer = 0.0;
            ship.pickup.grant(Weapon::Cannon);
            ship.pickup.cannon_rounds = held.saturating_add(gift.per_gift()).min(full);
        }
    }
}
