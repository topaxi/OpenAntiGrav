//! `[ai-aim.<weapon>]`: how this engine's own driver lines up each unguided weapon
//! (`docs/tools/mods.md`, "AI aim").

use std::collections::BTreeMap;

use oag_tables::weapons::aim::{AimField, AimPatch};

use super::{Error, bad, weapon};

/// The table as TOML shapes it: weapon, value, number. Ordered maps, so the patches come
/// out in one order whatever the file's.
pub(super) type Raw = BTreeMap<String, BTreeMap<String, f64>>;

pub(super) const KEY: &str = "ai-aim";

/// The checked patches, in weapon and value order.
pub(super) fn read(raw: Raw) -> Result<Vec<AimPatch>, Error> {
    let mut patches = Vec::new();
    for (name, values) in raw {
        let kind = weapon(KEY, &name)?;
        for (key, value) in values {
            let field = AimField::from_key(&key).ok_or_else(|| {
                let known: Vec<&str> = AimField::ALL.iter().map(|field| field.key()).collect();
                bad(
                    KEY,
                    format!("{name}.{key:?} is not an aim value: {}", known.join(", ")),
                )
            })?;
            let patch = AimPatch::new(kind, field, value as f32)
                .map_err(|why| bad(KEY, format!("{name}: {why}")))?;
            patches.push(patch);
        }
    }
    Ok(patches)
}
