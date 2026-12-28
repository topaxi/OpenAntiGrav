//! The hulls a console's craft may fly: those the picked team has open
//! ([`offered_hulls`], the desktop's list) and the data holds.

use oag_raceplay::catalogue::{self, Team};
use oag_raceplay::front::Pick;
use oag_raceplay::ship_select::livery_row::offered_hulls;
use oag_records::Store;
use oag_title::Title;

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

    /// The hulls `team` may fly besides its ordinary one: the shared list `Team Selection`'s
    /// livery row draws ([`offered_hulls`]), less those the data does not hold.
    #[must_use]
    pub fn hulls(&self, team: &str, records: &Store) -> Vec<String> {
        let Some(declared) = self.teams.iter().find(|t| t.id.eq_ignore_ascii_case(team)) else {
            return Vec::new();
        };
        offered_hulls(self.title, declared, records)
            .into_iter()
            .map(|(stem, _)| stem)
            .filter(|stem| {
                self.files
                    .iter()
                    .any(|(t, held)| *t == declared.id && held == stem)
                    && (self.held)(team, stem)
            })
            .collect()
    }

    /// Sets [`Pick::hull`]: the pick where the team offers it, else the ordinary hull, as the
    /// desktop races a stale or locked one.
    pub fn supply(&self, pick: &mut Pick, records: &Store) {
        pick.hull = self
            .hulls(&pick.team, records)
            .into_iter()
            .find(|stem| *stem == pick.variant)
            .unwrap_or_else(|| self.title.race.ships_for(&pick.team).hull.to_string());
    }
}
