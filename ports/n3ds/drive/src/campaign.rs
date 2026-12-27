//! Pulse's `RACE CAMPAIGN` on a console: `Grid Selection` and `Cell Selection` off the disc,
//! filled off the card's records and drawn by `oag_ui_screens::campaign`, as the desktop draws
//! them (`oag-game`'s `campaign_stage`). A confirmed cell is the port's to race.
//!
//! The title's ticker and the hex glow are not drawn here. A cell the port cannot run shows its
//! lock: a Tournament, whose legs it cannot run yet, and what [`Campaign::lock_unraceable`]
//! finds missing.

use oag_core::buttons::Input;
use oag_raceplay::campaign::read_grids;
use oag_raceplay::campaign::screens::{self, CellCursor, with_opening_difficulty};
use oag_records::Store;
use oag_tables::race_campaign::{Cell, Difficulty, Grid, MedalTiers};
use oag_title::Title;
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Skin};
use oag_ui_screens::campaign::{
    CellSelection, Event, GridSelection, cell_draw_list, cell_help_draw, grid_draw_list,
};
use oag_ui_screens::shell::campaign::{PulseScreens, read_pulse};

/// What the front end draws the campaign with.
pub struct Look<'a> {
    pub skin: &'a Skin,
    pub frame: &'a Frame,
    pub strings: &'a StringTable,
}

/// What a frame's presses asked for.
pub enum Outcome {
    Stay,
    /// Back off the first screen: the menu again.
    Closed,
    /// A cell was confirmed, at the rung the screen shows.
    Race {
        cell: Box<Cell>,
        difficulty: Difficulty,
    },
}

enum Page {
    Grid(GridSelection),
    Cell { model: CellSelection, grid: usize },
}

pub struct Campaign {
    grids: Vec<Grid>,
    screens: PulseScreens,
    title: &'static str,
    /// The records' name for this campaign, the PSP's.
    records_title: String,
    tiers: MedalTiers,
    records: Store,
    cursor: CellCursor,
    page: Page,
    /// The names of the cells `lock_unraceable` refused.
    unraceable: Vec<String>,
}

impl Campaign {
    /// The campaign of the source at `source`, on `Grid Selection`. `layout` is the loaded
    /// menu's, `records` what the card holds.
    ///
    /// # Errors
    ///
    /// The disc's screens or grids do not read.
    pub fn open(
        source: &str,
        title: &'static Title,
        layout: &crate::shell::Layout,
        strings: &StringTable,
        records: Store,
    ) -> Result<(Self, Vec<String>), String> {
        let mut report = Vec::new();
        let base = crate::shell::menu_sheet(source, title, &mut report)?;
        let mut archives =
            oag_assets::Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
        let globals: Vec<(&str, &str)> = layout
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let screens = read_pulse(
            &mut archives,
            strings,
            layout.faces,
            layout.grid,
            &base,
            &globals,
            title,
        )
        .map_err(|e| format!("the campaign's screens: {e:#}"))?;
        let grids = read_grids(
            &mut archives,
            oag_pulse::campaign::DEFINITION_ENTRY,
            title.campaign.grid_archive,
        )
        .map_err(|e| format!("the campaign's grids: {e:#}"))?;
        if grids.is_empty() {
            return Err("the campaign has no grid".into());
        }
        report.extend(screens.report.iter().cloned());
        let records_title = oag_records::campaign_title(title, oag_assets::Platform::Psp);
        let tiers = MedalTiers::standard().clone();
        let cursor = CellCursor::kept(records.campaign_cursor(&records_title));
        let mut campaign = Self {
            grids,
            screens,
            title: title.name,
            records_title,
            tiers,
            records,
            cursor,
            page: Page::Grid(GridSelection::new(Vec::new())),
            unraceable: Vec::new(),
        };
        campaign.open_grids();
        Ok((campaign, report))
    }

    /// Shows the lock on every cell `raceable` refuses, and returns how many those are. A data
    /// folder holding only some circuits refuses the cells on the others.
    pub fn lock_unraceable(&mut self, raceable: &dyn Fn(&Cell) -> bool) -> usize {
        self.unraceable = self
            .grids
            .iter()
            .flat_map(|grid| &grid.cells)
            .filter(|cell| !raceable(cell))
            .map(|cell| cell.name.clone())
            .collect();
        self.unraceable.len()
    }

    fn open_grids(&mut self) {
        let summaries = self
            .grids
            .iter()
            .map(|grid| {
                screens::grid_summary(grid, &self.records_title, &self.records, &self.tiers)
            })
            .collect();
        let mut model = GridSelection::new(summaries).with_tiers(self.tiers.clone());
        if let Some(index) = self.cursor.grid_in(
            self.grids.iter().map(|grid| grid.name.as_str()),
            &(0..self.grids.len()),
        ) {
            model.set_index(index);
        }
        self.page = Page::Grid(model);
    }

    fn open_cells(&mut self, index: usize) {
        let Some(grid) = self.grids.get(index) else {
            return;
        };
        if grid.cells.is_empty() {
            return;
        }
        let cells = grid.cells.clone();
        let tournaments: Vec<String> = cells
            .iter()
            .filter(|cell| {
                oag_raceplay::campaign::race_mode_for_cell(cell.mode.clone())
                    .is_none_or(|mode| mode == oag_race::Mode::Tournament)
            })
            .map(|cell| cell.name.clone())
            .collect();
        let unraceable = &self.unraceable;
        let model = screens::cell_selection(
            cells,
            &self.records,
            self.title,
            &self.records_title,
            &self.tiers,
        )
        .with_fixed_locks(&|name| {
            tournaments
                .iter()
                .chain(unraceable)
                .any(|other| other == name)
                .then_some(true)
        });
        let mut model = with_opening_difficulty(model, &self.records, &self.records_title, false);
        self.cursor.restore(&mut model);
        self.cursor.set_grid(&grid.name);
        self.page = Page::Cell { model, grid: index };
    }

