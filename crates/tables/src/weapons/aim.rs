//! A mod's override of how this engine's own driver lines up an unguided weapon
//! (`docs/tools/mods.md`, "AI aim"): one value of `oag_ai::WeaponAim` for the Rocket, the
//! Plasma or the Cannon. No disc authors these; they are our driver's tuning
//! (`docs/gameplay/ai.md`, "Per weapon"), carried here as plain data so a manifest reader
//! and a load can hold them without the driver crate.

use super::Weapon;

/// The weapons our driver aims ([`AimPatch::weapon`]): the straight shots.
pub const AIMED: [Weapon; 3] = [Weapon::Rocket, Weapon::Plasma, Weapon::Cannon];

/// One value of a weapon's aim, in the manifest's spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AimField {
    /// The share of the way the lean goes toward the rival; `0.0..=1.0`.
    Pull,
    /// The nearest rival, in units, the lean aims at.
    MinRange,
    /// The farthest rival, in units, the lean aims at; unset leans as far as the
    /// driver would shoot.
    MaxRange,
    /// The share of a rival's drift the lead predicts; `0.0..=1.0`.
    Lead,
    /// The longest flight, in seconds, a lead is trusted over.
    MaxFlight,
    /// How far, in units across, a led shot may pass from the rival for the trigger.
    LeadMiss,
    /// How long, in seconds held, the trigger waits for a lead.
    Patience,
    /// How long, in seconds held, before the lean starts.
    LeanAfter,
    /// How long, in seconds of a pressed shot's delay left, before the lean lets go.
    LetGo,
}

impl AimField {
    /// Every field, in the order the manifest documents them.
    pub const ALL: [Self; 9] = [
        Self::Pull,
        Self::MinRange,
        Self::MaxRange,
        Self::Lead,
        Self::MaxFlight,
        Self::LeadMiss,
        Self::Patience,
        Self::LeanAfter,
        Self::LetGo,
    ];

    /// The key that names it in a mod's manifest.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Pull => "pull",
            Self::MinRange => "min-range",
            Self::MaxRange => "max-range",
            Self::Lead => "lead",
            Self::MaxFlight => "max-flight",
            Self::LeadMiss => "lead-miss",
            Self::Patience => "patience",
            Self::LeanAfter => "lean-after",
            Self::LetGo => "let-go",
        }
    }

    /// The field a manifest key names.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|field| field.key() == key)
    }

    /// The largest value the field takes: a share is at most one, the rest unbounded.
    fn max(self) -> f32 {
        match self {
            Self::Pull | Self::Lead => 1.0,
            _ => f32::MAX,
        }
    }
}

/// One checked value: `weapon`'s `field` set to `value`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimPatch {
    weapon: Weapon,
    field: AimField,
    value: f32,
}

impl AimPatch {
    /// `weapon`'s `field` at `value`, or why not: the weapon has to be one our driver
    /// aims ([`AIMED`]) and the value finite, not negative, and a share no more than one.
    ///
    /// # Errors
    ///
    /// The reason, in words a mod author can act on.
    pub fn new(weapon: Weapon, field: AimField, value: f32) -> Result<Self, String> {
        if !AIMED.contains(&weapon) {
            let aimed: Vec<String> = AIMED
                .iter()
                .map(|weapon| weapon.as_type().to_ascii_lowercase())
                .collect();
            return Err(format!(
                "{:?} is not aimed by steering; only {} are",
                weapon.as_type().to_ascii_lowercase(),
                aimed.join(", ")
            ));
        }
        if !value.is_finite() || value < 0.0 || value > field.max() {
            let range = if field.max() < f32::MAX {
                format!("0 to {}", field.max())
            } else {
                "finite and not negative".to_string()
            };
            return Err(format!("{} is {value}; it must be {range}", field.key()));
        }
        Ok(Self {
            weapon,
            field,
            value,
        })
    }

    /// The weapon it sets.
    #[must_use]
    pub fn weapon(&self) -> Weapon {
        self.weapon
    }

    /// The value of that weapon's aim it sets.
    #[must_use]
    pub fn field(&self) -> AimField {
        self.field
    }

    /// What it sets it to.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.value
    }

    /// `<weapon>.<field>`, the way the manifest spells it.
    #[must_use]
    pub fn path(&self) -> String {
        format!(
            "{}.{}",
            self.weapon.as_type().to_ascii_lowercase(),
            self.field.key()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_names_its_field() {
        for field in AimField::ALL {
            assert_eq!(AimField::from_key(field.key()), Some(field));
        }
        assert_eq!(AimField::from_key("min_range"), None);
    }

    #[test]
    fn a_patch_refuses_a_guided_weapon_and_a_value_out_of_range() {
        assert!(AimPatch::new(Weapon::Missile, AimField::Pull, 0.5).is_err());
        assert!(AimPatch::new(Weapon::Rocket, AimField::Pull, 1.5).is_err());
        assert!(AimPatch::new(Weapon::Rocket, AimField::Lead, -0.1).is_err());
        assert!(AimPatch::new(Weapon::Rocket, AimField::MaxFlight, f32::NAN).is_err());
        let patch = AimPatch::new(Weapon::Cannon, AimField::MinRange, 60.0).unwrap();
        assert_eq!(patch.path(), "cannon.min-range");
        assert_eq!(patch.value(), 60.0);
    }
}
