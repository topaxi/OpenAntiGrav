//! A mod's per-attribute override of a weapon table
//! (`docs/tools/mods.md`, "Weapon tuning").
//!
//! The override is set on the file's own `<Weapon><Stats>` node before the one decoder reads
//! it, so a patched value is read by the disc's own rules (the Cannon's `rate` reciprocal and
//! `rounds` truncation included) and every other value is the disc's. It replaces an
//! attribute the block authors and never adds one: adding `venomspeed` to a single-`speed`
//! block would switch its dialect and fail the table.

use super::{Result, Weapon, WeaponStats, decode};
use crate::fexml::{self, Node};

/// The two table files a patch can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Table {
    /// [`super::RACE_ENTRY`].
    Race,
    /// [`super::ELIMINATION_ENTRY`].
    Elimination,
}

impl Table {
    /// Both, in the order their keys are listed.
    pub const ALL: [Self; 2] = [Self::Race, Self::Elimination];

    /// The key that names it in a mod's manifest.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Race => "race",
            Self::Elimination => "elimination",
        }
    }

    /// The table a manifest key names.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|table| table.key() == key)
    }
}

const SPEEDS: [&str; 4] = ["venomspeed", "flashspeed", "rapierspeed", "phantomspeed"];

/// The attributes of `weapon`'s `<Stats>` this crate decodes, in the file's spelling: what a
/// patch may name.
#[must_use]
pub fn attributes(weapon: Weapon) -> Vec<&'static str> {
    let (own, speeds): (&[&'static str], bool) = match weapon {
        Weapon::Rocket => (
            &[
                "absorb",
                "blastforce",
                "blastradius",
                "damage",
                "slowdown_time",
                "launchSpeed",
                "spread",
            ],
            true,
        ),
        Weapon::Missile => (
            &[
                "absorb",
                "blastforce",
                "blastradius",
                "damage",
                "slowdown_time",
                "launchSpeed",
                "lock_min_dist",
                "lock_max_dist",
            ],
            true,
        ),
        Weapon::Plasma => (
            &[
                "absorb",
                "blastforce",
                "blastradius",
                "damage",
                "slowdown_time",
                "launchSpeed",
            ],
            true,
        ),
        Weapon::Shuriken => (
            &[
                "absorb",
                "blastForce",
                "blastradius",
                "blastdamage",
                "rhicochetdamage",
                "rhicochetForce",
                "slowdown_time",
                "launchSpeed",
                "fuse",
            ],
            true,
        ),
        Weapon::Bomb | Weapon::Mine => (
            &[
                "absorb",
                "blastforce",
                "blastradius",
                "damage",
                "slowdown_time",
                "timetodie",
                "trigger_radius",
            ],
            false,
        ),
        Weapon::Cannon => (
            &[
                "absorb",
                "rounds",
                "rate",
                "damage_per_bullet",
                "slowdown_time",
            ],
            false,
        ),
        Weapon::LeachBeam => (
            &[
                "absorb",
                "lock_min_dist",
                "lock_max_dist",
                "damage",
                "repair",
                "slowShipFactor",
                "range",
                "active_time",
                "energy_multiplier",
            ],
            false,
        ),
        Weapon::Repulser => (
            &[
                "absorb",
                "damage",
                "blastforce",
                "slowdown_time",
                "blast_time",
                "wave_time",
            ],
            false,
        ),
        Weapon::Quake => (&["absorb", "damage", "radius", "slowdown_time"], true),
        Weapon::Turbo | Weapon::Shield | Weapon::Autopilot => (&["absorb", "time"], false),
        Weapon::Disruptor => (&["absorb"], false),
        Weapon::Extension(_) => (&[], false),
    };
    let speeds: &[&'static str] = if speeds { &SPEEDS } else { &[] };
    own.iter().chain(speeds).copied().collect()
}

/// One attribute of one weapon of one table, set to a value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    table: Table,
    weapon: Weapon,
    attribute: &'static str,
    value: f32,
}

