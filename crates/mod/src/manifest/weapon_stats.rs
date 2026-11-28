//! `[weapon-stats.<table>.<weapon>]`: the attributes a mod sets on a title's weapon tables
//! (`docs/tools/mods.md`, "Weapon tuning").

use std::collections::BTreeMap;

use oag_tables::weapons::patch::{Patch, Table};

use super::{Error, bad, weapon};

/// The table as TOML shapes it: table key, weapon, attribute, value. Ordered maps, so the
/// patches come out in one order whatever the file's.
pub(super) type Raw = BTreeMap<String, BTreeMap<String, BTreeMap<String, f64>>>;

pub(super) const KEY: &str = "weapon-stats";

/// The checked patches, in table, weapon and attribute order.
pub(super) fn read(raw: Raw) -> Result<Vec<Patch>, Error> {
    let mut patches = Vec::new();
    for (table_key, weapons) in raw {
        let table = Table::from_key(&table_key).ok_or_else(|| {
            let known: Vec<&str> = Table::ALL.iter().map(|table| table.key()).collect();
            bad(
                KEY,
                format!("{table_key:?} is not a weapon table: {}", known.join(", ")),
            )
        })?;
        for (name, attributes) in weapons {
            let kind = weapon(KEY, &name)?;
            for (attribute, value) in attributes {
                let patch = Patch::new(table, kind, &attribute, value as f32)
                    .map_err(|why| bad(KEY, format!("{table_key}.{name}: {why}")))?;
                if patches
                    .iter()
                    .any(|other: &Patch| other.path() == patch.path())
                {
                    return Err(bad(KEY, format!("{} is set twice", patch.path())));
                }
                patches.push(patch);
            }
        }
    }
    Ok(patches)
}
