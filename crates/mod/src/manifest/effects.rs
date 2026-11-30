//! `[effects]`: the mod's own particle effects, and the disc triggers each takes over
//! (`docs/tools/mods.md`, "Effects that take over a trigger").
//!
//! An entry is a `.toml` path, an effect a module plays and that replaces nothing, or
//! `{ file, as }`, where `as` is a trigger name, a `{ trigger, title?, platform? }` table,
//! or a list of either.

use std::collections::{BTreeMap, BTreeSet};

use oag_title::Trigger;
use oag_title::takeover::{self, Takeover};

use super::{Error, bad, valid_key};

/// One `[effects]` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModEffect {
    /// The effect's `.toml`, as a path in the mod.
    pub file: String,
    /// The triggers it takes over; empty for an effect only a module plays.
    pub takes: Vec<Takeover>,
}

const KEY: &str = "effects";

fn refused(name: &str, why: impl std::fmt::Display) -> Error {
    bad(KEY, format!("{name}: {why}"))
}

/// A table's string value under `key`, absent as `None`.
fn string<'a>(name: &str, table: &'a toml::Table, key: &str) -> Result<Option<&'a str>, Error> {
    table
        .get(key)
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| refused(name, format!("`{key}` is not a string")))
        })
        .transpose()
}

fn only(name: &str, table: &toml::Table, keys: &[&str]) -> Result<(), Error> {
    match table.keys().find(|key| !keys.contains(&key.as_str())) {
        Some(key) => Err(refused(name, format!("unknown key `{key}`"))),
        None => Ok(()),
    }
}

fn trigger(name: &str, spelt: &str) -> Result<Trigger, Error> {
    Trigger::from_name(spelt).ok_or_else(|| refused(name, format!("no trigger `{spelt}`")))
}

/// One claim of an `as`, checked against the manifest's `titles`.
fn claim(name: &str, value: &toml::Value, titles: &[String]) -> Result<Takeover, Error> {
    let table = match value {
        toml::Value::String(spelt) => {
            return Ok(Takeover {
                trigger: trigger(name, spelt)?,
                title: None,
                platform: None,
            });
        }
        toml::Value::Table(table) => table,
        _ => {
            return Err(refused(name, "`as` is not a trigger name or a table"));
        }
    };
    only(name, table, &["trigger", "title", "platform"])?;
    let spelt =
        string(name, table, "trigger")?.ok_or_else(|| refused(name, "`as` names no trigger"))?;
    let title = string(name, table, "title")?.map(str::to_ascii_lowercase);
    if let Some(title) = &title
        && !titles.is_empty()
        && !titles.iter().any(|t| t.eq_ignore_ascii_case(title))
    {
        return Err(refused(
            name,
            format!("`{title}` is not in the manifest's titles"),
        ));
    }
    let platform = string(name, table, "platform")?
        .map(|spelt| {
            let platform = takeover::platform_named(spelt)
                .ok_or_else(|| refused(name, format!("no platform `{spelt}` (psp, ps2)")))?;
            let named: Vec<String> = match &title {
                Some(title) => vec![title.clone()],
                None => titles.iter().map(|t| t.to_ascii_lowercase()).collect(),
            };
            if !named.is_empty() && !named.iter().any(|t| takeover::has_pressing(t, platform)) {
                return Err(refused(
                    name,
                    format!("{} has no {spelt} pressing", named.join(", ")),
                ));
            }
            Ok(platform)
        })
        .transpose()?;
    Ok(Takeover {
        trigger: trigger(name, spelt)?,
        title,
        platform,
    })
}

fn entry(name: &str, value: &toml::Value, titles: &[String]) -> Result<ModEffect, Error> {
    let table = match value {
        toml::Value::String(file) => {
            return Ok(ModEffect {
                file: file.clone(),
                takes: Vec::new(),
            });
        }
        toml::Value::Table(table) => table,
        _ => return Err(refused(name, "not a path or a `{ file, as }` table")),
    };
    only(name, table, &["file", "as"])?;
    let file = string(name, table, "file")?
        .ok_or_else(|| refused(name, "names no `file`"))?
        .to_string();
    let takes = match table.get("as") {
        None => Vec::new(),
        Some(toml::Value::Array(list)) if list.is_empty() => {
            return Err(refused(name, "`as` is an empty list"));
        }
        Some(toml::Value::Array(list)) => list
            .iter()
            .map(|value| claim(name, value, titles))
            .collect::<Result<_, _>>()?,
        Some(value) => vec![claim(name, value, titles)?],
    };
    Ok(ModEffect { file, takes })
}

/// `[effects]` checked: names, `.toml` files the mod holds (`has`), claims on the manifest's
/// `titles`, and no two claims equally specific for one trigger.
pub(super) fn read(
    raw: &BTreeMap<String, toml::Value>,
    titles: &[String],
    has: &dyn Fn(&str) -> bool,
) -> Result<BTreeMap<String, ModEffect>, Error> {
    let mut out = BTreeMap::new();
    let mut claimed = BTreeSet::new();
    for (name, value) in raw {
        if !valid_key(name) {
            return Err(bad(
                KEY,
                format!("{name:?} is not a name: letters, digits, '-', '_'"),
            ));
        }
        let effect = entry(name, value, titles)?;
        if !effect.file.to_ascii_lowercase().ends_with(".toml") || !has(&effect.file) {
            return Err(refused(
                name,
                format!("{:?} is not a .toml in the mod", effect.file),
            ));
        }
        for take in &effect.takes {
            let platform = takeover::PLATFORMS
                .iter()
                .find(|(_, platform)| Some(*platform) == take.platform)
                .map(|(spelt, _)| *spelt);
            if !claimed.insert((take.trigger.index(), take.title.clone(), platform)) {
                return Err(refused(
                    name,
                    format!(
                        "claims {} for the same title and pressing as another claim",
                        take.trigger.name()
                    ),
                ));
            }
        }
        out.insert(name.clone(), effect);
    }
    Ok(out)
}
