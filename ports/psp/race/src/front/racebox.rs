//! START on the RACE page leads through the pages the desktop's does: `Track Creation`
//! (`n3ds_drive::track_select`), `Team Selection`, then the race. Back goes one page back, and
//! what the cursor was on is kept.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use n3ds_drive::campaign::Look;
use n3ds_drive::field::Choice;
use n3ds_drive::menu::choice;
use n3ds_drive::team_select::{self, Chosen, TeamSelect};
use n3ds_drive::track_select::{self, TrackSelect};
use oag_core::buttons::Input;
use oag_ui::frontend::Draw;
use oag_ui::menu::Value;

use super::Front;
use super::team::{Chooser, TeamPages};
use crate::Power;
use crate::gu;
use crate::pages::{Band, card_band, sheet_bands};

pub(super) struct TrackPages {
    _chip: gu::Waits,
    pub(super) page: TrackSelect,
    /// The sheet's bands, then one for each still of the circuit shown.
    pub(super) sheet: Vec<Band>,
    base: usize,
}

pub(super) enum RaceBox {
    Track(Box<TrackPages>),
    Team(Box<TeamPages>),
}

/// The page to open on the next frame, its wait up.
#[derive(Clone, Copy)]
pub(super) enum Open {
    Track,
    /// `Track Select` again, by Back off `Team Selection`.
    TrackAgain,
    Team,
}

/// What a frame on these pages asked of the front end.
enum Asked {
    Nothing,
    /// The circuit under the cursor, kept at once.
    Circuit(Option<String>),
    CloseTrack,
    CircuitPicked(String),
    /// Back off `Team Selection`, with the team the cursor was on.
    TeamLeft(Option<Chosen>),
    TeamPicked(Chosen),
}

impl TrackPages {
    #[inline(never)]
    pub(super) fn list(
        &self,
        look: &Look<'_>,
        rows: &oag_ui::font::Atlas,
        small: Option<&oag_ui::font::Atlas>,
        pens: oag_ui::font::Pens,
    ) -> Vec<Draw> {
        let measure = oag_ui_screens::shell::fonts::text_ink(rows, pens);
        self.page.draw(look, &measure, (rows, small, pens))
    }
}

impl Front {
    /// Takes START on the RACE page: the pages the desktop goes through, or the race itself
    /// where this data holds none of them.
    pub(super) fn start_racebox(&mut self) -> Option<(Choice, Power)> {
        self.resume_campaign = None;
        if !n3ds_drive::menu::pages_pick_circuit_and_team(self.offer.title()) {
            return self.race_picked();
        }
        self.keep();
        self.say_loading();
        self.entering = Some(Open::Track);
        None
    }

    /// The race of the RACE page's picks, with these pages dropped.
    #[inline(never)]
    fn race_picked(&mut self) -> Option<(Choice, Power)> {
        self.racebox = None;
        self.keep();
        Some((choice(&self.pick, &self.offer), self.settings.power()))
    }

    #[inline(never)]
    pub(super) fn open_racebox(&mut self, open: Open) -> Option<(Choice, Power)> {
        self.note = None;
        self.racebox = None;
        let opened = match open {
            Open::Track | Open::TrackAgain => self.read_track(),
            Open::Team => self.read_race_team(),
        };
        match opened {
            Ok(pages) => {
                self.racebox = Some(pages);
                if let Some(RaceBox::Track(track)) = &self.racebox {
                    let selected = track.page.selected().map(String::from);
                    self.pick_circuit(selected);
                }
                None
            }
            Err(error) => {
                self.lines.push(error);
                // A page Back cannot reopen leaves the player on the menu, as the desktop and
                // the 3DS do; a page on the way in is skipped and the race starts.
                if matches!(open, Open::TrackAgain) {
                    self.keep();
                    return None;
                }
                self.race_picked()
            }
        }
    }

    #[inline(never)]
    fn read_track(&mut self) -> Result<RaceBox, String> {
        let started = crate::now();
        let free = crate::free().1;
        let mode = choice(&self.pick, &self.offer).mode;
        let (page, lines) = TrackSelect::open(&track_select::Opening {
            source: &self.source,
            title: self.offer.title(),
            layout: &self.layout,
            strings: &self.strings,
            records: &self.records,
            locks: &self.locks,
            circuits: self.offer.circuits.of(mode),
            mode,
            class: &self.pick.class,
            selected: &self.pick.circuit,
        })?;
        self.lines.extend(lines);
        let sheet = sheet_bands(page.sheet())?;
        self.lines.push(format!(
            "Track Select read in {} ms; heap grew by {} B",
            crate::now().wrapping_sub(started) / 1000,
            free.saturating_sub(crate::free().1)
        ));
        let base = sheet.len();
        Ok(RaceBox::Track(Box::new(TrackPages {
            _chip: gu::Waits,
            page,
            sheet,
            base,
        })))
    }

