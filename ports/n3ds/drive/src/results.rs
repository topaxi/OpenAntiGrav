//! A finished race's screens, the disc's `EndRace Results` and `EndRace Menu` drawn as the
//! desktop draws them. A campaign cell's race has `EndRace Rewards` between them; no other
//! race does.

use crate::cup::{Cup, Cups};
use crate::field::Field;
use oag_core::buttons::Input;
use oag_raceplay::tournament::tournament_results;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Skin};
use oag_ui_screens::endrace::build::{elimination_results, headline, menu_options, zone_results};
use oag_ui_screens::endrace::{
    EliminationResults, EndRaceMenu, Event, LapSplit, Layout, MenuOption, Results, Rewards,
    TournamentResults, ZoneResults, trophy,
};

/// The disc's own two screens, read with the menu's pages.
pub struct Screens {
    pub results: Layout,
    pub menu: Layout,
    pub rewards: Layout,
    /// `EndRace Rewards`' three medals.
    pub cups: Cups,
}

enum Table {
    Laps(Results),
    Elimination(EliminationResults),
    Zone(ZoneResults),
    Tournament(TournamentResults),
}

/// What one tick's presses on a finished race asked for.
#[derive(Default)]
pub struct Chosen {
    pub again: bool,
    pub leave: bool,
    /// The next circuit of the CIRCUIT row's list, with the same picks, or a tournament's next
    /// leg.
    pub next: bool,
}

pub struct Board {
    table: Table,
    menu: EndRaceMenu,
    rewards: Option<Rewards>,
    page: Page,
    /// Seconds `EndRace Rewards` has been up: what its medal turns by.
    rewarding: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Table,
    Rewards,
    Menu,
}

impl Board {
    /// The screens of the race `field` has finished.
    #[must_use]
    pub fn of(field: &Field) -> Self {
        let core = &field.race.core;
        let slot = core.player_slot();
        let world = &core.sim.world;
        let standing = world.ships[slot].standing;
        let stats = core.run_stats();
        let tournament = field.standings().and_then(|standings| {
            tournament_results(
                core.results(),
                standings,
                Some(&field.teams),
                standings.is_last_leg(),
                slot,
            )
        });
        let next_leg = field.next_leg().is_some();
        let table = match world.mode() {
            oag_race::Mode::Eliminator => Table::Elimination(elimination_results(
                &world.ships[..usize::from(world.ship_count)],
                Some(&field.teams),
                slot,
            )),
            oag_race::Mode::Zone => Table::Zone(zone_results(
                &world.race[slot],
                stats.perfect_zones,
                stats.top_speed_kmh(),
            )),
            mode => {
                let place = (!core.result_forfeited()).then(|| core.player_place());
                Table::Laps(Results {
                    headline: headline(mode, place),
                    laps: (0..oag_race::MAX_RECORDED_LAPS)
                        .filter_map(|lap| {
                            standing.lap_splits[lap].map(|ticks| LapSplit {
                                lap: (lap + 1) as u32,
                                ticks,
                                boosts: Some(stats.boosts_by_lap[lap]),
                            })
                        })
                        .collect(),
                    total_ticks: oag_race::race_clock_ticks(
                        standing.finish_tick.unwrap_or(world.tick),
                    ),
                })
            }
        };
        Self {
            table: tournament.map_or(table, Table::Tournament),
            menu: EndRaceMenu::new(menu_options(field.filing.campaign(), next_leg, false), None),
            rewards: field.filing.rewards.clone(),
            page: Page::Table,
            rewarding: 0.0,
        }
    }

    /// The d-pad while the table is up, which the race's spectator camera takes as it does on
    /// the desktop's `Race End Photo` (a console has no screen of its own before the table).
    pub fn spectate(&self, race: &mut oag_raceplay::Race, input: &mut Input) {
        if self.page == Page::Table {
            race.spectator_buttons(input);
        }
    }

