//! The campaign a source's `open_campaign` row opens: Pulse's grids ([`crate::campaign`]) or
//! Pure's `SINGLE PLAYER` chain ([`crate::pure_campaign`]), behind one set of calls, so a
//! port's screens hold either.

use crate::track_select::Card;
use oag_core::buttons::Input;
use oag_hud::sprite::Sheet;
use oag_records::Store;
use oag_tables::race_campaign::Cell;
use oag_title::Title;
use oag_ui::font::{Atlas, Pens};
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Skin};
use oag_ui_screens::campaign::footer::NavigationLegend;

use crate::{campaign, pure_campaign};

/// What the front end draws either campaign with.
pub struct Look<'a> {
    pub skin: &'a Skin,
    pub frame: &'a Frame,
    pub strings: &'a StringTable,
    pub legend: Option<&'a NavigationLegend>,
    pub rows: &'a Atlas,
    pub small: Option<&'a Atlas>,
    pub pens: Pens,
}

/// The campaign on show.
pub enum Campaign {
    Grids(Box<campaign::Campaign>),
    Chain {
        chain: Box<pure_campaign::Campaign>,
        /// The event last picked, whose screen Back from `Team Selection` lands on.
        event: Option<String>,
    },
}

impl Campaign {
    /// The campaign of the source at `source`, and what its load had to say.
    ///
    /// # Errors
    ///
    /// The disc's campaign or screens do not read.
    pub fn open(
        source: &str,
        title: &'static Title,
        layout: &crate::shell::Layout,
        strings: &StringTable,
        records: Store,
    ) -> Result<(Self, Vec<String>), String> {
        if title.campaign.list_entry.is_some() {
            let (chain, lines) =
                pure_campaign::Campaign::open(source, title, layout, strings, records)?;
            return Ok((
                Self::Chain {
                    chain: Box::new(chain),
                    event: None,
                },
                lines,
            ));
        }
        let (grids, lines) = campaign::Campaign::open(source, title, layout, strings, records)?;
        Ok((Self::Grids(Box::new(grids)), lines))
    }

    /// Locks the grid cells `raceable` refuses and returns how many. The chain lists only
    /// what its records open, and locks nothing here.
    pub fn lock_unraceable(&mut self, raceable: &dyn Fn(&Cell) -> bool) -> usize {
        match self {
            Self::Grids(grids) => grids.lock_unraceable(raceable),
            Self::Chain { .. } => 0,
        }
    }

    /// Whether a finished race offers `RETURN TO GRID`: the chain's ends on the menu, as the
    /// desktop's does.
    #[must_use]
    pub fn returns_to_grid(&self) -> bool {
        matches!(self, Self::Grids(_))
    }

    pub fn land_on(&mut self, cell: &str) {
        if let Self::Grids(grids) = self {
            grids.land_on(cell);
        }
    }

    /// The screen Back from a picked cell's `Team Selection` lands on.
    pub fn back_to_grids(&mut self) {
        match self {
            Self::Grids(grids) => grids.back_to_grids(),
            Self::Chain { chain, event } => {
                if let Some(event) = event.take() {
                    chain.return_to(&event);
                }
            }
        }
    }

    /// One frame's presses, Circle leaving a page.
    pub fn update(&mut self, input: &mut Input, skin: &Skin) -> campaign::Outcome {
        match self {
            Self::Grids(grids) => grids.update(input),
            Self::Chain { chain, event } => match chain.update(input, skin) {
                pure_campaign::Outcome::Stay => campaign::Outcome::Stay,
                pure_campaign::Outcome::Closed => campaign::Outcome::Closed,
                pure_campaign::Outcome::Start(picked) => {
                    *event = Some(picked.name.clone());
                    campaign::Outcome::Race {
                        cell: Box::new(picked.cell.clone()),
                        difficulty: pure_campaign::RUNG,
                    }
                }
            },
        }
    }

    /// Writes the rung and cursor the grids were left on.
    pub fn keep(&mut self, store: &mut Store) {
        if let Self::Grids(grids) = self {
            grids.keep(store);
        }
    }

    /// The textures the screens are drawn from.
    #[must_use]
    pub fn sheet(&self) -> &Sheet {
        match self {
            Self::Grids(grids) => grids.sheet(),
            Self::Chain { chain, .. } => chain.sheet(),
        }
    }

    /// The stills a port lays over [`Self::sheet`], and a number that moves when they are
    /// others. Pulse's grids have none.
    #[must_use]
    pub fn art(&self) -> (&[(String, Card)], u32) {
        match self {
            Self::Grids(_) => (&[], 0),
            Self::Chain { chain, .. } => chain.art(),
        }
    }

    /// The loader lines of what was read since the last call.
    pub fn take_report(&mut self) -> Vec<String> {
        match self {
            Self::Grids(_) => Vec::new(),
            Self::Chain { chain, .. } => chain.take_report(),
        }
    }

    /// The screen as it stands. `placed` finds a picture on [`Self::sheet`].
    #[must_use]
    pub fn draw(&self, look: &Look<'_>, placed: &dyn Fn(&str) -> Option<Placed>) -> Vec<Draw> {
        match self {
            Self::Grids(grids) => {
                let inner = campaign::Look {
                    skin: look.skin,
                    frame: look.frame,
                    strings: look.strings,
                };
                grids.draw(&inner, placed, (look.rows, None), &grids.footer())
            }
            Self::Chain { chain, .. } => {
                let inner = pure_campaign::Look {
                    skin: look.skin,
                    frame: look.frame,
                    legend: look.legend,
                    rows: look.rows,
                    small: look.small,
                    pens: look.pens,
                };
                chain.draw(&inner, placed)
            }
        }
    }
}