    /// Lands `Cell Selection` on the cell named `cell`, as `RETURN TO GRID` does.
    pub fn land_on(&mut self, cell: &str) {
        let Some(grid) = self
            .grids
            .iter()
            .position(|grid| grid.cells.iter().any(|c| c.name == cell))
        else {
            return;
        };
        self.open_cells(grid);
        if let Page::Cell { model, .. } = &mut self.page {
            model.select_by_name(cell);
        }
    }

    /// Shows `Grid Selection` again, as backing out of a cell's team does.
    pub fn back_to_grids(&mut self) {
        self.open_grids();
    }

    /// One frame's presses.
    pub fn update(&mut self, input: &mut Input) -> Outcome {
        match &mut self.page {
            Page::Grid(model) => {
                model.tick(crate::TICK_SECONDS);
                for event in model.update(input) {
                    match event {
                        Event::Confirmed => {
                            let index = model.index();
                            if screens::grid_slot_is_unlocked(
                                &self.grids,
                                &(0..self.grids.len()),
                                index,
                                &self.records,
                                &self.records_title,
                                &self.tiers,
                            ) {
                                self.open_cells(index);
                            }
                            return Outcome::Stay;
                        }
                        Event::Back => {
                            self.note();
                            return Outcome::Closed;
                        }
                        _ => {}
                    }
                }
            }
            Page::Cell { model, grid } => {
                model.tick(crate::TICK_SECONDS);
                let index = *grid;
                for event in model.update(input) {
                    match event {
                        Event::Confirmed => {
                            if model.selected_is_locked() {
                                return Outcome::Stay;
                            }
                            let difficulty = model.difficulty();
                            let Some(cell) = model.selected().cloned() else {
                                return Outcome::Stay;
                            };
                            self.cursor.remember(model);
                            return Outcome::Race {
                                cell: Box::new(cell),
                                difficulty,
                            };
                        }
                        Event::Back => {
                            self.cursor.remember(model);
                            self.open_grids();
                            if let Page::Grid(model) = &mut self.page {
                                model.set_index(index);
                            }
                            return Outcome::Stay;
                        }
                        Event::DifficultyChanged => {
                            let stored = oag_records::to_record_difficulty(model.difficulty());
                            self.records
                                .set_campaign_difficulty(&self.records_title, stored);
                        }
                        Event::Moved | Event::Help => {}
                    }
                }
            }
        }
        Outcome::Stay
    }

    fn note(&mut self) {
        match &self.page {
            Page::Grid(model) => {
                if let Some(grid) = self.grids.get(model.index()) {
                    self.cursor.set_grid(&grid.name);
                }
            }
            Page::Cell { model, .. } => self.cursor.remember(model),
        }
    }

    /// The rung and the cursor this campaign leaves in `store`.
    pub fn keep(&mut self, store: &mut Store) {
        self.note();
        if let Some(rung) = self.records.campaign_difficulty(&self.records_title) {
            store.set_campaign_difficulty(&self.records_title, rung);
        }
        store.set_campaign_cursor(&self.records_title, &self.cursor.clone().into_kept());
    }

    /// Shows the screens again with what `records` holds now, on the grid and cell left.
    pub fn refresh(&mut self, records: Store) {
        self.note();
        self.records = records;
        match &self.page {
            Page::Grid(_) => self.open_grids(),
            Page::Cell { grid, .. } => {
                let grid = *grid;
                self.open_cells(grid);
            }
        }
    }

    /// The hex textures and the menu's sheet, for the port to upload.
    #[must_use]
    pub fn sheet(&self) -> &oag_hud::sprite::Sheet {
        &self.screens.sprites
    }

    /// The page as it stands. `placed` finds a picture on [`Self::sheet`]; `help` is the face
    /// `Cell Help`'s overlay is set in and its small one.
    #[must_use]
    pub fn draw(
        &self,
        look: &Look<'_>,
        placed: &dyn Fn(&str) -> Option<Placed>,
        help: (
            &oag_ui::font::Atlas,
            Option<oag_ui_screens::campaign::HelpFace<'_>>,
        ),
        footer: &[Draw],
    ) -> Vec<Draw> {
        let layers = match &self.page {
            Page::Grid(model) => grid_draw_list(
                model,
                &self.screens.grid_layout,
                look.skin,
                look.frame,
                look.strings,
                None,
                false,
                placed,
                footer,
            ),
            Page::Cell { model, .. } => {
                let mut layers = cell_draw_list(
                    model,
                    &self.screens.cell_layout,
                    look.skin,
                    look.frame,
                    look.strings,
                    None,
                    false,
                    placed,
                    footer,
                );
                if model.help_open()
                    && let Some(layout) = &self.screens.cell_help
                {
                    layers
                        .body
                        .extend(cell_help_draw(layout, placed, help.0, help.1));
                }
                layers
            }
        };
        let mut list = layers.flatten();
        list.retain(|draw| {
            !matches!(
                draw,
                Draw::GlowStamp { .. } | Draw::GlowText { .. } | Draw::GlowTexel
            )
        });
        list
    }

    /// The footer's `Confirm` and `Back`, off the front-end root.
    #[must_use]
    pub fn footer(&self) -> Vec<Draw> {
        let faces = match &self.page {
            Page::Grid(_) => &self.screens.grid_layout.faces,
            Page::Cell { .. } => &self.screens.cell_layout.faces,
        };
        self.screens
            .nav_legend
            .as_ref()
            .map_or_else(Vec::new, |legend| legend.draw(faces))
    }
}
