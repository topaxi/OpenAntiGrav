//! A finished race's pages on a title that ends a race with Wipeout Pure's chain
//! (`oag_title::EndRaceDialect::Pure`): the desktop's reader, model, flow and draw list, over
//! the race the port flies. A console keeps no campaign, so its medal is judged for the page
//! alone, and no mode of one starts a Tournament.

use crate::field::Field;
use crate::results::Chosen;
use oag_core::buttons::{Button, Input};
use oag_core::math::Mat4;
use oag_display::space::Space;
use oag_raceplay::catalogue::{self, Team};
use oag_raceplay::pure_pages::{Facts, model, shown_medal};
use oag_tables::race_campaign::Medal;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::build::zone_results;
use oag_ui_screens::endrace::pure::{
    self, CONFIRM_AFTER_TICKS, Choice, Flow, Model, Press, draw_list,
};
use oag_ui_screens::picker::FaceScales;
use oag_ui_screens::shell::endrace::pure::{PureScreens, load};
use std::rc::Rc;

/// What the pages are read and drawn with, kept from the menu's load: the pages themselves are
/// read as a race loads ([`Self::read`]), so no disc read falls at the finish.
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
    /// The three cups' files, read with the pages so the finish reads nothing.
    cups: Vec<(String, Vec<u8>)>,
}

impl Loaded {
    /// The cups' files, as `(pack name, disc entry)`: what a converter turns into models.
    #[must_use]
    pub fn cup_entries(&self) -> Vec<(String, String)> {
        self.cups
            .iter()
            .map(|(entry, _)| (cup_pack(entry), entry.clone()))
            .collect()
    }

    /// The disc file of the cup at `entry`.
    #[must_use]
    pub fn cup_data(&self, entry: &str) -> Option<&[u8]> {
        self.cups
            .iter()
            .find(|(name, _)| name == entry)
            .map(|(_, data)| data.as_slice())
    }
}

/// The name of the model a port converts the cup at `entry` to.
#[must_use]
pub fn cup_pack(entry: &str) -> String {
    let lower = entry.to_ascii_lowercase();
    let file = lower.rsplit(['\\', '/']).next().unwrap_or(&lower);
    format!("cup-{}", file.strip_suffix(".vex").unwrap_or(file))
}

/// The cup on a results page, this frame.
pub struct Cup {
    pub entry: String,
    pub view_projection: Mat4,
    pub place: Mat4,
    /// How far its strips have drawn in.
    pub seconds: f32,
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
        let results = screens.layout(pure::Page::Results);
        let cups = [Medal::Gold, Medal::Silver, Medal::Bronze]
            .into_iter()
            .filter_map(|medal| {
                let pose = pure::trophy_pose(
                    pure::Page::Results,
                    medal,
                    pure::TROPHY_DELAY_TICKS,
                    results,
                )?;
                let data = archives.read_name(&pose.model.src).ok()?;
                Some((pose.model.src, data))
            })
            .collect();
        Ok(Loaded {
            screens,
            teams,
            cups,
        })
    }
}

/// The pages of one finished race, dropped with it.
pub struct Pages {
    loaded: Rc<Loaded>,
    model: Model,
    flow: Flow,
    /// The race tick the pages came up at, which holds a confirm back.
    opened: u64,
    /// The race tick the page on show came up at, which the cup counts from.
    turned: u64,
    revision: u32,
}

impl Pages {
    /// The pages of the race `field` has finished.
    #[must_use]
    pub fn of(field: &Field, loaded: Rc<Loaded>, strings: &StringTable) -> Self {
        let model = words(field, strings, &loaded.teams);
        Self {
            loaded,
            flow: Flow::new(&model.plan),
            model,
            opened: field.race.core.sim.world.tick,
            turned: field.race.core.sim.world.tick,
            revision: field.race.core.results_revision(),
        }
    }

    /// Retakes the tables that list the field when the board is newer than they show.
    pub fn refresh(&mut self, field: &Field, strings: &StringTable) {
        let revision = field.race.core.results_revision();
        if self.revision != revision {
            self.revision = revision;
            self.model.take_field(words(field, strings, &self.loaded.teams));
        }
    }

    /// One frame's presses at race tick `tick`. `start` is START's edge, which confirms like
    /// the accept button.
    pub fn press(&mut self, input: &mut Input, start: bool, tick: u64) -> Chosen {
        let mut chosen = Chosen::default();
        let was = self.flow.page();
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
        if self.flow.page() != was {
            self.turned = tick;
        }
        chosen
    }

    /// The cup the page shows at race tick `tick`: `None` without a medal, before it arrives
    /// and on a page without one.
    #[must_use]
    pub fn cup(&self, tick: u64) -> Option<Cup> {
        let medal = self.model.medal?;
        let page = self.flow.page();
        let ticks = u32::try_from(tick.saturating_sub(self.turned)).unwrap_or(u32::MAX);
        let pose = pure::trophy_pose(page, medal, ticks, self.loaded.screens.layout(page))?;
        let (view_projection, place) =
            oag_raceplay::ship_select::show::mode3d_view_projection_fov(
                &pose.model,
                Space::PSP,
                pose.fov_y,
            )?;
        Some(Cup {
            entry: pose.model.src,
            view_projection,
            place,
            seconds: pose.seconds,
        })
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
            &self.loaded.screens.box_area,
            self.loaded.screens.layout(self.flow.page()),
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
        medal: shown_medal(
            None,
            core,
            field.title,
            field.stats.as_ref(),
            field.filing.class(),
        ),
    };
    model(&facts, field.title, strings)
}
