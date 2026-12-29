//! The campaign's screens as this port runs them, and the `Team Selection` a confirmed cell
//! opens over its own sheet (`n3ds_drive::team_select`). Back from it shows `Grid Selection`;
//! its pick goes onto the RACE page's TEAM and the cell is raced with it. A race starts with
//! every page dropped.

use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

use n3ds_drive::campaign::{self, Look};
use n3ds_drive::field::Choice;
use n3ds_drive::menu::cell_choice;
use n3ds_drive::team_select::{CellOutcome, Chosen, ForCell, Opening, TeamSelect};

use oag_core::buttons::Input;
use oag_hud::sprite::Placed;
use oag_tables::race_campaign::{Cell, Difficulty};
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::menu::Value;

use super::Front;
use super::racebox::RaceBox;
use crate::Power;
use crate::gu;
use crate::pages::{Band, card_band, sheet_bands};

/// Who the page was opened for: a campaign cell, or the RACE page.
pub(super) enum Chooser {
    Cell(ForCell),
    Race(TeamSelect),
}

impl Chooser {
    pub(super) fn page(&self) -> &TeamSelect {
        match self {
            Self::Cell(cell) => cell.page(),
            Self::Race(page) => page,
        }
    }

    fn page_mut(&mut self) -> &mut TeamSelect {
        match self {
            Self::Cell(cell) => cell.page_mut(),
            Self::Race(page) => page,
        }
    }
}

pub(super) struct TeamPages {
    _chip: gu::Waits,
    pub(super) chooser: Chooser,
    /// The sheet's bands, then one for each still of the team shown.
    pub(super) sheet: Vec<Band>,
    base: usize,
    pub(super) placed: Vec<(alloc::string::String, Placed)>,
}

impl TeamPages {
    pub(super) fn new(chooser: Chooser) -> Result<Box<Self>, alloc::string::String> {
        let sheet = sheet_bands(chooser.page().sheet())?;
        let placed = chooser.page().sheet().entries().to_vec();
        let base = sheet.len();
        Ok(Box::new(Self {
            _chip: gu::Waits,
            chooser,
            base,
            sheet,
            placed,
        }))
    }

    /// Reads the team the cursor rests on, between frames: the GE is drained before the
    /// stills of the one before are freed. `None` while there is nothing to read.
    #[inline(never)]
    fn load_cards(
        &mut self,
        gpu: &mut gu::Gpu,
        archives: impl FnOnce() -> Result<oag_assets::Archives, alloc::string::String>,
        strings: &oag_ui::language::StringTable,
    ) -> Option<Vec<alloc::string::String>> {
        if !self.chooser.page().wants_load() {
            return None;
        }
        gpu.drain();
        self.sheet.truncate(self.base);
        let page = self.chooser.page_mut();
        page.drop_cards();
        let mut archives = match archives() {
            Ok(archives) => archives,
            Err(error) => {
                page.give_up();
                return Some(alloc::vec![error]);
            }
        };
        let started = crate::now();
        let free = crate::free().1;
        let mut lines = page.load(&mut archives, strings);
        for (src, card) in page.cards() {
            match card_band(card.placed.y, &card.texture) {
                Some(band) => self.sheet.push(band),
                None => lines.push(format!("{src}: too large for a texture")),
            }
        }
        gpu.flush();
        let bytes: usize = self.sheet[self.base..].iter().map(Band::bytes).sum();
        if bytes > 0 {
            lines.push(format!(
                "Team Selection's team read in {} ms; stills {} B, heap grew by {} B",
                crate::now().wrapping_sub(started) / 1000,
                bytes,
                free.saturating_sub(crate::free().1)
            ));
        }
        Some(lines)
    }

    #[inline(never)]
    pub(super) fn list(
        &self,
        look: &Look<'_>,
        placed: &dyn Fn(&str) -> Option<Placed>,
        rows: &Atlas,
        small: Option<&Atlas>,
        pens: oag_ui::font::Pens,
    ) -> Vec<Draw> {
        let measure = oag_ui_screens::shell::fonts::text_ink(rows, pens);
        self.chooser
            .page()
            .draw(look, placed, &measure, (rows, small, pens))
    }
}

/// What a frame on these screens asked of the front end.
enum Asked {
    Nothing,
    Close,
    Choose(Box<Cell>, Difficulty),
    Browsed(Chosen),
    Race(Box<Cell>, Difficulty, Chosen),
}

impl Front {
    /// Reads the stills of the `Team Selection` that is up, whichever opened it.
    #[inline(never)]
    pub(super) fn load_team_cards(&mut self, gpu: &mut gu::Gpu) {
        let team = match &mut self.racebox {
            Some(RaceBox::Team(team)) => Some(team),
            _ => match &mut self.campaign {
                Some(pages) if pages.team.is_some() => pages.team.as_mut(),
                _ => self.chain.as_mut().and_then(|chain| chain.team.as_mut()),
            },
        };
        let Some(team) = team else {
            return;
        };
        let (source, title) = (&self.source, self.offer.title());
        let open = || {
            oag_assets::Archives::open(source, title).map_err(|error| format!("the disc: {error}"))
        };
        if let Some(lines) = team.load_cards(gpu, open, &self.strings) {
            self.lines.extend(lines);
        }
    }

