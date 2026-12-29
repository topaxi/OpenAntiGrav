//! START on the RACE page leads through the pages the desktop's does: `Track Creation`
//! (`n3ds_drive::track_select`), `Team Selection`, then the race. Back goes one page back, and
//! what the cursor was on is kept.

use n3ds_drive::Input;
use n3ds_drive::campaign::Look;
use n3ds_drive::locks::Locks;
use n3ds_drive::menu::{Front, choice};
use n3ds_drive::shell::{self, Shell};
use n3ds_drive::team_select::{self, Opening, TeamSelect};
use n3ds_drive::track_select::{self, TrackSelect};
use oag_raceplay::front::Offer;
use oag_ui::frontend::{Draw, Placed};

use crate::campaign::load_stills;
use crate::gpu;
use crate::menu_gpu::Pages;
use crate::records::Keeper;
use crate::ship::Ship;
use crate::turning::Turning;

/// What a frame's presses asked of the host.
pub enum Asked {
    Stay,
    /// Back off `Track Creation`: the RACE page again.
    Closed,
    /// The pages' circuit and team stand on the RACE page: race them.
    Race,
}

/// What a frame's presses are read against.
pub struct Host<'a> {
    pub shell: &'a Shell,
    /// Everything the data folder holds, locked circuits included.
    pub offer: &'a Offer,
    pub locks: &'a Locks,
    pub keeper: &'a Keeper,
}

/// Whether the data folder was converted with `Track Creation`'s files: one circuit's outline
/// pack stands for them, which the converter writes with the rest.
pub fn converted() -> bool {
    std::fs::read_dir(".").is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("map-") && name.ends_with(".pack")
        })
    })
}

enum State {
    Track(Box<TrackSelect>),
    Team(Box<TeamSelect>),
}

pub struct RaceBox {
    state: State,
    /// The disc the page's circuit and ship are read from.
    archives: oag_assets::Archives,
    placed: Vec<(String, Placed)>,
    /// The menu's pages, set aside while these are up.
    menu_pages: Option<Pages>,
    turning: Turning,
}

/// The textures of `sheet`, in place of `pages`, whose own are returned.
fn upload(
    shell: &Shell,
    sheet: &oag_hud::sprite::Sheet,
    pages: &mut Option<Pages>,
) -> Result<Option<Pages>, String> {
    let faces = [shell::ROWS, shell::BODY, shell::TITLE].map(|slot| shell.atlases[slot].as_ref());
    let own = Pages::of(sheet, faces, 2).ok_or("out of memory for the selection page")?;
    Ok(pages.replace(own))
}

fn open_track(host: &Host<'_>, front: &Front) -> Result<(TrackSelect, Vec<String>), String> {
    let shell = host.shell;
    let records = host.keeper.store();
    let pick = front.pick();
    let mode = choice(pick, host.offer).mode;
    TrackSelect::open(&track_select::Opening {
        source: "disc",
        title: shell.title,
        layout: &shell.layout,
        strings: &shell.strings,
        records: &records,
        locks: host.locks,
        circuits: host.offer.circuits.of(mode),
        mode,
        class: &pick.class,
        selected: &pick.circuit,
    })
}

fn open_team(host: &Host<'_>, front: &Front) -> Result<(TeamSelect, Vec<String>), String> {
    let shell = host.shell;
    let records = host.keeper.store();
    let pick = front.pick();
    let open = host.locks.offer(host.offer, &records, &pick.class);
    let hulls_of = |team: &str| front.hulls(team);
    let mode = choice(pick, host.offer).mode;
    TeamSelect::open(&Opening {
        livery: pick.livery(),
        hulls_of: &hulls_of,
        skins_of: &|team| front.skins(team, mode),
        source: "disc",
        title: shell.title,
        layout: &shell.layout,
        strings: &shell.strings,
        records: &records,
        teams: &open.teams,
        mode,
        selected: &pick.team,
    })
}

impl RaceBox {
    /// `Track Creation` over `front`'s picks. `pages` gets its textures and gives up the
    /// menu's until [`Self::close`].
    pub fn open(
        host: &Host<'_>,
        front: &mut Front,
        pages: &mut Option<Pages>,
    ) -> Result<(Self, Vec<String>), String> {
        let (page, lines) = open_track(host, front)?;
        let archives = oag_assets::Archives::open("disc", host.shell.title)
            .map_err(|e| format!("the disc: {e}"))?;
        let placed = page.sheet().entries().to_vec();
        let menu_pages = upload(host.shell, page.sheet(), pages)?;
        if let Some(circuit) = page.selected() {
            front.pick_circuit(circuit);
        }
        Ok((
            Self {
                state: State::Track(Box::new(page)),
                archives,
                placed,
                menu_pages,
                turning: Turning::default(),
            },
            lines,
        ))
    }