impl Patch {
    /// A checked patch.
    ///
    /// # Errors
    ///
    /// Words naming what is wrong: an attribute `weapon` has no decoder for, a value that is
    /// not finite, or a Cannon `rate` (rounds per second) that is not above zero.
    pub fn new(
        table: Table,
        weapon: Weapon,
        attribute: &str,
        value: f32,
    ) -> std::result::Result<Self, String> {
        let known = attributes(weapon);
        let Some(attribute) = known.iter().find(|name| **name == attribute) else {
            return Err(format!(
                "{attribute:?} is not an attribute of {}: {}",
                weapon.as_type(),
                known.join(", ")
            ));
        };
        if !value.is_finite() {
            return Err(format!("{attribute} = {value} is not a finite number"));
        }
        if *attribute == "rate" && value <= 0.0 {
            return Err(format!("{attribute} = {value} must be above zero"));
        }
        Ok(Self {
            table,
            weapon,
            attribute,
            value,
        })
    }

    /// The table file it applies to.
    #[must_use]
    pub fn table(&self) -> Table {
        self.table
    }

    /// The weapon whose block it changes.
    #[must_use]
    pub fn weapon(&self) -> Weapon {
        self.weapon
    }

    /// The attribute, in the file's spelling.
    #[must_use]
    pub fn attribute(&self) -> &'static str {
        self.attribute
    }

    /// The value it sets.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.value
    }

    /// `elimination.leachbeam.damage`: its place in a manifest.
    #[must_use]
    pub fn path(&self) -> String {
        format!(
            "{}.{}.{}",
            self.table.key(),
            self.weapon.as_type().to_ascii_lowercase(),
            self.attribute
        )
    }
}

/// What one patch did to the file it was set on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It replaced the file's own text.
    Replaced(String),
    /// The file's block for the weapon authors no such attribute, or has no such block.
    Absent,
    /// An earlier patch in the list set the same attribute.
    Shadowed,
}

/// A table read with patches set on it.
#[derive(Debug, Clone)]
pub struct Patched {
    /// The table.
    pub stats: WeaponStats,
    /// One per patch, in the order given.
    pub outcomes: Vec<Outcome>,
}

/// [`super::from_blob`] with `patches` set on the file first. The caller passes the patches of
/// the table file `data` is; of two naming one attribute, the first wins.
///
/// # Errors
///
/// [`super::from_blob`]'s.
pub fn from_blob_patched(data: &[u8], patches: &[Patch]) -> Result<Patched> {
    let mut root = fexml::parse(&super::text_of(data)?);
    let outcomes = patches
        .iter()
        .enumerate()
        .map(|(at, patch)| {
            let taken = patches[..at].iter().any(|earlier| {
                earlier.weapon == patch.weapon && earlier.attribute == patch.attribute
            });
            if taken {
                return Outcome::Shadowed;
            }
            set(&mut root, patch).map_or(Outcome::Absent, Outcome::Replaced)
        })
        .collect();
    Ok(Patched {
        stats: decode(&root)?,
        outcomes,
    })
}

/// Sets `patch` on every block of its weapon under `node`'s `<WeaponStats>`, answering the
/// text it replaced.
fn set(node: &mut Node, patch: &Patch) -> Option<String> {
    if node.name != "WeaponStats" {
        return node.children.iter_mut().find_map(|child| set(child, patch));
    }
    let mut before = None;
    for weapon in node
        .children
        .iter_mut()
        .filter(|c| c.name.eq_ignore_ascii_case("Weapon"))
        .filter(|c| c.value("type") == Some(patch.weapon.as_type()))
    {
        let Some(block) = weapon
            .children
            .iter_mut()
            .find(|c| c.name.eq_ignore_ascii_case("Stats"))
        else {
            continue;
        };
        let Some(old) = block.value(patch.attribute).map(str::to_string) else {
            continue;
        };
        block
            .attrs
            .retain(|(key, _)| !key.eq_ignore_ascii_case(patch.attribute));
        block
            .attrs
            .push((patch.attribute.to_string(), patch.value.to_string()));
        before = Some(old);
    }
    before
}

#[cfg(test)]
mod tests;