    /// One frame on the campaign's screens; `Some` when a cell is raced.
    #[inline(never)]
    pub(super) fn update_campaign(&mut self, input: &mut Input) -> Option<(Choice, Power)> {
        let asked = {
            let pages = self.campaign.as_mut()?;
            if let Some(team) = &mut pages.team {
                let outcome = match &mut team.chooser {
                    Chooser::Cell(cell) => cell.update(input),
                    Chooser::Race(_) => CellOutcome::Stay,
                };
                match outcome {
                    CellOutcome::Stay => Asked::Nothing,
                    CellOutcome::Back(browsed) => {
                        pages.team = None;
                        pages.campaign.back_to_grids();
                        Asked::Browsed(browsed)
                    }
                    CellOutcome::Race {
                        cell,
                        difficulty,
                        chosen,
                    } => Asked::Race(cell, difficulty, chosen),
                }
            } else {
                match pages.campaign.update(input) {
                    campaign::Outcome::Stay => Asked::Nothing,
                    campaign::Outcome::Closed => Asked::Close,
                    campaign::Outcome::Race { cell, difficulty } => Asked::Choose(cell, difficulty),
                }
            }
        };
        match asked {
            Asked::Nothing => None,
            Asked::Close => {
                self.keep_campaign();
                self.campaign = None;
                None
            }
            Asked::Choose(cell, difficulty) => {
                self.say_loading();
                self.choosing = Some((cell, difficulty));
                None
            }
            Asked::Browsed(chosen) => {
                self.pick_team(&chosen);
                None
            }
            Asked::Race(cell, difficulty, chosen) => {
                self.pick_team(&chosen);
                self.race_cell(&cell, difficulty)
            }
        }
    }

    /// Opens `cell`'s `Team Selection`; a cell whose page does not open is raced with the
    /// RACE page's team.
    #[inline(never)]
    pub(super) fn open_team(
        &mut self,
        cell: Box<Cell>,
        difficulty: Difficulty,
    ) -> Option<(Choice, Power)> {
        self.note = None;
        match self.read_team(&cell, difficulty) {
            Ok(team) => {
                if let Some(pages) = &mut self.campaign {
                    pages.team = Some(team);
                }
                None
            }
            Err(error) => {
                self.lines.push(error);
                self.race_cell(&cell, difficulty)
            }
        }
    }

    #[inline(never)]
    pub(super) fn read_team(
        &mut self,
        cell: &Cell,
        difficulty: Difficulty,
    ) -> Result<Box<TeamPages>, alloc::string::String> {
        let mode = cell_choice(&self.pick, &self.offer, cell, difficulty)?.mode;
        let card = self.campaign.as_ref().map(|pages| &pages.card);
        let records = card
            .or_else(|| self.chain.as_ref().map(|chain| &chain.card))
            .ok_or("no campaign is open")?
            .records()
            .store()
            .clone();
        let started = crate::now();
        let free = crate::free().1;
        let hulls_of = |team: &str| self.hulls(team);
        let (page, lines) = TeamSelect::open(&Opening {
            livery: self.pick.livery(),
            hulls_of: &hulls_of,
            skins_of: &|team| self.skins(team, mode),
            source: &self.source,
            title: self.offer.title(),
            layout: &self.layout,
            strings: &self.strings,
            records: &records,
            teams: &self.shown.teams,
            mode,
            selected: &self.pick.team,
        })?;
        self.lines.extend(lines);
        let team = TeamPages::new(Chooser::Cell(ForCell::new(
            page,
            Box::new(cell.clone()),
            difficulty,
        )))?;
        self.lines.push(format!(
            "Team Selection read in {} ms; heap grew by {} B",
            crate::now().wrapping_sub(started) / 1000,
            free.saturating_sub(crate::free().1)
        ));
        Ok(team)
    }

    /// The alternate hulls `team` may fly, as `Team Selection` offers them.
    pub(super) fn hulls(&self, team: &str) -> alloc::vec::Vec<alloc::string::String> {
        self.variants
            .as_ref()
            .map_or_else(alloc::vec::Vec::new, |variants| {
                variants.hulls(team, &self.records)
            })
    }

    /// The paints `team`'s livery row offers in `mode`, as `Team Selection` shows them.
    pub(super) fn skins(
        &self,
        team: &str,
        mode: oag_race::Mode,
    ) -> alloc::vec::Vec<alloc::string::String> {
        self.variants
            .as_ref()
            .map_or_else(alloc::vec::Vec::new, |variants| {
                variants.skins(team, mode, &self.records)
            })
    }

    /// Puts `Team Selection`'s team on the RACE page's TEAM row and its livery on the pick.
    pub(super) fn pick_team(&mut self, chosen: &Chosen) {
        let team = chosen.team.as_str();
        if let Some(livery) = &chosen.livery {
            self.pick.choose_livery(self.offer.title(), livery);
        }
        self.menu.seed("race.team", &Value::Text(team.into()));
        self.pick.change(
            &mut self.menu,
            self.offer.title(),
            (&self.shown.circuits, &self.strings),
            "race.team",
            team.into(),
        );
        self.menu.settle();
        self.offer_variants();
    }

    /// The race of `cell`, with the campaign's screens dropped.
    #[inline(never)]
    fn race_cell(&mut self, cell: &Cell, difficulty: Difficulty) -> Option<(Choice, Power)> {
        match cell_choice(&self.pick, &self.offer, cell, difficulty) {
            Ok(choice) => {
                self.keep_campaign();
                self.campaign = None;
                self.resume_campaign = Some(cell.name.clone());
                Some((choice, self.settings.power()))
            }
            Err(error) => {
                self.say(error);
                None
            }
        }
    }
}
