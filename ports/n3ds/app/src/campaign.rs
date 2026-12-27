//! `RACE CAMPAIGN`'s screens on the 3DS: `n3ds_drive::campaign` and the `Team Selection` a cell
//! opens (`n3ds_drive::team_select`), each over its own textures, laid as the menu's pages are.

use n3ds_drive::Input;
use n3ds_drive::campaign::{Campaign, Look, Outcome};
use n3ds_drive::menu::cell_choice;
use n3ds_drive::shell::{self, Shell};
use n3ds_drive::team_select::{CellOutcome, ForCell, Opening, TeamSelect};
use oag_raceplay::front::{Offer, Pick};
use oag_tables::race_campaign::{Cell, Difficulty};
use oag_ui::frontend::{Draw, Placed};

use crate::gpu;
use crate::menu_gpu::Pages;
use crate::records::Keeper;
use crate::ship::Ship;

pub struct Screens {
    campaign: Campaign,
    placed: Vec<(String, Placed)>,
    /// The menu's pages, set aside while these are up.
    menu_pages: Option<Pages>,
    /// `Team Selection`, while a confirmed cell waits on its team.
    team: Option<Box<Team>>,
    /// Ships no longer shown, held while the GPU may still read them.
    retired: Vec<(u8, Ship)>,
}

/// Frames a ship's memory is kept after it was last drawn.
const HELD: u8 = 2;

struct Team {
    for_cell: ForCell,
    /// The disc the ship's camera and pose are read from.
    archives: Option<oag_assets::Archives>,
    /// The team the ship below was read for, whether or not it read.
    shown: String,
    ship: Option<Ship>,
    placed: Vec<(String, Placed)>,
    /// The campaign's pages, set aside while the team's are up.
    campaign_pages: Option<Pages>,
}

/// What a frame's presses asked of the host.
pub enum Asked {
    Stay,
    /// Back off `Grid Selection`: the menu again.
    Closed,
    /// Back off a cell's `Team Selection`, with the team the cursor was on.
    Browsed(String),
    Race {
        cell: Box<Cell>,
        difficulty: Difficulty,
        /// What `Team Selection` picked; `None` where it did not open.
        team: Option<String>,
    },
}

/// What a frame's presses are read against.
pub struct Host<'a> {
    pub shell: &'a Shell,
    pub offer: &'a Offer,
    pub pick: &'a Pick,
    pub keeper: &'a Keeper,
}

impl Screens {
    /// The screens over `shell`, on the cell named `land` where `RETURN TO GRID` asks. `pages`
    /// gets this screen's textures and gives up the menu's until [`Self::close`].
    pub fn open(
        shell: &Shell,
        keeper: &Keeper,
        offer: &Offer,
        pick: &Pick,
        land: Option<&str>,
        pages: &mut Option<Pages>,
    ) -> Result<(Self, Vec<String>), String> {
        let (mut campaign, mut lines) = Campaign::open(
            "disc",
            shell.title,
            &shell.layout,
            &shell.strings,
            keeper.store(),
        )?;
        let locked = campaign
            .lock_unraceable(&|cell| cell_choice(pick, offer, cell, Difficulty::Medium).is_ok());
        lines.push(format!(
            "{locked} campaign cells locked: not in this data folder"
        ));
        if let Some(cell) = land {
            campaign.land_on(cell);
        }
        let faces =
            [shell::ROWS, shell::BODY, shell::TITLE].map(|slot| shell.atlases[slot].as_ref());
        let own = Pages::of(campaign.sheet(), faces, 2)
            .ok_or("out of memory for the campaign's screens")?;
        let placed = campaign.sheet().entries().to_vec();
        let menu_pages = pages.replace(own);
        Ok((
            Self {
                campaign,
                placed,
                menu_pages,
                team: None,
                retired: Vec::new(),
            },
            lines,
        ))
    }

    /// One frame's presses, and the loader's lines.
    pub fn update(
        &mut self,
        input: &mut Input,
        host: &Host<'_>,
        pages: &mut Option<Pages>,
    ) -> (Asked, Vec<String>) {
        self.retired.retain_mut(|(left, _)| {
            *left = left.saturating_sub(1);
            *left > 0
        });
        if let Some(team) = &mut self.team {
            let outcome = team.for_cell.update(input);
            return (
                match outcome {
                    CellOutcome::Stay => Asked::Stay,
                    CellOutcome::Back(browsed) => {
                        self.leave_team(pages);
                        self.campaign.back_to_grids();
                        Asked::Browsed(browsed)
                    }
                    CellOutcome::Race {
                        cell,
                        difficulty,
                        team,
                    } => {
                        self.leave_team(pages);
                        Asked::Race {
                            cell,
                            difficulty,
                            team: Some(team),
                        }
                    }
                },
                Vec::new(),
            );
        }
        match self.campaign.update(input) {
            Outcome::Stay => (Asked::Stay, Vec::new()),
            Outcome::Closed => (Asked::Closed, Vec::new()),
            Outcome::Race { cell, difficulty } => {
                match self.open_team(host, &cell, difficulty, pages) {
                    Ok(lines) => (Asked::Stay, lines),
                    // A data folder made before the page was recorded flies the RACE page's team.
                    Err(error) => (
                        Asked::Race {
                            cell,
                            difficulty,
                            team: None,
                        },
                        vec![error],
                    ),
                }
            }
        }
    }

