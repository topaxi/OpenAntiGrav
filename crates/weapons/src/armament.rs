//! What one craft's `handlingstats.xml` says about its weapons: how many rockets a press
//! fires, how many mines a drop lays, and which weapons it may be handed at all.
//!
//! 2048 and Omega read `number_of_rockets` and `number_of_mines` off the craft's own
//! `<Weapons>` line; the executable truncates the number and clamps it to `1..=3`
//! and `1..=5`, and a craft whose file leaves the attribute out keeps the value its
//! stats record is constructed with, three and five
//! (`docs/ghidra/functions/ps4-omega-eu/weapon-counts.md`). The set is the `<WeaponSet>`
//! beside it (`oag_tables::handling::WeaponSet`). Pulse, Pure and HD author none of these,
//! so every craft there is the default.

use oag_tables::handling::{Stats, WeaponSet};

/// The most rockets one press puts in the air: the array every volley is built in.
pub const MAX_ROCKETS: u8 = 3;

/// The most mines one drop lays.
pub const MAX_MINES: u8 = 5;

/// One craft's rocket and mine counts and its weapon set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CraftArmament {
    /// Rockets per press, `1..=`[`MAX_ROCKETS`].
    pub rockets: u8,
    /// Mines per drop, `1..=`[`MAX_MINES`].
    pub mines: u8,
    /// What the craft may be handed.
    pub set: WeaponSet,
    /// Seconds between the heavy Cannon rounds this craft is handed with no pad, or `None`
    /// for a craft with no gift. A craft with one also fires and hits with the table's
    /// `GiftCannon` block (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`).
    pub gift_cannon_time: Option<f32>,
    /// Whether an absorb pays this craft anything. `false` for Auricom's prototype
    /// (`can_absorb="false"`): the weapon is still spent, the pool gains nothing and the absorb
    /// feedback does not play (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).
    pub can_absorb: bool,
    /// Scale on the damage this craft's weapons do (`weapon_damage_multiplier`, `1` where the
    /// file authors none).
    pub damage_multiplier: f32,
    /// Scale on the slowdown weapon hits owe this craft (`weapon_slow_down_multiplier`, `1`
    /// where the file authors none).
    pub slow_down_multiplier: f32,
    /// Scale on the push a blast gives this craft (`weapon_blast_force_multiplier`, `1` where
    /// the file authors none; nothing at or below zero).
    pub blast_force_multiplier: f32,
    /// Shield a second the craft regains while racing with damage on (`regenerate_health`,
    /// `0` where the file authors none).
    pub regenerate: f32,
    /// The pads this craft counts for the HUD's meter (`<SpeedPad>`), `None` for a craft
    /// with no meter. Every other craft flies the thrust and speed bars.
    pub pad_meter: Option<u8>,
    /// `speed_pad_increase_engine_amount_range` as authored, `0` for a craft with no meter.
    pub pad_engine_range: f32,
    /// The airbrake full steer gives a person flying this craft, percent (`auto_airbrakes`,
    /// `0..=100`, `0` where the file authors none).
    pub auto_airbrakes: f32,
    /// Whether a person flying this craft always has full thrust (`auto_thrust`).
    pub auto_thrust: bool,
    /// How long this craft's Shield pickup runs where the race takes it from the craft, seconds
    /// (`<ManualShieldStats life_time>`), or `None` for a craft whose file authors none
    /// (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "How long a pickup's Shield lasts").
    pub shield_life_time: Option<f32>,
}

impl Default for CraftArmament {
    /// The stats record's constructor values: a craft that authors no count.
    fn default() -> Self {
        Self {
            rockets: MAX_ROCKETS,
            mines: MAX_MINES,
            set: WeaponSet::default(),
            gift_cannon_time: None,
            can_absorb: true,
            damage_multiplier: 1.0,
            slow_down_multiplier: 1.0,
            blast_force_multiplier: 1.0,
            regenerate: 0.0,
            pad_meter: None,
            pad_engine_range: 0.0,
            auto_airbrakes: 0.0,
            auto_thrust: false,
            shield_life_time: None,
        }
    }
}

impl CraftArmament {
    /// The counts a craft's authored `<Weapons>` line gives, the executable's law:
    /// truncate toward zero, then clamp (rockets `1..=3`, mines `1..=5`); an attribute
    /// the line leaves out is the [`Default`].
    #[must_use]
    pub fn from_authored(rockets: Option<f32>, mines: Option<f32>) -> Self {
        let default = Self::default();
        Self {
            rockets: rockets.map_or(default.rockets, |n| clamp(n, MAX_ROCKETS)),
            mines: mines.map_or(default.mines, |n| clamp(n, MAX_MINES)),
            set: default.set,
            ..default
        }
    }

