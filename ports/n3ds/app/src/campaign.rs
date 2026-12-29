//! The campaign's screens on the 3DS (`n3ds_drive::campaign_screens`: Pulse's `RACE CAMPAIGN`,
//! Pure's `SINGLE PLAYER` chain) and the `Team Selection` a cell opens
//! (`n3ds_drive::team_select`), each over its own textures, laid as the menu's pages are.

use n3ds_drive::Input;
use n3ds_drive::campaign::{Look, Outcome};
use n3ds_drive::campaign_screens::{Campaign, Look as CampaignLook};
use n3ds_drive::locks::Locks;
use n3ds_drive::menu::cell_choice;
use n3ds_drive::shell::{self, Shell};
use n3ds_drive::team_select::{CellOutcome, Chosen, ForCell, Opening, TeamSelect};
use oag_raceplay::front::{Offer, Pick};
use oag_tables::race_campaign::{Cell, Difficulty};
use oag_ui::frontend::{Draw, Placed};

use crate::gpu;
use crate::menu_gpu::Pages;
use crate::records::Keeper;
use crate::ship::Ship;
use crate::turning::Turning;

/// `Team Selection` as it stands, in the faces the menu loaded.
pub fn team_list(
    page: &TeamSelect,
    shell: &Shell,
    look: &Look<'_>,
    placed: &dyn Fn(&str) -> Option<Placed>,
) -> Option<Vec<Draw>> {
    let rows = shell.atlases[shell::ROWS].as_ref()?;
    let measure = oag_ui_screens::shell::fonts::text_ink(rows, shell.pens);
    let small = shell.atlases[shell::TITLE].as_ref();
    Some(page.draw(look, placed, &measure, (rows, small, shell.pens)))
}

pub struct Screens {
    campaign: Campaign,
    placed: Vec<(String, Placed)>,
    /// The revision of the campaign's sheet the pages were made from.
    revision: u32,
    /// The menu's pages, set aside while these are up.
    menu_pages: Option<Pages>,
    /// `Team Selection`, while a confirmed cell waits on its team.
    team: Option<Box<Team>>,
    /// The team's ship, kept past the page while the GPU may still read it.
    turning: Turning,
}

struct Team {
    for_cell: ForCell,
    /// The disc the ship's camera and pose are read from.
    archives: Option<oag_assets::Archives>,
    placed: Vec<(String, Placed)>,
    /// The campaign's pages, set aside while the team's are up.
    campaign_pages: Option<Pages>,
}

/// What a frame's presses asked of the host.
pub enum Asked {
    Stay,
    /// Back off `Grid Selection`: the menu again.
    Closed,
    /// Back off a cell's `Team Selection`, with what the cursor was on.
    Browsed(Chosen),
    Race {
        cell: Box<Cell>,
        difficulty: Difficulty,
        /// What `Team Selection` picked; `None` where it did not open.
        chosen: Option<Chosen>,
    },
}

