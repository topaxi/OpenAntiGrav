//! Pure's `SINGLE PLAYER` chain as this port runs it (`n3ds_drive::pure_campaign`), and the
//! `Team Selection` the last screen's event opens over its own sheet. Back from it lands on
//! the screen that picked the event; its pick goes onto the RACE page's TEAM and the event is
//! raced with it. A race starts with every page dropped, and ends on the menu, as the desktop's
//! does.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use n3ds_drive::field::Choice;
use n3ds_drive::menu::cell_choice;
use n3ds_drive::pure_campaign::{Campaign, Look, Outcome, RUNG};
use n3ds_drive::team_select::CellOutcome;

use oag_core::buttons::Input;
use oag_hud::sprite::Placed;
use oag_tables::pure_campaign::Event;
use oag_ui::frontend::Draw;

use super::team::{Chooser, TeamPages};
use super::{BODY, Front, ROWS, TITLE};
use crate::Power;
use crate::gu;
use crate::pages::{Band, card_band, sheet_bands};
use crate::records::Keeper;

pub(super) struct ChainPages {
    _chip: gu::Waits,
    campaign: Campaign,
    sheet: Vec<Band>,
    placed: Vec<(String, Placed)>,
    /// The bands of the campaign's own sheet, which the row art's follow.
    base: usize,
    /// The revision of the campaign's art in `sheet`.
    revision: u32,
    pub(super) card: Keeper,
    /// `Team Selection`, while a picked event waits on its team.
    pub(super) team: Option<Box<TeamPages>>,
    /// The event picked, whose `Team Selection` opens on the next frame.
    picked: Option<Box<Event>>,
    /// The event whose `Team Selection` is up.
    event: String,
}

impl ChainPages {
    pub(super) fn sheet(&self) -> &[Band] {
        self.team.as_ref().map_or(&self.sheet, |team| &team.sheet)
    }

    /// Takes newer row art: its stills alone are uploaded, over any given before. Returns
    /// their bytes where there was newer art.
    fn upload(&mut self, gpu: &mut gu::Gpu, lines: &mut Vec<String>) -> Option<usize> {
        let (cards, revision) = self.campaign.art();
        if revision == self.revision {
            return None;
        }
        self.revision = revision;
        // The last picture's list may still read the old bands.
        gpu.drain();
        self.sheet.truncate(self.base);
        let on_sheet = self.campaign.sheet().entries();
        self.placed = cards
            .iter()
            .map(|(src, card)| (src.clone(), card.placed))
            .chain(on_sheet.to_vec())
            .collect();
        for (src, card) in cards {
            match card_band(card.placed.y, &card.texture) {
                Some(band) => self.sheet.push(band),
                None => lines.push(format!("{src}: too large for a texture")),
            }
        }
        gpu.flush();
        Some(self.sheet[self.base..].iter().map(Band::bytes).sum())
    }
}

/// What a frame on these screens asked of the front end.
enum Asked {
    Nothing,
    Close,
    Choose(Box<Event>),
    Back(String, n3ds_drive::team_select::Chosen),
    Race(
        Box<oag_tables::race_campaign::Cell>,
        n3ds_drive::team_select::Chosen,
    ),
}

impl Front {
    /// Whether a picked event's `Team Selection` opens on the next frame.
    pub(super) fn chain_waits(&self) -> bool {
        self.chain
            .as_ref()
            .is_some_and(|chain| chain.picked.is_some())
    }

    #[inline(never)]
    pub(super) fn open_chain(&mut self) {
        let (card, lines) = Keeper::open();
        self.lines.extend(lines);
        let started = crate::now();
        let free = crate::free().1;
        let opened = Campaign::open(
            &self.source,
            self.offer.title(),
            &self.layout,
            &self.strings,
            card.records().store().clone(),
        )
        .and_then(|(campaign, lines)| {
            let sheet = sheet_bands(campaign.sheet())?;
            Ok((campaign, lines, sheet))
        });
        match opened {
            Ok((campaign, lines, sheet)) => {
                self.lines.extend(lines);
                let placed = campaign.sheet().entries().to_vec();
                let revision = campaign.art().1;
                self.lines.push(format!(
                    "Pure's campaign read in {} ms; heap grew by {} B",
                    crate::now().wrapping_sub(started) / 1000,
                    free.saturating_sub(crate::free().1)
                ));
                self.note = None;
                self.chain = Some(Box::new(ChainPages {
                    _chip: gu::Waits,
                    campaign,
                    base: sheet.len(),
                    sheet,
                    placed,
                    revision,
                    card,
                    team: None,
                    picked: None,
                    event: String::new(),
                }));
            }
            Err(error) => self.say(error),
        }
    }

