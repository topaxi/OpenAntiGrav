//! The order a Tournament's later legs grid in: the title's own, or the rule an enabled mod's
//! `[tournament] grid` setting picks (`docs/tools/mods.md`, "Tournament grid").
//!
//! The rule reaches a race only as its grid (`oag_raceplay::Options::tournament_grid`), which a
//! recording keeps by value, so it is no part of a replay's or a network race's mod list.

use log::{debug, warn};
use oag_raceplay::tournament::GridRule;

use super::Mods;
use crate::settings::mod_settings::{self, ModSettings};

/// A setting's value that picks [`GridRule::Standings`].
pub const STANDINGS: &str = "overall standing";
/// A setting's value that picks [`GridRule::PreviousLeg`].
pub const PREVIOUS_LEG: &str = "previous leg";

/// The grid rule of a tournament raced on `title`: the first mod in search order that is on,
/// is for the title and picks one, else [`GridRule::Original`].
#[must_use]
pub fn rule(mods: &Mods, title: &oag_title::Title, picks: &ModSettings) -> GridRule {
    for m in mods.player_for(title) {
        let Some(setting) = &m.manifest.tournament_grid else {
            continue;
        };
        let value = mod_settings::get(picks, setting)
            .map(str::to_string)
            .or_else(|| row_default(m, setting));
        let rule = match value.as_deref() {
            Some(STANDINGS) => GridRule::Standings,
            Some(PREVIOUS_LEG) => GridRule::PreviousLeg,
            other => {
                warn!(
                    "mod {}: [tournament] grid reads {other:?}, which is neither \
                     {STANDINGS:?} nor {PREVIOUS_LEG:?}; its rule is left out",
                    m.manifest.id
                );
                continue;
            }
        };
        debug!("mod {}: tournament legs grid by {rule:?}", m.manifest.id);
        return rule;
    }
    GridRule::Original
}

/// [`rule`] over the mods `switches` see, or [`GridRule::Original`] with the reason logged when
/// they will not open.
#[must_use]
pub fn rule_or_original(
    switches: &crate::settings::Mods,
    title: &oag_title::Title,
    picks: &ModSettings,
) -> GridRule {
    match Mods::load(switches) {
        Ok(mods) => rule(&mods, title, picks),
        Err(e) => {
            warn!("mods: {e:#}; the tournament grids as the title does");
            GridRule::Original
        }
    }
}

/// The `default` of the `menu.toml` page row that writes `setting`: what the pick is until one
/// is saved.
fn row_default(m: &oag_mod::Mod, setting: &str) -> Option<String> {
    let menu = m.menu().ok().flatten()?.parse::<toml::Table>().ok()?;
    menu.get("page")?
        .as_array()?
        .iter()
        .filter_map(|page| page.get("entry")?.as_array())
        .flatten()
        .find(|row| row.get("setting").and_then(toml::Value::as_str) == Some(setting))?
        .get("default")?
        .as_str()
        .map(str::to_string)
}

#[cfg(test)]
mod tests;
