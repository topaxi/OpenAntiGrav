//! The VARIANT row on a console: the title's hull variants the picked team has open
//! ([`oag_raceplay::front::variants`], the desktop's rule) and the data holds.

use oag_raceplay::campaign::unlock::open_hull;
use oag_raceplay::catalogue::{self, Team};
use oag_raceplay::front::Pick;
use oag_records::Store;
use oag_title::Title;
use oag_ui::menu::{Choice, Menu, Value, ValueSource};

/// Whether the port holds what it draws of the hull `stem` of `team`.
type Held = Box<dyn Fn(&str, &str) -> bool>;

pub struct Variants {
    title: &'static Title,
    /// The disc's teams, for their `<Unlock>` rows.
    teams: Vec<Team>,
    /// The teams and stems whose file the data holds. A folder converted without them offers
    /// the ordinary hull alone.
    files: Vec<(String, &'static str)>,
    held: Held,
}

impl Variants {
    /// The row of `title`'s data at `source` (a disc, or a converted `disc/`). `held` answers
    /// for a hull other than the team's ordinary one.
    ///
    /// # Errors
    ///
    /// The data does not open or declares no team.
    pub fn read(source: &str, title: &'static Title, held: Held) -> Result<Self, String> {
        let mut archives =
            oag_assets::Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
        let documents = catalogue::documents(&mut archives, &[title.plugin_definition]);
        let teams = catalogue::all_teams(&documents);
        if teams.is_empty() {
            return Err("the disc's teams will not read".into());
        }
        let mut files = Vec::new();
        for team in &teams {
            let ships = title.race.ships_for(&team.id);
            for variant in title.race.hull_variants.into_iter().flatten() {
                let entry = ships.hull_entry_name(&team.id, None, Some(variant.stem));
                if archives.locate(&entry).is_some() {
                    files.push((team.id.clone(), variant.stem));
                }
            }
        }
        Ok(Self {
            title,
            teams,
            files,
            held,
        })
    }

    /// The row's values for `team`, the title's first variant leading. Fewer than two hides it.
    #[must_use]
    pub fn offered(&self, team: &str, records: &Store) -> Vec<Choice> {
        let Some(declared) = self.teams.iter().find(|t| t.id.eq_ignore_ascii_case(team)) else {
            return Vec::new();
        };
        let ordinary = self.title.race.ships_for(team).hull;
        self.title
            .race
            .hull_variants
            .into_iter()
            .flatten()
            .filter(|variant| {
                variant.stem.eq_ignore_ascii_case(ordinary)
                    || (self
                        .files
                        .iter()
                        .any(|(t, stem)| *t == declared.id && *stem == variant.stem)
                        && (self.held)(team, variant.stem))
            })
            .filter(|variant| open_hull(self.title, declared, variant.stem, records))
            .map(|variant| Choice::labelled(variant.stem, variant.label))
            .collect()
    }

    /// The hull `team` shows for the VARIANT pick `variant`: `None` for its ordinary one, which
    /// a team that does not offer the pick races too.
    #[must_use]
    pub fn hull_shown(&self, team: &str, variant: &str, records: &Store) -> Option<String> {
        let ordinary = self.title.race.ships_for(team).hull;
        self.offered(team, records)
            .into_iter()
            .map(|choice| choice.value)
            .find(|value| value == variant && !value.eq_ignore_ascii_case(ordinary))
    }

    /// Puts the row's values and the pick on `menu`, and sets [`Pick::hull`]: the pick where
    /// the team offers it, else the first it does, as the desktop races a stale or locked one.
    pub fn supply(&self, menu: &mut Menu, pick: &mut Pick, records: &Store) {
        let choices = self.offered(&pick.team, records);
        let raced = choices
            .iter()
            .find(|choice| choice.value == pick.variant)
            .or_else(|| choices.first())
            .map_or_else(String::new, |choice| choice.value.clone());
        menu.supply(ValueSource::RaceVariant, &choices);
        menu.seed("race.variant", &Value::Text(raced.clone()));
        menu.settle();
        pick.hull = raced;
    }
}
