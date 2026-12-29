//! The hulls and paints a console's craft may fly: those the picked team has open
//! ([`offered_hulls`] and [`ship_livery`], the desktop's lists) and the data holds.

use oag_raceplay::catalogue::{self, Team};
use oag_raceplay::front::Pick;
use oag_raceplay::campaign::unlock::model_gate::ModelGate;
use oag_raceplay::ship_select::livery_row::{RaceOn, hull_of, offered_hulls, ship_livery};
use oag_records::Store;
use oag_title::Title;

/// Whether the port holds what it draws of `team` in a hull's stem or a paint's archive entry.
pub type Held = Box<dyn Fn(&str, &str) -> bool>;

pub struct Variants {
    title: &'static Title,
    /// The disc's teams, for their `<Unlock>` rows.
    teams: Vec<Team>,
    /// The teams and stems whose file the data holds. A folder converted without them offers
    /// the ordinary hull alone.
    files: Vec<(String, &'static str)>,
    held: Held,
    painted: Held,
    gate: ModelGate,
}

impl Variants {
    /// The rows of `title`'s data at `source` (a disc, or a converted `disc/`). `held` answers
    /// for a hull other than the team's ordinary one, `painted` for a paint's archive entry.
    ///
    /// # Errors
    ///
    /// The data does not open or declares no team.
    pub fn read(
        source: &str,
        title: &'static Title,
        held: Held,
        painted: Held,
    ) -> Result<Self, String> {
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
        let gate = ModelGate::read(title, &mut archives);
        Ok(Self {
            title,
            teams,
            files,
            held,
            painted,
            gate,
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

    /// The paints `team`'s livery row offers in `mode`: the shared row's skins
    /// ([`ship_livery`]), less those the data does not hold.
    #[must_use]
    pub fn skins(&self, team: &str, mode: oag_race::Mode, records: &Store) -> Vec<String> {
        let Some(declared) = self.teams.iter().find(|t| t.id.eq_ignore_ascii_case(team)) else {
            return Vec::new();
        };
        let row = ship_livery(
            self.title,
            team,
            Some(declared),
            &oag_ui::language::StringTable::default(),
            records,
            &self.gate,
            RaceOn {
                mode,
                pictures: &[],
            },
        );
        row.variants
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| !id.is_empty() && hull_of(self.title, id).is_none())
            .filter(|id| {
                declared
                    .skin(id)
                    .is_some_and(|skin| (self.painted)(team, &skin.location))
            })
            .collect()
    }

    /// Sets [`Pick::hull`] and [`Pick::worn`]: the pick where the team offers it, else the
    /// ordinary hull and `Classic`, as the desktop races a stale or locked one. The paint is
    /// that of a plain race's row; a mode that fixes its own says so to the loader.
    pub fn supply(&self, pick: &mut Pick, records: &Store) {
        pick.hull = self
            .hulls(&pick.team, records)
            .into_iter()
            .find(|stem| *stem == pick.variant)
            .unwrap_or_else(|| self.title.race.ships_for(&pick.team).hull.to_string());
        pick.worn = self
            .skins(&pick.team, oag_race::Mode::SingleRace, records)
            .into_iter()
            .find(|name| name.eq_ignore_ascii_case(&pick.skin))
            .unwrap_or_default();
    }
}
