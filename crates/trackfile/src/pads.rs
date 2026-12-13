//! `[pads.<mode>]`: which of a track's pads each race mode arms (ours, not measured; the law
//! it mirrors is 2048's pad sets, `docs/gameplay/pickups.md`).

use std::collections::BTreeMap;

use oag_race::Mode;
use serde::{Deserialize, Serialize};

use crate::Error;

/// The largest `weapon_sets` mask: the four pad sets of `oag_vex::pads::PadSet::armed`.
pub const MAX_WEAPON_SETS: u8 = 0b1111;

/// What one mode says of the pads. A key left out keeps what the host title does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadRule {
    /// Which weapon pad sets are on: bit 0 offensive, 1 defensive, 2 and 3 their
    /// elimination twins. A pad of no set is always on.
    pub weapon_sets: Option<u8>,
    /// Whether the speed pads are on.
    pub speed: Option<bool>,
}

/// A track's `[pads]` table, keyed by [`Mode::name`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PadRules(pub BTreeMap<String, PadRule>);

impl PadRules {
    /// Whether the file has no table.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The rule of a race of `mode`: its own table, and for a tournament leg with none,
    /// Single Race's, whose rules a leg has.
    #[must_use]
    pub fn for_mode(&self, mode: Mode) -> Option<PadRule> {
        let own = self.0.get(mode.name());
        own.or_else(|| {
            (mode == Mode::Tournament)
                .then(|| self.0.get(Mode::SingleRace.name()))
                .flatten()
        })
        .copied()
    }

    /// The first thing a track may not say.
    pub(crate) fn check(&self) -> Result<(), String> {
        for (name, rule) in &self.0 {
            check_mode(name)?;
            if let Some(mask) = rule.weapon_sets {
                check_mask(name, i64::from(mask))?;
            }
        }
        Ok(())
    }
}

fn check_mode(name: &str) -> Result<(), String> {
    Mode::from_recorded_name(name)
        .map(|_| ())
        .ok_or_else(|| format!("pads.{name} names no race mode"))
}

fn check_mask(mode: &str, mask: i64) -> Result<u8, String> {
    u8::try_from(mask)
        .ok()
        .filter(|&m| m <= MAX_WEAPON_SETS)
        .ok_or_else(|| {
            format!("pads.{mode}.weapon_sets {mask} is not a mask from 0 to {MAX_WEAPON_SETS}")
        })
}

/// One `[pads.<mode>]` table as the manifest writes it.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PadTable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    weapon_sets: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    speed: Option<bool>,
    #[serde(flatten)]
    extra: BTreeMap<String, toml::Value>,
}

pub(crate) fn to_tables(rules: &PadRules) -> BTreeMap<String, PadTable> {
    rules
        .0
        .iter()
        .map(|(name, rule)| {
            let table = PadTable {
                weapon_sets: rule.weapon_sets.map(i64::from),
                speed: rule.speed,
                extra: BTreeMap::new(),
            };
            (name.clone(), table)
        })
        .collect()
}

/// The rules of `tables`, with every key this reader does not know added to `unread`.
pub(crate) fn from_tables(
    tables: BTreeMap<String, PadTable>,
    unread: &mut Vec<String>,
) -> Result<PadRules, Error> {
    let mut rules = BTreeMap::new();
    for (name, table) in tables {
        check_mode(&name).map_err(Error::Manifest)?;
        let weapon_sets = table
            .weapon_sets
            .map(|mask| check_mask(&name, mask))
            .transpose()
            .map_err(Error::Manifest)?;
        unread.extend(
            table
                .extra
                .into_keys()
                .map(|k| format!("manifest key pads.{name}.{k}")),
        );
        let rule = PadRule {
            weapon_sets,
            speed: table.speed,
        };
        rules.insert(name, rule);
    }
    Ok(PadRules(rules))
}
