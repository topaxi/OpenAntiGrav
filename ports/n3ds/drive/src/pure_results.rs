//! A finished race's pages on a title that ends a race with Wipeout Pure's chain
//! (`oag_title::EndRaceDialect::Pure`): the desktop's reader, model, flow and draw list, over
//! the race the port flies. A console keeps no campaign, so no medal and no trophy, and no
//! mode of one starts a Tournament.

use crate::field::Field;
use crate::results::Chosen;
use oag_core::buttons::{Button, Input};
use oag_raceplay::catalogue::{self, Team};
use oag_raceplay::pure_pages::{Facts, model};
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::build::zone_results;
use oag_ui_screens::endrace::pure::{
    self, CONFIRM_AFTER_TICKS, Choice, Flow, Model, Press, draw_list,
};
use oag_ui_screens::picker::FaceScales;
use oag_ui_screens::shell::endrace::pure::{PureScreens, load};

/// What the pages are read and drawn with, kept from the menu's load: the pages themselves are
/// read when a race finishes ([`Self::read`]).
pub struct Source {
    pub entry: &'static str,
    pub faces: FaceScales,
    pub grid: [f32; 2],
    /// The front end root's colour table.
    pub globals: Vec<(String, String)>,
}

/// The pages read off the disc, and the teams whose definition names them.
pub struct Loaded {
    screens: PureScreens,
    teams: Vec<Team>,
}

impl Source {
    /// The pages off the disc at `image`.
    #[inline(never)]
    pub fn read(
        &self,
        image: &str,
        title: &'static oag_title::Title,
        strings: &StringTable,
    ) -> Result<Loaded, String> {
        let mut archives =
            oag_assets::Archives::open(image, title).map_err(|e| format!("the disc: {e}"))?;
        let globals: Vec<(&str, &str)> = self
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let screens = load(
            &mut archives,
            self.entry,
            strings,
            self.faces,
            self.grid,
            &globals,
        )
        .map_err(|e| format!("{e:#}"))?;
        let mut teams: Vec<Team> =
            catalogue::documents(&mut archives, &[title.plugin_definition])
                .iter()
                .flat_map(|document| catalogue::teams(document))
                .collect();
        for team in &mut teams {
            team.key_by_name = title.pack_string_table.is_some();
        }
        Ok(Loaded { screens, teams })
    }
}

/// The pages of one finished race, dropped with it.
pub struct Pages {
    screens: PureScreens,
    teams: Vec<Team>,
    model: Model,
    flow: Flow,
    /// The race tick the pages came up at, which holds a confirm back.
    opened: u64,
    revision: u32,
}

impl Pages {
    /// The pages of the race `field` has finished.
    #[must_use]
    pub fn of(field: &Field, loaded: Loaded, strings: &StringTable) -> Self {
        let Loaded { screens, teams } = loaded;
        let model = words(field, strings, &teams);
        Self {
            screens,
            teams,
            flow: Flow::new(&model.plan),
            model,
            opened: field.race.core.sim.world.tick,
            revision: field.race.core.results_revision(),
        }
    }

    /// Retakes the tables that list the field when the board is newer than they show.
    pub fn refresh(&mut self, field: &Field, strings: &StringTable) {
        let revision = field.race.core.results_revision();
        if self.revision != revision {
            self.revision = revision;
            self.model.take_field(words(field, strings, &self.teams));
        }
    }

    /// One frame's presses at race tick `tick`. `start` is START's edge, which confirms like
    /// the accept button.
    pub fn press(&mut self, input: &mut Input, start: bool, tick: u64) -> Chosen {
        let mut chosen = Chosen::default();
        for (button, press) in [(Button::Up, Press::Up), (Button::Down, Press::Down)] {
            if input.take(button) {
                self.flow.press(press);
            }
        }
        let confirm = input.take(Button::Cross) || start;
        if confirm && tick >= self.opened + u64::from(CONFIRM_AFTER_TICKS) {
            match self.flow.press(Press::Confirm) {
                Some(Choice::ReturnToMainMenu | Choice::QuitTournament) => chosen.leave = true,
                Some(Choice::RaceAgain) => chosen.again = true,
                Some(Choice::NextRace) => chosen.next = true,
                None => {}
            }
        }
        chosen
    }

    #[must_use]
    pub fn page(&self) -> pure::Page {
        self.flow.page()
    }

    /// The page on show, in the layout's own 480x272.
    #[must_use]
    pub fn list(&self, strings: &StringTable) -> Vec<Draw> {
        draw_list(
            &self.model,
            &self.flow,
            &self.screens.box_area,
            self.screens.layout(self.flow.page()),
            strings,
        )
    }
}

fn words(field: &Field, strings: &StringTable, teams: &[Team]) -> Model {
    let core = &field.race.core;
    let laps: Vec<u32> = core
        .player_standing()
        .lap_splits
        .iter()
        .flatten()
        .copied()
        .collect();
    let zone = (core.sim.world.mode() == oag_race::Mode::Zone).then(|| {
        let stats = core.run_stats();
        zone_results(
            &core.sim.world.race[core.player_slot()],
            stats.perfect_zones,
            stats.top_speed_kmh(),
        )
    });
    let facts = Facts {
        board: core.results(),
        roster: core.slot_teams(),
        teams,
        laps: &laps,
        zone,
        tournament: None,
        medal: None,
    };
    model(&facts, field.title, strings)
}
