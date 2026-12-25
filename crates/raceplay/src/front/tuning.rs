//! The weapon values the desktop's mods set, as the data folder carries them
//! (`weapon-mods.txt`: mod, table, weapon, attribute, value, tab-separated). The converter
//! takes them from the mods' own manifests; the race sets them on the disc's table with the
//! desktop's patch code.

use oag_source::layers::{EnabledMod, Layering};
use oag_tables::weapons::{Weapon, patch};

/// The data folder's file.
pub const FILE: &str = "weapon-mods.txt";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tuning(pub Vec<(String, patch::Patch)>);

/// `patch::Patch::new` refuses a value that is not finite.
impl Eq for Tuning {}

impl Tuning {
    #[must_use]
    pub fn to_text(&self) -> String {
        self.0
            .iter()
            .map(|(id, patch)| {
                format!(
                    "{id}\t{}\t{}\t{}\t{}\n",
                    patch.table().key(),
                    patch.weapon().as_type(),
                    patch.attribute(),
                    patch.value()
                )
            })
            .collect()
    }

    /// # Errors
    ///
    /// A line that names no table, weapon, attribute or number.
    pub fn parse(text: &str) -> Result<Self, String> {
        text.lines()
            .map(|line| {
                let bad = || format!("{FILE}: {line:?}");
                let [id, table, weapon, attribute, value] =
                    line.split('\t').collect::<Vec<_>>()[..]
                else {
                    return Err(bad());
                };
                let patch = patch::Patch::new(
                    patch::Table::from_key(table).ok_or_else(bad)?,
                    Weapon::from_type(weapon).ok_or_else(bad)?,
                    attribute,
                    value.parse().map_err(|_| bad())?,
                )?;
                Ok((id.to_string(), patch))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The layers of a race that mounts these values and nothing else of the player's.
    #[must_use]
    pub fn layering(&self) -> Layering {
        let mut enabled: Vec<EnabledMod> = Vec::new();
        for (id, patch) in &self.0 {
            match enabled.iter_mut().find(|m| m.id == *id) {
                Some(module) => module.weapon_stats.push(*patch),
                None => enabled.push(EnabledMod {
                    id: id.clone(),
                    version: String::new(),
                    // The converter keeps only mods of the folder's own title.
                    titles: Vec::new(),
                    only_platform: None,
                    network: true,
                    weapon_stats: vec![*patch],
                    ai_aim: Vec::new(),
                    effects: Vec::new(),
                }),
            }
        }
        Layering {
            enabled,
            ..Layering::default()
        }
    }
}

#[cfg(test)]
mod tests;