    fn open_team(
        &mut self,
        host: &Host<'_>,
        cell: &Cell,
        difficulty: Difficulty,
        pages: &mut Option<Pages>,
    ) -> Result<Vec<String>, String> {
        let shell = host.shell;
        let mode = cell_choice(host.pick, host.offer, cell, difficulty)?.mode;
        let records = host.keeper.store();
        let (page, lines) = TeamSelect::open(&Opening {
            source: "disc",
            title: shell.title,
            layout: &shell.layout,
            strings: &shell.strings,
            records: &records,
            teams: &host.offer.teams,
            mode,
            selected: &host.pick.team,
        })?;
        let faces =
            [shell::ROWS, shell::BODY, shell::TITLE].map(|slot| shell.atlases[slot].as_ref());
        let own = Pages::of(page.sheet(), faces, 2).ok_or("out of memory for Team Selection")?;
        let placed = page.sheet().entries().to_vec();
        let campaign_pages = pages.replace(own);
        self.team = Some(Box::new(Team {
            for_cell: ForCell::new(page, Box::new(cell.clone()), difficulty),
            archives: oag_assets::Archives::open("disc", shell.title).ok(),
            shown: String::new(),
            ship: None,
            placed,
            campaign_pages,
        }));
        Ok(lines)
    }

    /// Reads the selected team's ship when the selection has changed. The ship before it is
    /// freed first, once the GPU is through with it: the linear heap has no room for two.
    pub fn turn_ship(&mut self, host: &Host<'_>, screen: &mut gpu::Gpu) -> Vec<String> {
        let Some(team) = &mut self.team else {
            return Vec::new();
        };
        let Some(selected) = team.for_cell.page().selected() else {
            return Vec::new();
        };
        if team.shown == selected {
            return Vec::new();
        }
        team.shown = selected.to_string();
        screen.settle();
        team.ship = None;
        self.retired.clear();
        let Some(archives) = &mut team.archives else {
            return Vec::new();
        };
        let started = std::time::Instant::now();
        let read = team
            .for_cell
            .page()
            .craft(archives, &host.shell.strings, host.shell.skin.space())
            .and_then(|craft| {
                craft
                    .map(|craft| Ship::load(&craft, host.shell.skin.space().size))
                    .transpose()
            });
        match read {
            Ok(ship) => {
                team.ship = ship;
                vec![format!(
                    "Team Selection's {} ship read in {} ms",
                    team.shown,
                    started.elapsed().as_millis()
                )]
            }
            // A data folder made before the ships were converted shows the page without one.
            Err(error) => vec![error],
        }
    }

    /// The ship to draw over the page: none under `Ship Help`.
    pub fn ship(&mut self) -> Option<&mut Ship> {
        let team = self.team.as_mut()?;
        if team.for_cell.page().help_open() {
            return None;
        }
        team.ship.as_mut()
    }

    fn leave_team(&mut self, pages: &mut Option<Pages>) {
        if let Some(mut team) = self.team.take() {
            *pages = team.campaign_pages.take();
            if let Some(ship) = team.ship.take() {
                self.retired.push((HELD, ship));
            }
        }
    }

    /// Writes the rung and cursor left, and gives `pages` the menu's back.
    pub fn close(mut self, keeper: &mut Keeper, pages: &mut Option<Pages>) -> Vec<String> {
        self.leave_team(pages);
        let campaign = &mut self.campaign;
        let lines = keeper.change(|store| campaign.keep(store));
        *pages = self.menu_pages.take();
        lines
    }

    pub fn list(&self, shell: &mut Shell) -> Option<Vec<Draw>> {
        let rows = shell.atlases[shell::ROWS].as_ref()?;
        shell.skin.tick_pulse(1.0 / 60.0);
        let (wide, high) = shell.skin.space().size;
        let look = Look {
            skin: &shell.skin,
            frame: &shell.frame,
            strings: &shell.strings,
        };
        let pictures = self.team.as_ref().map_or(&self.placed, |team| &team.placed);
        let placed = |src: &str| {
            pictures
                .iter()
                .find(|(name, _)| name == src)
                .map(|(_, placed)| *placed)
        };
        // The grid is not the screen's shape: what it leaves is black.
        let mut list = vec![Draw::Fill {
            rect: [-wide / 4.0, -high / 4.0, wide * 1.5, high * 1.5],
            color: [0.0, 0.0, 0.0, 1.0],
        }];
        if let Some(team) = &self.team {
            let measure = oag_ui_screens::shell::fonts::text_ink(rows, shell.pens);
            list.extend(
                team.for_cell
                    .page()
                    .draw(
                        &look,
                        &placed,
                        &measure,
                        (
                            rows,
                            shell.atlases[n3ds_drive::shell::TITLE].as_ref(),
                            shell.pens,
                        ),
                    ),
            );
        } else {
            let footer = self.campaign.footer();
            list.extend(self.campaign.draw(&look, &placed, (rows, None), &footer));
        }
        Some(list)
    }
}
