//! The pad count behind 2048's Feisar prototype HUD meter: the craft's `+0x5e0`, counted on
//! every new speed pad and taken back by damage and the lap line
//! (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`, "What drives the meter").
//!
//! Only a craft whose handling authors `<SpeedPad>` counts
//! ([`oag_weapons::armament::CraftArmament::pad_meter`]). Nothing in the simulation reads the
//! count, so it is presentation state and not hashed.

#[cfg(feature = "view")]
use oag_gameplay::MAX_SHIPS;

use super::sim::RaceSim;

/// Seconds a damage hit keeps the count from dropping again (the executable's `+0x5e4`).
const DROP_COOLDOWN_SECONDS: f32 = 0.5;

/// The least damage that drops a pad.
const DROP_DAMAGE: f32 = 0.1;

/// One craft's counted pads.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct PadMeter {
    pub count: u8,
    cooldown: f32,
}

impl PadMeter {
    fn pad(&mut self, cap: u8) {
        self.count = self.count.saturating_add(1).min(cap);
    }

    fn damaged(&mut self, lost: f32) {
        if lost >= DROP_DAMAGE && self.cooldown <= 0.0 && self.count > 0 {
            self.count -= 1;
            self.cooldown = DROP_COOLDOWN_SECONDS;
        }
    }

    fn tick(&mut self, dt: f32) {
        self.cooldown = (self.cooldown - dt).max(0.0);
    }

    fn lap(&mut self) {
        self.count = 0;
    }
}

impl RaceSim {
    /// A craft crossed onto a new speed pad.
    pub(super) fn meter_pad(&mut self, slot: usize) {
        if let Some(cap) = self.world.ships[slot].armament.pad_meter {
            self.pad_meters[slot].pad(cap);
        }
    }

    /// A craft lost `lost` shield to a wall or a weapon, the two sources the original counts
    /// (a craft-to-craft bump does not).
    pub(super) fn meter_damage(&mut self, slot: usize, lost: f32) {
        self.pad_meters[slot].damaged(lost);
    }

    /// A craft crossed the line.
    pub(super) fn meter_lap(&mut self, slot: usize) {
        self.pad_meters[slot].lap();
    }

    pub(super) fn tick_pad_meters(&mut self) {
        let dt = self.dt;
        for meter in &mut self.pad_meters {
            meter.tick(dt);
        }
    }

    /// The pads the meter shows for `slot`, `None` for a craft with no meter.
    #[cfg(feature = "view")]
    pub(super) fn pad_meter_lit(&self, slot: usize) -> Option<u8> {
        (slot < MAX_SHIPS && self.world.ships[slot].armament.pad_meter.is_some())
            .then(|| self.pad_meters[slot].count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_count_to_the_cap_and_damage_takes_one_back_at_most_twice_a_second() {
        let mut meter = PadMeter::default();
        for _ in 0..12 {
            meter.pad(10);
        }
        assert_eq!(meter.count, 10);
        meter.damaged(0.05);
        assert_eq!(meter.count, 10, "below the least damage");
        meter.damaged(1.0);
        meter.damaged(1.0);
        assert_eq!(meter.count, 9, "inside the cooldown");
        meter.tick(DROP_COOLDOWN_SECONDS);
        meter.damaged(1.0);
        assert_eq!(meter.count, 8);
        meter.lap();
        assert_eq!(meter.count, 0);
        meter.tick(1.0);
        meter.damaged(1.0);
        assert_eq!(meter.count, 0, "nothing to take");
    }
}