    /// What one craft's `handlingstats.xml` gives.
    #[must_use]
    pub fn from_stats(stats: &Stats) -> Self {
        let counts = stats.weapons.map_or_else(Self::default, |weapons| {
            Self::from_authored(weapons.number_of_rockets, weapons.number_of_mines)
        });
        Self {
            set: stats.weapon_set,
            // The executable asks only whether it is above zero.
            gift_cannon_time: stats
                .weapons
                .and_then(|weapons| weapons.gift_cannon_time)
                .filter(|&seconds| seconds > 0.0),
            // Left out, the stats record's constructor values: absorb, `1.0`.
            can_absorb: stats
                .weapons
                .and_then(|weapons| weapons.can_absorb)
                .unwrap_or(true),
            damage_multiplier: stats
                .weapons
                .and_then(|weapons| weapons.weapon_damage_multiplier)
                .unwrap_or(1.0),
            slow_down_multiplier: stats
                .weapons
                .and_then(|weapons| weapons.weapon_slow_down_multiplier)
                .unwrap_or(1.0),
            // The executable's push block runs only above zero.
            blast_force_multiplier: stats
                .weapons
                .and_then(|weapons| weapons.weapon_blast_force_multiplier)
                .map_or(1.0, |scale| scale.max(0.0)),
            // The executable asks only whether it is above zero.
            regenerate: stats
                .regenerate_health
                .filter(|&rate| rate > 0.0)
                .unwrap_or(0.0),
            // The HUD's bind asks only whether the range is above zero.
            pad_meter: stats
                .speed_pad
                .filter(|pad| pad.engine_amount_range.is_some_and(|range| range > 0.0))
                .and_then(|pad| pad.pads)
                .filter(|&pads| pads >= 1.0)
                .map(|pads| clamp(pads, u8::MAX)),
            pad_engine_range: stats
                .speed_pad
                .and_then(|pad| pad.engine_amount_range)
                .filter(|&range| range > 0.0)
                .unwrap_or(0.0),
            auto_airbrakes: stats.auto_airbrakes.map_or(0.0, |p| p.clamp(0.0, 100.0)),
            auto_thrust: stats.auto_thrust,
            // The executable raises no Shield for a time at or below zero.
            shield_life_time: stats.shield_life_time.filter(|&seconds| seconds > 0.0),
            ..counts
        }
    }
}

/// Truncates and clamps one authored count to `1..=max`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clamp(authored: f32, max: u8) -> u8 {
    // `as i32` truncates toward zero and saturates, the executable's `(int)` cast.
    (authored as i32).clamp(1, i32::from(max)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_the_constructor_values() {
        assert_eq!(
            CraftArmament::default(),
            CraftArmament {
                rockets: 3,
                mines: 5,
                set: WeaponSet::default(),
                gift_cannon_time: None,
                ..CraftArmament::default()
            }
        );
        assert_eq!(
            CraftArmament::from_authored(None, None),
            CraftArmament::default()
        );
    }

    #[test]
    fn an_authored_count_truncates_then_clamps() {
        let counts = |r, m| CraftArmament::from_authored(Some(r), Some(m));
        assert_eq!(
            counts(2.0, 4.0),
            CraftArmament {
                rockets: 2,
                mines: 4,
                set: WeaponSet::default(),
                gift_cannon_time: None,
                ..CraftArmament::default()
            }
        );
        assert_eq!(
            counts(1.9, 3.9),
            CraftArmament {
                rockets: 1,
                mines: 3,
                set: WeaponSet::default(),
                gift_cannon_time: None,
                ..CraftArmament::default()
            }
        );
        assert_eq!(
            counts(0.0, 0.0),
            CraftArmament {
                rockets: 1,
                mines: 1,
                set: WeaponSet::default(),
                gift_cannon_time: None,
                ..CraftArmament::default()
            }
        );
        assert_eq!(
            counts(-2.0, -1.0),
            CraftArmament {
                rockets: 1,
                mines: 1,
                set: WeaponSet::default(),
                gift_cannon_time: None,
                ..CraftArmament::default()
            }
        );
        assert_eq!(
            counts(9.0, 9.0),
            CraftArmament {
                rockets: 3,
                mines: 5,
                set: WeaponSet::default(),
                gift_cannon_time: None,
                ..CraftArmament::default()
            }
        );
    }

    #[test]
    fn one_attribute_leaves_the_other_at_its_default() {
        assert_eq!(
            CraftArmament::from_authored(Some(1.0), None),
            CraftArmament {
                rockets: 1,
                mines: 5,
                set: WeaponSet::default(),
                gift_cannon_time: None,
                ..CraftArmament::default()
            }
        );
    }
}