    /// One frame's presses, and the loader's lines. The GPU is settled where textures change.
    pub fn update(
        &mut self,
        input: &mut Input,
        host: &Host<'_>,
        front: &mut Front,
        screen: &mut gpu::Gpu,
        pages: &mut Option<Pages>,
    ) -> (Asked, Vec<String>) {
        self.turning.tick();
        let mut lines = Vec::new();
        let asked = match &mut self.state {
            State::Track(page) => match page.update(input) {
                track_select::Outcome::Stay => {
                    if let Some(circuit) = page.selected() {
                        front.pick_circuit(circuit);
                    }
                    Asked::Stay
                }
                track_select::Outcome::Back => Asked::Closed,
                track_select::Outcome::Picked(circuit) => {
                    front.pick_circuit(&circuit);
                    screen.settle();
                    self.turning.leave();
                    match open_team(host, front).and_then(|(page, said)| {
                        // The page before goes first: both sets of textures are more
                        // than the linear heap holds beside the menu's.
                        *pages = None;
                        upload(host.shell, page.sheet(), pages)?;
                        lines.extend(said);
                        Ok(page)
                    }) {
                        Ok(page) => {
                            self.placed = page.sheet().entries().to_vec();
                            self.state = State::Team(Box::new(page));
                            lines.extend(crate::machine::memory());
                            Asked::Stay
                        }
                        // A data folder without the page's files races the RACE page's team.
                        Err(error) => {
                            lines.push(error);
                            Asked::Race
                        }
                    }
                }
            },
            State::Team(page) => match page.update(input) {
                team_select::Outcome::Stay => Asked::Stay,
                team_select::Outcome::Back => {
                    if let Some(chosen) = page.chosen() {
                        front.pick_team(&chosen);
                    }
                    screen.settle();
                    self.turning.leave();
                    match open_track(host, front).and_then(|(page, said)| {
                        // The page before goes first: both sets of textures are more
                        // than the linear heap holds beside the menu's.
                        *pages = None;
                        upload(host.shell, page.sheet(), pages)?;
                        lines.extend(said);
                        Ok(page)
                    }) {
                        Ok(page) => {
                            self.placed = page.sheet().entries().to_vec();
                            self.state = State::Track(Box::new(page));
                            lines.extend(crate::machine::memory());
                            Asked::Stay
                        }
                        Err(error) => {
                            lines.push(error);
                            Asked::Closed
                        }
                    }
                }
                team_select::Outcome::Picked(chosen) => {
                    front.pick_team(&chosen);
                    Asked::Race
                }
            },
        };
        (asked, lines)
    }

    /// Reads what the page shows of its selection, between frames: the circuit's stills and
    /// outline, or the team's ship.
    pub fn show(
        &mut self,
        host: &Host<'_>,
        screen: &mut gpu::Gpu,
        pages: &mut Option<Pages>,
    ) -> Vec<String> {
        let space = host.shell.skin.space();
        match &mut self.state {
            State::Track(page) => {
                if !page.wants_load() {
                    return Vec::new();
                }
                let started = std::time::Instant::now();
                screen.settle();
                self.turning.leave();
                page.drop_cards();
                let mut lines = page.load(&mut self.archives, "disc");
                let cards: Vec<_> = page
                    .cards()
                    .cards
                    .iter()
                    .map(|(_, card)| (card.placed.y, &card.texture))
                    .collect();
                if let Some(pages) = pages
                    && !pages.set_cards(&cards)
                {
                    lines.push("out of memory for the circuit's stills".into());
                }
                if let Some(outline) = &page.cards().outline {
                    let key = outline.pack.as_str();
                    lines.extend(self.turning.show(key, screen, || {
                        Ship::read(key, outline.view_projection, outline.place, space.size)
                            .map(Some)
                    }));
                }
                lines.push(format!(
                    "Track Select's circuit read in {} ms",
                    started.elapsed().as_millis()
                ));
                lines
            }
            State::Team(page) => {
                if page.wants_load() {
                    let strings = &host.shell.strings;
                    return load_stills(page, &mut self.archives, strings, screen, pages);
                }
                let Some(selected) = page.selected() else {
                    return Vec::new();
                };
                if page.settling() {
                    return Vec::new();
                }
                let key = format!("{selected}/{}", page.livery());
                let archives = &mut self.archives;
                self.turning.show(&key, screen, || {
                    page.craft(archives, &host.shell.strings, space)?
                        .map(|craft| Ship::load(&craft, space.size))
                        .transpose()
                })
            }
        }
    }

    /// The model to draw over the page: none under its `Help`.
    pub fn ship(&mut self) -> Option<&mut Ship> {
        let help = match &self.state {
            State::Track(page) => page.help_open(),
            State::Team(page) => page.help_open(),
        };
        if help {
            return None;
        }
        self.turning.ship()
    }

    /// Gives `pages` the menu's back. The GPU is through with the last picture.
    pub fn close(mut self, pages: &mut Option<Pages>) {
        self.turning.leave();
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
        // The grid is not the screen's shape: what it leaves is black.
        let mut list = vec![Draw::Fill {
            rect: [-wide / 4.0, -high / 4.0, wide * 1.5, high * 1.5],
            color: [0.0, 0.0, 0.0, 1.0],
        }];
        match &self.state {
            State::Track(page) => {
                let measure = oag_ui_screens::shell::fonts::text_ink(rows, shell.pens);
                let small = shell.atlases[shell::TITLE].as_ref();
                list.extend(page.draw(&look, &measure, (rows, small, shell.pens)));
            }
            State::Team(page) => {
                let placed = |src: &str| {
                    self.placed
                        .iter()
                        .find(|(name, _)| name == src)
                        .map(|(_, placed)| *placed)
                };
                list.extend(crate::campaign::team_list(page, shell, &look, &placed)?);
            }
        }
        Some(list)
    }
}