    /// One frame's presses. `start` is START's edge: on the table it advances like the
    /// accept button (`crates/game/src/app/session/endrace.rs`, `tick_endrace`).
    pub fn press(&mut self, input: &mut Input, start: bool) -> Chosen {
        let mut chosen = Chosen::default();
        self.menu.tick();
        let advance = match self.page {
            Page::Menu => false,
            Page::Table | Page::Rewards => input.take(oag_core::buttons::Button::Cross) || start,
        };
        match self.page {
            Page::Table => {
                if advance {
                    self.page = if self.rewards.is_some() {
                        Page::Rewards
                    } else {
                        Page::Menu
                    };
                }
                return chosen;
            }
            Page::Rewards => {
                if let Some(loyalty) = self.rewards.as_mut().and_then(|r| r.loyalty.as_mut()) {
                    loyalty.reveal.tick();
                }
                if advance {
                    self.page = Page::Menu;
                }
                return chosen;
            }
            Page::Menu => {}
        }
        for event in self.menu.update(input) {
            if event == Event::Confirmed {
                match self.menu.selected() {
                    Some(MenuOption::RaceAgain) => chosen.again = true,
                    Some(MenuOption::ViewResultsAgain) => self.page = Page::Table,
                    Some(MenuOption::NextRace) => chosen.next = true,
                    Some(_) => chosen.leave = true,
                    None => {}
                }
            }
        }
        chosen
    }

    /// The medal the page up shows: `None` off `EndRace Rewards` and without one.
    #[must_use]
    pub fn cup(&self, screens: &Screens) -> Option<Cup> {
        if self.page != Page::Rewards {
            return None;
        }
        let at = trophy::index(
            self.rewards.as_ref(),
            trophy::placed(&screens.rewards).map(|(medal, _)| medal),
        )?;
        let (_, placed) = trophy::placed(&screens.rewards).nth(at)?;
        let pose = trophy::pose(&placed.model, (self.rewarding * 60.0) as u32);
        Cup::of(pose, false)
    }

    /// `seconds` passed with this screen up: a Tournament's table turns every three and a medal
    /// all the while.
    pub fn advance(&mut self, seconds: f32) {
        if self.page == Page::Rewards {
            self.rewarding += seconds;
        }
        if let (Page::Table, Table::Tournament(model)) = (self.page, &mut self.table) {
            model.tick(seconds);
        }
    }

    #[must_use]
    pub fn list(
        &self,
        screens: &Screens,
        skin: &Skin,
        frame: &Frame,
        strings: &StringTable,
        sprites: &dyn Fn(&str) -> Option<oag_ui::frontend::Placed>,
    ) -> Vec<Draw> {
        use oag_ui_screens::endrace::draw;
        let layers = if self.page == Page::Menu {
            draw::endrace_menu_draw_list(
                &self.menu,
                &screens.menu,
                skin,
                frame,
                strings,
                None,
                true,
                sprites,
            )
        } else if let (Page::Rewards, Some(model)) = (self.page, &self.rewards) {
            oag_ui_screens::endrace::rewards_draw_list(
                model,
                &screens.rewards,
                skin,
                frame,
                strings,
                None,
                true,
                sprites,
            )
        } else {
            match &self.table {
                Table::Tournament(model) => oag_ui_screens::endrace::tournament_results_draw_list(
                    model,
                    &screens.results,
                    skin,
                    frame,
                    strings,
                    None,
                    true,
                    sprites,
                ),
                Table::Laps(model) => draw::results_draw_list(
                    model,
                    &screens.results,
                    skin,
                    frame,
                    strings,
                    None,
                    true,
                    sprites,
                ),
                Table::Elimination(model) => {
                    oag_ui_screens::endrace::elimination_results_draw_list(
                        model,
                        &screens.results,
                        skin,
                        frame,
                        strings,
                        None,
                        true,
                        sprites,
                    )
                }
                Table::Zone(model) => oag_ui_screens::endrace::zone_results_draw_list(
                    model,
                    &screens.results,
                    skin,
                    frame,
                    strings,
                    None,
                    true,
                    sprites,
                ),
            }
        };
        layers.flatten()
    }
}
