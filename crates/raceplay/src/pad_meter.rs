//! What feeds the Feisar prototype's pad count
//! ([`oag_gameplay::pad_meter::PadMeter`]): a new speed pad, damage from a wall or a weapon,
//! and the lap line (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`, "What drives the
//! meter").

#[cfg(feature = "view")]
use oag_gameplay::MAX_SHIPS;

use super::sim::RaceSim;

impl RaceSim {
    /// A craft crossed onto a new speed pad.
    pub(super) fn meter_pad(&mut self, slot: usize) {
        let ship = &mut self.world.ships[slot];
        if let Some(cap) = ship.armament.pad_meter {
            ship.pad_meter.pad(cap);
        }
    }

    /// A craft lost `lost` shield to a wall or a weapon, the two sources the original counts
    /// (a craft-to-craft bump does not).
    pub(super) fn meter_damage(&mut self, slot: usize, lost: f32) {
        self.world.ships[slot].pad_meter.damaged(lost);
    }

    /// A craft crossed the line.
    pub(super) fn meter_lap(&mut self, slot: usize) {
        self.world.ships[slot].pad_meter.lap();
    }

    pub(super) fn tick_pad_meters(&mut self) {
        let dt = self.dt;
        for ship in &mut self.world.ships {
            ship.pad_meter.tick(dt);
        }
    }

    /// The pads the meter shows for `slot`, `None` for a craft with no meter.
    #[cfg(feature = "view")]
    pub(super) fn pad_meter_lit(&self, slot: usize) -> Option<u8> {
        let ship = self.world.ships.get(slot).filter(|_| slot < MAX_SHIPS)?;
        ship.armament.pad_meter.map(|_| ship.pad_meter.count)
    }
}
