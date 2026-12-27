//! `Team Selection`'s page: one row per team, and the [`Picker`] over them. A host adds what it
//! draws the craft from.

use oag_records::Store;
use oag_ui::language::StringTable;
use oag_ui_screens::picker::{self, Details, Entry, Kind, Layout, Picker};

use super::livery_row::{
    Livery, PlayerPicture, RaceOn, fixed_row, model_cells, own_craft_model_cells, ship_livery,
    ship_rating,
};
use crate::campaign::unlock::model_gate::ModelGate;
use crate::catalogue::Team;

/// What every row of one opening of the page is built from.
#[derive(Debug, Clone, Copy)]
pub struct Page<'a> {
    pub title: &'static oag_title::Title,
    pub layout: &'a Layout,
    /// The teams' own definitions.
    pub details: &'a [Team],
    pub strings: &'a StringTable,
    pub records: &'a Store,
    pub gate: &'a ModelGate,
    pub mode: oag_race::Mode,
    /// Whether the page prints the loyalty total.
    pub shows_loyalty: bool,
}

/// One team's row, and what a host needs to draw its craft.
#[derive(Debug, Clone)]
pub struct TeamRow {
    pub entry: Entry,
    /// The paint each livery id of the row wears, by entry name
    /// ([`Livery::skins`]).
    pub skins: Vec<(String, String)>,
    /// The livery ids the row offers, with their labels.
    pub variants: Vec<(String, String)>,
    /// `Team Ship Help`'s paragraph, empty where the team authors none.
    pub help: String,
    /// The footer's description, empty where the screen authors none.
    pub description: String,
}

/// Which of a team's liveries this host offers, beyond what the profile has opened.
pub struct Offered<'a> {
    /// Whether a livery id of the row can be flown.
    pub keeps: &'a dyn Fn(&str) -> bool,
    /// Whether the team's bare craft can be flown, where its row holds nothing.
    pub bare: bool,
    /// The mode's own craft is drawn in place of the team's: it is none of the team's models.
    pub own_craft: bool,
}

impl std::fmt::Debug for Offered<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Offered")
            .field("bare", &self.bare)
            .field("own_craft", &self.own_craft)
            .finish_non_exhaustive()
    }
}

impl Offered<'_> {
    /// A host that flies all a profile has opened.
    #[must_use]
    pub fn all() -> Offered<'static> {
        Offered {
            keeps: &|_| true,
            bare: true,
            own_craft: false,
        }
    }
}

impl Page<'_> {
    /// The row of team `id`, shown as `label`, with the player's own `pictures` for this race.
    /// `None` when `offered` leaves it nothing to fly.
    #[must_use]
    pub fn row(
        &self,
        id: &str,
        label: &str,
        pictures: &[PlayerPicture],
        offered: &Offered<'_>,
    ) -> Option<TeamRow> {
        let details = self.details.iter().find(|team| team.id == id);
        let Livery {
            skins,
            mut variants,
            ..
        } = ship_livery(
            self.title,
            id,
            details,
            self.strings,
            self.records,
            self.gate,
            RaceOn {
                mode: self.mode,
                pictures,
            },
        );
        variants.retain(|(variant, _)| (offered.keeps)(variant));
        if variants.is_empty() && !offered.bare {
            return None;
        }
        let ids = || variants.iter().map(|(variant, _)| variant.as_str());
        let join = self.title.race.join_for(id);
        let stats = details
            .map(|team| team.variant_stats(join, ids()))
            .unwrap_or_default();
        let models = if offered.own_craft {
            own_craft_model_cells()
        } else {
            details
                .map(|team| model_cells(self.title, team, &variants, self.mode))
                .unwrap_or_default()
        };
        // `TeamSelection_Update` writes the overlay's `Team Ship Help` from the selected team's
        // `HelpText` on every change, so a team that authors none (every PS2 team) writes an
        // empty string and the paragraph is blank
        // (`docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`, "`Team Ship Help` is set per
        // team", and the PS2's `0x001bd368`).
        let help = details
            .and_then(|team| team.help_text.as_deref())
            .and_then(|key| self.strings.get(key))
            .unwrap_or_default()
            .to_string();
        // Pure's `Text->Team Selection->Team->Feisar`, typed while the team is selected.
        let description = details
            .map_or_else(|| vec![id], |team| team.string_ids().collect())
            .into_iter()
            .filter_map(|key| picker::description_key(self.layout, key))
            .find_map(|key| self.strings.get(&key))
            .unwrap_or_default()
            .to_string();
        Some(TeamRow {
            entry: Entry {
                id: id.to_string(),
                label: label.to_string(),
                details: Details::Ship {
                    rating: ship_rating(self.title, details, self.mode),
                    variants: variants.clone(),
                    stats,
                    models,
                    logo: details.map(|team| picker::hd::logo_src(&team.location)),
                    loyalty: self
                        .shows_loyalty
                        .then(|| self.records.loyalty_total(self.title, id)),
                },
            },
            skins,
            variants,
            help,
            description,
        })
    }

    /// The page over `rows`, opened on team `selected` and its `livery`. `pictures` gives the
    /// player's own for a team, on no circuit.
    #[must_use]
    pub fn picker(
        &self,
        rows: Vec<(Entry, String, String)>,
        selected: &str,
        livery: &str,
        pictures: &dyn Fn(&str) -> Vec<PlayerPicture>,
    ) -> Picker {
        let mut entries = Vec::new();
        let mut help = Vec::new();
        let mut descriptions = Vec::new();
        for (entry, text, description) in rows {
            entries.push(entry);
            help.push(Some(text));
            descriptions.push(description);
        }
        let model = Picker::new(Kind::Ship, entries, Some(selected), Some(livery))
            .with_help_texts(help)
            .with_descriptions(descriptions)
            .with_fixed_livery(|team| fixed_row(self.title, team, self.mode, &pictures(team)));
        // HD's screen lays the teams out across (`Picker::with_entries_across`).
        if self.layout.hd.is_some() {
            model.with_entries_across()
        } else {
            model
        }
    }
}