    /// One frame on the chain's screens; `Some` when an event is raced.
    #[inline(never)]
    pub(super) fn update_chain(&mut self, input: &mut Input) -> Option<(Choice, Power)> {
        let started = crate::now();
        if let Some(event) = self.chain.as_mut().and_then(|chain| chain.picked.take()) {
            return self.open_event_team(&event);
        }
        let asked = {
            let chain = self.chain.as_mut()?;
            if let Some(team) = &mut chain.team {
                let outcome = match &mut team.chooser {
                    Chooser::Cell(cell) => cell.update(input),
                    Chooser::Race(_) => CellOutcome::Stay,
                };
                match outcome {
                    CellOutcome::Stay => Asked::Nothing,
                    CellOutcome::Back(browsed) => {
                        chain.team = None;
                        Asked::Back(chain.event.clone(), browsed)
                    }
                    CellOutcome::Race { cell, chosen, .. } => Asked::Race(cell, chosen),
                }
            } else {
                match chain.campaign.update(input, &self.skin) {
                    Outcome::Stay => Asked::Nothing,
                    Outcome::Closed => Asked::Close,
                    Outcome::Start(event) => Asked::Choose(event),
                }
            }
        };
        match asked {
            Asked::Nothing => {}
            Asked::Close => {
                self.chain = None;
                return None;
            }
            Asked::Choose(event) => {
                self.say_loading();
                if let Some(chain) = &mut self.chain {
                    chain.picked = Some(event);
                }
            }
            Asked::Back(name, chosen) => {
                self.pick_team(&chosen);
                if let Some(chain) = &mut self.chain {
                    chain.campaign.return_to(&name);
                }
            }
            Asked::Race(cell, chosen) => {
                self.pick_team(&chosen);
                return self.race_event(&cell);
            }
        }
        if let Some(chain) = &mut self.chain {
            let lines = chain.campaign.take_report();
            self.lines.extend(lines);
            if chain.campaign.art().1 != chain.revision {
                self.lines.push(format!(
                    "a row's art read in {} ms",
                    crate::now().wrapping_sub(started) / 1000
                ));
            }
        }
        None
    }

    /// Uploads the art of the row the cursor rests on, where it has been read.
    #[inline(never)]
    pub(super) fn load_chain_art(&mut self, gpu: &mut gu::Gpu) {
        let Some(chain) = &mut self.chain else {
            return;
        };
        let started = crate::now();
        if let Some(bytes) = chain.upload(gpu, &mut self.lines) {
            self.lines.push(format!(
                "a row's art uploaded in {} ms, {bytes} B",
                crate::now().wrapping_sub(started) / 1000
            ));
        }
    }

    /// Opens `event`'s `Team Selection`; an event whose page does not open is raced with the
    /// RACE page's team.
    #[inline(never)]
    fn open_event_team(&mut self, event: &Event) -> Option<(Choice, Power)> {
        self.note = None;
        match self.read_team(&event.cell, RUNG) {
            Ok(team) => {
                if let Some(chain) = &mut self.chain {
                    chain.team = Some(team);
                    chain.event.clone_from(&event.name);
                }
                None
            }
            Err(error) => {
                self.lines.push(error);
                self.race_event(&event.cell)
            }
        }
    }

    /// The race of `cell`, with the chain's screens dropped.
    #[inline(never)]
    fn race_event(&mut self, cell: &oag_tables::race_campaign::Cell) -> Option<(Choice, Power)> {
        match cell_choice(&self.pick, &self.offer, cell, RUNG) {
            Ok(choice) => {
                self.chain = None;
                Some((choice, self.settings.power()))
            }
            Err(error) => {
                self.say(error.to_string());
                None
            }
        }
    }

    /// The chain's screen, or its `Team Selection`, as it stands.
    #[inline(never)]
    pub(super) fn draw_chain(&mut self) {
        let Some(chain) = &self.chain else {
            return;
        };
        let Some(rows) = self.atlases[ROWS].as_ref() else {
            return;
        };
        let pictures = chain
            .team
            .as_ref()
            .map_or(&chain.placed, |team| &team.placed);
        let placed = |src: &str| {
            pictures
                .iter()
                .find(|(name, _)| name == src)
                .map(|(_, placed)| *placed)
        };
        let mut list: Vec<Draw> = match &chain.team {
            Some(team) => {
                let look = n3ds_drive::campaign::Look {
                    skin: &self.skin,
                    frame: &self.frame,
                    strings: &self.strings,
                };
                team.list(
                    &look,
                    &placed,
                    rows,
                    self.atlases[TITLE].as_ref(),
                    self.pens,
                )
            }
            None => chain.campaign.draw(
                &Look {
                    skin: &self.skin,
                    frame: &self.frame,
                    legend: self.legend.as_ref(),
                    rows,
                    small: self.atlases[BODY].as_ref(),
                    pens: self.pens,
                },
                &placed,
            ),
        };
        if let Some(note) = &self.note {
            list.push(super::note_draw(note));
        }
        self.paint(&list);
    }
}