    #[inline(never)]
    fn read_race_team(&mut self) -> Result<RaceBox, String> {
        let started = crate::now();
        let free = crate::free().1;
        let mode = choice(&self.pick, &self.offer).mode;
        let hulls_of = |team: &str| self.hulls(team);
        let (page, lines) = TeamSelect::open(&team_select::Opening {
            livery: self.pick.livery(),
            hulls_of: &hulls_of,
            skins_of: &|team| self.skins(team, mode),
            source: &self.source,
            title: self.offer.title(),
            layout: &self.layout,
            strings: &self.strings,
            records: &self.records,
            teams: &self.shown.teams,
            mode,
            selected: &self.pick.team,
        })?;
        self.lines.extend(lines);
        let team = TeamPages::new(Chooser::Race(page))?;
        self.lines.push(format!(
            "Team Selection read in {} ms; heap grew by {} B",
            crate::now().wrapping_sub(started) / 1000,
            free.saturating_sub(crate::free().1)
        ));
        Ok(RaceBox::Team(team))
    }

    /// One frame on these pages; `Some` when the race starts.
    #[inline(never)]
    pub(super) fn update_racebox(&mut self, input: &mut Input) -> Option<(Choice, Power)> {
        if input.pressed_mask() != 0 {
            self.note = None;
        }
        let asked = match self.racebox.as_mut()? {
            RaceBox::Track(track) => match track.page.update(input) {
                track_select::Outcome::Stay => {
                    Asked::Circuit(track.page.selected().map(String::from))
                }
                track_select::Outcome::Back => Asked::CloseTrack,
                track_select::Outcome::Picked(id) => Asked::CircuitPicked(id),
            },
            RaceBox::Team(team) => match &mut team.chooser {
                Chooser::Race(page) => match page.update(input) {
                    team_select::Outcome::Stay => Asked::Nothing,
                    team_select::Outcome::Back => Asked::TeamLeft(page.chosen()),
                    team_select::Outcome::Picked(chosen) => Asked::TeamPicked(chosen),
                },
                Chooser::Cell(_) => Asked::Nothing,
            },
        };
        match asked {
            Asked::Nothing => None,
            Asked::Circuit(id) => {
                self.pick_circuit(id);
                None
            }
            Asked::CloseTrack => {
                self.racebox = None;
                self.keep();
                None
            }
            Asked::CircuitPicked(id) => {
                self.pick_circuit(Some(id));
                self.say_loading();
                self.entering = Some(Open::Team);
                None
            }
            Asked::TeamLeft(chosen) => {
                if let Some(chosen) = &chosen {
                    self.pick_team(chosen);
                }
                self.say_loading();
                self.entering = Some(Open::TrackAgain);
                None
            }
            Asked::TeamPicked(chosen) => {
                self.pick_team(&chosen);
                self.race_picked()
            }
        }
    }

    /// Puts `circuit` on the RACE page's TRACK row, as the desktop's cursor does.
    fn pick_circuit(&mut self, circuit: Option<String>) {
        let Some(circuit) = circuit else { return };
        if self.pick.circuit == circuit {
            return;
        }
        self.menu
            .seed("race.track", &Value::Text(circuit.as_str().into()));
        self.pick.change(
            &mut self.menu,
            self.offer.title(),
            (&self.shown.circuits, &self.strings),
            "race.track",
            circuit,
        );
        self.menu.settle();
    }

    /// Reads the circuit the cursor rests on, between frames: the GE is drained before the
    /// stills of the one before are freed.
    #[inline(never)]
    pub fn load_cards(&mut self, gpu: &mut gu::Gpu) {
        self.load_team_cards(gpu);
        self.load_chain_art(gpu);
        let Some(RaceBox::Track(track)) = &mut self.racebox else {
            return;
        };
        if !track.page.wants_load() {
            return;
        }
        gpu.drain();
        track.sheet.truncate(track.base);
        track.page.drop_cards();
        let started = crate::now();
        let free = crate::free().1;
        let title = self.offer.title();
        let mut archives = match oag_assets::Archives::open(&self.source, title) {
            Ok(archives) => archives,
            Err(error) => {
                self.lines.push(format!("the disc: {error}"));
                return;
            }
        };
        let lines = track.page.load(&mut archives, &self.source);
        self.lines.extend(lines);
        for (src, card) in &track.page.cards().cards {
            match card_band(card.placed.y, &card.texture) {
                Some(band) => track.sheet.push(band),
                None => self.lines.push(format!("{src}: too large for a texture")),
            }
        }
        gpu.flush();
        let bytes: usize = track.sheet[track.base..].iter().map(Band::bytes).sum();
        self.lines.push(format!(
            "Track Select's circuit read in {} ms; stills {} B, heap grew by {} B",
            crate::now().wrapping_sub(started) / 1000,
            bytes,
            free.saturating_sub(crate::free().1)
        ));
    }
}
