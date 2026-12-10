//! The craft a player has looked at on Select Team since they opened: what the `NEW` badge
//! counts against (`ShipModelData`'s seen flag,
//! `docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`, "The NEW badge").
//!
//! One row per (campaign, team, livery), filed under [`super::campaign_title`] and the
//! disc's own `M_TEAM`/`M_LIVERY` spellings. A file written before this existed has no
//! `[[craft_seen]]` table and reads as none seen.

use serde::{Deserialize, Serialize};

use super::Store;

/// A craft the player has looked at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenCraftRecord {
    /// [`super::campaign_title`]'s string, lower-cased.
    pub title: String,
    /// `M_TEAM`.
    pub team: String,
    /// `M_LIVERY`.
    pub livery: String,
}

impl Store {
    /// Whether the craft has been looked at.
    #[must_use]
    pub fn craft_seen(&self, title: &str, team: &str, livery: &str) -> bool {
        let title = title.to_lowercase();
        self.craft_seen
            .iter()
            .any(|row| row.title == title && row.team == team && row.livery == livery)
    }

    /// Keeps the craft as looked at; the rows stay sorted. Returns whether it was new.
    pub fn record_seen(&mut self, title: &str, team: &str, livery: &str) -> bool {
        if self.craft_seen(title, team, livery) {
            return false;
        }
        self.craft_seen.push(SeenCraftRecord {
            title: title.to_lowercase(),
            team: team.to_string(),
            livery: livery.to_string(),
        });
        self.craft_seen.sort_by(|a, b| {
            (&a.title, &a.team, &a.livery).cmp(&(&b.title, &b.team, &b.livery))
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Store, parse};

    #[test]
    fn a_seen_set_round_trips_and_an_old_save_reads_empty() {
        let mut store = Store::default();
        assert!(store.record_seen("Wipeout 2048", "Qirex2048", "combat"));
        assert!(!store.record_seen("wipeout 2048", "Qirex2048", "combat"));
        let text = toml::to_string_pretty(&store).expect("serialises");
        let (parsed, notes) = parse(&text).expect("parses back");
        assert!(notes.is_empty(), "{notes:?}");
        assert!(parsed.craft_seen("wipeout 2048", "Qirex2048", "combat"));
        assert!(!parsed.craft_seen("wipeout 2048", "Qirex2048", "speed"));

        let (old, notes) = parse("xp = 5\n").expect("an old file parses");
        assert!(notes.is_empty(), "{notes:?}");
        assert!(!old.craft_seen("wipeout 2048", "Qirex2048", "combat"));
    }
}