/// What a frame's presses are read against.
pub struct Host<'a> {
    pub shell: &'a Shell,
    pub offer: &'a Offer,
    pub locks: &'a Locks,
    pub pick: &'a Pick,
    pub keeper: &'a Keeper,
    /// The alternate hulls a team may fly, as `Team Selection` offers them.
    pub hulls_of: &'a dyn Fn(&str) -> Vec<String>,
    pub skins_of: &'a dyn Fn(&str, oag_race::Mode) -> Vec<String>,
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
        let sheet = campaign.sheet();
        let revision = campaign.art().1;
        let own = Pages::of(sheet, faces, 2).ok_or("out of memory for the campaign's screens")?;
        let placed = sheet.entries().to_vec();
        let menu_pages = pages.replace(own);
        Ok((
            Self {
                campaign,
                placed,
                revision,
                menu_pages,
                team: None,
                turning: Turning::default(),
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
        self.turning.tick();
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
                        chosen,
                    } => {
                        self.leave_team(pages);
                        Asked::Race {
                            cell,
                            difficulty,
                            chosen: Some(chosen),
                        }
                    }
                },
                Vec::new(),
            );
        }
        match self.campaign.update(input, &host.shell.skin) {
            Outcome::Stay => (Asked::Stay, self.campaign.take_report()),
            Outcome::Closed => (Asked::Closed, Vec::new()),
            Outcome::Race { cell, difficulty } => {
                match self.open_team(host, &cell, difficulty, pages) {
                    Ok(lines) => (Asked::Stay, lines),
                    // A data folder made before the page was recorded flies the RACE page's team.
                    Err(error) => (
                        Asked::Race {
                            cell,
                            difficulty,
                            chosen: None,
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
        let open = host.locks.offer(host.offer, &records, &host.pick.class);
        let (page, lines) = TeamSelect::open(&Opening {
            livery: host.pick.livery(),
            hulls_of: host.hulls_of,
            skins_of: &|team| (host.skins_of)(team, mode),
            source: "disc",
            title: shell.title,
            layout: &shell.layout,
            strings: &shell.strings,
            records: &records,
            teams: &open.teams,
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
            placed,
            campaign_pages,
        }));
        Ok(lines)
    }

    /// Takes newer row art: its stills alone are uploaded. The last picture may still read
    /// the old textures, so the GPU is waited for first.
    fn upload(&mut self, screen: &mut gpu::Gpu, pages: &mut Option<Pages>) -> Vec<String> {
        let (art, revision) = self.campaign.art();
        if revision == self.revision {
            return Vec::new();
        }
        self.revision = revision;
        screen.settle();
        let on_sheet = self.campaign.sheet().entries();
        self.placed = art
            .iter()
            .map(|(src, card)| (src.clone(), card.placed))
            .chain(on_sheet.iter().cloned())
            .collect();
        let cards: Vec<_> = art
            .iter()
            .map(|(_, card)| (card.placed.y, &card.texture))
            .collect();
        match pages {
            Some(pages) if !pages.set_cards(&cards) => {
                vec!["out of memory for the campaign's art".to_string()]
            }
            _ => Vec::new(),
        }
    }

    /// Takes the campaign's new art, or reads the selected team's ship when the selection has
    /// changed.
    pub fn turn_ship(
        &mut self,
        host: &Host<'_>,
        screen: &mut gpu::Gpu,
        pages: &mut Option<Pages>,
    ) -> Vec<String> {
        let Some(team) = &mut self.team else {
            return self.upload(screen, pages);
        };
        let Some(archives) = &mut team.archives else {
            return Vec::new();
        };
        if team.for_cell.page().wants_load() {
            let page = team.for_cell.page_mut();
            return load_stills(page, archives, &host.shell.strings, screen, pages);
        }
        let page = team.for_cell.page();
        let Some(selected) = page.selected() else {
            return Vec::new();
        };
        let space = host.shell.skin.space();
        if page.settling() {
            return Vec::new();
        }
        let key = format!("{selected}/{}", page.livery());
        self.turning.show(&key, screen, || {
            page.craft(archives, &host.shell.strings, space)?
                .map(|craft| Ship::load(&craft, space.size))
                .transpose()
        })
    }

    /// The ship to draw over the page: none under `Ship Help`.
    pub fn ship(&mut self) -> Option<&mut Ship> {
        if self.team.as_ref()?.for_cell.page().help_open() {
            return None;
        }
        self.turning.ship()
    }

    fn leave_team(&mut self, pages: &mut Option<Pages>) {
        if let Some(mut team) = self.team.take() {
            *pages = team.campaign_pages.take();
            self.turning.leave();
        }
    }

    /// Writes the rung and cursor left, and gives `pages` the menu's back.
    pub fn close(mut self, keeper: &mut Keeper, pages: &mut Option<Pages>) {
        self.leave_team(pages);
        let campaign = &mut self.campaign;
        keeper.change(|store| campaign.keep(store));
        *pages = self.menu_pages.take();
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
        let campaign_look = CampaignLook {
            skin: &shell.skin,
            frame: &shell.frame,
            strings: &shell.strings,
            legend: shell.legend.as_ref(),
            rows,
            small: shell.atlases[shell::BODY].as_ref(),
            pens: shell.pens,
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
            list.extend(team_list(team.for_cell.page(), shell, &look, &placed)?);
        } else {
            list.extend(self.campaign.draw(&campaign_look, &placed));
        }
        Some(list)
    }
}

/// Reads the stills of the team `page`'s cursor rests on into `pages`' textures, the GPU
/// waited for first: it may still read the last team's.
pub(crate) fn load_stills(
    page: &mut TeamSelect,
    archives: &mut oag_assets::Archives,
    strings: &oag_ui::language::StringTable,
    screen: &mut gpu::Gpu,
    pages: &mut Option<Pages>,
) -> Vec<String> {
    screen.settle();
    let mut lines = page.load(archives, strings);
    let cards: Vec<_> = (page.cards().iter())
        .map(|(_, card)| (card.placed.y, &card.texture))
        .collect();
    if let Some(pages) = pages
        && !pages.set_cards(&cards)
    {
        lines.push("out of memory for the team's stills".into());
    }
    lines
}
